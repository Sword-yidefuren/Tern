//! Read-only public evidence in, dated source-backed events out. The model never gets tools,
//! a credential, a filesystem path or the ability to specify which links Tern will open.
mod evidence;
mod ledger;
#[cfg(test)]
mod tests;

use crate::provider;
use ledger::Ledger;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::Manager;
use time::{OffsetDateTime, UtcOffset};

type Api<'a> = dyn FnMut(&str, &Value) -> Result<Value, String> + 'a;
const SEARCH: &str = "/v1/tools/search";
const CHAT: &str = "/chat/completions";
const MAX_OUTPUT: u64 = 4096;
static ACTIVE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Official,
    Community,
    Search,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Source {
    title: String,
    source: String,
    url: String,
    date: String,
    summary: String,
    kind: Kind,
}
#[derive(Serialize, Deserialize, Clone)]
struct Event {
    title: String,
    summary: String,
    impact: String,
    score: u8,
    sources: Vec<Source>,
}
#[derive(Serialize)]
pub struct Usage {
    month: String,
    spent: f64,
    searches: u64,
    analyses: u64,
    cached: Vec<(String, i64, Vec<Source>)>,
}
#[derive(Serialize)]
pub struct Brief {
    events: Vec<Event>,
    warning: String,
    usage: Usage,
}

pub(crate) struct DataRoot(pub PathBuf);

fn path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let active = &app.state::<DataRoot>().0;
    let legacy = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "无法定位旧用量目录，已暂停调用")?;
    ledger_path(active, &legacy)
}

fn ledger_path(active: &Path, legacy: &Path) -> Result<PathBuf, String> {
    let name = "ds-brief-v1.json";
    let current = active.join(name);
    let old = legacy.join(name);
    // Never turn an unreadable ledger into a fresh monthly allowance.
    if current == old
        || !old
            .try_exists()
            .map_err(|_| "无法确认旧用量记录，已暂停调用")?
    {
        return Ok(current);
    }
    if current
        .try_exists()
        .map_err(|_| "无法确认当前用量记录，已暂停调用")?
    {
        return Err("发现两份用量记录，已暂停调用，请先核对账本".into());
    }
    Ok(old)
}
fn beijing() -> OffsetDateTime {
    OffsetDateTime::now_utc().to_offset(UtcOffset::from_hms(8, 0, 0).unwrap())
}

#[tauri::command]
pub async fn ds_usage(app: tauri::AppHandle) -> Result<Usage, String> {
    tauri::async_runtime::spawn_blocking(move || Ok(Ledger::load(&path(&app)?, beijing())?.usage()))
        .await
        .map_err(|_| "读取用量中断".to_owned())?
}

#[tauri::command]
pub async fn ds_brief(
    app: tauri::AppHandle,
    topics: Vec<String>,
    items: Vec<Source>,
    budget: u32,
) -> Result<Brief, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = ACTIVE
            .try_lock()
            .map_err(|_| "正在生成晨报，请勿重复提交")?;
        if !provider::ds_configured()? {
            return Err("请先在设置中配置 DeepSeek API 密钥".into());
        }
        run(
            &path(&app)?,
            beijing(),
            topics,
            items,
            budget,
            &mut provider::request,
        )
    })
    .await
    .map_err(|_| "生成晨报中断，请先检查本月用量".to_owned())?
}

fn run(
    path: &Path,
    now: OffsetDateTime,
    topics: Vec<String>,
    items: Vec<Source>,
    budget: u32,
    api: &mut Api<'_>,
) -> Result<Brief, String> {
    if !(1..=100).contains(&budget) {
        return Err("每月预算应为 1 至 100 元的整数".into());
    }
    let topics = evidence::validate_topics(topics)?;
    let mut warnings = Vec::new();
    let mut sources = evidence::feeds(items, &mut warnings)?;
    let mut ledger = Ledger::load(path, now)?;
    let cap = u64::from(budget) * 1_000_000;
    for topic in &topics {
        match ledger.search(path, api, topic, now, cap) {
            Ok(found) => evidence::extend(&mut sources, found),
            Err(e) => {
                warnings.push(format!("部分主题搜索未完成：{e}"));
                if ledger.blocked {
                    break;
                }
            }
        }
    }
    warnings.dedup();
    if sources.is_empty() {
        return Err(if warnings.is_empty() {
            "本次没有可分析的公开资料".into()
        } else {
            warnings.join("；")
        });
    }
    let (mut events, unseen) = ledger.hits(&topics, &sources);
    if unseen.is_empty() {
        warnings.push("原文未变，已复用本地分析".into());
    } else if !ledger.blocked {
        let body = evidence::prompt(&topics, &unseen, &events, now);
        let result = ledger
            .analyze(path, api, &body, cap)
            .and_then(|raw| evidence::decode(&raw, &unseen, &mut events));
        match result {
            Ok(new_events) => {
                let count = new_events
                    .iter()
                    .flat_map(|e| &e.sources)
                    .filter(|s| unseen.contains(s))
                    .count();
                if count < unseen.len() {
                    warnings.push("部分资料未形成可核验的事件".into())
                }
                ledger.remember(&topics, &new_events);
                if ledger.save(path).is_err() {
                    warnings.push("本次分析未能缓存，请检查磁盘空间".into())
                }
                events.extend(new_events);
            }
            Err(e) => warnings.push(e),
        }
    }
    if events.is_empty() {
        return Err(warnings.join("；"));
    }
    events.sort_by_key(|e| {
        std::cmp::Reverse((e.score, e.sources.iter().any(|s| s.kind == Kind::Official)))
    });
    Ok(Brief {
        events,
        warning: warnings.join("；"),
        usage: ledger.usage(),
    })
}
