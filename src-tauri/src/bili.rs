//! T-12. Poll fixed public collections in the desktop process, even with the WebView hidden.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use tauri::{Emitter, Manager};
use tauri_winrt_notification::Toast;

struct Feed {
    seed: &'static str,
    author: u64,
    season: u64,
    label: &'static str,
    interval: i64,
}
const JJ: u64 = 1802759954;
const FEEDS: [Feed; 3] = [
    Feed {
        seed: "BV1CgSLzsExH",
        author: JJ,
        season: 8820518,
        label: "渐近自由JJZY · 突发快讯",
        interval: 300,
    },
    Feed {
        seed: "BV1fiS5zmETf",
        author: 3706929260006322,
        season: 7569444,
        label: "黑鸦Heya · AI日报",
        interval: 600,
    },
    Feed {
        seed: "BV1MSSMz1ETi",
        author: JJ,
        season: 8305190,
        label: "渐近自由JJZY · AI日报",
        interval: 600,
    },
];

fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
fn valid_bv(id: &str) -> bool {
    id.len() == 12 && id.starts_with("BV") && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[derive(Clone, Serialize, Deserialize)]
struct Video {
    bv: String,
    title: String,
    published: i64,
    #[serde(default)]
    duration: u32,
    #[serde(default)]
    aid: u64,
    #[serde(default)]
    cid: u64,
}

fn parse(data: &str, feed: &Feed, at: i64) -> Result<Vec<Video>, String> {
    let response: serde_json::Value = serde_json::from_str(data).map_err(|_| "B 站返回格式异常")?;
    if response["code"] != 0 {
        return Err("B 站暂未提供合集，稍后重试".into());
    }
    let d = &response["data"];
    let season = &d["ugc_season"];
    if d["owner"]["mid"] != feed.author
        || season["id"] != feed.season
        || season["mid"] != feed.author
    {
        return Err("UP 主或合集已变化，请核对来源".into());
    }
    let mut videos = Vec::new();
    for section in season["sections"].as_array().ok_or("缺少合集分区")? {
        for ep in section["episodes"].as_array().ok_or("缺少投稿列表")? {
            let arc = &ep["arc"];
            let bv = ep["bvid"].as_str().unwrap_or_default();
            let published = arc["pubdate"].as_i64().unwrap_or_default();
            let title = arc["title"]
                .as_str()
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if arc["author"]["mid"] != feed.author
                || !valid_bv(bv)
                || title.is_empty()
                || title.len() > 1024
                || title.chars().any(char::is_control)
                || !(1..=at).contains(&published)
            {
                continue;
            }
            videos.push(Video {
                bv: bv.to_owned(),
                title,
                published,
                duration: arc["duration"]
                    .as_u64()
                    .or_else(|| ep["page"]["duration"].as_u64())
                    .unwrap_or_default() as u32,
                aid: ep["aid"].as_u64().unwrap_or_default(),
                cid: ep["cid"].as_u64().unwrap_or_default(),
            });
        }
    }
    videos.sort_by_key(|v| std::cmp::Reverse(v.published));
    let mut ids = HashSet::new();
    videos.retain(|v| ids.insert(v.bv.clone()));
    videos.truncate(20);
    if videos.is_empty() {
        return Err("未读到有效投稿，保留上次结果".into());
    }
    Ok(videos)
}

fn fetch(i: usize) -> Result<Vec<Video>, String> {
    let feed = &FEEDS[i];
    let url = format!(
        "https://api.bilibili.com/x/web-interface/view?bvid={}",
        feed.seed
    );
    let raw = crate::news::fetch(&url).map_err(|_| "未连上 B 站，稍后重试")?;
    parse(&raw, feed, now())
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Chapter {
    start: u32,
    title: String,
}
fn parse_chapters(raw: &str, video: &Video) -> Result<Vec<Chapter>, String> {
    let response: serde_json::Value = serde_json::from_str(raw).map_err(|_| "章节格式异常")?;
    let d = &response["data"];
    if response["code"] != 0 || d["aid"] != video.aid || d["cid"] != video.cid {
        return Err("暂时无法读取章节".into());
    }
    let mut list = Vec::new();
    if let Some(points) = d["view_points"].as_array() {
        for point in points {
            let Some(start) = point["from"].as_u64() else {
                continue;
            };
            let title = point["content"].as_str().unwrap_or_default().trim();
            if start < u64::from(video.duration) && !title.is_empty() && title.len() <= 1024 {
                list.push(Chapter {
                    start: start as u32,
                    title: title.to_owned(),
                });
            }
        }
    }
    list.sort_by_key(|p| p.start);
    list.dedup_by_key(|p| p.start);
    list.truncate(200);
    Ok(list)
}
fn fetch_chapters(video: &Video) -> Result<Vec<Chapter>, String> {
    let url = format!(
        "https://api.bilibili.com/x/player/v2?aid={}&cid={}",
        video.aid, video.cid
    );
    let raw = crate::news::fetch(&url).map_err(|_| "未连上 B 站")?;
    parse_chapters(&raw, video)
}
#[tauri::command]
pub async fn bili_chapters(
    bv: String,
    state: tauri::State<'_, Monitor>,
) -> Result<Vec<Chapter>, String> {
    if !valid_bv(&bv) {
        return Err("视频编号无效".into());
    }
    let cached = state
        .lock()
        .map_err(|_| "订阅状态不可用")?
        .cache
        .channels
        .iter()
        .flat_map(|c| c.videos.iter())
        .find(|v| v.bv == bv && v.aid > 0 && v.cid > 0 && v.duration > 0)
        .cloned();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(video) = cached {
            return fetch_chapters(&video);
        }
        // An older favorite or a 0.2.7 cache may only have the BV number.
        let url = format!("https://api.bilibili.com/x/web-interface/view?bvid={bv}");
        let raw = crate::news::fetch(&url).map_err(|_| "未连上 B 站")?;

        let d: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "视频格式异常")?;
        let d = &d["data"];
        if d["bvid"] != bv
            || !FEEDS
                .iter()
                .any(|f| d["owner"]["mid"] == f.author && d["ugc_season"]["id"] == f.season)
        {
            return Err("无法核对原视频".into());
        }
        let video = Video {
            bv,
            title: String::new(),
            published: 0,
            aid: d["aid"].as_u64().ok_or("缺少视频编号")?,
            cid: d["cid"].as_u64().ok_or("缺少分段编号")?,
            duration: d["duration"].as_u64().unwrap_or_default() as u32,
        };
        fetch_chapters(&video)
    })
    .await
    .map_err(|_| "读取章节中断".to_string())?
}

