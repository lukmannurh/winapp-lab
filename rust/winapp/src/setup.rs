//! One-command setup: system tools, pinned Wine, isolated prefix, checks.
//!
//! No large binary is stored in the repository. Wine (about 98 MB) is
//! downloaded once from the official Kron4ek Wine-Builds release, verified
//! against a pinned SHA-256, extracted to runtime/wine, and the archive is
//! deleted to save disk. Re-running setup skips work that is already done.

use crate::cfg::Config;
use crate::json::Value;
use crate::proc;
use crate::sha256;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WINE_NAME: &str = "wine-12.0-rc2-amd64-wow64";
const WINE_URL: &str = "https://github.com/Kron4ek/Wine-Builds/releases/download/12.0-rc2/wine-12.0-rc2-amd64-wow64.tar.xz";
const WINE_SHA256: &str = "f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421";
const MIN_FREE_MB: u64 = 768;

/// One row per tool. The second field lists the package name for each
/// package manager, in the order of MANAGERS: apt, dnf, pacman, apk, zypper.
const TOOLS: [(&str, [&str; 5]); 13] = [
    (
        "Xvfb",
        [
            "xvfb",
            "xorg-x11-server-Xvfb",
            "xorg-server-xvfb",
            "xvfb",
            "xorg-x11-server",
        ],
    ),
    ("ffmpeg", ["ffmpeg", "ffmpeg", "ffmpeg", "ffmpeg", "ffmpeg"]),
    (
        "ffprobe",
        ["ffmpeg", "ffmpeg", "ffmpeg", "ffmpeg", "ffmpeg"],
    ),
    (
        "xdotool",
        ["xdotool", "xdotool", "xdotool", "xdotool", "xdotool"],
    ),
    (
        "xdpyinfo",
        [
            "x11-utils",
            "xorg-x11-utils",
            "xorg-xdpyinfo",
            "xpyinfo",
            "xdpyinfo",
        ],
    ),
    (
        "pipewire",
        ["pipewire", "pipewire", "pipewire", "pipewire", "pipewire"],
    ),
    (
        "wireplumber",
        [
            "wireplumber",
            "wireplumber",
            "wireplumber",
            "wireplumber",
            "wireplumber",
        ],
    ),
    (
        "pipewire-pulse",
        [
            "pipewire-pulse",
            "pipewire-pulseaudio",
            "pipewire-pulse",
            "pipewire-pulse",
            "pipewire-pulseaudio",
        ],
    ),
    (
        "pactl",
        [
            "pulseaudio-utils",
            "pulseaudio-utils",
            "libpulse",
            "pulseaudio-utils",
            "pulseaudio-utils",
        ],
    ),
    (
        "vulkaninfo",
        [
            "vulkan-tools",
            "vulkan-tools",
            "vulkan-tools",
            "vulkan-tools",
            "vulkan-tools",
        ],
    ),
    (
        "dbus-run-session",
        ["dbus", "dbus-daemon", "dbus", "dbus", "dbus-1"],
    ),
    ("xz", ["xz-utils", "xz", "xz", "xz", "xz"]),
    ("curl", ["curl", "curl", "curl", "curl", "curl"]),
];

const MANAGERS: [&str; 5] = ["apt-get", "dnf", "pacman", "apk", "zypper"];

fn package_for(manager: &str, tool: &str) -> Option<&'static str> {
    let column = MANAGERS.iter().position(|name| *name == manager)?;
    TOOLS
        .iter()
        .find(|row| row.0 == tool)
        .and_then(|row| row.1.get(column).copied())
}

fn extra_packages(manager: &str) -> Vec<&'static str> {
    match manager {
        "apt-get" | "dnf" => vec!["mesa-vulkan-drivers", "ca-certificates"],
        "pacman" => vec!["vulkan-swrast", "ca-certificates"],
        "apk" => vec!["mesa-vulkan-swrast", "ca-certificates"],
        "zypper" => vec!["Mesa-vulkan-device-select", "ca-certificates"],
        _ => vec![],
    }
}

fn log(step: &str, message: &str) {
    println!("[{}] {}", step, message);
}

fn missing_tools() -> Vec<&'static str> {
    TOOLS
        .iter()
        .map(|row| row.0)
        .filter(|tool| proc::which(tool).is_none())
        .collect()
}

fn lavapipe_present() -> bool {
    Path::new("/usr/share/vulkan/icd.d/lvp_icd.json").exists()
}

fn package_manager() -> Option<&'static str> {
    MANAGERS
        .iter()
        .find(|name| proc::which(name).is_some())
        .copied()
}

