use quick_xml::de::from_str;
use serde::{Deserialize, Serialize};
use std::{env, path::PathBuf, process::{Command, Stdio}};

const SOURCES: [(&str, &str, &str); 3] = [
    ("Codex", "模型动态", "https://learn.chatgpt.com/docs/changelog/rss.xml"),
    ("OpenAI", "模型动态", "https://openai.com/news/rss.xml"),
    ("Antigravity", "模型动态", "agy://changelog"),
];
const AGY_CHANGELOG_URL: &str = "https://antigravity.google/docs/changelog/?tab=cli";

#[derive(Debug, Serialize, Clone)]
pub struct NewsItem {
    pub title: String,
    pub source: String,
    pub category: String,
    pub kind: String,
    pub date: String,
    pub summary: String,
    pub url: String,
}

const COMMUNITY_ITEMS: [(&str, &str, &str, &str, &str); 1] = [
    (
        "Codex 额度明早 8 点前重置",
        "B站 · AI日报 12.19",
        "2026.12.19",
        "视频说明提到 OpenAI Codex 负责人 Tibo 预告全局额度将在北京时间 12 月 20 日早上 8 点前到账。这是社区线索，先以账号实际用量和官方公告为准。",
        "https://www.bilibili.com/zh-Hans/video/BV1RBULzGEB6/",
    ),
];

#[derive(Debug, Deserialize)]
struct Feed {
    channel: Channel,
}

#[derive(Debug, Deserialize)]
struct Channel {
    #[serde(rename = "item", default)]
    items: Vec<FeedItem>,
}

#[derive(Debug, Deserialize)]
struct FeedItem {
    title: Option<String>,
    link: Option<String>,
    description: Option<String>,
    #[serde(rename = "pubDate")]
    pub_date: Option<String>,
}

fn curl_path() -> Result<PathBuf, String> {
    let root = env::var_os("SystemRoot").ok_or("找不到 Windows 系统目录")?;
    let path = PathBuf::from(root).join("System32/curl.exe");
    path.is_file().then_some(path).ok_or("找不到系统 HTTPS 客户端".to_owned())
}