#[derive(Clone, Serialize)]
struct Reset {
    product: &'static str,
    target: i64,
    key: String,
}
static SPECULATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"[?？]|可能|或将|有望|疑似|传闻|猜测|预测|暗示|求重置|会不会|快回来|快来重置|未重置|并未|没有|取消|辟谣|不重置|还没|没重置|不会|何时|什么时候|能否|再次呼吁|上周|回顾|昨天|昨日|前天|据传|网传|爆料|教程|怎么|如何|按钮|重置机制|重置规则|开胃菜|呼吁|密码|上下文|密钥|重置设置|重置时间表|重置失败|尚未|并非"
).unwrap()
});
static RESET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"重置|额度(?:已|即将|全部|再次)?(?:刷新|补满|恢复|翻倍|补偿|到账)|(?:刷新|恢复|补满|补偿).{0,4}额度"
).unwrap()
});
static TARGET_DAY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:(\d{1,2})月)?(\d{1,2})\s*[日号]").unwrap());

fn china_day(t: i64) -> i64 {
    (t + 28800) / 86400
}
// Only unambiguous clauses justify a toast. Unknown titles remain readable in the feed.
fn reset(v: &Video) -> Option<Reset> {
    for clause in v.title.split(['；', ';', '|', '。', '｜']) {
        if SPECULATION.is_match(clause) || !RESET.is_match(clause) {
            continue;
        }
        let lower = clause.to_ascii_lowercase();
        let product = if lower.contains("codex") {
            "Codex"
        } else if lower.contains("antigravity")
            || lower.contains("gemini")
            || clause.contains("反重力")
        {
            if lower.contains("gemini")
                && !lower.contains("antigravity")
                && !clause.contains("反重力")
            {
                "Gemini"
            } else {
                "Antigravity"
            }
        } else if lower.contains("chatgpt") {
            "ChatGPT"
        } else if lower.contains("deepseek") {
            "DeepSeek"
        } else {
            continue;
        };
        let mut target = china_day(v.published);
        if let Some(cap) = TARGET_DAY.captures(clause) {
            let day = cap[2].parse::<u8>().ok()?;
            let month = cap.get(1).and_then(|m| m.as_str().parse::<u8>().ok());
            target = (target..=target + 7).find(|n| {
                time::OffsetDateTime::from_unix_timestamp(n * 86400)
                    .is_ok_and(|dt| dt.day() == day && month.is_none_or(|m| m == dt.month() as u8))
            })?;
        } else if ["明天", "明早", "明日", "今明", "明晨"]
            .iter()
            .any(|w| clause.contains(w))
        {
            target += 1;
        }
        return Some(Reset {
            product,
            target,
            key: format!("{product}:{target}"),
        });
    }
    None
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    channels: [Channel; 3],
    seen: Vec<String>,
    known: Vec<String>,
}
#[derive(Default, Serialize, Deserialize)]
struct Channel {
    videos: Vec<Video>,
    checked: i64,
    #[serde(skip)]
    failures: u32,
    #[serde(skip)]
    error: String,
    #[serde(skip)]
    due: i64,
}
fn remember(list: &mut Vec<String>, id: String) {
    if !list.contains(&id) {
        list.push(id);
    }
    if list.len() > 300 {
        list.remove(0);
    }
}

