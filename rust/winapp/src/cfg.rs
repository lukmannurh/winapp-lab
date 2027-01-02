//! Project root discovery and configuration.

use crate::json;
use crate::proc;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub root: PathBuf,
    pub display: String,
    pub dll_overrides: String,
    pub prefix: PathBuf,
    pub proxy_local: String,
    pub resolution: (u32, u32),
    pub vulkan_icd: String,
    pub wine: PathBuf,
    pub wineserver: PathBuf,
}

/// Bundled Wine pair first, one system install second.
///
/// `doctor` already reports a system Wine as present. Before this fallback the
/// launcher then ran a path under `runtime/wine` that did not exist, so the same
/// host passed the check and failed the run. `wine` and `wineserver` must come
/// from the same install: a server from another version can refuse the prefix
/// or corrupt its state. Keep the bundled paths when no complete pair exists;
/// the caller reports them as missing.
fn pick_wine_pair(bundled_wine: PathBuf, bundled_server: PathBuf) -> (PathBuf, PathBuf) {
    pick_pair_from(&bundled_wine, &bundled_server, &path_dirs())
}

fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|v| {
            std::env::split_paths(&v)
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn pick_pair_from(
    bundled_wine: &Path,
    bundled_server: &Path,
    dirs: &[PathBuf],
) -> (PathBuf, PathBuf) {
    if proc::is_executable(bundled_wine) && proc::is_executable(bundled_server) {
        return (bundled_wine.to_path_buf(), bundled_server.to_path_buf());
    }
    for dir in dirs {
        let wine = dir.join("wine");
        let server = dir.join("wineserver");
        if proc::is_executable(&wine) && proc::is_executable(&server) {
            return (wine, server);
        }
    }
    (bundled_wine.to_path_buf(), bundled_server.to_path_buf())
}

/// Private runtime directory for sockets and markers. Use the
/// caller's XDG_RUNTIME_DIR when it exists, belongs to this uid,
/// and is not a symlink. Otherwise create $TMPDIR/winrun-<uid>
/// with mode 0700. A fixed shared path would let another account
/// plant sockets there first.
pub fn runtime_dir() -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let uid = libc_getuid();
    if let Some(cand) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !cand.is_empty() {
            let p = PathBuf::from(cand);
            if is_private_dir(&p, uid) {
                return Ok(p);
            }
        }
    }
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let path = PathBuf::from(base).join(format!("winrun-{}", uid));
    // symlink_metadata below rejects a symlink planted at this path. Creating
    // the directory first would follow it.
    if std::fs::symlink_metadata(&path)
        .map(|m| m.is_symlink())
        .unwrap_or(false)
    {
        return Err(std::io::Error::other(format!(
            "{} is a symlink, refusing to use it as runtime dir",
            path.display()
        )));
    }
    std::fs::create_dir_all(&path)?;
    let md = std::fs::symlink_metadata(&path)?;
    if !md.is_dir() {
        return Err(std::io::Error::other(format!(
            "{} is not a directory",
            path.display()
        )));
    }
    if md.uid() != uid {
        return Err(std::io::Error::other(format!(
            "{} is owned by uid {}, expected {}",
            path.display(),
            md.uid(),
            uid
        )));
    }
    if md.permissions().mode() & 0o777 != 0o700 {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
    }
    if !is_private_dir(&path, uid) {
        return Err(std::io::Error::other(format!(
            "{} is not private after chmod",
            path.display()
        )));
    }
    Ok(path)
}

/// True when the path is a real directory, owned by `uid`, mode 0700.
fn is_private_dir(path: &Path, uid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    match std::fs::symlink_metadata(path) {
        Ok(md) => md.is_dir() && md.uid() == uid && md.mode() & 0o077 == 0,
        Err(_) => false,
    }
}

/// Single-instance guard.
///
/// Two winrun processes shared the display, the proxy port, and the Wine
/// prefix. Their windows then mixed in one capture, and one instance
/// reached the network through the other instance's proxy credentials.
/// `setup` and `run` own the session. `capture`, `vcapture`, and
/// `services` join a live session, because recording the running app
/// is the normal workflow.
/// This guard records the owner pid and its kernel start time, so a
/// recycled pid does not look like a live owner.
#[derive(Debug)]
pub struct InstanceLock {
    path: PathBuf,
    body: String,
}

