//! Virtual speaker and microphone through PipeWire.

use crate::cfg::{runtime_dir, Config};
use crate::proc;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn ensure_audio(cfg: &Config) -> Result<(), String> {
    let env = cfg.base_env();
    let dir = runtime_dir().map_err(|e| format!("runtime dir: {}", e))?;
    let marker = dir.join("winapp-audio-ready");
    let sock = dir.join("pulse/native");

    // Fast path: a marker newer than the Pulse socket means a previous
    // run already created war_speaker and war_mic and set the defaults.
    let fresh = match (mtime(&marker), mtime(&sock)) {
        (Some(m), Some(s)) => m >= s,
        _ => false,
    };
    if fresh {
        return Ok(());
    }

    let pactl_ok = || proc::ok_env("pactl", &["info"], &env);

    if !pactl_ok() {
        let starts: [&[&str]; 3] = [
            &["pipewire"],
            &["dbus-run-session", "--", "wireplumber"],
            &["pipewire-pulse"],
        ];
        for cmd in starts {
            if proc::which(cmd[0]).is_some() {
                let mut child = Command::new(cmd[0]);
                child
                    .args(&cmd[1..])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                for (k, v) in &env {
                    child.env(k, v);
                }
                child.spawn().ok();
            }
        }
        proc::wait_until(pactl_ok, Duration::from_secs(10));
    }

    let sinks = proc::run_env("pactl", &["list", "short", "sinks"], &env)
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    if !sinks.contains("war_speaker") {
        let calls: [&[&str]; 3] = [
            &["load-module", "module-null-sink", "sink_name=war_speaker"],
            &[
                "load-module",
                "module-virtual-source",
                "source_name=war_mic",
                "master=war_speaker.monitor",
            ],
            &["set-sink-volume", "war_speaker", "100%"],
        ];
        for args in calls {
            proc::run_env("pactl", args, &env).ok();
        }
    }
    // Make the virtual devices the defaults so Wine apps pick them up.
    proc::run_env("pactl", &["set-default-sink", "war_speaker"], &env).ok();
    proc::run_env("pactl", &["set-default-source", "war_mic"], &env).ok();
    std::fs::File::create(&marker).ok();
    Ok(())
}

fn mtime(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_marker_is_not_fresh() {
        assert!(mtime(std::path::Path::new("/nonexistent/marker")).is_none());
    }
}
