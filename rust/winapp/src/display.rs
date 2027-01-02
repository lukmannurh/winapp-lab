//! Virtual display control.

use crate::cfg::{runtime_dir, Config};
use crate::proc;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn display_up(cfg: &Config) -> bool {
    // A socket file alone is not proof: after a kill or machine
    // restart it stays behind with no Xvfb behind it, and apps then
    // quit on a dead display. Connect to prove it lives; clear a
    // stale socket and lock so Xvfb can start again.
    let num = cfg.display.rsplit(':').next().unwrap_or("");
    let num = num.split('.').next().unwrap_or("");
    let sock = format!("/tmp/.X11-unix/X{}", num);
    if std::path::Path::new(&sock).exists() {
        use std::os::unix::net::UnixStream;
        match UnixStream::connect(&sock) {
            Ok(_) => return true,
            Err(_) => {
                std::fs::remove_file(&sock).ok();
                std::fs::remove_file(format!("/tmp/.X{}-lock", num)).ok();
                return false;
            }
        }
    }
    // No xdpyinfo (setup installs x11-utils): report down and let
    // ensure_display start Xvfb instead of crashing.
    proc::ok("xdpyinfo", &["-display", &cfg.display])
}

/// Size of the live screen, not the configured value.
///
/// WINAPP_RESOLUTION and the Xorg dual display can make the live screen
/// differ from config/default.json. Capture callers must use this size,
/// or the capture request is larger than the screen and fails.
pub fn display_size(cfg: &Config) -> (u32, u32) {
    if let Ok(out) = proc::run_env("xdpyinfo", &["-display", &cfg.display], &cfg.base_env()) {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some(rest) = line.split("dimensions:").nth(1) {
                    let token = rest.split_whitespace().next().unwrap_or("");
                    let mut parts = token.split('x');
                    if let (Some(w), Some(h)) = (parts.next(), parts.next()) {
                        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            if w > 0 && h > 0 {
                                return (w, h);
                            }
                        }
                    }
                }
            }
        }
    }
    cfg.resolution
}

/// Record file for the server this launcher started.
///
/// A PID alone is not ownership: PIDs are reused, so the start time
/// from `/proc/<pid>/stat` is recorded beside it.
fn record_path() -> Option<std::path::PathBuf> {
    runtime_dir().ok().map(|dir| dir.join("display.pid"))
}

fn start_ticks(pid: u32) -> Option<String> {
    let text = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let rest = text.rsplit_once(')')?.1;
    // Field 3 (state) is the first token after the command name, so
    // field 22 (starttime) is token index 19.
    rest.split_whitespace().nth(19).map(|s| s.to_string())
}

fn process_name(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{}/comm", pid))
        .ok()
        .map(|s| s.trim().to_string())
}

/// A zombie holds a `/proc` entry but runs nothing, so it counts as gone.
fn process_alive(pid: u32) -> bool {
    let Ok(text) = std::fs::read_to_string(format!("/proc/{}/stat", pid)) else {
        return false;
    };
    match text.rsplit_once(')') {
        Some((_, rest)) => rest.split_whitespace().next() != Some("Z"),
        None => false,
    }
}

/// True when the recorded process still runs and is the same process
/// that was recorded. A reused PID has a different start time.
fn record_matches(pid: u32, ticks: &str, allowed: &[&str]) -> bool {
    if !process_alive(pid) {
        return false;
    }
    match (start_ticks(pid), process_name(pid)) {
        (Some(now), Some(name)) => now == ticks && allowed.contains(&name.as_str()),
        _ => false,
    }
}

/// Remember the server this process started, so a later `stop` can end it.
pub fn note_spawned(pid: u32, name: &str) {
    if let Some(path) = record_path() {
        note_spawned_at(&path, pid, name);
    }
}

fn note_spawned_at(path: &std::path::Path, pid: u32, name: &str) {
    let ticks = start_ticks(pid).unwrap_or_else(|| "0".to_string());
    let text = format!("{} {} {}\n", pid, ticks, name);
    if std::fs::write(path, text).is_ok() {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).ok();
    }
}

/// End the recorded display server. Returns true when a server was
/// stopped here, false when the record was absent, stale, or pointed at
/// a process this launcher does not own.
pub fn stop_spawned() -> bool {
    match record_path() {
        Some(path) => stop_spawned_at(&path, &["Xvfb", "Xorg"]),
        None => false,
    }
}

/// The record is the authority, and the process name must be a display
/// server. A stale record and a reused PID both fail here.
fn stop_spawned_at(path: &std::path::Path, allowed: &[&str]) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    std::fs::remove_file(path).ok();
    let mut parts = text.split_whitespace();
    let (Some(pid), Some(ticks), Some(_name)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let Ok(pid) = pid.parse::<u32>() else {
        return false;
    };
    if !record_matches(pid, ticks, allowed) {
        return false;
    }
    let pid_text = pid.to_string();
    proc::ok("kill", &["-TERM", &pid_text]);
    if proc::wait_until(|| !process_alive(pid), Duration::from_secs(2)) {
        return true;
    }
    proc::ok("kill", &["-KILL", &pid_text]);
    proc::wait_until(|| !process_alive(pid), Duration::from_secs(2))
}

/// Owns a display server that this process started.
///
/// Dropped at the end of the command, including error paths, so a
/// single `capture` or `vcapture` does not leave an X server behind.
/// A server that was already up is not owned and is never stopped here.
pub struct OwnedDisplay {
    armed: bool,
}

impl Drop for OwnedDisplay {
    fn drop(&mut self) {
        if self.armed {
            stop_spawned();
        }
    }
}