/// Field 22 of /proc/<pid>/stat: start time in clock ticks since boot.
/// The comm field can contain spaces and parentheses, so parse from the
/// last ')'.
fn proc_start(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let after = text.rsplit_once(')')?.1;
    after.split_whitespace().nth(19)?.parse().ok()
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // Remove the file only while it still holds our record. A second
        // process that found the record stale took the lock legitimately.
        if std::fs::read_to_string(&self.path).ok().as_deref() == Some(self.body.as_str()) {
            std::fs::remove_file(&self.path).ok();
        }
    }
}

impl InstanceLock {
    pub fn owner(&self) -> (u32, String) {
        let mut parts = self.body.split_whitespace();
        let pid = parts
            .next()
            .and_then(|p| p.parse::<u32>().ok())
            .unwrap_or(0);
        let _start = parts.next();
        let cmd = parts.next().unwrap_or("").to_string();
        (pid, cmd)
    }
}

/// Commands that observe or serve a running app instead of owning the
/// session. Capture and services must stay usable while `run` holds the
/// lock: recording the app is the normal workflow, not a second session.
/// They still refuse while `setup` owns the lock, because setup rewrites
/// the prefix and the runtime.
fn joins_session(cmd: &str) -> bool {
    matches!(cmd, "capture" | "vcapture" | "services")
}

/// Take the instance lock for `cmd`.
///
/// Returns Ok(None) when WINRUN_PARALLEL=1, so parallel runs stay
/// possible on request, and when a joining command finds a live session
/// it may observe. WINRUN_PARALLEL=0 keeps the lock, like the other
/// WINAPP_* switches in this launcher.
pub fn lock_instance(cmd: &str) -> Result<Option<InstanceLock>, String> {
    use std::os::unix::fs::OpenOptionsExt;
    if std::env::var("WINRUN_PARALLEL")
        .map(|v| v == "1")
        .unwrap_or(false)
    {
        return Ok(None);
    }
    let dir = runtime_dir().map_err(|e| format!("runtime dir: {}", e))?;
    let path = dir.join("instance.lock");
    let me = std::process::id();
    let my_start = proc_start(me)
        .ok_or_else(|| "instance lock: cannot read own start time from /proc".to_string())?;
    let body = format!("{} {} {}\n", me, my_start, cmd);
    // A creator makes the file before it writes the record, so an empty
    // or partial record gets a short grace period before it counts as
    // stale. Without it, a second process could delete a live lock in
    // the window between create and write.
    let mut grace = 0;
    for _ in 0..30 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(body.as_bytes())
                    .map_err(|e| format!("instance lock: {}", e))?;
                return Ok(Some(InstanceLock { path, body }));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let mut parts = text.split_whitespace();
                let pid: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
                let start: u64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
                let raw_cmd = parts.next().unwrap_or("unknown");
                let owner_cmd =
                    if !raw_cmd.is_empty() && raw_cmd.chars().all(|c| c.is_ascii_alphanumeric()) {
                        raw_cmd
                    } else {
                        "unknown"
                    };
                if pid != 0 && start != 0 && proc_start(pid) == Some(start) {
                    if joins_session(cmd) && owner_cmd != "setup" {
                        return Ok(None);
                    }
                    return Err(format!(
                        "another instance is running (pid {}, command {}). \
                         Stop it first: winrun stop. Parallel runs: set WINRUN_PARALLEL=1",
                        pid, owner_cmd
                    ));
                }
                if (pid == 0 || start == 0) && grace < 10 {
                    grace += 1;
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    continue;
                }
                // Stale record: the pid is gone or was recycled. Remove
                // it only while it still holds the record we read, so a
                // successor that took the lock in between keeps it.
                if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
                    std::fs::remove_file(&path).ok();
                }
            }
            Err(e) => return Err(format!("instance lock {}: {}", path.display(), e)),
        }
    }
    Err("instance lock: could not take the lock".to_string())
}

fn libc_getuid() -> u32 {
    // std has no getuid; read it from /proc/self/status.
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(first) = rest.split_whitespace().next() {
                    if let Ok(uid) = first.parse() {
                        return uid;
                    }
                }
            }
        }
    }
    0
}

