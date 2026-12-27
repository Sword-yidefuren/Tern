use super::{parse, valid_date, CampusIndex, Report};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

const PREFIX: &str = "gongwentong_daily_";
const ERROR_PREFIX: &str = "gongwentong_error_";
const MAX_REPORT: u64 = 2 * 1024 * 1024;
const CONFIG_ERROR: &str = "无法读取校园日报配置，请重新选择文件夹";
const FOLDER_ERROR: &str = "无法访问日报文件夹，请检查位置和读取权限";
const UNSAFE_PATH: &str = "请选择普通本机文件夹，不能使用网络路径、链接或重解析点";

fn file_info(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // The File owns a live handle; Windows writes the information for this exact open object.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

// Keep the parent handles (without FILE_SHARE_DELETE) alive while indexing/reading:
// validating just the last path component would allow traversal through a junction.
fn guard(folder: &str) -> Result<Vec<File>, String> {
    let path = Path::new(folder);
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(UNSAFE_PATH.into());
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return Err(UNSAFE_PATH.into());
    };
    if !matches!(parts.next(), Some(Component::RootDir))
        || folder.len() > 16_384
        || folder[2..].contains(':')
        || folder.chars().any(char::is_control)
        || parts.any(|p| !matches!(p, Component::Normal(_)))
    {
        return Err(UNSAFE_PATH.into());
    }
    let drive = [letter as u16, b':' as u16, b'\\' as u16, 0];
    // GetDriveTypeW: removable, fixed or RAM disk. In particular reject mapped network drives.
    if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6) {
        return Err(UNSAFE_PATH.into());
    }
    let mut parents: Vec<_> = path.ancestors().collect();
    if parents.len() > 128 {
        return Err("文件夹层级过深".into());
    }
    parents.reverse();
    parents
        .into_iter()
        .map(|dir| {
            let handle = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(dir)
                .map_err(|_| FOLDER_ERROR)?;
            let info = file_info(&handle).map_err(|_| FOLDER_ERROR)?;
            if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(UNSAFE_PATH.into());
            }
            if !handle.metadata().map_err(|_| FOLDER_ERROR)?.is_dir() {
                return Err(FOLDER_ERROR.into());
            }
            Ok(handle)
        })
        .collect()
}

fn open_plain(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let info = file_info(&file)?;
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || info.nNumberOfLinks != 1
        || !file.metadata()?.is_file()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

pub(super) fn load(config: &Path) -> Result<Option<String>, String> {
    let file = match open_plain(config) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(CONFIG_ERROR.into()),
    };
    let mut folder = String::new();
    file.take(16_385)
        .read_to_string(&mut folder)
        .map_err(|_| CONFIG_ERROR)?;
    if folder.is_empty() || folder.len() > 16_384 {
        return Err(CONFIG_ERROR.into());
    }
    Ok(Some(folder))
}

pub(super) fn connect(config: &Path, folder: &str) -> Result<bool, String> {
    let _parents = guard(folder)?;
    fs::read_dir(folder).map_err(|_| FOLDER_ERROR)?;
    if load(config).ok().flatten().as_deref() == Some(folder) {
        return Ok(false);
    }
    let error = "无法保存校园日报文件夹，请检查本机配置权限";
    fs::create_dir_all(config.parent().ok_or(error)?).map_err(|_| error)?;
    let tmp = config.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create_new(&tmp).map_err(|_| error)?;
    let result = file
        .write_all(folder.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    if result.and_then(|_| fs::rename(&tmp, config)).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(error.into());
    }
    Ok(true)
}

pub(super) fn disconnect(config: &Path) -> Result<(), String> {
    match fs::remove_file(config) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("无法清除校园日报配置，请检查本机配置权限".into()),
    }
}

pub(super) fn dates(folder: &str) -> Result<Vec<String>, String> {
    let _parents = guard(folder)?;
    let mut dates = Vec::new();
    for entry in fs::read_dir(folder).map_err(|_| FOLDER_ERROR)? {
        let entry = entry.map_err(|_| FOLDER_ERROR)?;
        let name = entry.file_name();
        let Some(date) = name
            .to_str()
            .and_then(|n| {
                n.strip_prefix(PREFIX)
                    .or_else(|| n.strip_prefix(ERROR_PREFIX))
            })
            .and_then(|n| n.strip_suffix(".json"))
            .filter(|d| valid_date(d))
        else {
            continue;
        };
        let meta = entry.metadata().map_err(|_| FOLDER_ERROR)?;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("日报文件夹内有同名链接或重解析点，请检查文件".into());
        }
        if meta.is_file() {
            if dates.len() >= 10_000 {
                return Err("日报数量过多，请选择较小的文件夹".into());
            }
            dates.push(date.to_owned());
        }
    }
    dates.sort_unstable_by(|a, b| b.cmp(a));
    dates.dedup();
    Ok(dates)
}

pub(super) fn index(config: &Path) -> Result<CampusIndex, String> {
    let folder = load(config)?;
    let (dates, error) = match folder.as_deref().map(dates) {
        Some(Ok(dates)) => (dates, None),
        Some(Err(error)) => (Vec::new(), Some(error)),
        None => (Vec::new(), None),
    };
    Ok(CampusIndex {
        folder,
        dates,
        error,
    })
}

pub(super) fn read_report(folder: &str, date: &str) -> Result<Report, String> {
    if !valid_date(date) {
        return Err("日报日期无效，请使用 YYYY-MM-DD".into());
    }
    let _parents = guard(folder)?;
    let path = Path::new(folder).join(format!("{PREFIX}{date}.json"));
    // A failed retry does not replace an earlier successful report.
    let issue_path = Path::new(folder).join(format!("{ERROR_PREFIX}{date}.json"));
    let issue_error = "无法读取采集状态，请重新检查";
    let issue = match open_plain(&issue_path) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(4097)
                .read_to_end(&mut bytes)
                .map_err(|_| issue_error)?;
            if bytes.len() > 4096 {
                return Err(issue_error.into());
            }
            let check: super::Issue = serde_json::from_slice(&bytes).map_err(|_| issue_error)?;
            if check.date != date || !super::valid_clock(&check.checked_at) {
                return Err(issue_error.into());
            }
            Some(check)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return Err(issue_error.into()),
    };
    let file = match open_plain(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && issue.is_some() => {
            return Ok(Report {
                date: date.to_owned(),
                articles: vec![],
                collection: None,
                issue,
            })
        }
        result => result.map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => "未找到这期日报，请刷新后重试",
            io::ErrorKind::InvalidData => "日报不是普通文件，请勿使用链接或重解析点",
            _ => "无法打开日报，请检查读取权限或稍后重试",
        })?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_REPORT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取日报，请稍后重试")?;
    if bytes.len() as u64 > MAX_REPORT {
        return Err("日报文件超过 2 MiB，已停止读取".into());
    }
    let mut report = parse(&bytes, date)?;
    report.issue = issue;
    Ok(report)
}
