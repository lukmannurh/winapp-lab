//! App launch: launcher flags, virtual services, and process handover.

use crate::audio;
use crate::cfg::Config;
use crate::display;
use crate::pe;
use crate::proc;
use crate::proxy;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn delay_seconds(args: &[String]) -> Option<u32> {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--delay" {
            return args.get(i + 1).and_then(|v| v.parse::<u32>().ok());
        }
        if let Some(v) = a.strip_prefix("--delay=") {
            return v.parse::<u32>().ok();
        }
        i += 1;
    }
    None
}

/// True when every --delay value is an integer from 0 to 60.
pub fn validate_delay(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--delay" || a.starts_with("--delay=") {
            let value = if a == "--delay" {
                match args.get(i + 1) {
                    Some(v) => v.clone(),
                    None => return Err("--delay needs a value in seconds".to_string()),
                }
            } else {
                a.split_once('=')
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_default()
            };
            match value.parse::<u32>() {
                Ok(n) if n <= 60 => {}
                _ => {
                    return Err(format!(
                        "--delay must be an integer from 0 to 60, got: {}",
                        value
                    ))
                }
            }
        }
        i += 1;
    }
    Ok(())
}

/// True when --toast has a title and a body.
pub fn validate_toast(args: &[String]) -> Result<(), String> {
    match args.iter().position(|a| a == "--toast") {
        None => Ok(()),
        Some(i) => {
            let title = args.get(i + 1).map(|s| !s.is_empty()).unwrap_or(false);
            let body = args.get(i + 2).map(|s| !s.is_empty()).unwrap_or(false);
            if title && body {
                Ok(())
            } else {
                Err("--toast needs a title and a body".to_string())
            }
        }
    }
}

/// Remove the flags that belong to the launcher. A Windows app must
/// never see them.
pub fn strip_launcher_flags(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--dual" || a == "--audio" || a == "--no-display" {
            i += 1;
        } else if a == "--toast" {
            i += 3;
        } else if a == "--delay" {
            i += 2;
        } else if a.starts_with("--delay=") {
            i += 1;
        } else {
            out.push(a.clone());
            i += 1;
        }
    }
    out
}

/// Compare the WINEPREFIX entry of a /proc environ block with `want`.
/// Paths are canonicalized when they exist, so a trailing slash or a
/// symlinked prefix still matches. An unreadable environ counts as no
/// match: a wrong guess costs one warmup, a wrong match skips it.
fn prefix_matches(environ: &[u8], want: &Path) -> bool {
    // The last entry wins, matching getenv when a block repeats a name.
    let raw = match environ
        .split(|b| *b == 0)
        .filter_map(|kv| kv.strip_prefix(b"WINEPREFIX="))
        .next_back()
    {
        Some(raw) => raw,
        None => return false,
    };
    let text = match std::str::from_utf8(raw) {
        Ok(text) => text,
        Err(_) => return false,
    };
    fn norm(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| {
            let trimmed = path.to_string_lossy();
            let trimmed = trimmed.trim_end_matches('/');
            PathBuf::from(if trimmed.is_empty() { "/" } else { trimmed })
        })
    }
    // A relative WINEPREFIX resolves against the wineserver working
    // directory, which this process cannot see. Count it as no match:
    // the cost is one warmup. WinRun itself always sets an absolute path.
    !text.is_empty() && Path::new(text).is_absolute() && norm(Path::new(text)) == norm(want)
}

/// Pid of the resident wineserver for `prefix`, if any. A wineserver
/// from another prefix used to count as ours, which skipped the warmup and
/// left the app waiting for its own services.
fn server_pid(prefix: &Path) -> Option<u32> {
    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if pid_is_server(&entry.path(), prefix) {
            return name.parse().ok();
        }
    }
    None
}

fn pid_is_server(proc_dir: &Path, prefix: &Path) -> bool {
    let Ok(cmd) = std::fs::read(proc_dir.join("cmdline")) else {
        return false;
    };
    let first = cmd.split(|b| *b == 0).next().unwrap_or(&[]);
    if !first.ends_with(b"wineserver") {
        return false;
    }
    match std::fs::read(proc_dir.join("environ")) {
        Ok(environ) => prefix_matches(&environ, prefix),
        Err(_) => false,
    }
}