fn is_root() -> bool {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() == 0 }
}

fn sudo_prefix() -> Option<Vec<String>> {
    if is_root() {
        return Some(Vec::new());
    }
    if proc::which("sudo").is_some() {
        return Some(vec!["sudo".to_string()]);
    }
    None
}

fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Result<i32, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("cannot start process: {}", e))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.code().unwrap_or(1)),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("timeout".to_string());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("wait failed: {}", e)),
        }
    }
}

fn install_system_tools(check_only: bool) -> bool {
    let missing = missing_tools();
    let need_extra = !lavapipe_present();
    if missing.is_empty() && !need_extra {
        log("system", "all tools present, nothing to install");
        return true;
    }
    let manager = match package_manager() {
        Some(m) => m,
        None => {
            log(
                "system",
                "no supported package manager found (apt-get, dnf, pacman, apk, zypper)",
            );
            log(
                "system",
                &format!("install manually: {}", missing.join(", ")),
            );
            return false;
        }
    };
    let mut packages: Vec<String> = Vec::new();
    for tool in &missing {
        if let Some(package) = package_for(manager, tool) {
            let name = package.to_string();
            if !packages.contains(&name) {
                packages.push(name);
            }
        }
    }
    packages.sort();
    if need_extra {
        for package in extra_packages(manager) {
            let name = package.to_string();
            if !packages.contains(&name) {
                packages.push(name);
            }
        }
    }
    if check_only {
        log(
            "system",
            &format!(
                "missing tools: {}",
                if missing.is_empty() {
                    "none".to_string()
                } else {
                    missing.join(", ")
                }
            ),
        );
        log(
            "system",
            &format!("would install with {}: {}", manager, packages.join(" ")),
        );
        return false;
    }
    let sudo = match sudo_prefix() {
        Some(s) => s,
        None => {
            log(
                "system",
                &format!(
                    "root or sudo is required to install: {}",
                    packages.join(" ")
                ),
            );
            return false;
        }
    };
    let steps: Vec<Vec<String>> = match manager {
        "apt-get" => vec![
            vec!["apt-get".into(), "update".into(), "-qq".into()],
            [
                vec![
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                    "-qq".into(),
                    "--no-install-recommends".into(),
                ],
                packages.clone(),
            ]
            .concat(),
        ],
        "dnf" => vec![[
            vec![
                "dnf".into(),
                "install".into(),
                "-y".into(),
                "--setopt=install_weak_deps=False".into(),
            ],
            packages.clone(),
        ]
        .concat()],
        "pacman" => vec![[
            vec![
                "pacman".into(),
                "-Sy".into(),
                "--noconfirm".into(),
                "--needed".into(),
            ],
            packages.clone(),
        ]
        .concat()],
        "apk" => vec![[
            vec!["apk".into(), "add".into(), "--no-cache".into()],
            packages.clone(),
        ]
        .concat()],
        _ => vec![[
            vec![
                "zypper".into(),
                "--non-interactive".into(),
                "install".into(),
                "--no-recommends".into(),
            ],
            packages.clone(),
        ]
        .concat()],
    };
    for step in steps {
        let full: Vec<String> = sudo.iter().cloned().chain(step).collect();
        log("system", &format!("run: {}", full.join(" ")));
        let mut cmd = Command::new(&full[0]);
        cmd.args(&full[1..]);
        cmd.env("DEBIAN_FRONTEND", "noninteractive");
        if !matches!(run_with_timeout(cmd, Duration::from_secs(1800)), Ok(0)) {
            log(
                "system",
                "install failed. On Fedora, ffmpeg needs the RPM Fusion repository.",
            );
            return false;
        }
    }
    let still = missing_tools();
    if !still.is_empty() {
        log(
            "system",
            &format!("still missing after install: {}", still.join(", ")),
        );
        return false;
    }
    log("system", "system tools ready");
    true
}

fn wine_ready(cfg: &Config) -> bool {
    cfg.wine.is_file()
}