/// Pick the cheapest Wine synchronisation this kernel supports:
/// fsync needs futex2 waitv (kernel 5.16 and newer), esync needs a
/// high open-file limit, anything else keeps server sync.
fn auto_sync() -> String {
    if let Ok(release) = std::fs::read_to_string("/proc/sys/kernel/osrelease") {
        let mut parts = release.trim().split('.');
        let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let minor: u32 = parts
            .next()
            .and_then(|p| {
                p.trim_end_matches(|c: char| !c.is_ascii_digit())
                    .parse()
                    .ok()
            })
            .unwrap_or(0);
        if (major, minor) >= (5, 16) {
            return "fsync".to_string();
        }
    }
    if let Ok(limits) = std::fs::read_to_string("/proc/self/limits") {
        for line in limits.lines() {
            if line.starts_with("Max open files") {
                let soft: u64 = line
                    .split_whitespace()
                    .nth(3)
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(0);
                if soft >= 65536 {
                    return "esync".to_string();
                }
            }
        }
    }
    "off".to_string()
}

/// Find the project root: the nearest ancestor of the binary or of the
/// current directory that holds config/default.json.
pub fn find_root() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("WINAPP_ROOT") {
        let p = PathBuf::from(root);
        if p.join("config/default.json").is_file() {
            return Some(p);
        }
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        for dir in start.ancestors().skip(1).take(8) {
            if dir.join("config/default.json").is_file() {
                return Some(dir.to_path_buf());
            }
        }
    }
    None
}

impl Config {
    pub fn load() -> Result<Config, String> {
        let root = find_root().ok_or_else(|| {
            "config/default.json not found; run winrun from the project directory".to_string()
        })?;
        Config::load_from(&root)
    }

    pub fn load_from(root: &Path) -> Result<Config, String> {
        let path = root.join("config/default.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let value = json::parse(&text).map_err(|e| format!("{}: {}", path.display(), e))?;
        let need = |key: &str| -> Result<String, String> {
            value
                .str_field(key)
                .ok_or_else(|| format!("config key {:?} missing", key))
        };
        let res = value
            .get("resolution")
            .and_then(|r| r.as_arr())
            .and_then(|a| {
                if a.len() == 2 {
                    Some((a[0].as_i64()? as u32, a[1].as_i64()? as u32))
                } else {
                    None
                }
            })
            .ok_or_else(|| "config key \"resolution\" must be [width, height]".to_string())?;
        let rel = |p: String| root.join(p);
        let (wine, wineserver) = pick_wine_pair(rel(need("wine")?), rel(need("wineserver")?));
        Ok(Config {
            root: root.to_path_buf(),
            display: need("display")?,
            dll_overrides: need("dll_overrides")?,
            prefix: rel(need("prefix")?),
            proxy_local: need("proxy_local")?,
            resolution: res,
            vulkan_icd: need("vulkan_icd")?,
            wine,
            wineserver,
        })
    }

    pub fn prefix_ready(&self) -> bool {
        self.prefix.join("system.reg").is_file()
    }

    pub fn wine_ready(&self) -> bool {
        proc::is_executable(&self.wine)
    }

    /// Environment for Wine runs: fixed display, quiet Wine, one thread
    /// per numeric library, software GL, and a local proxy.
    pub fn base_env(&self) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = std::env::vars()
            .filter(|(k, _)| !k.to_lowercase().contains("proxy"))
            .collect();
        let threads = std::env::var("WINAPP_THREADS").unwrap_or_else(|_| "1".to_string());
        // A runtime directory that cannot be made private is left unset:
        // Wine then uses its own per-user default. Never point Wine at a
        // directory other accounts can write to.
        let rdir = match runtime_dir() {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(e) => {
                eprintln!("winrun: runtime dir: {}", e);
                String::new()
            }
        };
        let pairs = [
            ("WINEPREFIX", self.prefix.to_string_lossy().to_string()),
            ("WINEARCH", "win64".to_string()),
            ("DISPLAY", self.display.clone()),
            ("WINEDLLOVERRIDES", self.dll_overrides.clone()),
            ("WINEDEBUG", "-all".to_string()),
            ("LIBGL_ALWAYS_SOFTWARE", "1".to_string()),
            ("XDG_RUNTIME_DIR", rdir),
            ("LP_NUM_THREADS", threads.clone()),
            ("OMP_NUM_THREADS", threads.clone()),
            ("OPENBLAS_NUM_THREADS", threads.clone()),
            ("MKL_NUM_THREADS", threads.clone()),
            ("MALLOC_ARENA_MAX", "2".to_string()),
            ("GALLIUM_DRIVER", "llvmpipe".to_string()),
            ("http_proxy", self.proxy_local.clone()),
        ];
        for (k, v) in pairs {
            env.retain(|(key, _)| key != k);
            if v.is_empty() {
                continue;
            }
            env.push((k.to_string(), v));
        }
        // Wine sync: fsync by default on kernels with futex2 waitv
        // (5.16 and newer), esync only with a high file-descriptor
        // limit, server sync otherwise. WINAPP_SYNC=fsync, esync,
        // or off forces one path. Server sync round-trips the
        // wineserver for every wait; fsync waits in the kernel.
        let sync = std::env::var("WINAPP_SYNC").unwrap_or_else(|_| "auto".to_string());
        let sync = if sync == "auto" { auto_sync() } else { sync };
        match sync.as_str() {
            "fsync" => env.push(("WINEFSYNC".to_string(), "1".to_string())),
            "esync" => env.push(("WINEESYNC".to_string(), "1".to_string())),
            _ => {}
        }
        if Path::new(&self.vulkan_icd).exists() {
            env.push(("VK_ICD_FILENAMES".to_string(), self.vulkan_icd.clone()));
        }
        env
    }