pub fn ensure_display_owned(cfg: &Config, dual: bool) -> Result<OwnedDisplay, String> {
    let started = ensure_display(cfg, dual)?;
    Ok(OwnedDisplay {
        armed: started.is_some(),
    })
}

fn spawn_quiet(program: &str, args: &[&str], env: &[(String, String)]) -> std::io::Result<u32> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    Ok(cmd.spawn()?.id())
}

/// Start the display when it is down. Returns the child id when this
/// call started a server, or None when the display was already up.
pub fn ensure_display(cfg: &Config, dual: bool) -> Result<Option<u32>, String> {
    runtime_dir().map_err(|e| format!("runtime dir: {}", e))?;
    if display_up(cfg) {
        return Ok(None);
    }
    let env = cfg.base_env();
    if dual {
        let conf = cfg.root.join("config/xorg-dummy.conf");
        let pid = spawn_quiet(
            "Xorg",
            &[
                &cfg.display,
                "-config",
                &conf.to_string_lossy(),
                "-noreset",
                "-nolisten",
                "tcp",
            ],
            &env,
        )
        .map_err(|e| format!("cannot start Xorg: {}", e))?;
        note_spawned(pid, "Xorg");
        proc::wait_until(|| display_up(cfg), Duration::from_secs(10));
        // argv arrays, not one shell string: nothing interprets the text, and
        // a mode that already exists only fails its own xrandr call.
        const MODE: &str = "1366x768_60";
        for argv in [
            vec![
                "--newmode",
                MODE,
                "85.50",
                "1366",
                "1436",
                "1579",
                "1782",
                "768",
                "771",
                "781",
                "798",
                "-hsync",
                "+vsync",
            ],
            vec!["--addmode", "DUMMY1", MODE],
            vec!["--output", "DUMMY0", "--mode", "1366x768", "--pos", "0x0"],
            vec!["--output", "DUMMY1", "--mode", MODE, "--right-of", "DUMMY0"],
        ] {
            let _ = proc::run_env("xrandr", &argv, &env);
        }
        return Ok(Some(pid));
    }
    let (w, h) = std::env::var("WINAPP_RESOLUTION")
        .ok()
        .and_then(|res| {
            let mut p = res.split('x');
            let w = p.next()?.parse::<u32>().ok()?;
            let h = p.next()?.parse::<u32>().ok()?;
            Some((w, h))
        })
        .unwrap_or(cfg.resolution);
    let geometry = format!("{}x{}x24", w, h);
    let pid = spawn_quiet(
        "Xvfb",
        &[
            &cfg.display,
            "-screen",
            "0",
            &geometry,
            "-nolisten",
            "tcp",
            "-noreset",
        ],
        &env,
    )
    .map_err(|e| format!("cannot start Xvfb: {}", e))?;
    note_spawned(pid, "Xvfb");
    if !proc::wait_until(|| display_up(cfg), Duration::from_secs(5)) {
        stop_spawned();
        return Err(format!("display {} did not come up", cfg.display));
    }
    Ok(Some(pid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfg::Config;

    fn cfg_for(display: &str) -> Config {
        // Unique per call: both tests use :77 and run in parallel.
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "winapp-disp-{}-{}-{}",
            std::process::id(),
            display.replace(':', ""),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config/default.json"),
            format!(
                r#"{{"display": "{}", "dll_overrides": "", "prefix": "prefix",
                    "proxy_local": "http://127.0.0.1:18080", "resolution": [1024, 600],
                    "vulkan_icd": "/nonexistent/icd.json", "wine": "w",
                    "wineserver": "ws"}}"#,
                display
            ),
        )
        .unwrap();
        Config::load_from(&dir).unwrap()
    }

    #[test]
    fn down_display_reports_false() {
        let cfg = cfg_for(":77");
        assert!(!display_up(&cfg));
    }

    fn spawn_sleeper() -> std::process::Child {
        std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap()
    }

    #[test]
    fn recorded_server_is_stopped() {
        let cfg = cfg_for(":77");
        let mut child = spawn_sleeper();
        let record = cfg.root.join("display.pid");
        note_spawned_at(&record, child.id(), "Xvfb");
        // The name matches the record, so the kill path is exercised
        // without an X server.
        assert!(
            stop_spawned_at(&record, &["sleep"]),
            "recorded server must stop"
        );
        assert!(!child.wait().unwrap().success(), "child must be killed");
        assert!(!record.exists(), "record must be consumed");
    }

    #[test]
    fn foreign_process_is_not_stopped() {
        let cfg = cfg_for(":77");
        let mut child = spawn_sleeper();
        let record = cfg.root.join("display.pid");
        note_spawned_at(&record, child.id(), "Xvfb");
        assert!(
            !stop_spawned_at(&record, &["Xvfb", "Xorg"]),
            "a process that is not a display server must survive"
        );
        assert!(
            child.try_wait().unwrap().is_none(),
            "process must still run"
        );
        child.kill().ok();
        child.wait().ok();
    }

    #[test]
    fn stale_record_is_dropped_without_killing() {
        let cfg = cfg_for(":77");
        let record = cfg.root.join("display.pid");
        std::fs::write(&record, "999999 12345 Xvfb\n").unwrap();
        assert!(!stop_spawned_at(&record, &["Xvfb", "Xorg"]));
        assert!(!record.exists(), "stale record must be removed");
    }

    #[test]
    fn size_falls_back_to_config() {
        let cfg = cfg_for(":77");
        assert_eq!(display_size(&cfg), (1024, 600));
    }
}