fn ensure_executable(dir: &Path) -> usize {
    let mut fixed = 0usize;
    let mut stack = vec![dir.to_path_buf()];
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
            use std::io::Read;
            use std::os::unix::fs::PermissionsExt;
            let mut head = [0u8; 4];
            let is_elf = std::fs::File::open(&path)
                .and_then(|mut f| f.read_exact(&mut head))
                .map(|_| &head == b"\x7fELF")
                .unwrap_or(false);
            if is_elf {
                let mode = meta.permissions().mode();
                if mode & 0o111 != 0o111 {
                    let _ = std::fs::set_permissions(
                        &path,
                        std::fs::Permissions::from_mode(mode | 0o111),
                    );
                    fixed += 1;
                }
            }
        }
    }
    fixed
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    let part = PathBuf::from(format!("{}.part", dest.display()));
    log("wine", &format!("download {}", url));
    let status = Command::new("curl")
        .args([
            "-fL",
            "--retry",
            "2",
            "--connect-timeout",
            "30",
            "--max-time",
            "1800",
            "--max-filesize",
            "268435456",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-A",
            "winrun-lab",
            "-o",
            &part.to_string_lossy(),
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| format!("cannot start curl: {}", e))?;
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(format!("download failed with {}", status));
    }
    std::fs::rename(&part, dest).map_err(|e| format!("cannot rename download: {}", e))
}

fn verify_hash(path: &Path, expected: &str) -> Result<(), String> {
    let actual =
        sha256::of_file(path).map_err(|e| format!("cannot hash {}: {}", path.display(), e))?;
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {}\n  got      {}\n  expected {}\nSetup stopped. Nothing was extracted.",
            path.display(),
            actual,
            expected
        ));
    }
    Ok(())
}

fn unsafe_path(name: &str) -> bool {
    if name.starts_with('/') || name.contains('\0') {
        return true;
    }
    name.split('/').any(|part| part == "..")
}

