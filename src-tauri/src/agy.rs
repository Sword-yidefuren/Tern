//! Parse `agy usage --json` (Antigravity CLI >= 1.5.22), never the rounded text table.
//! - <https://antigravity.google/docs/cli/commands/usage.md>
//! - Public output (including disabled buckets): <https://discuss.ai.google.dev/t/215495>
//! - Envelope and epoch sentinel: <https://github.com/get-bb/bb/commit/8564fa844b377f0342e59c7efbbdf8a98d206896>
//! - Bare groups fixture: <https://github.com/desplega-ai/agent-swarm/commit/f8317328949b4d954eb5e4641f1b7ab94535ab91>

use crate::{Group, Snapshot, Window};
use chrono::DateTime;
use serde_json::Value;

pub fn parse(raw: &str) -> Option<Snapshot> {
    let root: Value = serde_json::from_str(raw).ok()?;
    if root.get("status").is_some_and(|status| status != "SUCCESS") {
        return None;
    }
    let data = match root.get("command") {
        Some(command) if command["name"] == "usage" => &command["data"],
        Some(_) => return None,
        None => &root,
    };
    let mut groups: Vec<_> = data["groups"]
        .as_array()?
        .iter()
        .filter_map(group)
        .collect();
    groups.sort_by_key(|g| !g.name.to_ascii_lowercase().contains("gemini"));
    (!groups.is_empty()).then_some(Snapshot {
        groups,
        resets: None,
        expires: None,
    })
}

fn group(value: &Value) -> Option<Group> {
    let name = value["name"].as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let buckets = value["buckets"].as_array()?;
    let window = |kind: &str| {
        buckets
            .iter()
            .filter(|b| b["window"] == kind && b["disabled"] != true)
            .find_map(bucket)
    };
    let short = window("5h");
    let week = window("weekly");
    (short.is_some() || week.is_some()).then(|| Group {
        name: name.to_owned(),
        short,
        week,
    })
}

fn bucket(value: &Value) -> Option<Window> {
    // Count-only limits have no known denominator. Zero, however, is a valid fraction.
    let fraction = value["remaining_fraction"].as_f64()?;
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let reset = value["reset_time"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp())
        .filter(|&seconds| seconds > 0);
    Some(Window {
        remaining: fraction * 100.0,
        reset,
    })
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn prioritizes_gemini_without_mixing_groups_or_reporting_disabled_limits() {
        let raw = r#"{
          "status":"SUCCESS", "command":{"name":"usage","data":{"groups":[
            {"name":"Claude and GPT models","buckets":[
              {"window":"weekly","remaining_fraction":0},
              {"window":"5h","disabled":true,"remaining_fraction":1}
            ]},
            {"name":"Gemini Models","buckets":[
              {"window":"weekly","remaining_fraction":0.625,"reset_time":"2025-01-01T08:00:00+08:00"},
              {"window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}
            ]}
          ]}}
        }"#;
        let snapshot = parse(raw).unwrap();
        assert_eq!(snapshot.groups.len(), 2);
        let gemini = &snapshot.groups[0];
        assert_eq!(gemini.name, "Gemini Models");
        let week = gemini.week.as_ref().unwrap();
        assert_eq!(week.remaining, 62.5);
        assert_eq!(week.reset, Some(1_735_689_600));
        let short = gemini.short.as_ref().unwrap();
        assert_eq!(short.remaining, 100.0);
        assert_eq!(short.reset, None);
        let other = &snapshot.groups[1];
        assert!(other.short.is_none());
        assert_eq!(other.week.as_ref().unwrap().remaining, 0.0);
        assert_eq!((snapshot.resets, snapshot.expires), (None, None));
    }

    #[test]
    fn keeps_valid_fraction_when_reset_or_siblings_are_invalid() {
        let raw = r#"{"groups":[{"name":"Gemini Models","buckets":[
          {"window":"weekly","remaining_fraction":1.5},
          {"window":"5h","remaining_fraction":0.125,"reset_time":"bad"}
        ]}]}"#;
        let snapshot = parse(raw).unwrap();
        let group = &snapshot.groups[0];
        assert!(group.week.is_none());
        let short = group.short.as_ref().unwrap();
        assert_eq!(short.remaining, 12.5);
        assert_eq!(short.reset, None);
    }

    #[test]
    fn never_invents_a_percentage() {
        for raw in [
            "not JSON",
            r#"{"status":"ERROR","groups":[{"name":"G","buckets":[{"window":"5h","remaining_fraction":1}]}]}"#,
            r#"{"groups":[{"name":"G","buckets":[
              {"window":"weekly","remaining_amount":2},
              {"window":"5h","remaining_fraction":-1},
              {"window":"monthly","remaining_fraction":0.8}
            ]}]}"#,
        ] {
            assert!(parse(raw).is_none());
        }
    }
}
