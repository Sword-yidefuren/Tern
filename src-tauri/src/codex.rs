//! Read a single snapshot over the official Codex app-server stdio protocol.
use crate::{Group, Snapshot, Window};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(12);
const IO_ERROR: &str = "Codex 通信中断，请稍后重试";
const INVALID: &str = "Codex 返回格式异常，请检查 CLI 版本";
const PLUGINS: &str = "无法确认插件已禁用，已停止查询";

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) && self.0.kill().is_ok() {
            let _ = self.0.wait();
        }
    }
}

/// The native caller selects the trusted installation, never a webview argument.
pub fn query(exe: &Path) -> Result<Snapshot, String> {
    if !exe.is_absolute()
        || !exe
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("codex.exe"))
    {
        return Err("未找到有效的 Codex CLI".into());
    }
    let mut command = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut server = Server(
        command
            .args(["--disable", "plugins", "app-server"])
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| "无法启动 Codex CLI")?,
    );
    let stdin = server.0.stdin.take().ok_or(IO_ERROR)?;
    let stdout = server.0.stdout.take().ok_or(IO_ERROR)?;
    let stderr = server.0.stderr.take().ok_or(IO_ERROR)?;

    // Keep both blocking pipe operations off the thread that owns the deadline.
    let (tx, rx) = mpsc::sync_channel(1);
    let (err_tx, err_rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.take(32 * 1024).read_to_end(&mut bytes);
            let text = String::from_utf8_lossy(&bytes).trim().to_owned();
            let _ = err_tx.send(text);
        })
        .map_err(|_| IO_ERROR)?;
    thread::Builder::new()
        .spawn(move || {
            let _ = tx.send(exchange(stdout, stdin));
        })
        .map_err(|_| IO_ERROR)?;
    let result = rx.recv_timeout(TIMEOUT).map_err(|e| match e {
        RecvTimeoutError::Timeout => "Codex 查询超时，请稍后重试",
        RecvTimeoutError::Disconnected => IO_ERROR,
    })?;

    // exchange has closed stdin. Allow a short clean shutdown before Drop reaps it.
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end && matches!(server.0.try_wait(), Ok(None)) {
        thread::sleep(Duration::from_millis(20));
    }
    result.map_err(|message| {
        let stderr = err_rx.try_recv().unwrap_or_default();
        if stderr.is_empty() { message.to_owned() } else { format!("{message}：{}", stderr.chars().take(500).collect::<String>()) }
    })
}

fn send(out: &mut impl Write, message: Value) -> Result<(), &'static str> {
    writeln!(out, "{message}")
        .and_then(|()| out.flush())
        .map_err(|_| IO_ERROR)
}

fn reply(input: &mut impl BufRead, id: u64, failure: &'static str) -> Result<Value, &'static str> {
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line).map_err(|_| IO_ERROR)? == 0 {
            return Err(IO_ERROR);
        }
        let mut msg: Value = serde_json::from_str(&line).map_err(|_| INVALID)?;
        // Notifications and server-initiated requests are not responses, even with the same id.
        if msg.get("method").is_some() || msg["id"].as_u64() != Some(id) {
            continue;
        }
        if msg.get("error").is_some() {
            return Err(failure);
        }
        if !msg["result"].is_object() {
            return Err(INVALID);
        }
        return Ok(msg["result"].take());
    }
}

fn exchange(input: impl Read, mut out: impl Write) -> Result<Snapshot, &'static str> {
    // Bound the entire session, including notifications and unterminated lines.
    let mut input = BufReader::new(input.take(4 * 1024 * 1024));
    send(
        &mut out,
        json!({"id":1, "method":"initialize", "params": {
            "clientInfo":{"name":"tern", "title":"Tern", "version":env!("CARGO_PKG_VERSION")},
            "capabilities": null
        }}),
    )?;
    reply(&mut input, 1, "Codex 初始化失败，请检查 CLI 版本")?;
    send(&mut out, json!({"method":"initialized"}))?;
    send(
        &mut out,
        json!({"id":2, "method":"config/read", "params": {
            "includeLayers":false, "excludeOrigins":true
        }}),
    )?;
    if reply(&mut input, 2, PLUGINS)?["config"]["features"]["plugins"].as_bool() != Some(false) {
        return Err(PLUGINS);
    }
    send(
        &mut out,
        json!({"id":3, "method":"account/rateLimits/read"}),
    )?;
    snapshot(&reply(
        &mut input,
        3,
        "无法读取额度，请检查 Codex 登录状态和网络",
    )?)
}

fn timestamp(value: &Value) -> Option<i64> {
    // Unix seconds only. Reject millisecond dates instead of silently guessing units.
    value.as_i64().filter(|t| (1..=253_402_300_799).contains(t))
}