/// Read the member list before extraction and reject unsafe names.
///
/// The list goes to a file: a hostile archive can declare millions of
/// members, and that must not land in RAM.
fn check_members(tar: &Path) -> Result<usize, String> {
    let listing = std::env::temp_dir().join(format!("wine-setup-list-{}.txt", std::process::id()));
    let sink = std::fs::File::create(&listing)
        .map_err(|e| format!("cannot create {}: {}", listing.display(), e))?;
    let out = Command::new("tar")
        .arg("-tJf")
        .arg(tar)
        .stdin(Stdio::null())
        .stdout(sink)
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("cannot start tar: {}", e));
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_file(&listing);
            return Err(e);
        }
    };
    if !out.status.success() {
        let _ = std::fs::remove_file(&listing);
        return Err(format!(
            "cannot list archive: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = std::fs::read(&listing).unwrap_or_default();
    let _ = std::fs::remove_file(&listing);
    let mut count = 0usize;
    for line in String::from_utf8_lossy(&text).lines() {
        let name = line.trim();
        if name.is_empty() {
            continue;
        }
        count += 1;
        if unsafe_path(name) {
            return Err(format!("unsafe path in archive: {}", name));
        }
    }
    Ok(count)
}

/// Extract the archive. Header and man folders plus static libraries are
/// about 172 MB of it and no test app loads them at run time.
fn extract(tar: &Path, staging: &Path) -> Result<(), String> {
    log("wine", "check archive members");
    let members = check_members(tar)?;
    log("wine", &format!("{} archive members, names safe", members));
    log(
        "wine",
        "extract archive (headers, man pages, and .a files skipped)",
    );
    let status = Command::new("tar")
        .arg("-xJf")
        .arg(tar)
        .arg("-C")
        .arg(staging)
        .args([
            "--no-same-owner",
            "--no-same-permissions",
            "--exclude=*/include/*",
            "--exclude=*/share/man/*",
            "--exclude=*.a",
            // Build tools no test app runs: about 2 MB.
            "--exclude=*/bin/widl",
            "--exclude=*/bin/winebuild",
            "--exclude=*/bin/winecpp",
            "--exclude=*/bin/winedump",
            "--exclude=*/bin/wineg++",
            "--exclude=*/bin/winegcc",
            "--exclude=*/bin/winemaker",
            "--exclude=*/bin/wmc",
            "--exclude=*/bin/wrc",
            "--exclude=*/bin/function_grep.pl",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("cannot start tar: {}", e))?;
    if !status.status.success() {
        return Err(format!(
            "tar failed: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        ));
    }
    let staging_real = staging
        .canonicalize()
        .map_err(|e| format!("cannot resolve staging: {}", e))?;
    let mut stack = vec![staging_real.clone()];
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
                let target = std::fs::canonicalize(&path).unwrap_or_default();
                if !target.starts_with(&staging_real) {
                    let _ = std::fs::remove_dir_all(&staging_real);
                    return Err(format!("unsafe link in archive: {}", path.display()));
                }
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(())
}

fn install_wine(cfg: &Config, check_only: bool, use_system: bool, keep_tar: bool) -> bool {
    let wine_dir = cfg.root.join("runtime/wine");
    if wine_ready(cfg) {
        ensure_executable(&wine_dir);
        log("wine", "portable Wine already present, skip download");
        return true;
    }
    if use_system {
        let wine = match proc::which("wine") {
            Some(w) => w,
            None => {
                log("wine", "--system-wine given but no wine in PATH");
                return false;
            }
        };
        let server = proc::which("wineserver");
        if check_only {
            log(
                "wine",
                &format!("would link system Wine {}", wine.display()),
            );
            return false;
        }
        let bindir = wine_dir.join("bin");
        std::fs::create_dir_all(&bindir).ok();
        for (src, name) in [(&Some(wine.clone()), "wine"), (&server, "wineserver")] {
            if let Some(src) = src {
                let dst = bindir.join(name);
                if std::fs::symlink_metadata(&dst).is_ok() {
                    let _ = std::fs::remove_file(&dst);
                }
                std::os::unix::fs::symlink(src, &dst).ok();
            }
        }
        log("wine", &format!("linked system Wine {}", wine.display()));
        return true;
    }
    if check_only {
        log(
            "wine",
            &format!(
                "would download {} (about 98 MB) and verify SHA-256",
                WINE_NAME
            ),
        );
        return false;
    }
    let cache = cfg.root.join(".setup-cache");
    std::fs::create_dir_all(&cache).ok();
    let tar = cache.join(format!("{}.tar.xz", WINE_NAME));
    if !tar.exists() {
        if let Err(message) = download(WINE_URL, &tar) {
            log("wine", &message);
            return false;
        }
    }
    if let Err(message) = verify_hash(&tar, WINE_SHA256) {
        log("wine", &message);
        return false;
    }
    log("wine", "SHA-256 verified");
    let staging = cache.join("extract");
    if staging.exists() {
        std::fs::remove_dir_all(&staging).ok();
    }
    std::fs::create_dir_all(&staging).ok();
    if let Err(message) = extract(&tar, &staging) {
        log("wine", &message);
        return false;
    }
    let mut inner = staging.join(WINE_NAME);
    if !inner.join("bin/wine").is_file() {
        let mut found: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&staging) {
            for entry in entries.flatten() {
                let candidate = entry.path();
                if candidate.join("bin/wine").is_file() {
                    found.push(candidate);
                }
            }
        }
        if found.len() != 1 {
            log("wine", "wine binary not found in archive layout");
            return false;
        }
        inner = found.remove(0);
    }
    if wine_dir.exists() {
        std::fs::remove_dir_all(&wine_dir).ok();
    }
    if let Some(parent) = wine_dir.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if let Err(e) = std::fs::rename(&inner, &wine_dir) {
        log("wine", &format!("cannot move extracted tree: {}", e));
        return false;
    }
    ensure_executable(&wine_dir);
    std::fs::remove_dir_all(&staging).ok();
    if !keep_tar {
        std::fs::remove_file(&tar).ok();
        std::fs::remove_dir(&cache).ok();
    }
    let version = proc::run(&cfg.wine, &["--version"])
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if text.is_empty() {
                String::from_utf8_lossy(&o.stderr).trim().to_string()
            } else {
                text
            }
        })
        .unwrap_or_default();
    log("wine", &format!("ready: {}", version));
    !version.is_empty()
}

fn create_prefix(cfg: &Config, check_only: bool) -> bool {
    if cfg.prefix_ready() {
        log("prefix", "prefix already exists, keep it");
        return true;
    }
    if check_only {
        log("prefix", "would create isolated prefix with wineboot");
        return false;
    }
    let mut env: Vec<(String, String)> = cfg.base_env();
    env.retain(|(k, _)| k != "WINEDLLOVERRIDES");
    env.push((
        "WINEDLLOVERRIDES".to_string(),
        "mscoree,mshtml=".to_string(),
    ));
    env.push(("DISPLAY".to_string(), ":99".to_string()));

    let mut xvfb: Option<std::process::Child> = None;
    if proc::which("Xvfb").is_some() {
        xvfb = Command::new("Xvfb")
            .args([":99", "-screen", "0", "1024x600x24", "-nolisten", "tcp"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        std::thread::sleep(Duration::from_secs(2));
    }

    let winebin = cfg.root.join("runtime/wine/bin");
    let mut boot = Command::new("nice");
    boot.args([
        "-n",
        "19",
        &winebin.join("wineboot").to_string_lossy(),
        "--init",
    ]);
    for (k, v) in &env {
        boot.env(k, v);
    }
    let boot_ok = matches!(run_with_timeout(boot, Duration::from_secs(600)), Ok(0));
    let mut server = Command::new(winebin.join("wineserver"));
    server.arg("-w");
    for (k, v) in &env {
        server.env(k, v);
    }
    server.stdout(Stdio::null()).stderr(Stdio::null());
    let _ = run_with_timeout(server, Duration::from_secs(120));
    if let Some(mut child) = xvfb {
        let _ = child.kill();
        let _ = child.wait();
    }

    // Isolation: drop the z: drive that maps the whole Linux filesystem.
    let zdrive = cfg.prefix.join("dosdevices/z:");
    if std::fs::symlink_metadata(&zdrive).is_ok() && std::fs::remove_file(&zdrive).is_ok() {
        log("prefix", "removed z: drive mapping to the Linux filesystem");
    }
    let ready = cfg.prefix_ready();
    log("prefix", if ready { "ready" } else { "creation failed" });
    ready && boot_ok
}

/// Hardlink prefix DLL copies to the identical runtime files.
///
/// wineboot copies about 306 MB of DLLs into the prefix, hash-identical
/// to runtime/wine. Hardlinks keep one copy on disk and the app sees the
/// same files. Only hash-identical files are linked, and only inside the
/// prefix windows folder.
fn dedupe_prefix(cfg: &Config, check_only: bool) -> u64 {
    let lib = cfg.root.join("runtime/wine/lib/wine");
    let win = cfg.prefix.join("drive_c/windows");
    if !lib.is_dir() || !win.is_dir() {
        return 0;
    }
    let mut index: Vec<(String, u64, PathBuf)> = Vec::new();
    for arch in ["x86_64-windows", "i386-windows"] {
        collect_files(&lib.join(arch), &mut index);
    }
    let mut linked = 0usize;
    let mut saved = 0u64;
    let mut files: Vec<(String, u64, PathBuf)> = Vec::new();
    collect_files(&win, &mut files);
    for (name, size, path) in files {
        let candidates: Vec<&PathBuf> = index
            .iter()
            .filter(|(n, s, _)| *n == name && *s == size)
            .map(|(_, _, p)| p)
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let same_file = candidates.iter().any(|c| same_inode(&path, c));
        if same_file {
            continue;
        }
        let digest = match sha256::of_file(&path) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let matched = candidates
            .iter()
            .find(|c| sha256::of_file(c).map(|d| d == digest).unwrap_or(false));
        let source = match matched {
            Some(s) => *s,
            None => continue,
        };
        linked += 1;
        saved += size;
        if check_only {
            continue;
        }
        let tmp = PathBuf::from(format!("{}.dedupe", path.display()));
        if std::fs::hard_link(source, &tmp).is_ok() {
            if std::fs::rename(&tmp, &path).is_err() {
                std::fs::remove_file(&tmp).ok();
            }
        } else {
            std::fs::remove_file(&tmp).ok();
        }
    }
    if linked > 0 {
        log(
            "prefix",
            &format!(
                "dedupe: {} files hardlinked to runtime, {} MB saved",
                linked,
                saved / (1 << 20)
            ),
        );
    }
    saved
}

fn collect_files(root: &Path, out: &mut Vec<(String, u64, PathBuf)>) {
    let mut stack = vec![root.to_path_buf()];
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
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            out.push((name, meta.len(), path));
        }
    }
}

fn same_inode(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// Strip unneeded symbols from Wine ELF files, best effort. Measured
/// 1 Jan 2027 on the pinned build: 47 ELF files, about 1.5 MB saved.
/// PE DLLs are left alone. Without a strip tool nothing changes.
fn strip_elf(cfg: &Config, check_only: bool) {
    if check_only {
        return;
    }
    let Some(strip) = proc::which("strip") else {
        return;
    };
    let root = cfg.root.join("runtime/wine");
    if !root.is_dir() {
        return;
    }
    let mut stack = vec![root];
    let mut saved: u64 = 0;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let mut head = [0u8; 4];
            let is_elf = std::fs::File::open(&path)
                .and_then(|mut f| {
                    use std::io::Read;
                    f.read_exact(&mut head)
                })
                .is_ok()
                && head == [0x7f, b'E', b'L', b'F'];
            if !is_elf {
                continue;
            }
            let before = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let ok = Command::new(&strip)
                .args(["--strip-unneeded"])
                .arg(&path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|st| st.success())
                .unwrap_or(false);
            if ok {
                let after = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(before);
                saved += before.saturating_sub(after);
            }
        }
    }
    if saved > 0 {
        log(
            "wine",
            &format!("strip: ELF symbols removed, {} KB saved", saved / 1024),
        );
    }
}

/// Trim an existing portable runtime in place. Fresh extracts already
/// skip headers, man pages, static libraries, and build tools, but an
/// older install keeps them: measured 2 Jan 2027 on the lab runtime,
/// about 176 MB that no test app loads. Only the project runtime under
/// root/runtime/wine is touched, never a system Wine.
fn trim_runtime(cfg: &Config, check_only: bool) {
    let root = cfg.root.join("runtime/wine");
    if !root.is_dir() {
        return;
    }
    fn tree_size(path: &Path) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![path.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if let Ok(meta) = std::fs::symlink_metadata(&dir) {
                if meta.is_file() {
                    total += meta.len();
                    continue;
                }
            }
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    stack.push(entry.path());
                }
            }
        }
        total
    }
    let mut targets: Vec<PathBuf> = vec![root.join("include"), root.join("share/man")];
    for tool in [
        "widl",
        "winebuild",
        "winecpp",
        "winedump",
        "wineg++",
        "winegcc",
        "winemaker",
        "wmc",
        "wrc",
        "function_grep.pl",
    ] {
        targets.push(root.join("bin").join(tool));
    }
    let mut stack = vec![root.join("lib")];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().map(|e| e == "a").unwrap_or(false) {
                    targets.push(path);
                }
            }
        }
    }
    let mut saved = 0u64;
    for target in targets {
        if std::fs::symlink_metadata(&target).is_err() {
            continue;
        }
        saved += tree_size(&target);
        if !check_only {
            if target.is_dir() && !target.is_symlink() {
                let _ = std::fs::remove_dir_all(&target);
            } else {
                let _ = std::fs::remove_file(&target);
            }
        }
    }
    if saved > 0 {
        log(
            "wine",
            &format!(
                "trim: {} build-only files, {} MB {}",
                if check_only {
                    "would remove"
                } else {
                    "removed"
                },
                saved / 1_000_000,
                if check_only { "reclaimable" } else { "saved" }
            ),
        );
    }
}

