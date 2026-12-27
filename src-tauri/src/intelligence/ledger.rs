use super::*;
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Read, Write},
};

// Costs are integer micro-yuan at peak rates, deliberately ignoring provider discounts.
const SEARCH_FEE: u64 = 5_000;
const CACHE_LIMIT: u64 = 8 * 1024 * 1024;
const WRITE_ERROR: &str = "本地用量记录写入失败，为避免超支已暂停调用";
const READ_ERROR: &str = "无法读取本地用量记录，为避免超支已暂停调用";
#[derive(Serialize, Deserialize)]
struct SearchCache {
    topic: String,
    at: i64,
    items: Vec<Source>,
}
#[derive(Serialize, Deserialize)]
struct CachedEvent {
    topics: Vec<String>,
    event: Event,
}
#[derive(Serialize, Deserialize, Default)]
pub(super) struct Ledger {
    month: String,
    micros: u64,
    searches: u64,
    analyses: u64,
    search_cache: Vec<SearchCache>,
    analysis_cache: Vec<CachedEvent>,
    #[serde(skip)]
    pub(super) blocked: bool,
}
impl Ledger {
    pub(super) fn load(path: &Path, now: OffsetDateTime) -> Result<Self, String> {
        let month = format!("{:04}-{:02}", now.year(), now.month() as u8);
        let mut data = match fs::File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(CACHE_LIMIT + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| READ_ERROR)?;
                if bytes.len() as u64 > CACHE_LIMIT {
                    return Err(READ_ERROR.into());
                }
                serde_json::from_slice::<Self>(&bytes).map_err(|_| READ_ERROR)?
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Self::default(),
            Err(_) => return Err(READ_ERROR.into()),
        };
        if data.month > month {
            return Err("本月早于已记录账期，请检查系统时间".into());
        }
        if data.month != month {
            data.month = month;
            data.micros = 0;
            data.searches = 0;
            data.analyses = 0;
        }
        Ok(data)
    }
    pub(super) fn usage(&self) -> Usage {
        Usage {
            month: self.month.clone(),
            spent: self.micros as f64 / 1e6,
            searches: self.searches,
            analyses: self.analyses,
            cached: self
                .search_cache
                .iter()
                .rev()
                .map(|entry| {
                    let items =
                        evidence::found(&entry.items.iter().map(|i| json!(i)).collect::<Vec<_>>());
                    (entry.topic.clone(), entry.at, items)
                })
                .collect(),
        }
    }
    pub(super) fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|_| WRITE_ERROR)?;
        if bytes.len() as u64 > CACHE_LIMIT {
            return Err(WRITE_ERROR.into());
        }
        let fail = |step: &str, e: std::io::Error| format!("{WRITE_ERROR}（{step}：{e}）");
        fs::create_dir_all(path.parent().ok_or(WRITE_ERROR)?).map_err(|e| fail("创建目录", e))?;
        let tmp = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| fail("创建临时文件", e))?;
        let written = f.write_all(&bytes).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = written
            .map_err(|e| fail("保存数据", e))
            .and_then(|_| fs::rename(&tmp, path).map_err(|e| fail("更新账本", e)))
        {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
    }
    // Record a worst-case hold before EACH outbound request. A crash, ambiguous network
    // error or missing usage leaves the hold in place, never resetting the monthly meter.
    fn charged(
        &mut self,
        path: &Path,
        api: &mut Api<'_>,
        endpoint: &str,
        body: &Value,
        cap: u64,
    ) -> Result<Value, String> {
        let search = endpoint == SEARCH;
        let hold = if search {
            SEARCH_FEE
        } else {
            // UTF-8 byte upper bound plus chat framing and the explicit generation limit.
            (body.to_string().len() as u64 + 2048) * 2 + MAX_OUTPUT * 8
        };
        if self.micros.saturating_add(hold) > cap {
            return Err("本月预算不足以覆盖下一次请求，已跳过调用".into());
        }
        self.micros += hold;
        if search {
            self.searches = self.searches.saturating_add(1)
        } else {
            self.analyses = self.analyses.saturating_add(1)
        }
        if let Err(e) = self.save(path) {
            self.blocked = true;
            return Err(e);
        }
        let result = api(endpoint, body);
        let actual = match &result {
            Err(e) if provider::not_billed(e) => 0,
            Err(_) => hold,
            Ok(v) if search => {
                if v["results"].as_array().is_some_and(Vec::is_empty) {
                    0
                } else {
                    hold
                }
            }
            Ok(v) => match (
                v["usage"]["prompt_tokens"].as_u64(),
                v["usage"]["completion_tokens"].as_u64(),
            ) {
                (Some(input), Some(output)) if input > 0 => input
                    .saturating_mul(2)
                    .saturating_add(output.saturating_mul(8)),
                _ => hold,
            },
        };
        let reserved = self.micros;
        self.micros = (self.micros - hold).saturating_add(actual);
        if let Err(e) = self.save(path) {
            self.blocked = true;
            self.micros = reserved;
            return Err(e);
        }
        result
    }
    pub(super) fn search(
        &mut self,
        path: &Path,
        api: &mut Api<'_>,
        topic: &str,
        now: OffsetDateTime,
        cap: u64,
    ) -> Result<Vec<Source>, String> {
        let stamp = now.unix_timestamp();
        self.search_cache
            .retain(|entry| (0..900).contains(&(stamp.saturating_sub(entry.at))));
        if let Some(hit) = self.search_cache.iter().find(|s| s.topic == topic) {
            return Ok(evidence::found(
                &hit.items.iter().map(|item| json!(item)).collect::<Vec<_>>(),
            ));
        }
        let since = now.date() - time::Duration::days(7);
        let body = json!({"query":format!("{topic} after:{since}"),"count":3,"need_content":true});
        let result = self.charged(path, api, SEARCH, &body, cap)?;
        let results = result["results"].as_array().ok_or("搜索响应缺少结果列表")?;
        let items = evidence::found(results);
        if items.is_empty() {
            return Err("未发现可用的公开链接".into());
        }
        self.search_cache.push(SearchCache {
            topic: topic.to_owned(),
            at: stamp,
            items: items.clone(),
        });
        if self.search_cache.len() > 12 {
            self.search_cache.remove(0);
        }
        if self.save(path).is_err() {
            self.blocked = true;
            return Err(WRITE_ERROR.into());
        }
        Ok(items)
    }
    pub(super) fn analyze(
        &mut self,
        path: &Path,
        api: &mut Api<'_>,
        body: &Value,
        cap: u64,
    ) -> Result<Value, String> {
        self.charged(path, api, CHAT, body, cap)
    }
    // Reuse only if every source of the prior event is still present, unchanged and
    // relevant to this topic selection. Partial matches cannot inherit its conclusions.
    pub(super) fn hits(&self, topics: &[String], sources: &[Source]) -> (Vec<Event>, Vec<Source>) {
        let mut remaining = sources.to_vec();
        let mut events = Vec::new();
        for hit in self.analysis_cache.iter().rev() {
            if hit.topics == topics
                && !hit.event.sources.is_empty()
                && hit.event.sources.iter().all(|s| remaining.contains(s))
            {
                remaining.retain(|s| !hit.event.sources.contains(s));
                events.push(hit.event.clone());
            }
        }
        events.reverse();
        (events, remaining)
    }
    pub(super) fn remember(&mut self, topics: &[String], events: &[Event]) {
        self.analysis_cache
            .extend(events.iter().map(|e| CachedEvent {
                topics: topics.to_vec(),
                event: e.clone(),
            }));
        let mut count = 0;
        let keep = self
            .analysis_cache
            .iter()
            .rev()
            .take_while(|entry| {
                count += entry.event.sources.len();
                count <= 256
            })
            .count();
        self.analysis_cache
            .drain(..self.analysis_cache.len() - keep);
    }
}