fn fetch(url: &str) -> Result<String, String> {
    let mut command = Command::new(curl_path()?);
    command
        .args([
            "--fail-with-body",
            "--silent",
            "--show-error",
            "--max-time",
            "12",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--url",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|_| "无法访问官方情报源")?;
    if !output.status.success() {
        return Err("官方情报源暂时不可用".into());
    }
    if output.stdout.len() > 8 * 1024 * 1024 {
        return Err("官方情报源返回内容过大".into());
    }
    String::from_utf8(output.stdout).map_err(|_| "官方情报源返回格式异常".into())
}

fn fetch_agy() -> Result<String, String> {
    let local = env::var_os("LOCALAPPDATA").ok_or("找不到用户应用目录".to_owned())?;
    let path = PathBuf::from(local).join("agy/bin/agy.exe");
    if !path.is_file() { return Err("找不到 Antigravity CLI".to_owned()) }
    let mut command = Command::new(path);
    command.args(["changelog"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|_| "无法读取 Antigravity 更新记录".to_owned())?;
    if !output.status.success() || output.stdout.len() > 512 * 1024 { return Err("Antigravity 更新记录暂时不可用".to_owned()) }
    String::from_utf8(output.stdout).map_err(|_| "Antigravity 更新记录格式异常".to_owned())
}

fn clean(value: Option<String>, max: usize) -> String {
    value
        .unwrap_or_default()
        .replace("\r", " ")
        .replace('\n', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

fn parse_feed(raw: &str, source: &str, category: &str) -> Vec<NewsItem> {
    let Ok(feed) = from_str::<Feed>(raw) else { return Vec::new() };
    feed.channel
        .items
        .into_iter()
        .filter_map(|item| {
            let title = clean(item.title, 140);
            let url = clean(item.link, 500);
            if title.is_empty() || !url.starts_with("https://") { return None }
            Some(NewsItem {
                title,
                source: source.to_owned(),
                category: category.to_owned(),
                kind: "official".to_owned(),
                date: clean(item.pub_date, 80),
                summary: clean(item.description, 260),
                url,
            })
        })
        .take(8)
        .collect()
}

fn parse_markdown(raw: &str, source: &str, category: &str, url: &str) -> Vec<NewsItem> {
    let mut result = Vec::new();
    let mut title = None;
    let mut summary = String::new();
    for line in raw.lines() {
        if let Some(next) = line.strip_prefix("## ").or_else(|| line.strip_prefix("### ")) {
            if let Some(title) = title.take() {
                result.push(NewsItem { title, source: source.to_owned(), category: category.to_owned(), kind: "official".into(), date: String::new(), summary: clean(Some(std::mem::take(&mut summary)), 260), url: url.to_owned() });
                if result.len() >= 8 { break }
            }
            title = Some(clean(Some(next.to_owned()), 140));
            summary.clear();
        } else if title.is_some() && !line.trim().is_empty() {
            summary.push(' ');
            summary.push_str(line.trim());
        }
    }
    if result.len() < 8 {
        if let Some(title) = title {
            result.push(NewsItem { title, source: source.to_owned(), category: category.to_owned(), kind: "official".into(), date: String::new(), summary: clean(Some(summary), 260), url: url.to_owned() });
        }
    }
    result
}

fn parse_agy(raw: &str) -> Vec<NewsItem> {
    let mut result = Vec::new();
    let mut title = None;
    let mut summary = String::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let is_version = trimmed.ends_with(':') && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit());
        if is_version {
            if let Some(title) = title.take() {
                result.push(NewsItem { title: format!("Antigravity CLI {title}"), source: "Antigravity".into(), category: "模型动态".into(), kind: "official".into(), date: String::new(), summary: clean(Some(std::mem::take(&mut summary)), 260), url: AGY_CHANGELOG_URL.into() });
                if result.len() >= 8 { break }
            }
            title = Some(trimmed.trim_end_matches(':').to_owned());
        } else if title.is_some() && trimmed.starts_with('·') {
            summary.push(' ');
            summary.push_str(trimmed.trim_start_matches('·').trim());
        }
    }
    if result.len() < 8 {
        if let Some(title) = title {
            result.push(NewsItem { title: format!("Antigravity CLI {title}"), source: "Antigravity".into(), category: "模型动态".into(), kind: "official".into(), date: String::new(), summary: clean(Some(summary), 260), url: AGY_CHANGELOG_URL.into() });
        }
    }
    result
}

#[tauri::command]
pub async fn fetch_news() -> Result<Vec<NewsItem>, String> {
    tauri::async_runtime::spawn_blocking(|| -> Result<Vec<NewsItem>, String> {
        let mut items = Vec::new();
        for (source, category, url) in SOURCES {
            if url == "agy://changelog" {
                let Ok(raw) = fetch_agy() else { continue };
                items.extend(parse_agy(&raw));
                continue;
            }
            let Ok(raw) = fetch(url) else { continue };
            if url.ends_with(".md") {
                items.extend(parse_markdown(&raw, source, category, url));
            } else {
                items.extend(parse_feed(&raw, source, category));
            }
        }
        items.extend(COMMUNITY_ITEMS.iter().map(|(title, source, date, summary, url)| NewsItem {
            title: (*title).to_owned(),
            source: (*source).to_owned(),
            category: "社区线索".to_owned(),
            kind: "community".to_owned(),
            date: (*date).to_owned(),
            summary: (*summary).to_owned(),
            url: (*url).to_owned(),
        }));
        (!items.is_empty()).then_some(items).ok_or("没有拿到可显示的官方情报".to_owned())
    })
    .await
    .map_err(|_| "更新情报中断".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::{parse_agy, parse_feed, parse_markdown, COMMUNITY_ITEMS};

    #[test]
    fn feed_parser_keeps_only_https_items() {
        let raw = r#"<rss><channel><item><title><![CDATA[ New model ]]></title><link>https://example.com/new</link><description> A useful update </description><pubDate>2026-12-20</pubDate></item><item><title>bad</title><link>http://example.com/bad</link></item></channel></rss>"#;
        let items = parse_feed(raw, "Test", "模型动态");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "New model");
        assert_eq!(items[0].summary, "A useful update");
        assert_eq!(items[0].kind, "official");
    }

    #[test]
    fn markdown_parser_extracts_recent_headings() {
        let items = parse_markdown("## First\nA short note\n### Second\nAnother note", "Test", "模型动态", "https://example.com/changelog.md");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "First");
        assert_eq!(items[1].summary, "Another note");
    }

    #[test]
    fn agy_parser_extracts_release_notes() {
        let items = parse_agy("1.6.1:\n· First change\n· Second change\n1.6.0:\n· Older change");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Antigravity CLI 1.6.1");
        assert!(items[0].summary.contains("First change"));
    }

    #[test]
    fn community_item_is_marked_as_unverified() {
        assert_eq!(COMMUNITY_ITEMS[0].1, "B站 · AI日报 12.19");
        assert!(COMMUNITY_ITEMS[0].3.contains("社区线索"));
        assert!(COMMUNITY_ITEMS[0].4.starts_with("https://www.bilibili.com/"));
    }
}
