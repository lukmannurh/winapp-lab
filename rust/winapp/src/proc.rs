//! Process helpers: PATH lookup, command output, readiness polling.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

pub fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return if is_executable(&p) { Some(p) } else { None };
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(md) => md.is_file() && md.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

pub fn run<S: AsRef<OsStr>>(program: S, args: &[&str]) -> std::io::Result<Output> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
}

pub fn run_env<S: AsRef<OsStr>>(
    program: S,
    args: &[&str],
    env: &[(String, String)],
) -> std::io::Result<Output> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output()
}

pub fn ok<S: AsRef<OsStr>>(program: S, args: &[&str]) -> bool {
    run(program, args)
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn ok_env<S: AsRef<OsStr>>(program: S, args: &[&str], env: &[(String, String)]) -> bool {
    run_env(program, args, env)
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Poll a predicate at 20 ms until it is true or the timeout passes.
pub fn wait_until<F: FnMut() -> bool>(mut predicate: F, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if predicate() {
            return true;
        }
        if start.elapsed() >= timeout {
            return predicate();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// TCP port check on the loopback interface, without a full HTTP client.
pub fn port_open(host: &str, port: u16) -> bool {
    use std::net::TcpStream;
    let target = format!("{}:{}", host, port);
    match target.parse() {
        Ok(addr) => TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok(),
        Err(_) => false,
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        home().join(rest)
    } else if path == "~" {
        home()
    } else {
        PathBuf::from(path)
    }
}

/// Keep only the last `limit` bytes of a byte string.
pub fn tail(bytes: &[u8], limit: usize) -> String {
    let start = bytes.len().saturating_sub(limit);
    String::from_utf8_lossy(&bytes[start..]).to_string()
}

pub fn free_mb(path: &Path) -> u64 {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    #[repr(C)]
    struct StatVfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        f_files: u64,
        f_ffree: u64,
        f_favail: u64,
        f_fsid: u64,
        f_flag: u64,
        f_namemax: u64,
        spare: [i32; 6],
    }
    extern "C" {
        fn statvfs(path: *const std::os::raw::c_char, buf: *mut StatVfs) -> i32;
    }
    let c = match CString::new(path.as_os_str().as_bytes()) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let mut buf = std::mem::MaybeUninit::<StatVfs>::zeroed();
    unsafe {
        if statvfs(c.as_ptr(), buf.as_mut_ptr()) != 0 {
            return 0;
        }
        let buf = buf.assume_init();
        (buf.f_bavail as u128 * buf.f_frsize as u128 / (1 << 20) as u128) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_echo() {
        assert!(which("sh").is_some());
        assert!(which("definitely-not-a-real-binary-xyz").is_none());
    }

    #[test]
    fn wait_until_gives_up() {
        let start = Instant::now();
        assert!(!wait_until(|| false, Duration::from_millis(60)));
        assert!(start.elapsed() >= Duration::from_millis(60));
    }

    #[test]
    fn tail_keeps_last_bytes() {
        assert_eq!(tail(b"abcdef", 3), "def");
        assert_eq!(tail(b"ab", 10), "ab");
    }

    #[test]
    fn port_check_is_closed_on_unused_port() {
        assert!(!port_open("127.0.0.1", 9));
    }
}
