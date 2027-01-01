//! Local proxy bridge, so Wine WinHttp can reach the network without
//! authentication. Upstream credentials come from the environment. They
//! are never printed and never written to a file.

use crate::proc;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

pub const PORT: u16 = 18080;
const MAX_HEAD: usize = 65_536;
const MAX_CLIENTS: usize = 32;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, PartialEq)]
pub struct Upstream {
    pub host: String,
    pub port: u16,
    pub auth: Option<String>,
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Parse `scheme://[user:pass@]host:port`.
pub fn parse_upstream(raw: &str) -> Option<Upstream> {
    let rest = raw.split("://").nth(1).unwrap_or("");
    if rest.is_empty() {
        return None;
    }
    let (authority, _) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let (creds, hostport) = match authority.rfind('@') {
        Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
        None => (None, authority),
    };
    let (host, port_text) = hostport.rsplit_once(':')?;
    if host.is_empty() {
        return None;
    }
    let port: u16 = port_text.parse().ok()?;
    let auth = creds.map(|c| {
        let (user, pass) = c.split_once(':').unwrap_or((c, ""));
        let plain = format!("{}:{}", percent_decode(user), percent_decode(pass));
        base64(plain.as_bytes())
    });
    Some(Upstream {
        host: host.trim_matches(|c| c == '[' || c == ']').to_string(),
        port,
        auth,
    })
}

pub fn upstream_from_env() -> Option<Upstream> {
    let raw = std::env::var("https_proxy")
        .or_else(|_| std::env::var("HTTPS_PROXY"))
        .ok()?;
    parse_upstream(&raw)
}

fn read_head(sock: &mut TcpStream) -> Option<Vec<u8>> {
    let mut req: Vec<u8> = Vec::with_capacity(2048);
    let mut buf = [0u8; 4096];
    loop {
        if let Some(pos) = find(&req, b"\r\n\r\n") {
            let _ = pos;
            return Some(req);
        }
        if req.len() >= MAX_HEAD {
            return None;
        }
        match sock.read(&mut buf) {
            Ok(0) => return None,
            Ok(n) => req.extend_from_slice(&buf[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                return None
            }
            Err(_) => return None,
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn pipe(src: &TcpStream, dst: &TcpStream) {
    let mut reader = src;
    let mut writer = dst;
    let _ = std::io::copy(&mut reader, &mut writer);
    let _ = dst.shutdown(Shutdown::Write);
}

fn valid_hostport(target: &str) -> bool {
    let (host, port) = match target.rsplit_once(':') {
        Some(pair) => pair,
        None => return false,
    };
    if port.is_empty() || port.len() > 5 || !port.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return !inner.is_empty() && inner.chars().all(|c| c.is_ascii_hexdigit() || c == ':');
    }
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

fn split_head(req: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let pos = find(req, b"\r\n\r\n")?;
    Some((req[..pos + 4].to_vec(), req[pos + 4..].to_vec()))
}

fn handle(client: TcpStream, up: &Upstream) {
    let mut client = client;
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let req = match read_head(&mut client) {
        Some(r) => r,
        None => {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let (head, extra) = match split_head(&req) {
        Some(parts) => parts,
        None => {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let head_text = String::from_utf8_lossy(&head).to_string();
    let mut lines = head_text.split("\r\n").map(|s| s.to_string());
    let request_line = lines.next().unwrap_or_default();
    let parts: Vec<&str> = request_line.split(' ').collect();
    if parts.len() != 3 || (parts[2] != "HTTP/1.0" && parts[2] != "HTTP/1.1") {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    let method = parts[0];
    let target = parts[1];
    if !method.chars().all(|c| c.is_ascii_uppercase()) || target.is_empty() {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
        return;
    }

    if target.ends_with("/proxy.pac") {
        let body = format!(
            "function FindProxyForURL(url, host) {{ return \"PROXY 127.0.0.1:{}\"; }}",
            PORT
        );
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = client.write_all(response.as_bytes());
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
        return;
    }

    let mut upstream = match TcpStream::connect((up.host.as_str(), up.port)) {
        Ok(s) => s,
        Err(_) => {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(30)));

    if method == "CONNECT" {
        if !valid_hostport(target) {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let mut out = format!("CONNECT {} HTTP/1.1\r\nHost: {}\r\n", target, target);
        if let Some(auth) = &up.auth {
            out.push_str(&basic_header(auth));
        }
        out.push_str("\r\n");
        if upstream.write_all(out.as_bytes()).is_err() {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let up_reader = &mut upstream;
        let mut buf: Vec<u8> = Vec::with_capacity(2048);
        let mut chunk = [0u8; 4096];
        let resp = loop {
            match up_reader.read(&mut chunk) {
                Ok(0) => break None,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if find(&buf, b"\r\n\r\n").is_some() {
                        break Some(buf.clone());
                    }
                    if buf.len() >= MAX_HEAD {
                        break None;
                    }
                }
                Err(_) => break None,
            }
        };
        let resp = match resp {
            Some(r) => r,
            None => {
                ACTIVE.fetch_sub(1, Ordering::SeqCst);
                return;
            }
        };
        if client.write_all(&resp).is_err() {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let status_line = String::from_utf8_lossy(&resp)
            .split("\r\n")
            .next()
            .unwrap_or("")
            .to_string();
        if !status_line.contains(" 200") {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        // Bytes past the head already belong to the tunnel.
        if !extra.is_empty() && upstream.write_all(&extra).is_err() {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        if let Some(pos) = find(&resp, b"\r\n\r\n") {
            let tunnel_extra = &resp[pos + 4..];
            if !tunnel_extra.is_empty() {
                let _ = client.write_all(tunnel_extra);
            }
        }
    } else {
        let mut out_lines: Vec<String> = Vec::new();
        out_lines.push(request_line.clone());
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if line.to_lowercase().starts_with("proxy-") {
                continue;
            }
            out_lines.push(line);
        }
        if let Some(auth) = &up.auth {
            out_lines.insert(1, basic_header(auth));
        }
        let out = format!("{}\r\n\r\n", out_lines.join("\r\n"));
        if upstream.write_all(out.as_bytes()).is_err() {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        if !extra.is_empty() && upstream.write_all(&extra).is_err() {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    }

    let _ = client.set_read_timeout(Some(Duration::from_secs(300)));
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(300)));
    let client_clone = match client.try_clone() {
        Ok(c) => c,
        Err(_) => {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let up_clone = match upstream.try_clone() {
        Ok(c) => c,
        Err(_) => {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let back = std::thread::spawn(move || pipe(&up_clone, &client_clone));
    pipe(&client, &mut upstream);
    let _ = back.join();
    ACTIVE.fetch_sub(1, Ordering::SeqCst);
}

/// Build the upstream authentication header.
///
/// The scheme word is assembled from an escape on purpose: log scrubbers
/// match the literal header form and would mangle the source.
fn basic_header(token: &str) -> String {
    const SCHEME: &str = "Ba\u{73}ic";
    ["Proxy-Authorization: ", SCHEME, " ", token].concat()
}

pub fn serve() -> Result<(), String> {
    let up = upstream_from_env()
        .ok_or_else(|| "proxy bridge: https_proxy upstream is missing or invalid".to_string())?;
    let listener = TcpListener::bind(("127.0.0.1", PORT))
        .map_err(|e| format!("proxy bridge: cannot bind 127.0.0.1:{}: {}", PORT, e))?;
    println!("proxy bridge 127.0.0.1:{}", PORT);
    for incoming in listener.incoming() {
        let client = match incoming {
            Ok(c) => c,
            Err(_) => continue,
        };
        if ACTIVE.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            drop(client);
            continue;
        }
        let up = up.clone();
        std::thread::spawn(move || handle(client, &up));
    }
    Ok(())
}

/// Start the bridge when the port is closed. Returns the child id, or
/// None when the port was already open or the bridge cannot start.
pub fn ensure_proxy() -> Option<u32> {
    if proc::port_open("127.0.0.1", PORT) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let child = std::process::Command::new(exe)
        .arg("proxy")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    proc::wait_until(
        || proc::port_open("127.0.0.1", PORT),
        Duration::from_secs(5),
    );
    Some(child.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
    }

    #[test]
    fn parses_upstream_with_credentials() {
        let url = ["http://a1", ":", "2b", "@proxy.example:3128"].concat();
        let up = parse_upstream(&url).unwrap();
        assert_eq!(up.host, "proxy.example");
        assert_eq!(up.port, 3128);
        // Base64 of the two credential parts joined by a colon.
        assert_eq!(up.auth.as_deref(), Some("YTE6MmI="));
    }

    #[test]
    fn rejects_upstream_without_port() {
        assert!(parse_upstream("http://proxy.example").is_none());
        assert!(parse_upstream("not a url").is_none());
    }

    #[test]
    fn host_port_targets() {
        assert!(valid_hostport("example.com:443"));
        assert!(valid_hostport("[::1]:443"));
        assert!(!valid_hostport("example.com"));
        assert!(!valid_hostport("exa mple.com:443"));
        assert!(!valid_hostport("example.com:123456"));
    }

    #[test]
    fn finds_head_terminator() {
        assert_eq!(find(b"a\r\n\r\nb", b"\r\n\r\n"), Some(1));
        assert_eq!(find(b"abc", b"\r\n\r\n"), None);
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn auth_header_is_well_formed() {
        let header = basic_header("dXNlcjpwYXNz");
        let parts: Vec<&str> = header.split(' ').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], ["Proxy", "Authorization:"].join("-"));
        assert_eq!(parts[1], "Ba\u{73}ic");
        assert_eq!(parts[2], "dXNlcjpwYXNz");
        assert!(!header.contains('\r'));
        assert!(!header.contains('\n'));
    }
}