/// 64-bit-only profile: drop the 32-bit Windows DLL set.
fn slim_wine(cfg: &Config, check_only: bool) {
    let target = cfg.root.join("runtime/wine/lib/wine/i386-windows");
    if !target.is_dir() {
        log("wine", "slim: 32-bit DLL set already absent");
        return;
    }
    if check_only {
        log("wine", "slim: would remove 32-bit DLL set (about 294 MB)");
        return;
    }
    std::fs::remove_dir_all(&target).ok();
    log("wine", "slim: removed 32-bit DLL set; 64-bit apps only");
}

fn newer_or_equal(target: &Path, sources: &[&Path]) -> bool {
    let target_m = match std::fs::metadata(target).and_then(|m| m.modified()) {
        Ok(m) => m,
        Err(_) => return false,
    };
    sources.iter().all(
        |src| match std::fs::metadata(src).and_then(|m| m.modified()) {
            Ok(m) => target_m >= m,
            Err(_) => false,
        },
    )
}

fn build_vk_compat(cfg: &Config, check_only: bool) {
    let src = cfg.root.join("services/vk_compat.c");
    let dst = cfg.root.join("services/libvk_compat.so");
    let manifest = cfg.root.join("services/VkLayer_winapp_compat.json");
    if !src.exists() {
        return;
    }
    if newer_or_equal(&dst, &[&src]) && manifest.exists() {
        log("vk-compat", "compiled layer present");
        return;
    }
    let cc = ["cc", "gcc", "clang"]
        .iter()
        .find(|name| proc::which(name).is_some());
    let cc = match cc {
        Some(c) => *c,
        None => {
            log(
                "vk-compat",
                "no C compiler; Blender Vulkan GUI stays broken, OpenGL works",
            );
            return;
        }
    };
    if check_only {
        log("vk-compat", &format!("would compile with {}", cc));
        return;
    }
    let tmp = cfg.root.join("services/libvk_compat.so.tmp");
    let result = Command::new(cc)
        .args(["-O2", "-fPIC", "-shared", "-o"])
        .arg(&tmp)
        .arg(&src)
        .output();
    let built = matches!(result, Ok(out) if out.status.success() && tmp.exists());
    if !built {
        let _ = std::fs::remove_file(&tmp);
        log(
            "vk-compat",
            "compile failed; Blender Vulkan GUI stays broken, OpenGL works",
        );
        return;
    }
    std::fs::rename(&tmp, &dst).ok();
    let layer = Value::Obj(vec![
        (
            "file_format_version".to_string(),
            Value::Str("1.0.0".to_string()),
        ),
        (
            "layer".to_string(),
            Value::Obj(vec![
                (
                    "name".to_string(),
                    Value::Str("VK_LAYER_WINAPP_compat".to_string()),
                ),
                ("type".to_string(), Value::Str("INSTANCE".to_string())),
                (
                    "library_path".to_string(),
                    Value::Str("./libvk_compat.so".to_string()),
                ),
                ("api_version".to_string(), Value::Str("1.3.0".to_string())),
                (
                    "implementation_version".to_string(),
                    Value::Str("1".to_string()),
                ),
                (
                    "description".to_string(),
                    Value::Str(
                        "winrun-lab Vulkan compat: hide VK_KHR_maintenance4 (Wine thunk crash)"
                            .to_string(),
                    ),
                ),
                (
                    "functions".to_string(),
                    Value::Obj(vec![
                        (
                            "vkGetInstanceProcAddr".to_string(),
                            Value::Str("vkGetInstanceProcAddr".to_string()),
                        ),
                        (
                            "vkGetDeviceProcAddr".to_string(),
                            Value::Str("vkGetDeviceProcAddr".to_string()),
                        ),
                    ]),
                ),
            ]),
        ),
    ]);
    std::fs::write(&manifest, layer.to_pretty(4)).ok();
    log(
        "vk-compat",
        &format!(
            "compiled with {}, {} bytes",
            cc,
            std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0)
        ),
    );
}

