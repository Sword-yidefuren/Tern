use std::ptr::{null_mut, write_volatile};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NOT_FOUND},
    Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    },
};

const TARGET: *const u16 = windows_sys::w!("com.tern.personal.desktop/DeepSeek/api.deepseek.com");
const MISSING: &str = "请先在设置中保存 DeepSeek API 密钥";
const INVALID: &str = "DeepSeek 密钥格式不正确，请检查后重新保存";
const DENIED: &str = "无法访问 Windows 凭据管理器，请检查当前用户权限";
const MAX_KEY: usize = 512;

pub(super) fn is_local_error(message: &str) -> bool {
    matches!(message, MISSING | INVALID | DENIED)
}

fn valid(key: &[u8]) -> bool {
    (16..=MAX_KEY).contains(&key.len())
        && key.starts_with(b"sk-")
        && key
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

// Never derive Debug, Clone or Serialize on native credential buffers.
pub(super) struct Secret<T: Default>(pub Vec<T>);
impl<T: Default> Drop for Secret<T> {
    fn drop(&mut self) {
        for element in &mut self.0 {
            // SAFETY: each element is initialized and exclusively borrowed. Used for u8/u16 only.
            unsafe { write_volatile(element, T::default()) };
        }
    }
}

pub(super) fn save(key: String) -> Result<(), String> {
    let mut secret = Secret(key.into_bytes());
    if !valid(&secret.0) {
        return Err(INVALID.into());
    }
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: TARGET.cast_mut(),
        UserName: windows_sys::w!("DeepSeek").cast_mut(),
        CredentialBlob: secret.0.as_mut_ptr(),
        CredentialBlobSize: secret.0.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: CredWriteW copies the input synchronously; the blob outlives the call.
    if unsafe { CredWriteW(&cred, 0) } == 0 {
        return Err(DENIED.into());
    }
    Ok(())
}

pub(super) fn delete() -> Result<(), String> {
    // SAFETY: TARGET is a static NUL-terminated string. Deletion is idempotent.
    unsafe {
        if CredDeleteW(TARGET, CRED_TYPE_GENERIC, 0) == 0 && GetLastError() != ERROR_NOT_FOUND {
            return Err(DENIED.into());
        }
    }
    Ok(())
}

fn with_key<T>(use_key: impl FnOnce(&[u8]) -> T) -> Result<T, String> {
    let mut raw = null_mut();
    // SAFETY: CredReadW returns one CredFree-owned allocation containing both
    // the record and its blob. Do not let borrowed data outlive that allocation.
    unsafe {
        if CredReadW(TARGET, CRED_TYPE_GENERIC, 0, &mut raw) == 0 {
            return Err(if GetLastError() == ERROR_NOT_FOUND {
                MISSING
            } else {
                DENIED
            }
            .into());
        }
        let ptr = (*raw).CredentialBlob;
        let len = (*raw).CredentialBlobSize as usize;
        let result = if ptr.is_null() || len > MAX_KEY {
            Err(INVALID.into())
        } else {
            let bytes = std::slice::from_raw_parts_mut(ptr, len);
            let result = if valid(bytes) {
                Ok(use_key(bytes))
            } else {
                Err(INVALID.into())
            };
            for b in bytes {
                write_volatile(b, 0);
            }
            result
        };
        CredFree(raw.cast());
        result
    }
}

pub(super) fn configured() -> Result<bool, String> {
    match with_key(|_| true) {
        Err(e) if e == MISSING => Ok(false),
        other => other,
    }
}

pub(super) fn headers() -> Result<Secret<u16>, String> {
    with_key(|key| {
        let mut chars = Vec::with_capacity(key.len() + 120);
        chars.extend(
            "Content-Type: application/json\r\nAccept: application/json\r\nAuthorization: Bearer "
                .encode_utf16(),
        );
        chars.extend(key.iter().copied().map(u16::from));
        chars.extend([13, 10, 0]);
        Secret(chars)
    })
}

#[test]
fn credential_validation_is_pure_and_rejects_header_injection() {
    let fake = format!("sk-{}", "z".repeat(32));
    assert!(valid(fake.as_bytes()));
    for suffix in [" ", "\r\nX: x", "\0", "，", "\t"] {
        assert!(!valid(format!("{fake}{suffix}").as_bytes()));
    }
    assert!(!valid(b""));
    assert!(!valid(format!("sk-{}", "z".repeat(MAX_KEY)).as_bytes()));
}
