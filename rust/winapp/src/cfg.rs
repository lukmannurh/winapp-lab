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

pub const XDG: &str = "/tmp/xdg-runtime";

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
        Ok(Config {
            root: root.to_path_buf(),
            display: need("display")?,
            dll_overrides: need("dll_overrides")?,
            prefix: rel(need("prefix")?),
            proxy_local: need("proxy_local")?,
            resolution: res,
            vulkan_icd: need("vulkan_icd")?,
            wine: rel(need("wine")?),
            wineserver: rel(need("wineserver")?),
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
        let pairs = [
            ("WINEPREFIX", self.prefix.to_string_lossy().to_string()),
            ("WINEARCH", "win64".to_string()),
            ("DISPLAY", self.display.clone()),
            ("WINEDLLOVERRIDES", self.dll_overrides.clone()),
            ("WINEDEBUG", "-all".to_string()),
            ("LIBGL_ALWAYS_SOFTWARE", "1".to_string()),
            ("XDG_RUNTIME_DIR", XDG.to_string()),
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
            env.push((k.to_string(), v));
        }
        // Opt-in Wine sync, see winrun: WINAPP_SYNC=fsync or esync.
        match std::env::var("WINAPP_SYNC").unwrap_or_default().as_str() {
            "fsync" => env.push(("WINEFSYNC".to_string(), "1".to_string())),
            "esync" => env.push(("WINEESYNC".to_string(), "1".to_string())),
            _ => {}
        }
        if Path::new(&self.vulkan_icd).exists() {
            env.push(("VK_ICD_FILENAMES".to_string(), self.vulkan_icd.clone()));
        }
        let _ = std::fs::create_dir_all(XDG);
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
        let dir = std::env::temp_dir().join(format!(
            "winapp-cfg-{}-{}",
            std::process::id(),
            n
        ));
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
        assert_eq!(cfg.wine, root.join("runtime/wine/bin/wine"));
        assert_eq!(cfg.proxy_local, "http://127.0.0.1:18080");
        std::fs::remove_dir_all(&root).ok();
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
        let dir = std::env::temp_dir().join(format!("winapp-bad-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("config/default.json"), r#"{"display": ":99"}"#).unwrap();
        assert!(Config::load_from(&dir).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