/// Marker proving persistence was already asserted for this prefix.
/// The warm path used to spawn `wineserver -p` and scan all of /proc on
/// every run. With a live marker pid the warm path only checks that one
/// process. A stale or foreign marker falls back to the full path, so
/// the worst case is one cold start, never a wrong server.
fn marker_path(prefix: &Path) -> Option<PathBuf> {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in prefix.to_string_lossy().bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let dir = crate::cfg::runtime_dir().ok()?;
    Some(dir.join(format!("winrun-server-{:016x}", hash)))
}

fn marker_pid(prefix: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(marker_path(prefix)?).ok()?;
    let pid: u32 = text.trim().parse().ok()?;
    if pid_is_server(&PathBuf::from(format!("/proc/{}", pid)), prefix) {
        Some(pid)
    } else {
        None
    }
}

fn write_marker(prefix: &Path) {
    if let (Some(path), Some(pid)) = (marker_path(prefix), server_pid(prefix)) {
        let _ = std::fs::write(path, pid.to_string());
    }
}

pub fn toast_forward(args: &[String]) {
    let i = match args.iter().position(|a| a == "--toast") {
        Some(i) => i,
        None => return,
    };
    let title = args.get(i + 1).cloned().unwrap_or_default();
    let body = args.get(i + 2).cloned().unwrap_or_default();
    if !title.is_empty() && proc::which("notify-send").is_some() {
        proc::run("notify-send", &[&title, &body]).ok();
    }
}