impl Cache {
    fn apply(
        &mut self,
        i: usize,
        result: Result<Vec<Video>, String>,
        at: i64,
    ) -> Vec<(Video, Option<Reset>)> {
        let ch = &mut self.channels[i];
        let mut alerts = vec![];
        match result {
            Err(e) => {
                ch.error = e;
                ch.failures = (ch.failures + 1).min(4);
                ch.due = at + (FEEDS[i].interval << (ch.failures - 1)).min(3600);
            }
            Ok(videos) => {
                for v in videos.iter().rev() {
                    let fresh = ch.checked > 0
                        && !self.seen.contains(&v.bv)
                        && (0..=6 * 3600).contains(&(at - v.published));
                    remember(&mut self.seen, v.bv.clone());
                    if let Some(event) = reset(v) {
                        if fresh
                            && event.target >= china_day(at)
                            && !self.known.contains(&event.key)
                        {
                            alerts.push((v.clone(), Some(event.clone())));
                        }
                        remember(&mut self.known, event.key);
                    } else if fresh {
                        alerts.push((v.clone(), None));
                    }
                }
                ch.videos = videos;
                ch.checked = at;
                ch.failures = 0;
                ch.error.clear();
                ch.due = at + FEEDS[i].interval;
            }
        }
        alerts
    }
}

#[derive(Clone, Serialize)]
pub struct Snapshot {
    feeds: Vec<FeedStatus>,
    videos: Vec<Post>,
    warning: String,
    last_alert: i64,
}
#[derive(Clone, Serialize)]
struct FeedStatus {
    label: &'static str,
    minutes: i64,
    checked: i64,
    error: String,
    busy: bool,
    due: i64,
}
#[derive(Clone, Serialize)]
struct Post {
    #[serde(flatten)]
    video: Video,
    source: &'static str,
    reset: Option<Reset>,
}

#[derive(Default)]
pub(crate) struct State {
    cache: Cache,
    notify: Option<bool>,
    uploads: bool,
    active: Option<usize>,
    warning: String,
    last_alert: i64,
    manual: i64,
}
type Monitor = Arc<Mutex<State>>;
impl State {
    fn snapshot(&self) -> Snapshot {
        let mut feeds = vec![];
        let mut videos = vec![];
        for (i, ch) in self.cache.channels.iter().enumerate() {
            let src = &FEEDS[i];
            feeds.push(FeedStatus {
                label: src.label,
                minutes: src.interval / 60,
                checked: ch.checked,
                error: ch.error.clone(),
                busy: self.active == Some(i),
                due: ch.due,
            });
            for v in &ch.videos {
                videos.push(Post {
                    video: v.clone(),
                    source: src.label,
                    reset: reset(v),
                });
            }
        }
        Snapshot {
            feeds,
            videos,
            warning: self.warning.clone(),
            last_alert: self.last_alert,
        }
    }
}

fn load(file: &Path) -> Cache {
    let cache = fs::metadata(file)
        .ok()
        .filter(|m| m.len() <= 256 * 1024)
        .and_then(|_| fs::read(file).ok())
        .and_then(|raw| serde_json::from_slice::<Cache>(&raw).ok())
        .unwrap_or_default();
    let valid = cache.channels.iter().all(|c| {
        c.videos.len() <= 20
            && c.videos.iter().all(|v| {
                valid_bv(&v.bv)
                    && v.title.len() <= 1024
                    && (1..=now() + 86400).contains(&v.published)
            })
    });
    if valid {
        cache
    } else {
        Cache::default()
    }
}
fn save(file: &Path, cache: &Cache) -> std::io::Result<()> {
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(cache)?)?;
    fs::rename(tmp, file)
}
fn show(id: &str, title: &str, body: &str) -> Result<(), String> {
    Toast::new(id)
        .title(title)
        .text1(body)
        .show()
        .map_err(|_| "系统通知发送失败，请检查 Windows 通知设置".into())
}

