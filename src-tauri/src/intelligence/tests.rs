use super::*;
use std::{
    fs,
    sync::atomic::{AtomicU32, Ordering},
};

struct Sample(PathBuf);
impl Sample {
    fn new() -> Self {
        static ID: AtomicU32 = AtomicU32::new(0);
        Self(std::env::temp_dir().join(format!(
            "tern-brief-{}-{}-{}.json",
            std::process::id(),
            beijing().unix_timestamp_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        )))
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn feed() -> Source {
    Source {
        title: "Codex release".into(),
        source: "Codex".into(),
        url: "https://learn.chatgpt.com/docs/changelog/".into(),
        date: "2026-12-21".into(),
        summary: "Simulated announcement".into(),
        kind: Kind::Official,
    }
}
fn draft(ids: &[usize], score: u8) -> Value {
    json!({"title":"滚动更新","summary":"分批开放","impact":"请先核实范围","score":score,"ids":ids})
}
fn response(events: Value) -> Value {
    json!({"usage":{"prompt_tokens":1000,"completion_tokens":500},"choices":[{"finish_reason":"stop","message":{"content":json!({"events":events}).to_string()}}]})
}

#[test]
fn portable_ledger_follows_active_profile_and_preserves_legacy() {
    let fixture = Sample::new();
    let root = &fixture.0;
    let portable = root.join("免安装版").join("TernData");
    let legacy = root.join("AppData");
    let name = "ds-brief-v1.json";
    let path = ledger_path(&portable, &legacy).unwrap();
    assert_eq!(path, portable.join(name));
    let now = beijing();
    let mut meter = Ledger::load(&path, now).unwrap();
    meter
        .analyze(
            &path,
            &mut |_, _| Ok(response(json!([]))),
            &json!({}),
            1_000_000,
        )
        .unwrap();
    assert_eq!(
        Ledger::load(&ledger_path(&portable, &legacy).unwrap(), now)
            .unwrap()
            .usage()
            .analyses,
        1
    );
    assert!(!legacy.exists());
    fs::create_dir_all(&legacy).unwrap();
    fs::rename(&path, legacy.join(name)).unwrap();
    assert_eq!(ledger_path(&portable, &legacy).unwrap(), legacy.join(name));
    meter.save(&path).unwrap();
    assert!(ledger_path(&portable, &legacy).is_err());
    assert_eq!(ledger_path(&portable, &portable).unwrap(), path);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_reservation_never_sends_a_request() {
    let fixture = Sample::new();
    fs::write(&fixture.0, b"not a directory").unwrap();
    let mut meter = Ledger::default();
    let error = meter
        .analyze(
            &fixture.0.join("test.json"),
            &mut |_, _| panic!("unexpected request"),
            &json!({}),
            1_000_000,
        )
        .unwrap_err();
    assert!(error.contains("创建目录") && meter.blocked);
}

#[test]
fn model_variants_keep_only_original_evidence() {
    let row = json!({"title":"模型更新","summary":"支持 Windows/Linux 开发","source_ids":["1"],"score":"85.0","confidence":"medium"});
    let mut raw = response(json!([]));
    raw["choices"][0]["message"]["content"] =
        json!(format!("```json\n{}\n```", json!({"events":[row]})));
    let out = evidence::decode(&raw, &[feed()], &mut vec![]).unwrap();
    assert_eq!(out[0].sources[0].url, feed().url);
    assert_eq!(out[0].score, 85);
    assert!(out[0].impact.contains("尚不明确"));
    for bad in [
        json!(["1.1"]),
        json!([0]),
        json!("https://example.org"),
        json!([1, 1]),
    ] {
        let mut row = draft(&[1], 80);
        row["ids"] = bad;
        assert!(
            evidence::decode(&response(json!([row])), &[feed()], &mut vec![])
                .err()
                .unwrap()
                .contains("引用异常 1")
        );
    }
}
#[test]
fn search_remains_readable_after_empty_model_output() {
    let f = Sample::new();
    let now = beijing();
    let mut calls = 0;
    let failure = run(
        &f.0,
        now,
        vec!["Codex".into()],
        vec![],
        10,
        &mut |endpoint, _| {
            calls += 1;
            if endpoint == SEARCH {
                Ok(json!({"results":[{"title":"Release","url":"https://openai.com/index/demo"}]}))
            } else {
                Ok(response(json!([])))
            }
        },
    );
    assert!(failure.err().unwrap().contains("空事件列表"));
    assert_eq!(calls, 2);
    let usage = Ledger::load(&f.0, now).unwrap().usage();
    assert_eq!(usage.cached[0].2[0].url, "https://openai.com/index/demo");
    assert_eq!(usage.analyses, 1);
}
#[test]
fn only_public_feeds_and_topics() {
    let mut other = feed();
    other.title = "A different release".into();
    let mut spoof = feed();
    spoof.url = "https://nbw.sztu.edu.cn/info/123/456.htm".into();
    let mut bad = feed();
    bad.summary = "公文通内容".into();
    let mut warnings = Vec::new();
    let found = evidence::feeds(vec![feed(), feed(), other, spoof, bad], &mut warnings).unwrap();
    assert_eq!(found.len(), 2);
    assert!(!warnings.is_empty());
    for t in [
        vec!["a".repeat(81)],
        vec!["a".into(); 4],
        vec!["校园公文通".into()],
        vec!["file:///secret".into()],
    ] {
        assert!(evidence::validate_topics(t).is_err())
    }
    let mut items = Vec::new();
    let results = json!([{"title":"abc","url":"https://openai.com/index/a#one"},{"title":"def","url":"https://openai.com/index/a/?utm_source=abc"},{"title":"私有","url":"http://127.0.0.1/"}]);
    evidence::extend(&mut items, evidence::found(results.as_array().unwrap()));
    assert_eq!(items.len(), 1);
    assert!(items[0].kind == Kind::Search)
}

#[test]
fn bad_citations_and_generated_urls_never_become_events() {
    let mut injected = draft(&[1], 40);
    injected["url"] = json!("https://other.example.com");
    let mut linked = draft(&[1], 80);
    linked["summary"] = json!("看 https://other.example.com");
    for row in [
        injected,
        linked,
        draft(&[0], 40),
        draft(&[1, 9], 40),
        draft(&[1, 1], 40),
        draft(&[1], 101),
    ] {
        assert!(evidence::decode(&response(json!([row])), &[feed()], &mut Vec::new()).is_err());
    }
}

#[test]
fn dual_sources_cache_restart_and_incremental_merge() {
    let fixture = Sample::new();
    let path = &fixture.0;
    let now = beijing();
    let topics = vec!["Codex".into()];
    let result=run(path,now,topics.clone(),vec![feed()],2,&mut |endpoint,body|{
        if endpoint==SEARCH{
            assert!(body["query"].as_str().unwrap().contains("after:"));
            Ok(json!({"results":[{"title":"Community report","snippet":"unverified","url":"https://github.com/openai/codex/issues/123","date":null}]}))
        }else{
            assert_eq!(body["thinking"]["type"],"disabled");assert!(body.get("tools").is_none());
            assert!(!body.to_string().contains("https://"));
            Ok(response(json!([draft(&[1,2],75)])))
        }
    }).unwrap();
    assert_eq!(result.events.len(), 1);
    assert_eq!(result.usage.spent, 0.011);
    let search = &result.events[0].sources[1];
    assert_eq!(search.source, "github.com");
    assert!(search.date.is_empty() && search.kind == Kind::Search);
    let cached = run(path, now, topics.clone(), vec![feed()], 2, &mut |_, _| {
        panic!("unexpected charge")
    })
    .unwrap();
    assert_eq!(cached.usage.analyses, 1);
    let mut more = feed();
    more.title = "Update".into();
    more.summary = "Additional evidence".into();
    let updated = run(
        path,
        now,
        topics,
        vec![feed(), more],
        2,
        &mut |endpoint, body| {
            assert_eq!(endpoint, CHAT);
            assert!(!body.to_string().contains("Simulated announcement"));
            Ok(response(json!([draft(&[1, 2], 94)])))
        },
    )
    .unwrap();
    assert_eq!(updated.events.len(), 1);
    assert_eq!(updated.events[0].sources.len(), 3);
}
#[test]
fn partial_search_failure_still_ranks_feed_and_other_topic() {
    let fixture = Sample::new();
    let now = beijing();
    let result=run(&fixture.0,now,vec!["a".into(),"b".into()],vec![feed()],2,&mut |url,body|{
        if url==CHAT{return Ok(response(json!([draft(&[1],10),draft(&[2],90)])))}
        if body["query"].as_str().unwrap().starts_with('a'){return Err("超时".into())}
        Ok(json!({"results":[{"title":"Other result","url":"https://github.com/example/project"}]}))
    }).unwrap();
    assert_eq!(result.events[0].score, 90);
    assert!(result.warning.contains("超时"));
    assert_eq!(result.usage.searches, 2);
}
#[test]
fn monthly_hold_survives_timeout_and_corrupt_ledger_fails_closed() {
    let fixture = Sample::new();
    let path = &fixture.0;
    let now = beijing();
    let mut ledger = Ledger::load(path, now).unwrap();
    let _ = ledger.analyze(path, &mut |_, _| Err("超时".into()), &json!({}), 1_000_000);
    let mut restored = Ledger::load(path, now).unwrap();
    assert!(restored.usage().spent > 0.0);
    assert!(restored
        .analyze(path, &mut |_, _| panic!("over budget"), &json!({}), 10)
        .is_err());
    assert_eq!(
        Ledger::load(path, now + time::Duration::days(32))
            .unwrap()
            .usage()
            .spent,
        0.
    );
    fs::write(path, b"bad").unwrap();
    assert!(Ledger::load(path, now).is_err());
}
