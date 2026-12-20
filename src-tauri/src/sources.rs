//! No webview-supplied command paths or arguments. Executables are proposed by
//! detection or the native picker and require an explicit per-provider opt-in.
use crate::{agy, codex, Snapshot};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{
    env, fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{mpsc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

const DB_ERROR: &str = "无法写入本地记录，请检查磁盘权限";
const NAMES: [&str; 2] = ["codex.exe", "agy.exe"];
fn valid(i: usize, p: &Path) -> bool {
    i < 2
        && p.is_absolute()
        && p.to_str()
            .is_some_and(|s| s.as_bytes().get(1) == Some(&b':'))
        && p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(NAMES[i]))
        && p.is_file()
}
fn discover(i: usize) -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("USERPROFILE")?);
    let local = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    let mut list = if i == 0 {
        let mut v = vec![
            home.join(".codex/bin/codex.exe"),
            home.join(".local/bin/codex.exe"),
            local.join("Programs/OpenAI/Codex/bin/codex.exe"),
            local.join("Programs/OpenAI/Codex/resources/codex.exe"),
            local.join("Programs/Codex/resources/codex.exe"),
            local.join("Microsoft/WindowsApps/codex.exe"),
        ];
        for sub in [".codex/bin", ".cache/codex/bin"] {
            let mut folders: Vec<_> = fs::read_dir(home.join(sub))
                .into_iter()
                .flatten()
                .flatten()
                .collect();
            folders
                .sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
            v.extend(folders.iter().map(|f| f.path().join("codex.exe")));
        }
        if let Some(roam) = env::var_os("APPDATA") {
            let pkg = PathBuf::from(roam).join("npm/node_modules/@openai");
            for sub in [
                "codex/node_modules/@openai/codex-win32-x64",
                "codex-win32-x64",
                "codex",
            ] {
                v.push(
                    pkg.join(sub)
                        .join("vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
                )
            }
        }
        v
    } else {
        vec![
            local.join("agy/bin/agy.exe"),
            home.join(".local/bin/agy.exe"),
            home.join(".antigravity/antigravity/bin/agy.exe"),
            home.join(".antigravity/bin/agy.exe"),
            local.join("Programs/Antigravity/bin/agy.exe"),
            local.join("Programs/Antigravity CLI/agy.exe"),
            local.join("Microsoft/WinGet/Links/agy.exe"),
        ]
    };
    if let Some(path) = env::var_os("PATH") {
        list.extend(
            env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(NAMES[i])),
        )
    }
    list.into_iter().find(|p| valid(i, p))
}

#[derive(Default)]
struct Entry {
    candidate: Option<PathBuf>,
    active: Option<PathBuf>,
    busy: bool,
    started: Option<Instant>,
}
pub struct Sources {
    db: Mutex<Option<Connection>>,
    entries: [Mutex<Entry>; 2],
}
#[derive(Serialize)]
pub struct Status {
    candidate: Option<PathBuf>,
    enabled: bool,
    history: Vec<(String, String, f64)>,
}
fn init(db: Connection) -> rusqlite::Result<Connection> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS sources(i INTEGER PRIMARY KEY,path TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS history(i INTEGER,day TEXT,category TEXT,used REAL,PRIMARY KEY(i,day));")?;
    Ok(db)
}
impl Sources {
    pub fn new(dir: PathBuf, portable: bool) -> Self {
        let db = fs::create_dir_all(&dir)
            .ok()
            .and_then(|_| Connection::open(dir.join("tern.db")).and_then(init).ok());
        let entries = std::array::from_fn(|i| {
            let active = db
                .as_ref()
                .and_then(|db| {
                    db.query_row("SELECT path FROM sources WHERE i=?", [i], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()
                    .ok()
                    .flatten()
                })
                .map(PathBuf::from);
            // Never auto-execute a path loaded from a potentially copied portable database.
            Mutex::new(Entry {
                candidate: active.clone().or_else(|| discover(i)),
                active: if portable { None } else { active },
                ..Entry::default()
            })
        });
        Self {
            db: Mutex::new(db),
            entries,
        }
    }
    fn entry(&self, i: usize) -> Result<std::sync::MutexGuard<'_, Entry>, String> {
        self.entries
            .get(i)
            .ok_or("未知来源")?
            .lock()
            .map_err(|_| "请重新打开应用".into())
    }
    fn database<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, String> {
        let mut guard = self.db.lock().map_err(|_| DB_ERROR)?;
        f(guard.as_mut().ok_or(DB_ERROR)?).map_err(|_| DB_ERROR.into())
    }
}

