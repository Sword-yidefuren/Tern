use super::*;
use std::fs;

const DAY: &str = "2026-12-21";
const SAMPLE: &[u8] = br#"{"date":"2026-12-21","articles":[
    {"title":"A","url":"https://nbw.sztu.edu.cn/info/1001/10001.htm","is_new":true,"tag":"extra"},
    {"title":"B","url":"https://nbw.sztu.edu.cn/info/1001/10002.htm"},
    {"title":"A","url":"https://nbw.sztu.edu.cn/info/1001/10001.htm","is_new":false}
]}"#;

#[test]
fn checks_dates_before_constructing_paths() {
    assert!(valid_date("2024-02-29"));
    for date in [
        "2026-02-29",
        "0000-01-01",
        "2026-03-32",
        "2026-13-01",
        "2026-00-00",
        "../..",
        "2026-12-21/..",
        "中文测试",
    ] {
        assert!(!valid_date(date));
        assert!(local::read_report("", date)
            .err()
            .unwrap()
            .contains("日期无效"));
    }
}

#[test]
fn checks_original_urls_and_browser_allowlist() {
    use crate::reference_url;
    for url in [
        "https://nbw.sztu.edu.cn/info/1001/10001.htm",
        "https://openai.com/index/news/",
        "https://www.bilibili.com/zh-Hans/video/BV1RBULzGEB6/",
        "https://antigravity.google/docs/changelog/?tab=cli",
    ] {
        assert!(reference_url(url).is_ok());
    }
    for url in [
        "https://nbw.sztu.edu.cn/info/",
        "https://nbw.sztu.edu.cn/info/../logout",
        "https://nbw.sztu.edu.cn/info/%2e%2e/info/x",
        "https://nbw.sztu.edu.cn/info/a%2fb",
        "https://nbw.sztu.edu.cn/info/a?next=a",
        "https://nbw.sztu.edu.cn:443/info/1",
        "https://a@nbw.sztu.edu.cn/info/1",
        "https://nbw.sztu.edu.cn.example.org/info/1",
        "https://www.bilibili.com/other",
        "https://openai.com.example.org/",
        "http://openai.com/",
        "file:///C:/data",
    ] {
        assert!(!valid_url(url));
        assert!(reference_url(url).is_err());
    }
}

