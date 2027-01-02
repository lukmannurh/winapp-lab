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
        &[&cfg.display, "-screen", "0", &geometry, "-nolisten", "tcp"],
        &env,
    )
    .map_err(|e| format!("cannot start Xvfb: {}", e))?;
    if !proc::wait_until(|| display_up(cfg), Duration::from_secs(5)) {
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

    #[test]
    fn size_falls_back_to_config() {
        let cfg = cfg_for(":77");
        assert_eq!(display_size(&cfg), (1024, 600));
    }
}