#[tauri::command]
pub fn sources(state: tauri::State<Sources>) -> Result<Vec<Status>, String> {
    (0..2)
        .map(|i| {
            let e = state.entry(i)?;
            let history = state.database(|db| {
                let mut q = db.prepare(
                    "SELECT day,category,used FROM history WHERE i=? ORDER BY day DESC LIMIT 7",
                )?;
                let rows = q.query_map([i], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()
            })?;
            Ok(Status {
                candidate: e.candidate.clone(),
                enabled: e.active.is_some(),
                history,
            })
        })
        .collect()
}
#[tauri::command]
pub fn pick(
    i: usize,
    window: tauri::WebviewWindow,
    state: tauri::State<Sources>,
) -> Result<Option<PathBuf>, String> {
    let filename = NAMES.get(i).ok_or("未知来源")?;
    let filter: Vec<_> = format!("官方命令行 ({filename})\0{filename}\0\0")
        .encode_utf16()
        .collect();
    let mut buffer = [0u16; 4096];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window.hwnd().map_err(|_| "窗口未就绪")?.0,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    // Synchronous, both buffers live until the modal dialog returns.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return Ok(None);
    }
    let n = buffer.iter().position(|&c| c == 0).ok_or("路径过长")?;
    let p = PathBuf::from(String::from_utf16(&buffer[..n]).map_err(|_| "无效路径")?);
    if !valid(i, &p) {
        return Err(format!("请从本机选择官方 {filename}"));
    }
    let mut e = state.entry(i)?;
    if e.active.is_some() {
        return Err("请先断开原连接".into());
    }
    e.candidate = Some(p.clone());
    Ok(Some(p))
}
#[tauri::command]
pub fn connect(i: usize, state: tauri::State<Sources>) -> Result<(), String> {
    let mut e = state.entry(i)?;
    let path = e
        .candidate
        .clone()
        .filter(|p| valid(i, p))
        .ok_or("请选择官方命令行程序")?;
    state.database(|db| {
        db.execute(
            "INSERT OR REPLACE INTO sources VALUES(?,?)",
            params![i, path.to_string_lossy()],
        )
    })?;
    e.active = Some(path);
    Ok(())
}
#[tauri::command]
pub fn disconnect(i: usize, state: tauri::State<Sources>) -> Result<(), String> {
    let mut e = state.entry(i)?;
    if e.busy {
        return Err("本轮查询结束后再试".into());
    }
    state.database(|db| {
        let t = db.transaction()?;
        t.execute("DELETE FROM sources WHERE i=?", [i])?;
        t.execute("DELETE FROM history WHERE i=?", [i])?;
        t.commit()
    })?;
    e.active = None;
    e.started = None;
    e.candidate = discover(i);
    Ok(())
}
fn google(path: &Path) -> Result<Snapshot, String> {
    let mut child = Command::new(path)
        .args(["usage", "--json"])
        .creation_flags(0x08000000)
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Antigravity CLI")?;
    let (tx, rx) = mpsc::sync_channel(1);
    let out = child.stdout.take().unwrap();
    thread::spawn(move || {
        let mut raw = String::new();
        let _ = tx.send(out.take(1024 * 1024).read_to_string(&mut raw).map(|_| raw));
    });
    let until = Instant::now() + Duration::from_secs(18);
    let success = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Antigravity 查询超时，请稍后重试".into());
            }
        }
    };
    if !success {
        return Err("请检查 agy 版本、网络与 Google 登录状态".into());
    }
    let raw = rx
        .recv_timeout(Duration::from_millis(500))
        .ok()
        .and_then(Result::ok)
        .ok_or("未收到有效回复")?;
    agy::parse(raw.trim_start_matches('\u{feff}'))
        .ok_or("未返回可显示的窗口，请确认使用 Google 账号而非 API Key".into())
}
#[tauri::command]
pub async fn refresh(i: usize, state: tauri::State<'_, Sources>) -> Result<Snapshot, String> {
    let path = {
        let mut e = state.entry(i)?;
        let p = e.active.clone().ok_or("尚未连接")?;
        if !valid(i, &p) {
            return Err("找不到原命令行，请断开后重新选择".into());
        }
        if e.busy
            || e.started
                .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
        {
            return Err("请稍后再刷新".into());
        }
        e.busy = true;
        e.started = Some(Instant::now());
        p
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        if i == 0 {
            codex::query(&path)
        } else {
            google(&path)
        }
    })
    .await;
    let mut e = state.entry(i)?;
    e.busy = false;
    let snapshot = result.map_err(|_| "查询中断")??;
    if let Some(g) = snapshot.groups.first() {
        if let Some(week) = &g.week {
            let today = chrono::Local::now().date_naive();
            if week
                .reset
                .is_none_or(|t| t > chrono::Utc::now().timestamp())
            {
                state.database(|db| {
                    let t = db.transaction()?;
                    t.execute(
                        "DELETE FROM history WHERE i=? AND day<?",
                        params![i, (today - chrono::Days::new(6)).to_string()],
                    )?;
                    t.execute(
                        "INSERT OR REPLACE INTO history VALUES(?,?,?,?)",
                        params![i, today.to_string(), g.name, 100. - week.remaining],
                    )?;
                    t.commit()
                })?;
            }
        }
    }
    Ok(snapshot)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_store_and_dedup() {
        let db = init(Connection::open_in_memory().unwrap()).unwrap();
        for used in [17., 26.] {
            db.execute(
                "INSERT OR REPLACE INTO history VALUES(0,'2026-12-19','Codex',?)",
                [used],
            )
            .unwrap();
        }
        assert_eq!(
            db.query_row("SELECT sum(used) FROM history", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            26.
        );
    }
    #[test]
    fn reject_untrusted_locations() {
        for path in [
            "codex.exe",
            "C:\\Windows\\explorer.exe",
            r"\\server\share\codex.exe",
        ] {
            assert!(!valid(0, Path::new(path)));
        }
    }
}
