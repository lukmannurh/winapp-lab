//! Set up portable Wine from an official source with hash verification.
//!
//! Proven build on this VM: Kron4ek Wine builds, wine-12.0-rc2-amd64-wow64,
//! tar SHA-256 f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421.
//! Download only from the official release page of the chosen build project.
//! A hash mismatch stops the setup. Nothing is extracted before verification.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use winapp::json::Value;
use winapp::proc;
use winapp::sha256;

pub const MAX_DOWNLOAD: u64 = 512 << 20;
pub const DEFAULT_NAME: &str = "wine-12.0-rc2-amd64-wow64.tar.xz";
pub const DEFAULT_SHA256: &str = "f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421";

pub fn known_hash(name: &str) -> Option<&'static str> {
    if name == DEFAULT_NAME {
        Some(DEFAULT_SHA256)
    } else {
        None
    }
}

/// Reject anything that is not a plain https URL with a sane file name.
pub fn check_url(url: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "download URL must be https".to_string())?;
    let (host, path) = match rest.split_once('/') {
        Some((h, p)) => (h, p),
        None => (rest, ""),
    };
    if host.is_empty() || host.contains('@') && host.split('@').next().unwrap_or("").is_empty() {
        return Err("download URL has no host".to_string());
    }
    let name = path.rsplit('/').next().unwrap_or("").to_string();
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err("download file name is not valid".to_string());
    }
    Ok(name)
}

/// curl arguments for a download. The protocol pins keep a redirect from
/// leaving https, even though check_url already refuses a plain http URL.
/// --max-time bounds a stalled peer that keeps the socket open.
fn curl_args(url: &str, part: &str) -> Vec<String> {
    vec![
        "-fL".to_string(),
        "--proto".to_string(),
        "=https".to_string(),
        "--proto-redir".to_string(),
        "=https".to_string(),
        "--retry".to_string(),
        "2".to_string(),
        "--connect-timeout".to_string(),
        "60".to_string(),
        "--max-time".to_string(),
        "1800".to_string(),
        "--max-filesize".to_string(),
        MAX_DOWNLOAD.to_string(),
        "-A".to_string(),
        "winrun-lab".to_string(),
        "-o".to_string(),
        part.to_string(),
        url.to_string(),
    ]
}

fn download(url: &str, dest: &Path) -> Result<PathBuf, String> {
    let name = check_url(url)?;
    std::fs::create_dir_all(dest)
        .map_err(|e| format!("cannot create {}: {}", dest.display(), e))?;
    let tar = dest.join(&name);
    let part = PathBuf::from(format!("{}.part", tar.display()));
    println!("download {}", url);
    let status = Command::new("curl")
        .args(curl_args(url, &part.to_string_lossy()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("cannot start curl: {}", e))?;
    if !status.status.success() {
        let _ = std::fs::remove_file(&part);
        let text = String::from_utf8_lossy(&status.stderr);
        return Err(format!(
            "download failed ({}): {}",
            status.status,
            proc::tail(text.as_bytes(), 200)
        ));
    }
    if let Ok(meta) = std::fs::metadata(&part) {
        if meta.len() > MAX_DOWNLOAD {
            let _ = std::fs::remove_file(&part);
            return Err("download above the 512 MB limit. Stopped.".to_string());
        }
    }
    std::fs::rename(&part, &tar).map_err(|e| format!("cannot rename download: {}", e))?;
    Ok(tar)
}

fn is_device(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::FileTypeExt;
    let ft = meta.file_type();
    ft.is_block_device() || ft.is_char_device() || ft.is_fifo() || ft.is_socket()
}

/// Extract into `dest` and refuse anything that escapes it.
pub fn extract_checked(tar: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest)
        .map_err(|e| format!("cannot create {}: {}", dest.display(), e))?;
    let out = Command::new("tar")
        .arg("-xJf")
        .arg(tar)
        .arg("-C")
        .arg(dest)
        .args(["--no-same-owner", "--no-same-permissions"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("cannot start tar: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "tar failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let root = dest
        .canonicalize()
        .map_err(|e| format!("cannot resolve {}: {}", dest.display(), e))?;
    let mut stack = vec![root.clone()];
    while let Some(current) = stack.pop() {
        let entries = match std::fs::read_dir(&current) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if is_device(&meta) {
                return Err(format!("device file in archive: {}", path.display()));
            }
            if meta.file_type().is_symlink() {
                let target = std::fs::canonicalize(&path)
                    .map_err(|_| format!("dangling or unsafe link: {}", path.display()))?;
                if !target.starts_with(&root) {
                    return Err(format!("unsafe link in archive: {}", path.display()));
                }
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(())
}

pub fn find_wine(root: &Path) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    let mut found: Vec<PathBuf> = Vec::new();
    while let Some(current) = stack.pop() {
        let entries = match std::fs::read_dir(&current) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if path.file_name().map(|n| n == "wine").unwrap_or(false)
                && path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n == "bin")
                    .unwrap_or(false)
                && proc::is_executable(&path)
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found.into_iter().next()
}

fn run_version(wine: &Path) -> Result<String, String> {
    let mut cmd = Command::new(wine);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("cannot run wine: {}", e))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() > Duration::from_secs(60) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("wine --version timed out".to_string());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("wait failed: {}", e)),
        }
    };
    let out = child.wait_with_output().ok();
    let text = out
        .map(|o| {
            let mut bytes = o.stdout;
            bytes.extend_from_slice(&o.stderr);
            String::from_utf8_lossy(&bytes).trim().to_string()
        })
        .unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "wine --version failed ({}): {}",
            status.code().unwrap_or(-1),
            proc::tail(text.as_bytes(), 200)
        ));
    }
    Ok(text)
}