#[test]
fn dedupes_by_url_and_keeps_unknown_flags_null() {
    let result = parse(SAMPLE, DAY).unwrap();
    assert_eq!(result.articles.len(), 2);
    assert_eq!(result.articles[0].is_new, Some(true));
    assert_eq!(result.articles[1].is_new, None);
    let value = serde_json::to_value(result).unwrap();
    assert!(value["articles"][1]["is_new"].is_null());
    assert_eq!(value["articles"][0].as_object().unwrap().len(), 5);
    assert!(parse(SAMPLE, "2026-12-20").is_err());
    assert!(parse(&SAMPLE[..35], DAY).is_err());
    let bad = String::from_utf8_lossy(SAMPLE).replace("nbw.sztu.edu.cn", "example.org");
    assert!(parse(bad.as_bytes(), DAY).is_err());
    assert!(parse(br#"{"date":"2026-12-21","articles":[]}"#, DAY)
        .unwrap()
        .articles
        .is_empty());
}

#[test]
fn folder_lifecycle_is_scoped_and_read_only() {
    let root = std::env::temp_dir().join(format!(
        "tern-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let config = root.join("config.txt");
    let dir = root.join("日报");
    let folder = dir.to_str().unwrap();
    fs::create_dir(&dir).unwrap();
    let source = dir.join("gongwentong_daily_2026-12-21.json");
    fs::write(&source, SAMPLE).unwrap();
    for name in [
        "gongwentong_daily_2026-12-20.json",
        "gongwentong_daily_2026-12-21.txt",
        "gongwentong_daily_2026-02-29.json",
        "other.json",
    ] {
        fs::write(dir.join(name), b"{").unwrap();
    }
    assert!(local::index(&config).unwrap().folder.is_none());
    assert!(local::connect(&config, folder).unwrap());
    assert!(!local::connect(&config, folder).unwrap());
    assert_eq!(local::index(&config).unwrap().dates, [DAY, "2026-12-20"]);
    assert_eq!(local::read_report(folder, DAY).unwrap().articles.len(), 2);
    let failure = dir.join("gongwentong_error_2026-12-21.json");
    let event = r#"{"date":"2026-12-21","reason":"network","checked_at":"09:10:00"}"#;
    fs::write(&failure, event).unwrap();
    assert_eq!(local::dates(folder).unwrap(), [DAY, "2026-12-20"]);
    let retry = local::read_report(folder, DAY).unwrap();
    assert_eq!(retry.articles.len(), 2);
    assert!(matches!(retry.issue.unwrap().reason, Reason::Network));
    fs::write(&failure, event.replace("network", "untrusted")).unwrap();
    assert!(local::read_report(folder, DAY).is_err());
    fs::remove_file(&failure).unwrap();
    let missing = dir.join("gongwentong_error_2026-12-22.json");
    fs::write(&missing, event).unwrap();
    assert!(local::read_report(folder, "2026-12-22").is_err());
    fs::write(&missing, event.replace(DAY, "2026-12-22")).unwrap();
    assert_eq!(local::dates(folder).unwrap()[0], "2026-12-22");
    let failed = local::read_report(folder, "2026-12-22").unwrap();
    assert!(failed.articles.is_empty() && failed.issue.is_some());
    fs::remove_file(missing).unwrap();
    assert!(local::read_report(folder, "2026-12-20").is_err());
    assert!(local::read_report(folder, "2026-12-19").is_err());
    assert!(local::dates(r"\\server\share").is_err());
    assert!(local::dates(r"C:\..\folder").is_err());
    let link = dir.join("gongwentong_daily_2026-12-22.json");
    fs::hard_link(&source, &link).unwrap();
    assert!(local::read_report(folder, DAY).is_err());
    fs::remove_file(link).unwrap();
    let large = dir.join("gongwentong_daily_2026-12-23.json");
    fs::File::create(large)
        .unwrap()
        .set_len(2 * 1024 * 1024 + 1)
        .unwrap();
    assert!(local::read_report(folder, "2026-12-23")
        .err()
        .unwrap()
        .contains("2 MiB"));
    let second = root.join("other");
    fs::create_dir(&second).unwrap();
    assert!(local::connect(&config, second.to_str().unwrap()).unwrap());
    fs::remove_dir(&second).unwrap();
    let index = local::index(&config).unwrap();
    assert_eq!(index.folder.as_deref(), second.to_str());
    assert!(index.error.is_some());
    local::disconnect(&config).unwrap();
    local::disconnect(&config).unwrap();
    assert!(local::index(&config).unwrap().folder.is_none());
    assert_eq!(fs::read(&source).unwrap(), SAMPLE);
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires an explicitly authorized local report folder"]
fn authorized_latest_report() {
    let folder = std::env::var("TERN_TEST_CAMPUS_FOLDER").expect("请显式指定测试目录");
    let dates = local::dates(&folder).unwrap();
    let report = local::read_report(&folder, dates.first().expect("没有日报")).unwrap();
    println!(
        "日报期数 {}，最新一期 {} 条，新增 {}，未知 {}",
        dates.len(),
        report.articles.len(),
        report
            .articles
            .iter()
            .filter(|a| a.is_new == Some(true))
            .count(),
        report
            .articles
            .iter()
            .filter(|a| a.is_new.is_none())
            .count()
    );
}

#[test]
fn collection_requires_consistent_counts_and_flags() {
    let good = r#"{"date":"2026-12-21","articles":[{"title":"Mock","url":"https://nbw.sztu.edu.cn/info/1/1.htm","is_new":false}],"collection":{"checked_at":"08:30:15","matched":1,"new_count":0}}"#;
    assert!(parse(good.as_bytes(), DAY).unwrap().collection.is_some());
    for bad in [
        good.replace("08:30", "28:30"),
        good.replace("false", "null"),
        good.replace(":1,", ":2,"),
        good.replace(":0}", ":1}"),
    ] {
        assert!(parse(bad.as_bytes(), DAY).is_err());
    }
}