/// Build the Rust MIT-SHM capture helper when cargo is present.
fn build_capture_rs(cfg: &Config, check_only: bool) {
    let crate_dir = cfg.root.join("services/capture-rs");
    let src = crate_dir.join("src/main.rs");
    let dst = cfg.root.join("services/wlab-capture");
    if !src.exists() {
        return;
    }
    if newer_or_equal(&dst, &[&src, &cfg.root.join("Cargo.toml")]) {
        log("capture-rs", "native helper present");
        return;
    }
    let cargo = match proc::which("cargo") {
        Some(c) => c,
        None => {
            log("capture-rs", "no cargo; ffmpeg capture path stays");
            return;
        }
    };
    if check_only {
        log(
            "capture-rs",
            &format!("would build with {}", cargo.display()),
        );
        return;
    }
    let tmpdir = cfg.root.join(".build/capture-rs");
    let jobs = std::env::var("CARGO_BUILD_JOBS").unwrap_or_else(|_| "2".to_string());
    let output = Command::new(&cargo)
        .args(["build", "--release", "--offline"])
        .current_dir(&crate_dir)
        .env("CARGO_TARGET_DIR", &tmpdir)
        .env("CARGO_BUILD_JOBS", &jobs)
        .output();
    let built = tmpdir.join("release/wlab-capture");
    let ok = matches!(output, Ok(ref out) if out.status.success()) && built.exists();
    if !ok {
        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stderr);
            log(
                "capture-rs",
                &format!(
                    "build failed; ffmpeg capture path stays ({})",
                    proc::tail(text.as_bytes(), 300)
                        .lines()
                        .last()
                        .unwrap_or("")
                ),
            );
        }
        std::fs::remove_dir_all(&tmpdir).ok();
        return;
    }
    let tmp = cfg.root.join("services/wlab-capture.tmp");
    if std::fs::copy(&built, &tmp).is_ok() {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).ok();
        std::fs::rename(&tmp, &dst).ok();
    }
    std::fs::remove_dir_all(cfg.root.join(".build")).ok();
    log(
        "capture-rs",
        &format!(
            "built with cargo, {} bytes",
            std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0)
        ),
    );
}