#[tauri::command]
pub fn test_notification(app: tauri::AppHandle) -> Result<(), String> {
    show(
        &app.config().identifier,
        "Tern · 通知测试",
        "这是一条测试消息。新投稿和额度快讯会在这里提醒你。",
    )
}

#[tauri::command]
pub fn bili_sync(
    state: tauri::State<'_, Monitor>,
    notify: bool,
    uploads: bool,
    refresh: bool,
) -> Result<Snapshot, String> {
    let mut state = state.lock().map_err(|_| "订阅状态不可用")?;
    state.notify = Some(notify);
    state.uploads = uploads;
    let at = now();
    if refresh && at - state.manual >= 60 {
        state.manual = at;
        for ch in &mut state.cache.channels {
            if ch.failures == 0 && at - ch.checked >= 60 {
                ch.due = 0
            }
        }
    }
    Ok(state.snapshot())
}

pub fn start(app: &tauri::AppHandle, profile: &Path) {
    let file = profile.join("bili-v1.json");
    let monitor = Arc::new(Mutex::new(State {
        cache: load(&file),
        ..Default::default()
    }));
    app.manage(monitor.clone());
    let app = app.clone();
    std::thread::spawn(move || loop {
        // Keep HTTP out of the lock. The window supplies its stored notification preference
        // before we start. A suspended PC resumes with the next due check.
        std::thread::sleep(Duration::from_secs(3));
        let i = {
            let Ok(mut s) = monitor.lock() else { return };
            if s.notify.is_none() {
                continue;
            }
            let Some(i) = s.cache.channels.iter().position(|c| c.due <= now()) else {
                continue;
            };
            s.active = Some(i);
            let _ = app.emit("bili-updated", s.snapshot());
            i
        };
        let result = fetch(i);
        let Ok(mut s) = monitor.lock() else { return };
        let ok = result.is_ok();
        let at = now();
        let alerts = s.cache.apply(i, result, at);
        s.active = None;
        if ok && save(&file, &s.cache).is_err() {
            s.warning = "订阅进度保存失败，重启后可能重复提醒".into();
        }
        for (video, event) in alerts {
            let title = match event {
                Some(e) if s.notify == Some(true) => {
                    format!("Tern · {} 额度线索 · 待核实", e.product)
                }
                None if s.uploads => format!("Tern · {}", FEEDS[i].label),
                _ => continue,
            };
            let body = video.title;
            match show(&app.config().identifier, &title, &body) {
                Ok(()) => s.last_alert = at,
                Err(e) => s.warning = e,
            }
        }
        let _ = app.emit("bili-updated", s.snapshot());
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1798246800;
    fn post(bv: &str, title: &str) -> Video {
        Video {
            bv: bv.into(),
            title: title.into(),
            published: T,
            duration: 63,
            aid: 11,
            cid: 22,
        }
    }
    #[test]
    fn verified_entries_only() {
        let f = &FEEDS[0];
        let episode = |id: &str, t: i64| serde_json::json!({"bvid":id,"arc":{"author":{"mid":JJ},"pubdate":t,"duration":63,"title":" test "}});
        let mut r = serde_json::json!({"code":0,"data":{"owner":{"mid":JJ},"ugc_season":{"mid":JJ,"id":f.season,"sections":[{"episodes":[episode(f.seed,T-1),episode("bad",T),episode(FEEDS[2].seed,T+1)]},{"episodes":[episode(f.seed,T),episode(FEEDS[2].seed,T-2)]}]}}});
        let items = parse(&r.to_string(), f, T).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].duration, 63);
        assert_eq!(items[0].published, T);
        assert_eq!(items[1].title, "test");
        assert!(parse(&r.to_string(), &FEEDS[2], T).is_err());
        r["data"]["owner"]["mid"] = 0.into();
        assert!(parse(&r.to_string(), f, T).is_err());
    }
    #[test]
    fn chapters_are_bounded_sorted_and_verified() {
        let v = post(FEEDS[0].seed, "测试");
        let mut raw = serde_json::json!({"code":0,"data":{"aid":11,"cid":22,"view_points":[{"from":60,"content":"末尾"},{"from":0,"content":"起点"},{"from":60,"content":"重复"},{"from":63,"content":"越界"},{"from":-1,"content":"负数"},{"from":3,"content":" "}]}});
        let points = parse_chapters(&raw.to_string(), &v).unwrap();
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].start, 0);
        assert_eq!(points[1].title, "末尾");
        raw["data"]["view_points"] = serde_json::Value::Null;
        assert!(parse_chapters(&raw.to_string(), &v).unwrap().is_empty());
        raw["data"]["cid"] = 33.into();
        assert!(parse_chapters(&raw.to_string(), &v).is_err());
    }

    #[test]
    fn ordinary_upload_and_legacy_cache() {
        let v: Video = serde_json::from_str(
            r#"{"bv":"BV1MSSMz1ETi","title":"旧视频","published":1798246800}"#,
        )
        .unwrap();
        assert_eq!(v.duration, 0);
        let mut db = Cache::default();
        assert!(db.apply(0, Ok(vec![v]), T).is_empty());
        let new = post(FEEDS[0].seed, "新投稿");
        let received = db.apply(0, Ok(vec![new.clone()]), T + 10);
        assert_eq!(received.len(), 1);
        assert!(received[0].1.is_none());
        assert!(db.apply(0, Ok(vec![new]), T + 20).is_empty());
        assert!(db
            .apply(0, Ok(vec![post("old", "过期")]), T + 21601)
            .is_empty());
    }
    #[test]
    #[ignore = "reads public chapters"]
    fn live_collections_chapters() {
        let videos = fetch(2).unwrap();
        let v = videos
            .iter()
            .find(|v| v.bv == FEEDS[2].seed)
            .unwrap_or(&videos[0]);
        let chapters = fetch_chapters(v).unwrap();
        println!("{}: {}s, {} chapters", v.bv, v.duration, chapters.len());
        assert!(!chapters.is_empty());
    }
    #[test]
    fn title_signals() {
        let check = |title: &str| reset(&post("a", title));
        let a = check("快讯！Tibo：Codex 已重置，明天继续！连续 2 次重置！").unwrap();
        let b = check("圣诞核弹！OpenAI 今明分两次重置Codex额度，Tibo深夜官宣").unwrap();
        assert_eq!(a.key, b.key);
        assert_eq!(a.target, china_day(T) + 1);
        assert_eq!(check("Codex 27 日早上重置").unwrap().key, a.key);
        assert_eq!(
            check("Antigravity 重置、支持中文；Tibo 人呢？快回来重置！")
                .unwrap()
                .product,
            "Antigravity"
        );
        for line in [
            "Codex重置密码",
            "Codex 额度还没有重置",
            "Codex 明天重置？",
            "呼吁Codex重置",
            "Codex重置上下文",
            "传闻 Codex 额度已刷新",
            "Codex 发布；Grok 重置",
            "Codex 机制更新",
            "Codex 昨天重置",
            "Codex 额度重置教程",
        ] {
            assert!(check(line).is_none(), "{line}");
        }
    }
    #[test]
    fn first_poll_restart_recovery_and_duplicate_event() {
        let mut db = Cache::default();
        for i in 0..3 {
            assert!(db
                .apply(i, Ok(vec![post(FEEDS[i].seed, "ChatGPT 额度重置")]), T)
                .is_empty());
        }
        db.apply(1, Err("offline".into()), T + 10);
        db.apply(1, Err("offline".into()), T + 620);
        assert_eq!(db.channels[1].due, T + 1820);
        assert_eq!(db.channels[1].videos.len(), 1);
        assert_eq!(db.channels[0].due, T + 300);
        let new = post("bv", "Codex 额度已刷新");
        assert_eq!(db.apply(0, Ok(vec![new.clone()]), T + 700).len(), 1);
        let mut db: Cache = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        assert!(db
            .apply(1, Ok(vec![new, post("other", "Codex 已重置")]), T + 1900)
            .is_empty());
        assert!(db
            .apply(2, Ok(vec![post("stale", "Gemini 额度重置")]), T + 21601)
            .is_empty());
    }
    #[test]
    #[ignore = "reads the three public Bilibili feeds"]
    fn live_collections() {
        let mut errors = 0;
        for (i, feed) in FEEDS.iter().enumerate() {
            match fetch(i) {
                Ok(entries) => println!(
                    "{}: {} retained, latest {}, signals {:?}",
                    feed.label,
                    entries.len(),
                    entries[0].published,
                    entries
                        .iter()
                        .filter_map(reset)
                        .map(|r| r.key)
                        .collect::<Vec<_>>()
                ),
                Err(e) => {
                    println!("{}: {}", feed.label, e);
                    errors += 1;
                }
            }
        }
        assert_eq!(errors, 0);
    }
}
