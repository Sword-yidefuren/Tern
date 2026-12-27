use std::net::{IpAddr, ToSocketAddrs};
use tauri::Url;

const DENIED: &str = "仅支持可验证的公网 HTTPS 来源，不支持本机、内网或校内链接";

// Keep feed filtering entirely offline. Resolve names only after the user
// chooses to open a source. IP literals and ambiguous URL spellings are rejected.
fn checked(input: &str) -> Option<Url> {
    if input.len() > 4096
        || input.contains(['\\', '"', '<', '>'])
        || input.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let raw = input
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    if raw.len() > 253 || !raw.contains('.') || !raw.is_ascii() {
        return None;
    }
    let url = Url::parse(input).ok()?;
    let host = url.domain()?;
    if !host.eq_ignore_ascii_case(raw) || host.parse::<IpAddr>().is_ok() {
        return None;
    }
    if host.split('.').any(|label| {
        label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return None;
    }
    let tld = host.rsplit('.').next()?;
    if tld.len() < 2 || !tld.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let reserved = [
        "localhost",
        "local",
        "internal",
        "home",
        "lan",
        "corp",
        "intranet",
        "private",
        "invalid",
        "test",
        "example",
        "onion",
        "arpa",
        "sztu.edu.cn",
        "nip.io",
        "sslip.io",
        "localtest.me",
        "lvh.me",
    ];
    if reserved.iter().any(|suffix| {
        host == *suffix
            || host
                .strip_suffix(suffix)
                .is_some_and(|prefix| prefix.ends_with('.'))
    }) {
        return None;
    }
    Some(url)
}

pub(crate) fn public_url(input: &str) -> bool {
    checked(input).is_some()
}

fn public_ip(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        // Accept only global unicast; exclude transition, documentation and special-use blocks.
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            matches!(seg[0], 0x2000..=0x3fff)
                && !matches!(seg, [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002 | 0x3fff, ..])
        }
    }
}

pub(super) fn open(input: &str) -> Result<(), String> {
    let url = checked(input).ok_or(DENIED)?;
    let host = url.domain().ok_or(DENIED)?;
    // Reject mixed DNS answers as well. The external browser owns any later
    // redirects and performs its own resolution; this is not a network sandbox.
    let mut addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|_| "无法核验来源地址，请检查网络")?
        .peekable();
    if addresses.peek().is_none() || !addresses.all(|a| public_ip(a.ip())) {
        return Err(DENIED.into());
    }
    crate::open_browser(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_plain_public_web_names() {
        for input in [
            "https://openai.com/index/news",
            "https://GitHub.com/a-b/c?q=中文#anchor",
            "https://news.example.com",
        ] {
            assert!(public_url(input), "{input}");
        }
        for input in [
            "file:///C:/",
            "javascript:alert(0)",
            "http://example.com/",
            "https://localhost/",
            "https://127.1",
            "https://0x7f000001",
            "https://[::1]",
            "https://10.0.0.1",
            "https://nbw.sztu.edu.cn/info/1",
            "https://SZTU.edu.cn",
            "https://x.local/",
            "https://example.com:443",
            "https://user@example.com/",
            "https://example.com\\@localhost",
            "https://127.0.0.1.nip.io",
            "https://a.b.corp",
            "https://a.com./",
            "https://localhost%2elocal/",
            "https://x.com/\r\n",
            "https://x.com/\"file",
        ] {
            assert!(!public_url(input), "{input}");
        }
    }
    #[test]
    fn dns_rejects_private_and_special_addresses_without_network() {
        for input in [
            "10.0.1.1",
            "172.31.2.1",
            "127.0.0.1",
            "169.254.169.254",
            "192.168.0.1",
            "100.64.0.1",
            "198.18.0.1",
            "255.255.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "fe80::2",
            "2001:db8::1",
            "2002:7f00:1::",
        ] {
            assert!(!public_ip(input.parse().unwrap()), "{input}");
        }
        for input in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public_ip(input.parse().unwrap()));
        }
    }
}