pub fn run_app(cfg: &Config, exe: &Path, args: &[String]) -> i32 {
    if let Err(message) = validate_delay(args).and_then(|_| validate_toast(args)) {
        eprintln!("winrun: {}", message);
        return 2;
    }
    let has_any = |set: &[&str]| args.iter().any(|a| set.contains(&a.as_str()));
    let cli_only = has_any(&["--version", "--help", "-h"]);

    // PE inspection before launch (2 Jan 2027): route installers and
    // batch files, reject a foreign CPU with a clear message, warn
    // about runtime DLLs Wine does not ship, and let a console app
    // skip the virtual display on its own. A Wine builtin name has
    // no file to inspect and keeps the old behaviour.
    let info = pe::inspect(exe);
    if let Some(info) = &info {
        if !pe::host_can_run(info.arch) {
            eprintln!(
                "winrun: {} is a {} Windows binary; this {} host cannot run it through Wine (no CPU emulation is shipped)",
                exe.display(),
                info.arch,
                std::env::consts::ARCH
            );
            return 2;
        }
        if info.dll {
            eprintln!(
                "winrun: {} is a DLL, not an app; run its host program instead",
                exe.display()
            );
            return 2;
        }
        let app_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let search = vec![
            cfg.prefix.join("drive_c/windows/system32"),
            cfg.prefix.join("drive_c/windows/syswow64"),
            cfg.root.join("runtime/wine/lib/wine/x86_64-windows"),
            cfg.root.join("runtime/wine/lib/wine/i386-windows"),
        ];
        let missing = pe::missing_imports(info, app_dir, &search);
        if !missing.is_empty() {
            eprintln!(
                "winrun: warning: imported DLLs not found beside the app or in the prefix: {}",
                missing.join(", ")
            );
            eprintln!(
                "winrun: install the runtime into the prefix or copy the DLLs beside the app; continuing"
            );
        }
        if info.arch == "x86" {
            let syswow64 = cfg.prefix.join("drive_c/windows/syswow64");
            let populated = std::fs::read_dir(&syswow64)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false);
            if !populated {
                eprintln!(
                    "winrun: warning: 32-bit app and the prefix syswow64 is empty; this Wine build may refuse it (measured 2 Jan 2027)"
                );
            }
        }
        if info.dotnet {
            eprintln!(
                "winrun: note: .NET app; Wine Mono or a .NET runtime in the prefix is required"
            );
        }
    }
    let console_app = info
        .as_ref()
        .map(|i| i.subsystem == "console")
        .unwrap_or(false);

    // Background work that needs no window can skip the virtual display
    // and save its memory. Opt in per run:
    //   winrun run App.exe --no-display -b ...
    // A console-subsystem app needs no window either, unless the
    // caller asked for a display explicitly with --dual or --audio.
    let no_display = has_any(&["--no-display"])
        || std::env::var("WINAPP_NO_DISPLAY")
            .map(|v| v == "1")
            .unwrap_or(false)
        || (console_app && !has_any(&["--dual", "--audio"]));
    let need_audio = args.iter().any(|a| {
        a.starts_with("--record") || a.starts_with("--self-check") || a.starts_with("--encode")
    }) || has_any(&["--audio"]);

    if !cli_only && !no_display {
        if let Err(e) = display::ensure_display(cfg, has_any(&["--dual"])) {
            eprintln!("winrun: {}", e);
            return 1;
        }
    }
    if need_audio {
        if let Err(e) = audio::ensure_audio(cfg) {
            eprintln!("winrun: {}", e);
        }
    }
    if has_any(&["--check-update"]) {
        proxy::ensure_proxy();
    }
    toast_forward(args);

    let wait_s = delay_seconds(args);
    let forwarded = strip_launcher_flags(args);
    if let Some(seconds) = wait_s {
        if seconds > 0 {
            std::thread::sleep(std::time::Duration::from_secs(seconds as u64));
        }
    }

    let mut env = cfg.base_env();

    // Vulkan compat layer: hides VK_KHR_maintenance4, whose
    // vkGetDeviceBufferMemoryRequirementsKHR crashes in Wine's unix
    // call. Auto for blender.exe, opt in with WINAPP_VULKAN_COMPAT=1.
    let exe_name = exe
        .file_name()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let layer_dir = cfg.root.join("services");
    // Auto only for a GUI run: a background or CLI run gains nothing
    // from the layer and still pays Vulkan loader work. Explicit
    // WINAPP_VULKAN_COMPAT=1 always enables it, =0 never does.
    let compat = std::env::var("WINAPP_VULKAN_COMPAT").unwrap_or_default();
    let wants_layer =
        compat == "1" || (compat != "0" && !no_display && !cli_only && exe_name == "blender.exe");
    if wants_layer && layer_dir.join("libvk_compat.so").exists() {
        env.retain(|(k, _)| k != "VK_ADD_LAYER_PATH" && k != "VK_INSTANCE_LAYERS");
        env.push((
            "VK_ADD_LAYER_PATH".to_string(),
            layer_dir.to_string_lossy().to_string(),
        ));
        env.push((
            "VK_INSTANCE_LAYERS".to_string(),
            "VK_LAYER_WINAPP_compat".to_string(),
        ));
    }
    if no_display {
        env.retain(|(k, _)| k != "DISPLAY");
        env.push(("DISPLAY".to_string(), String::new()));
    }

    // Persistent wineserver: keep the server and its services resident
    // between trials. Plain Wine pays full session boot and shutdown on
    // every run (measured 1 Jan 2027: hostname.exe wall 1.7 to 5.5 s
    // cold, 0.037 s with a persistent server, about 45x faster).
    // `winrun stop` ends it. WINAPP_PERSIST=0 opts out.
    //
    // Cold start warms up through a detached wineboot with null stdio.
    // Without it the resident services inherit the app's stdout pipe
    // and a caller capturing output never sees EOF. When a server is
    // already running the services hold an older stdio, so warmup is
    // skipped and only persistence is asserted (about 5 ms).
    if std::env::var("WINAPP_PERSIST")
        .map(|v| v != "0")
        .unwrap_or(true)
    {
        // Fast path: persistence already asserted for a live server.
        if marker_pid(&cfg.prefix).is_none() {
            let warm = server_pid(&cfg.prefix).is_some();
            let mut server = Command::new(&cfg.wineserver);
            server.arg("-p");
            for (k, v) in &env {
                server.env(k, v);
            }
            server
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let _ = server.status();
            if !warm {
                let mut boot = Command::new(&cfg.wine);
                boot.arg("wineboot").arg("--init");
                for (k, v) in &env {
                    boot.env(k, v);
                }
                boot.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                let _ = boot.status();
            }
            write_marker(&cfg.prefix);
        }
    }

    // Route by file kind: an .msi goes to msiexec, a .bat/.cmd to
    // cmd, a shortcut to wine start. Everything else runs direct.
    let exe_text = exe.to_string_lossy().to_string();
    let mut wine_args: Vec<String> = match pe::route(exe) {
        pe::Route::Msi => vec!["msiexec".into(), "/i".into(), exe_text],
        pe::Route::Batch => vec!["cmd".into(), "/c".into(), exe_text],
        pe::Route::Start => vec!["start".into(), exe_text],
        pe::Route::Direct => vec![exe_text],
    };
    wine_args.extend(forwarded.iter().cloned());

    let wine = cfg.wine.to_string_lossy().to_string();
    let mut cmd = Command::new(&wine);
    cmd.args(&wine_args);
    for (k, v) in &env {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    // No forced nice level: an app under test must not run at the
    // lowest priority while plain Wine runs at normal priority. Set
    // WINAPP_NICE=19 to be polite on a shared machine.
    let nice = std::env::var("WINAPP_NICE").unwrap_or_default();
    if nice.parse::<i32>().is_ok() {
        let mut wrapped = Command::new("nice");
        wrapped.arg("-n").arg(&nice).arg(&wine).args(&wine_args);
        for (k, v) in &env {
            wrapped.env(k, v);
        }
        wrapped.stdin(Stdio::inherit());
        let err = wrapped.exec();
        eprintln!("winrun: cannot start nice: {}", err);
        return 1;
    }

    // Replace this process with Wine. The launcher leaves memory and
    // the exit code is Wine's own.
    let err = cmd.exec();
    eprintln!("winrun: cannot start {}: {}", wine, err);
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn prefix_match_requires_the_same_prefix() {
        let environ = b"PATH=/usr/bin\0WINEPREFIX=/tmp/satu\0";
        assert!(prefix_matches(environ, Path::new("/tmp/satu")));
        assert!(!prefix_matches(environ, Path::new("/tmp/dua")));
    }

    #[test]
    fn missing_wineprefix_is_not_a_match() {
        assert!(!prefix_matches(b"PATH=/usr/bin\0", Path::new("/tmp/satu")));
        assert!(!prefix_matches(b"WINEPREFIX=\0", Path::new("/tmp/satu")));
    }

    #[test]
    fn trailing_slash_still_matches() {
        // WINE* variables are often written with a trailing slash; the
        // canonical path may not exist during the test.
        let environ = b"WINEPREFIX=/tmp/satu/\0";
        assert!(prefix_matches(environ, Path::new("/tmp/satu")));
    }

    #[test]
    fn last_wineprefix_entry_wins_and_relative_is_no_match() {
        let environ = b"WINEPREFIX=/tmp/dua\0WINEPREFIX=/tmp/satu\0";
        assert!(prefix_matches(environ, Path::new("/tmp/satu")));
        assert!(!prefix_matches(environ, Path::new("/tmp/dua")));
        assert!(!prefix_matches(
            b"WINEPREFIX=relative/prefix\0",
            Path::new("relative/prefix")
        ));
    }

    #[test]
    fn dotdot_and_symlink_forms_still_match() {
        assert!(prefix_matches(
            b"WINEPREFIX=/tmp/../tmp\0",
            Path::new("/tmp")
        ));
    }

    use super::*;

    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_both_delay_forms() {
        assert_eq!(delay_seconds(&v(&["-b", "--delay", "5"])), Some(5));
        assert_eq!(delay_seconds(&v(&["--delay=7"])), Some(7));
        assert_eq!(delay_seconds(&v(&["-b"])), None);
    }

    #[test]
    fn rejects_bad_delay_values() {
        assert!(validate_delay(&v(&["--delay", "61"])).is_err());
        assert!(validate_delay(&v(&["--delay", "abc"])).is_err());
        assert!(validate_delay(&v(&["--delay"])).is_err());
        assert!(validate_delay(&v(&["--delay", "0"])).is_ok());
        assert!(validate_delay(&v(&["--delay=60"])).is_ok());
    }

    #[test]
    fn requires_toast_title_and_body() {
        assert!(validate_toast(&v(&["--toast", "T", "B"])).is_ok());
        assert!(validate_toast(&v(&["--toast", "T"])).is_err());
        assert!(validate_toast(&v(&["--toast", "", "B"])).is_err());
        assert!(validate_toast(&v(&["-b"])).is_ok());
    }

    #[test]
    fn strips_every_launcher_flag() {
        let args = v(&[
            "--delay",
            "999",
            "--toast",
            "Judul",
            "Isi",
            "--dual",
            "--audio",
            "-b",
            "file.blend",
            "--delay=3",
        ]);
        assert_eq!(strip_launcher_flags(&args), v(&["-b", "file.blend"]));
    }

    #[test]
    fn keeps_app_flags_that_look_alike() {
        let args = v(&["--toastmaster", "x", "--delayish"]);
        assert_eq!(strip_launcher_flags(&args), args);
    }
}