    /// Environment entries as a slice-friendly vector of owned strings.
    pub fn apply_env<S: AsRef<std::ffi::OsStr>>(&self, cmd: &mut std::process::Command) {
        for (k, v) in self.base_env() {
            cmd.env(k, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        // Unique per call: tests run in parallel in one process, and a
        // shared fixture directory let one test delete the config
        // while another was reading it (seen on GitHub CI).
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("winapp-cfg-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config/default.json"),
            r#"{"display": ":99", "dll_overrides": "a=b", "prefix": "prefix",
                "proxy_bridge": "services/proxy_bridge.py",
                "proxy_local": "http://127.0.0.1:18080",
                "resolution": [1024, 600],
                "vulkan_icd": "/usr/share/vulkan/icd.d/lvp_icd.json",
                "wine": "runtime/wine/bin/wine",
                "wineserver": "runtime/wine/bin/wineserver"}"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn loads_expected_values() {
        let root = fixture();
        let cfg = Config::load_from(&root).unwrap();
        assert_eq!(cfg.display, ":99");
        assert_eq!(cfg.resolution, (1024, 600));
        let want = root.join("runtime/wine/bin/wine");
        assert!(
            cfg.wine == want || cfg.wine.file_name().is_some_and(|n| n == "wine"),
            "unexpected wine path: {}",
            cfg.wine.display()
        );
        assert_eq!(cfg.wine.parent(), cfg.wineserver.parent());
        assert_eq!(cfg.proxy_local, "http://127.0.0.1:18080");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn pick_pair_never_mixes_installs() {
        let base = std::env::temp_dir().join(format!("cfg-pair-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let make = |dir: &Path, name: &str| {
            let f = dir.join(name);
            std::fs::write(&f, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&f, std::os::unix::fs::PermissionsExt::from_mode(0o755))
                .unwrap();
            f
        };
        // wine only in a, wineserver only in b: no complete pair, keep bundled.
        make(&a, "wine");
        make(&b, "wineserver");
        let bundled_wine = base.join("bundled/wine");
        let bundled_server = base.join("bundled/wineserver");
        assert_eq!(
            pick_pair_from(&bundled_wine, &bundled_server, &[a.clone(), b.clone()]),
            (bundled_wine.clone(), bundled_server.clone())
        );
        // Complete pair in b wins as a pair.
        make(&b, "wine");
        assert_eq!(
            pick_pair_from(&bundled_wine, &bundled_server, &[a.clone(), b.clone()]),
            (b.join("wine"), b.join("wineserver"))
        );
        // Bundled pair beats PATH.
        std::fs::create_dir_all(base.join("bundled")).unwrap();
        make(&base.join("bundled"), "wine");
        make(&base.join("bundled"), "wineserver");
        assert_eq!(
            pick_pair_from(&bundled_wine, &bundled_server, std::slice::from_ref(&b)),
            (bundled_wine, bundled_server)
        );
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn base_env_drops_inherited_proxies() {
        std::env::set_var("https_proxy", "http://user:pass@example:3128");
        std::env::set_var("HTTPS_PROXY", "http://user:pass@example:3128");
        let root = fixture();
        let cfg = Config::load_from(&root).unwrap();
        let env = cfg.base_env();
        assert!(!env.iter().any(|(k, _)| k == "https_proxy"));
        assert!(!env.iter().any(|(k, _)| k == "HTTPS_PROXY"));
        let http = env.iter().find(|(k, _)| k == "http_proxy").unwrap();
        assert_eq!(http.1, "http://127.0.0.1:18080");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_key_is_an_error() {
        let dir = std::env::temp_dir().join(format!(
            "winapp-bad-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("config/default.json"), r#"{"display": ":99"}"#).unwrap();
        assert!(Config::load_from(&dir).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn runtime_dir_rejects_loose_env_and_planted_symlink() {
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        use std::os::unix::fs::PermissionsExt;
        let uid = libc_getuid();
        let base = std::env::temp_dir().join(format!("winapp-rt-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        std::fs::create_dir_all(&base).unwrap();

        // A directory owned by the user but writable by others must not
        // become XDG_RUNTIME_DIR: another account can drop a socket in it.
        let loose = base.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::set_permissions(&loose, std::fs::Permissions::from_mode(0o777)).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &loose);
        std::env::set_var("TMPDIR", &base);
        let dir = runtime_dir().unwrap();
        assert_eq!(dir, base.join(format!("winrun-{}", uid)));
        let mode = std::fs::symlink_metadata(&dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);

        // A symlink planted at the fallback path must fail, not be used.
        std::fs::remove_dir_all(&dir).unwrap();
        let elsewhere = base.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
        assert!(runtime_dir().is_err());

        std::fs::remove_dir_all(&base).ok();
    }

    /// Env vars are process-wide and the test harness runs tests in
    /// parallel threads, so every test that rewrites them holds this lock.
    static ENV_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn private_rt(tag: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("winapp-{}-{}", tag, std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        dir
    }

    #[test]
    fn instance_lock_is_exclusive_and_released_on_drop() {
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let rt = private_rt("lock");
        let first = lock_instance("run").unwrap().expect("first lock");
        assert!(rt.join("instance.lock").exists());

        let second = lock_instance("run").unwrap_err();
        assert!(second.contains("another instance is running"), "{}", second);

        drop(first);
        assert!(!rt.join("instance.lock").exists());
        let third = lock_instance("run").unwrap();
        assert!(third.is_some());
        drop(third);
        std::fs::remove_dir_all(&rt).ok();
    }

    #[test]
    fn stale_instance_record_is_replaced() {
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let rt = private_rt("stale");
        // A pid that cannot exist holds the record: the run before this
        // one crashed without removing the file.
        std::fs::write(rt.join("instance.lock"), "999999 1 run\n").unwrap();
        let lock = lock_instance("capture").unwrap().expect("stale record");
        let text = std::fs::read_to_string(rt.join("instance.lock")).unwrap();
        assert!(
            text.starts_with(&format!("{} ", std::process::id())),
            "{}",
            text
        );
        drop(lock);
        std::fs::remove_dir_all(&rt).ok();
    }

    #[test]
    fn parallel_env_skips_the_lock() {
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let rt = private_rt("parallel");
        std::env::set_var("WINRUN_PARALLEL", "1");
        let lock = lock_instance("run").unwrap();
        assert!(lock.is_none());
        assert!(!rt.join("instance.lock").exists());
        std::env::remove_var("WINRUN_PARALLEL");
        std::fs::remove_dir_all(&rt).ok();
    }

    #[test]
    fn capture_joins_a_running_session_but_not_setup() {
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let rt = private_rt("join");
        let first = lock_instance("run").unwrap().expect("run lock");
        // Recording the running app must keep working.
        assert!(lock_instance("capture").unwrap().is_none());
        assert!(lock_instance("vcapture").unwrap().is_none());
        assert!(lock_instance("services").unwrap().is_none());
        assert!(lock_instance("setup").is_err());
        drop(first);
        let setup = lock_instance("setup").unwrap().expect("setup lock");
        assert!(lock_instance("capture").is_err());
        assert!(lock_instance("run").is_err());
        drop(setup);
        std::fs::remove_dir_all(&rt).ok();
    }

    #[test]
    fn parallel_zero_keeps_the_lock_and_record_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let _serial = ENV_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let rt = private_rt("parallel-zero");
        std::env::set_var("WINRUN_PARALLEL", "0");
        let lock = lock_instance("run").unwrap().expect("lock with =0");
        let mode = std::fs::metadata(rt.join("instance.lock"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(lock.owner(), (std::process::id(), "run".to_string()));
        drop(lock);
        std::env::remove_var("WINRUN_PARALLEL");
        std::fs::remove_dir_all(&rt).ok();
    }
}