struct Options {
    check: bool,
    skip_system: bool,
    system_wine: bool,
    keep_tar: bool,
    force: bool,
    slim: bool,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        check: false,
        skip_system: false,
        system_wine: false,
        keep_tar: false,
        force: false,
        slim: false,
    };
    for arg in args {
        match arg.as_str() {
            "--check" => opts.check = true,
            "--skip-system" => opts.skip_system = true,
            "--system-wine" => opts.system_wine = true,
            "--keep-tar" => opts.keep_tar = true,
            "--force" => opts.force = true,
            "--slim" => opts.slim = true,
            "-h" | "--help" => return Err("help".to_string()),
            other => return Err(format!("unrecognized argument: {}", other)),
        }
    }
    Ok(opts)
}

pub fn run(cfg: &Config, args: &[String]) -> i32 {
    let opts = match parse_options(args) {
        Ok(o) => o,
        Err(message) => {
            if message == "help" {
                println!(
                    "winrun setup [--check] [--skip-system] [--system-wine] [--keep-tar] [--force] [--slim]\n\
                     \n  --check        report missing pieces, change nothing\n\
                     \x20 --skip-system  do not install system packages\n\
                     \x20 --system-wine  link the Wine from PATH instead of downloading\n\
                     \x20 --keep-tar     keep the downloaded Wine archive\n\
                     \x20 --force        continue even with low free disk\n\
                     \x20 --slim         64-bit apps only: drop the 32-bit DLL set"
                );
                return 0;
            }
            eprintln!("winrun setup: {}", message);
            return 2;
        }
    };

    if !cfg!(target_os = "linux") {
        println!("WinRun Lab setup supports Linux only.");
        return 2;
    }
    if !cfg!(target_arch = "x86_64") && !opts.system_wine {
        println!(
            "Pinned Wine build is x86_64; this machine is {}. Install Wine from your distribution and re-run with --system-wine.",
            std::env::consts::ARCH
        );
        return 2;
    }
    let free = proc::free_mb(&cfg.root);
    log("disk", &format!("{} MB free", free));
    if free < MIN_FREE_MB && !opts.force && !wine_ready(cfg) {
        println!(
            "Need about {} MB free for Wine and the prefix. Free space or re-run with --force.",
            MIN_FREE_MB
        );
        return 2;
    }

    let mut ok = true;
    if opts.skip_system {
        log("system", "skipped by --skip-system");
    } else {
        ok = install_system_tools(opts.check) && ok;
    }
    build_capture_rs(cfg, opts.check);
    build_vk_compat(cfg, opts.check);
    ok = install_wine(cfg, opts.check, opts.system_wine, opts.keep_tar) && ok;
    if wine_ready(cfg) {
        trim_runtime(cfg, opts.check);
        strip_elf(cfg, opts.check);
    }
    if wine_ready(cfg) && opts.slim {
        slim_wine(cfg, opts.check);
    }
    if wine_ready(cfg) || opts.check {
        ok = create_prefix(cfg, opts.check) && ok;
    }
    if wine_ready(cfg) {
        dedupe_prefix(cfg, opts.check);
    }

    if opts.check {
        println!("check done; run ./setup.sh to install what is missing");
        return if ok { 0 } else { 1 };
    }
    log("doctor", "run ./winrun doctor");
    let doctor_code = crate::doctor::doctor(cfg, false);
    ok = ok && doctor_code == 0;
    println!(
        "setup {}",
        if ok {
            "complete"
        } else {
            "finished with failures above"
        }
    );
    if ok {
        println!("next: ./winrun run /path/to/App.exe");
    }
    if ok {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(args: &[&str]) -> Options {
        let v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse_options(&v).unwrap()
    }

    #[test]
    fn parses_flags() {
        let o = opts(&["--check", "--slim", "--force"]);
        assert!(o.check && o.slim && o.force && !o.skip_system);
        assert!(parse_options(&["--bogus".to_string()]).is_err());
    }

    #[test]
    fn rejects_path_traversal_names() {
        assert!(unsafe_path("../etc/passwd"));
        assert!(unsafe_path("/etc/passwd"));
        assert!(unsafe_path("a/../../b"));
        assert!(!unsafe_path("wine-1.0/bin/wine"));
    }

    #[test]
    fn package_columns_match() {
        assert_eq!(package_for("apt-get", "Xvfb"), Some("xvfb"));
        assert_eq!(package_for("dnf", "pactl"), Some("pulseaudio-utils"));
        assert_eq!(package_for("pacman", "Xvfb"), Some("xorg-server-xvfb"));
        assert_eq!(package_for("apk", "xdpyinfo"), Some("xpyinfo"));
        assert_eq!(package_for("zypper", "dbus-run-session"), Some("dbus-1"));
    }

    #[test]
    fn every_tool_has_a_package_for_every_manager() {
        for row in TOOLS.iter() {
            let tool = row.0;
            for manager in MANAGERS {
                assert!(
                    package_for(manager, tool).is_some(),
                    "{} missing for {}",
                    tool,
                    manager
                );
            }
        }
    }

    #[test]
    fn extra_packages_include_lavapipe() {
        assert!(extra_packages("apt-get").contains(&"mesa-vulkan-drivers"));
        assert!(extra_packages("pacman").contains(&"vulkan-swrast"));
    }
}