pub struct SetupRequest {
    pub tar: Option<PathBuf>,
    pub url: Option<String>,
    pub sha256: Option<String>,
    pub dest: PathBuf,
}

pub fn run(req: &SetupRequest) -> Result<Value, String> {
    let tar = match (&req.tar, &req.url) {
        (Some(path), _) => Some(path.clone()),
        (None, Some(url)) => Some(download(url, &req.dest)?),
        (None, None) => None,
    };
    let tar = tar.ok_or_else(|| "tar file is missing".to_string())?;
    if !tar.is_file() {
        return Err(format!("{} is not a file", tar.display()));
    }
    let name = tar
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let expected = req
        .sha256
        .clone()
        .or_else(|| known_hash(&name).map(|s| s.to_string()))
        .ok_or_else(|| "SHA-256 is mandatory for an unknown file".to_string())?;
    let actual = sha256::of_file(&tar).map_err(|e| format!("cannot hash: {}", e))?;
    if actual != expected.to_lowercase() {
        return Err(format!(
            "hash mismatch: {} != {}. Stopped.",
            actual, expected
        ));
    }
    println!("hash matches: {}", actual);
    extract_checked(&tar, &req.dest)?;
    let wine =
        find_wine(&req.dest).ok_or_else(|| "wine binary not found after extraction".to_string())?;
    let version = run_version(&wine)?;
    println!("wine ready: {} :: {}", wine.display(), version);
    Ok(Value::Obj(vec![
        (
            "wine".to_string(),
            Value::Str(wine.to_string_lossy().to_string()),
        ),
        ("version".to_string(), Value::Str(version)),
        ("sha256".to_string(), Value::Str(actual)),
        (
            "tar".to_string(),
            Value::Str(tar.to_string_lossy().to_string()),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_only() {
        assert!(check_url("http://example.com/wine.tar.xz").is_err());
        assert!(check_url("https://example.com/wine.tar.xz").is_ok());
        assert!(check_url("https://example.com/").is_err());
        assert!(check_url("https://example.com/..").is_err());
        assert_eq!(
            check_url("https://example.com/a/b/wine-1.tar.xz").unwrap(),
            "wine-1.tar.xz"
        );
    }

    #[test]
    fn curl_stays_on_https_and_has_a_deadline() {
        let args = curl_args("https://example.com/wine.tar.xz", "/tmp/x.part");
        let pos = |needle: &str| args.iter().position(|a| a == needle);
        assert_eq!(args[pos("--proto").unwrap() + 1], "=https");
        assert_eq!(args[pos("--proto-redir").unwrap() + 1], "=https");
        assert_eq!(args[pos("--max-time").unwrap() + 1], "1800");
        assert!(args[pos("--max-filesize").unwrap() + 1] == MAX_DOWNLOAD.to_string());
        assert_eq!(args.last().unwrap(), "https://example.com/wine.tar.xz");
    }

    #[test]
    fn known_hashes_are_pinned() {
        assert_eq!(known_hash(DEFAULT_NAME), Some(DEFAULT_SHA256));
        assert_eq!(known_hash("other.tar.xz"), None);
        assert_eq!(DEFAULT_SHA256.len(), 64);
        assert!(DEFAULT_SHA256.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