fn group(id: &str, bucket: &Value) -> Option<Group> {
    let mut short = None;
    let mut week = None;
    for w in [&bucket["primary"], &bucket["secondary"]] {
        let Some(used) = w["usedPercent"].as_f64() else {
            continue;
        };
        let target = match w["windowDurationMins"].as_u64() {
            Some(300) => &mut short,
            Some(10080) => &mut week,
            _ => continue,
        };
        target.get_or_insert(Window {
            remaining: (100.0 - used).clamp(0.0, 100.0),
            reset: timestamp(&w["resetsAt"]),
        });
    }
    if short.is_none() && week.is_none() {
        return None;
    }
    let name = if id == "codex" {
        "Codex".to_owned()
    } else {
        bucket["limitName"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect()
    };
    Some(Group { name, short, week })
}

fn limit_id(bucket: &Value) -> Option<&str> {
    bucket["limitId"]
        .as_str()
        .or_else(|| bucket["limit_id"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn snapshot(data: &Value) -> Result<Snapshot, &'static str> {
    let mut buckets = BTreeMap::new();
    if let Some(map) = data["rateLimitsByLimitId"].as_object() {
        for (key, bucket) in map {
            let id = limit_id(bucket).unwrap_or(key.trim()).to_ascii_lowercase();
            if !id.is_empty() {
                buckets.entry(id).or_insert(bucket);
            }
        }
    }
    // The old single-bucket view mirrors a bucket, not necessarily the main one.
    let legacy = &data["rateLimits"];
    if let Some(id) = limit_id(legacy) {
        buckets.entry(id.to_ascii_lowercase()).or_insert(legacy);
    } else if buckets.is_empty() && legacy.is_object() {
        buckets.insert("codex".into(), legacy);
    }
    let mut groups = Vec::new();
    if let Some(main) = buckets.remove("codex").and_then(|b| group("codex", b)) {
        groups.push(main);
    }
    groups.extend(buckets.into_iter().filter_map(|(id, b)| group(&id, b)));

    // The API can omit or truncate details. Never infer the count from the rows.
    let summary = &data["rateLimitResetCredits"];
    let resets = summary["availableCount"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok());
    let expires = summary["credits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["status"] == "available" && resets != Some(0))
        .filter_map(|c| timestamp(&c["expiresAt"]))
        .min();
    if groups.is_empty() && resets.is_none() {
        return Err("Codex 未提供可显示的额度");
    }
    Ok(Snapshot {
        groups,
        resets,
        expires,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_checks_protocol_and_handles_notifications() {
        let fixture = concat!(
            r#"{"id":1,"result":{}}"#,
            "\n",
            r#"{"method":"notice"}"#,
            "\n",
            r#"{"id":2,"method":"server/request"}"#,
            "\n",
            r#"{"id":2,"result":{"config":{"features":{"plugins":false}}}}"#,
            "\n",
            r#"{"id":3,"result":{"rateLimits":{"primary":{"usedPercent":10.5,"windowDurationMins":300}}}}"#,
            "\n"
        );
        let mut out = Vec::new();
        let s = exchange(fixture.as_bytes(), &mut out).unwrap();
        assert_eq!(s.groups[0].short.as_ref().unwrap().remaining, 89.5);
        assert!(s.groups[0].week.is_none() && s.resets.is_none() && s.expires.is_none());
        let methods: Vec<_> = std::str::from_utf8(&out)
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).unwrap()["method"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            methods,
            [
                "initialize",
                "initialized",
                "config/read",
                "account/rateLimits/read"
            ]
        );
    }

    #[test]
    fn plugin_check_fails_closed_and_does_not_echo_errors() {
        for response in [
            json!({"id":2, "result":{}}),
            json!({"id":2, "result":{"config":{"features":{"plugins":true}}}}),
            json!({"id":2, "result":{"config":{"features":{"plugins":"false"}}}}),
            json!({"id":2, "error":{"message":"private server details"}}),
        ] {
            let input = format!("{}\n{response}\n", json!({"id":1,"result":{}}));
            let mut out = Vec::new();
            assert_eq!(exchange(input.as_bytes(), &mut out).err(), Some(PLUGINS));
            assert!(!std::str::from_utf8(&out).unwrap().contains("account/"));
        }
    }

    #[test]
    fn map_wins_over_mirror_and_duration_not_position_selects_window() {
        let s = snapshot(&json!({
            "rateLimitsByLimitId": {
                "a": {"limitId":"extra", "limitName":"Extra", "primary":{"windowDurationMins":300, "usedPercent":105}},
                "z": {"limit_id":"codex", "primary":{"windowDurationMins":10080,"usedPercent":20,"resetsAt":1900000000},
                    "secondary":{"windowDurationMins":300,"usedPercent":0}}
            },
            "rateLimits":{"limitId":"extra","primary":{"windowDurationMins":300,"usedPercent":17}},
            "rateLimitResetCredits":{"availableCount":8, "credits":[
                {"status":"redeemed", "expiresAt":1800000000},
                {"status":"available", "expiresAt":1900000000},
                {"status":"available", "expiresAt":1850000000}
            ]}
        })).unwrap();
        assert_eq!(s.groups.len(), 2);
        assert_eq!(s.groups[0].name, "Codex");
        assert_eq!(s.groups[0].week.as_ref().unwrap().reset, Some(1900000000));
        assert_eq!(s.groups[0].short.as_ref().unwrap().remaining, 100.0);
        assert_eq!(s.groups[1].short.as_ref().unwrap().remaining, 0.0);
        assert_eq!((s.resets, s.expires), (Some(8), Some(1850000000)));
    }

    #[test]
    fn missing_fields_are_not_estimates() {
        let s = snapshot(&json!({
            "rateLimits":{"primary":{"usedPercent":5}, "secondary":{"windowDurationMins":10080}},
            "rateLimitResetCredits":{"availableCount":3,"credits":null}
        }))
        .unwrap();
        assert!(s.groups.is_empty());
        assert_eq!((s.resets, s.expires), (Some(3), None));
        assert!(snapshot(&json!({"rateLimitResetCredits":{"credits":[]}})).is_err());
    }
}
