use super::credential;
use serde_json::Value;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{w, Win32::Networking::WinHttp::*};

const MAX_INPUT: usize = 512 * 1024;
const MAX_RESULT: usize = 2 * 1024 * 1024;
const SETUP: &str = "无法初始化 Windows 安全连接";
const BAD_INPUT: &str = "DeepSeek 请求类型或大小不符合限制";
const NETWORK: &str = "DeepSeek 连接中断或超时，请检查网络";
const RESPONSE: &str = "DeepSeek 响应过大或格式异常";
const CLIENT: &str = "DeepSeek 拒绝了请求，请检查模型或参数";
const AUTH: &str = "DeepSeek 身份验证失败，请检查密钥和访问权限";
const FUNDS: &str = "DeepSeek 余额不足，未继续调用";
const LIMITED: &str = "DeepSeek 请求过于频繁，请稍后重试";
const MAX_DURATION: Duration = Duration::from_secs(75);

pub(super) fn rejected(message: &str) -> bool {
    matches!(message, SETUP | BAD_INPUT | CLIENT | AUTH | FUNDS | LIMITED)
}

fn check_status(status: u32) -> Result<(), String> {
    Err(match status {
        200 => return Ok(()),
        400 | 404 | 422 => CLIENT,
        401 | 403 => AUTH,
        402 => FUNDS,
        429 => LIMITED,
        300..=399 => "DeepSeek 返回重定向，已停止请求",
        _ => "DeepSeek 服务暂时不可用",
    }
    .into())
}

// Each handle belongs to one synchronous operation. Locals are dropped in
// request -> connection -> session order. Never share a handle with another thread.
struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, String> {
        if raw.is_null() {
            Err(SETUP.into())
        } else {
            Ok(Self(raw))
        }
    }
    fn set(&self, option: u32, value: u32) -> Result<(), String> {
        // SAFETY: only DWORD options are used, with a live 4-byte argument.
        if unsafe { WinHttpSetOption(self.0, option, (&value as *const u32).cast(), 4) } == 0 {
            return Err(SETUP.into());
        }
        Ok(())
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this non-cloneable wrapper owns a non-null WinHTTP handle.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn prepare(endpoint: &str, body: &Value) -> Result<(*const u16, Vec<u8>), String> {
    let path = match endpoint {
        "/v1/tools/search" => w!("/v1/tools/search"),
        "/chat/completions" => w!("/chat/completions"),
        _ => return Err(BAD_INPUT.into()),
    };
    let data = serde_json::to_vec(body).map_err(|_| BAD_INPUT)?;
    if !body.is_object() || data.len() > MAX_INPUT {
        return Err(BAD_INPUT.into());
    }
    Ok((path, data))
}

fn bounded_read(
    mut read: impl FnMut(&mut [u8]) -> Result<usize, String>,
    start: Instant,
) -> Result<Value, String> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        if start.elapsed() >= MAX_DURATION {
            return Err(NETWORK.into());
        }
        let n = read(&mut buffer)?;
        if n == 0 {
            break;
        }
        if n > buffer.len() || n > MAX_RESULT - bytes.len() {
            return Err(RESPONSE.into());
        }
        bytes.extend_from_slice(&buffer[..n]);
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| RESPONSE)?;
    if !value.is_object() || value.get("error").is_some_and(|e| !e.is_null()) {
        return Err(RESPONSE.into());
    }
    Ok(value)
}

pub(super) fn post(endpoint: &str, body: &Value) -> Result<Value, String> {
    let (path, data) = prepare(endpoint, body)?;
    let header = credential::headers()?;
    let start = Instant::now();
    // SAFETY: static NUL-terminated host/verb/path, native-only header, bounded
    // JSON allocation alive until request close. No callbacks, retries or logs.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Tern/0.2"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ))?;
        session.set(WINHTTP_OPTION_CONNECT_RETRIES, 1)?;
        if WinHttpSetTimeouts(session.0, 5000, 8000, 10000, 45000) == 0 {
            return Err(SETUP.into());
        }
        let connection = Handle::new(WinHttpConnect(session.0, w!("api.deepseek.com"), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("POST"),
            path,
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        req.set(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES,
        )?;
        req.set(WINHTTP_OPTION_MAX_RESPONSE_HEADER_SIZE, 65536)?;
        if WinHttpSendRequest(
            req.0,
            header.0.as_ptr(),
            (header.0.len() - 1) as u32,
            data.as_ptr().cast(),
            data.len() as u32,
            data.len() as u32,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(NETWORK.into());
        }
        let mut status = 0u32;
        let mut length = 4u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut length,
            null_mut(),
        ) == 0
        {
            return Err(NETWORK.into());
        }
        // Never return provider diagnostics: even error bodies can reflect a credential.
        check_status(status)?;
        bounded_read(
            |buffer| {
                let budget = MAX_DURATION
                    .saturating_sub(start.elapsed())
                    .as_millis()
                    .clamp(1, 10000) as u32;
                req.set(WINHTTP_OPTION_RECEIVE_TIMEOUT, budget)
                    .map_err(|_| NETWORK)?;
                let mut count = 0;
                if WinHttpReadData(
                    req.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut count,
                ) == 0
                {
                    return Err(NETWORK.into());
                }
                Ok(count as usize)
            },
            start,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;
    #[test]
    fn routes_and_payloads_are_closed_before_credentials() {
        for ep in ["/v1/tools/search", "/chat/completions"] {
            assert!(prepare(ep, &json!({"text":"中文"})).is_ok());
            assert!(prepare(ep, &json!({"x":"a".repeat(MAX_INPUT)})).is_err());
            assert!(prepare(ep, &Value::Null).is_err());
        }
        for ep in [
            "/",
            "https://other.com/",
            "/chat/completions?x",
            "/v1/tools/search\0",
        ] {
            assert!(prepare(ep, &json!({})).is_err());
        }
    }
    #[test]
    fn no_redirects_or_ambiguous_refunds() {
        assert!(check_status(200).is_ok());
        for status in [301, 307, 308, 408, 500, 503] {
            assert!(!super::super::not_billed(
                &check_status(status).unwrap_err()
            ));
        }
        for status in [400, 401, 402, 403, 404, 422, 429] {
            assert!(super::super::not_billed(&check_status(status).unwrap_err()));
        }
    }
    #[test]
    fn bounded_json_ignores_untrusted_provider_errors() {
        let decode = |mut data: &[u8]| {
            bounded_read(|b| data.read(b).map_err(|_| NETWORK.into()), Instant::now())
        };
        assert_eq!(decode(br#"{"results":[]}"#).unwrap(), json!({"results":[]}));
        for body in ["", "<html>", "[]", "{\"error\":\"sensitive\"}"] {
            assert_eq!(decode(body.as_bytes()).unwrap_err(), RESPONSE);
        }
        assert_eq!(
            bounded_read(|b| Ok(b.len()), Instant::now()).unwrap_err(),
            RESPONSE
        );
        assert_eq!(
            bounded_read(
                |_| panic!("deadline must be checked before read"),
                Instant::now() - MAX_DURATION
            )
            .unwrap_err(),
            NETWORK
        );
    }
}
