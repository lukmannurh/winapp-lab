//! Wine test harness: one isolated prefix per app, Xvfb at a fixed
//! resolution, screenshots, counted PASS / FAIL / UNTESTABLE scenarios,
//! and a report that separates proof in Wine from substitute backends.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use winapp::json::Value;
use winapp::proc;
use winapp::sha256;

pub const MAX_TAIL: u64 = 65_536;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Untestable,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Pass => "PASS",
            Status::Fail => "FAIL",
            Status::Untestable => "UNTESTABLE",
        }
    }
}

pub struct Scenario {
    pub group: String,
    pub name: String,
    pub status: Status,
    pub detail: String,
    pub evidence: String,
}

pub struct Harness {
    pub root: PathBuf,
    pub exe: PathBuf,
    pub wine: PathBuf,
    pub wineserver: PathBuf,
    pub prefix: PathBuf,
    pub shots: PathBuf,
    pub winver: String,
    pub resolution: (u32, u32),
    pub display: String,
    env: Vec<(String, String)>,
    pub results: Vec<Scenario>,
    xvfb: Option<Child>,
}

fn valid_winver(value: &str) -> bool {
    value == "win10" || value == "win11"
}

/// A display name must be `:N` or `:N.M`, nothing else reaches Xvfb.
pub fn valid_display(text: &str) -> bool {
    let rest = match text.strip_prefix(':') {
        Some(r) => r,
        None => return false,
    };
    let (num, frac) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    match frac {
        None => true,
        Some(f) => !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()),
    }
}

/// Keep a scenario name inside shots/: basename only, safe characters only.
pub fn safe_shot_name(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == '_').to_string();
    if trimmed.is_empty() {
        "shot".to_string()
    } else {
        trimmed
    }
}

impl Harness {
    pub fn new(
        root: &Path,
        exe: &Path,
        wine_dir: &Path,
        winver: &str,
        resolution: (u32, u32),
        display: &str,
    ) -> Result<Harness, String> {
        if !valid_winver(winver) {
            return Err("winver must be win10 or win11".to_string());
        }
        if !(320..=7680).contains(&resolution.0) || !(200..=4320).contains(&resolution.1) {
            return Err("resolution outside 320x200..7680x4320".to_string());
        }
        if !valid_display(display) {
            return Err("display must look like :99".to_string());
        }
        let root = proc::expand(&root.to_string_lossy());
        let exe = proc::expand(&exe.to_string_lossy());
        let wine_dir = proc::expand(&wine_dir.to_string_lossy());
        let shots = root.join("shots");
        fs::create_dir_all(&shots)
            .map_err(|e| format!("cannot create {}: {}", shots.display(), e))?;
        let prefix = root.join("prefix");
        let mut env: Vec<(String, String)> = std::env::vars().collect();
        env.retain(|(k, _)| {
            !k.eq_ignore_ascii_case("http_proxy")
                && !k.eq_ignore_ascii_case("https_proxy")
                && !k.eq_ignore_ascii_case("all_proxy")
        });
        for (key, value) in [
            ("WINEPREFIX", prefix.to_string_lossy().to_string()),
            ("WINEARCH", "win64".to_string()),
            ("DISPLAY", display.to_string()),
            ("WINEDLLOVERRIDES", "mscoree,mshtml=".to_string()),
            ("WINEDEBUG", "-all".to_string()),
            ("LIBGL_ALWAYS_SOFTWARE", "1".to_string()),
        ] {
            env.retain(|(k, _)| k != key);
            env.push((key.to_string(), value));
        }
        Ok(Harness {
            root,
            exe,
            wine: wine_dir.join("bin/wine"),
            wineserver: wine_dir.join("bin/wineserver"),
            prefix,
            shots,
            winver: winver.to_string(),
            resolution,
            display: display.to_string(),
            env,
            results: Vec::new(),
            xvfb: None,
        })
    }

    fn sock_path(&self) -> PathBuf {
        let num = self.display[1..].split('.').next().unwrap_or("0");
        PathBuf::from(format!("/tmp/.X11-unix/X{}", num))
    }

    pub fn apply_env(&self, cmd: &mut Command) {
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
    }

    /// Start Xvfb when the display socket is absent. Returns readiness.
    pub fn ensure_xvfb(&mut self) -> bool {
        let sock = self.sock_path();
        if sock.exists() {
            return true;
        }
        let (w, h) = self.resolution;
        self.xvfb = Command::new("Xvfb")
            .arg(&self.display)
            .args([
                "-screen",
                "0",
                &format!("{}x{}x24", w, h),
                "-nolisten",
                "tcp",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if sock.exists() {
                return true;
            }
            if let Some(child) = self.xvfb.as_mut() {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return false;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        sock.exists()
    }

    pub fn stop_xvfb(&mut self) {
        if let Some(mut child) = self.xvfb.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn kill_server(&self) {
        let mut cmd = Command::new(&self.wineserver);
        cmd.arg("-k");
        self.apply_env(&mut cmd);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(mut child) = cmd.spawn() {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(30) {
                match child.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                    Err(_) => return,
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// First boot, set Windows mode, drop the z: filesystem mapping.
    pub fn init_prefix(&mut self) -> bool {
        self.ensure_xvfb();
        if !self.prefix.join("system.reg").exists() {
            let mut cmd = Command::new(&self.wine);
            cmd.arg("wineboot").arg("--init");
            self.apply_env(&mut cmd);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let ok = matches!(wait_child(cmd, Duration::from_secs(180)), Ok(Some(0)));
            self.kill_server();
            if !ok {
                return false;
            }
        }
        let mut reg = Command::new(&self.wine);
        reg.args(["reg", "add", "HKCU\\Software\\Wine", "/v", "Version", "/d"])
            .arg(&self.winver)
            .arg("/f");
        self.apply_env(&mut reg);
        reg.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let reg_ok = matches!(wait_child(reg, Duration::from_secs(60)), Ok(Some(0)));
        self.kill_server();
        if !reg_ok {
            return false;
        }
        // Security: remove z: -> / so the app cannot walk the whole disk.
        let zlink = self.prefix.join("dosdevices/z:");
        if fs::symlink_metadata(&zlink).is_ok() {
            let _ = fs::remove_file(&zlink);
        }
        self.prefix.join("system.reg").exists()
    }

    pub fn record(&mut self, group: &str, name: &str, status: Status, detail: &str) {
        self.record_evidence(group, name, status, detail, "wine");
    }

    pub fn record_evidence(
        &mut self,
        group: &str,
        name: &str,
        status: Status,
        detail: &str,
        evidence: &str,
    ) {
        let detail = proc::tail(detail.as_bytes(), 300).replace('\n', " | ");
        println!("[{}] {} :: {} :: {}", status.as_str(), group, name, detail);
        self.results.push(Scenario {
            group: group.to_string(),
            name: name.to_string(),
            status,
            detail,
            evidence: evidence.to_string(),
        });
    }

    /// Screenshot the virtual display. A stale file must not count as new
    /// evidence, so any previous file at the same path is removed first.
    pub fn shot(&mut self, name: &str) -> Option<PathBuf> {
        let safe = safe_shot_name(name);
        let path = self.shots.join(format!("{}.png", safe));
        if fs::symlink_metadata(&path).is_ok() {
            let _ = fs::remove_file(&path);
        }
        let (w, h) = self.resolution;
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "x11grab",
            "-video_size",
            &format!("{}x{}", w, h),
            "-i",
            &self.display,
            "-frames:v",
            "1",
        ])
        .arg(&path);
        self.apply_env(&mut cmd);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = wait_child(cmd, Duration::from_secs(30));
        // A file size alone is a bad test: a blank 1024x600 screen compresses
        // to about 2 KB. Read the PNG header instead.
        match read_png_size(&path) {
            Some((pw, ph)) if pw == w && ph == h => Some(path),
            _ => None,
        }
    }

    pub fn run_cli(
        &mut self,
        group: &str,
        name: &str,
        args: &[String],
        timeout: Duration,
        expect_exit: i32,
    ) -> Option<i32> {
        self.ensure_xvfb();
        // Output goes to a file and only the tail is read: an app that
        // prints without limit must not fill RAM on a small machine.
        let sink_path = self.root.join(".harness-output.log");
        let sink = match fs::File::create(&sink_path) {
            Ok(f) => f,
            Err(e) => {
                self.record(
                    group,
                    name,
                    Status::Fail,
                    &format!("cannot open log: {}", e),
                );
                return None;
            }
        };
        let sink2 = sink.try_clone().ok();
        let mut cmd = Command::new(&self.wine);
        cmd.arg(&self.exe).args(args);
        self.apply_env(&mut cmd);
        cmd.stdin(Stdio::null()).stdout(sink).stderr(Stdio::from(
            sink2.unwrap_or_else(|| fs::File::create("/dev/null").unwrap()),
        ));
        let code = match wait_child(cmd, timeout) {
            Ok(Some(code)) => code,
            Ok(None) => {
                self.record(
                    group,
                    name,
                    Status::Fail,
                    &format!("timeout {}s", timeout.as_secs()),
                );
                self.kill_server();
                return None;
            }
            Err(e) => {
                self.record(group, name, Status::Fail, &e);
                self.kill_server();
                return None;
            }
        };
        let text = read_tail(&sink_path, MAX_TAIL).unwrap_or_default();
        let tail = text.trim().replace('\n', " | ");
        let status = if code == expect_exit {
            Status::Pass
        } else {
            Status::Fail
        };
        self.record(group, name, status, &format!("exit={} {}", code, tail));
        self.kill_server();
        Some(code)
    }

    /// Launch a GUI mode, screenshot it, check the process lives.
    ///
    /// A live process is not proof the feature works. Read the screenshot.
    /// An error dialog means FAIL for that feature.
    pub fn run_gui(
        &mut self,
        group: &str,
        name: &str,
        args: &[String],
        wait: u64,
        shot_name: &str,
    ) -> (bool, Option<PathBuf>) {
        self.ensure_xvfb();
        let mut cmd = Command::new(&self.wine);
        cmd.arg(&self.exe).args(args);
        self.apply_env(&mut cmd);
        // DEVNULL, not a pipe: nobody drains a pipe here, and a chatty
        // GUI app would block on a full pipe buffer.
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.record(group, name, Status::Fail, &format!("spawn failed: {}", e));
                return (false, None);
            }
        };
        std::thread::sleep(Duration::from_secs(wait.min(120)));
        let alive = matches!(child.try_wait(), Ok(None));
        let shot = if alive { self.shot(shot_name) } else { None };
        self.kill_server();
        let exit = finish_child(child, Duration::from_secs(15));
        let ok = alive || exit == Some(0);
        self.record(
            group,
            name,
            if ok { Status::Pass } else { Status::Fail },
            &format!(
                "alive={} exit={} shot={}",
                alive,
                exit.map(|c| c.to_string()).unwrap_or_else(|| "-".into()),
                shot.is_some()
            ),
        );
        (alive, shot)
    }

    /// Click via xdotool. Without xdotool this is UNTESTABLE, not faked.
    pub fn click(&mut self, group: &str, name: &str, x: i64, y: i64) -> bool {
        if proc::which("xdotool").is_none() {
            self.record(
                group,
                name,
                Status::Untestable,
                "xdotool is not installed on this machine",
            );
            return false;
        }
        let (w, h) = self.resolution;
        if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
            self.record(
                group,
                name,
                Status::Fail,
                &format!("click outside screen {},{}", x, y),
            );
            return false;
        }
        let mut cmd = Command::new("xdotool");
        cmd.args(["mousemove", &x.to_string(), &y.to_string(), "click", "1"])
            .env("DISPLAY", &self.display);
        let ok = matches!(wait_child(cmd, Duration::from_secs(15)), Ok(Some(0)));
        self.record(
            group,
            name,
            if ok { Status::Pass } else { Status::Fail },
            &format!("click {},{}", x, y),
        );
        ok
    }

    pub fn type_text(&mut self, group: &str, name: &str, text: &str) -> bool {
        if proc::which("xdotool").is_none() {
            self.record(
                group,
                name,
                Status::Untestable,
                "xdotool is not installed on this machine",
            );
            return false;
        }
        let mut cmd = Command::new("xdotool");
        cmd.arg("type")
            .arg("--")
            .arg(text)
            .env("DISPLAY", &self.display);
        let ok = matches!(wait_child(cmd, Duration::from_secs(15)), Ok(Some(0)));
        self.record(
            group,
            name,
            if ok { Status::Pass } else { Status::Fail },
            &format!("typed {} characters", text.chars().count()),
        );
        ok
    }

    pub fn summary(&self) -> (usize, usize, usize, usize) {
        let count = |status: Status| self.results.iter().filter(|r| r.status == status).count();
        (
            count(Status::Pass),
            count(Status::Fail),
            count(Status::Untestable),
            self.results.len(),
        )
    }

    fn exe_hash(&self) -> String {
        sha256::of_file(&self.exe).unwrap_or_else(|_| "unavailable".to_string())
    }

    pub fn results_json(&self) -> String {
        let (pass, fail, untestable, total) = self.summary();
        let rows: Vec<Value> = self
            .results
            .iter()
            .map(|r| {
                Value::Obj(vec![
                    ("group".into(), Value::Str(r.group.clone())),
                    ("name".into(), Value::Str(r.name.clone())),
                    ("status".into(), Value::Str(r.status.as_str().to_string())),
                    ("detail".into(), Value::Str(r.detail.clone())),
                    ("evidence".into(), Value::Str(r.evidence.clone())),
                ])
            })
            .collect();
        Value::Obj(vec![
            (
                "exe".into(),
                Value::Str(self.exe.to_string_lossy().to_string()),
            ),
            ("exe_sha256".into(), Value::Str(self.exe_hash())),
            ("winver".into(), Value::Str(self.winver.clone())),
            (
                "summary".into(),
                Value::Obj(vec![
                    ("PASS".into(), Value::Num(pass as f64)),
                    ("FAIL".into(), Value::Num(fail as f64)),
                    ("UNTESTABLE".into(), Value::Num(untestable as f64)),
                    ("total".into(), Value::Num(total as f64)),
                ]),
            ),
            ("results".into(), Value::Arr(rows)),
        ])
        .to_pretty(1)
    }

    pub fn write_results(&self) -> Result<PathBuf, String> {
        let path = self.root.join("results.json");
        fs::write(&path, self.results_json())
            .map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
        Ok(path)
    }

    pub fn write_report(&self, title: &str) -> Result<PathBuf, String> {
        let (pass, fail, untestable, total) = self.summary();
        let mut lines: Vec<String> = vec![
            format!("# {}", title),
            String::new(),
            format!("Berkas diuji: `{}`", self.exe.display()),
            format!("SHA-256: `{}`", self.exe_hash()),
            format!(
                "Mode Windows: {}. Resolusi: {}x{}.",
                self.winver, self.resolution.0, self.resolution.1
            ),
            String::new(),
            format!(
                "Total skenario: {}. Lulus {}. Gagal {}. Tidak bisa diuji {}.",
                total, pass, fail, untestable
            ),
            String::new(),
            "## Skenario".to_string(),
            String::new(),
        ];
        for r in &self.results {
            lines.push(format!(
                "- [{}] {} :: {} ({}) {}",
                r.status.as_str(),
                r.group,
                r.name,
                r.evidence,
                r.detail
            ));
        }
        lines.extend([
            String::new(),
            "## Batas bukti".to_string(),
            String::new(),
            "Hasil ini membuktikan perilaku di Wine saja. Backend pengganti membuktikan alur, bukan encoder Windows asli. Encoder Media Foundation, WASAPI, hotkey global, DPI, multi-monitor, driver kernel, dan anti-cheat tetap butuh Windows asli.".to_string(),
            String::new(),
        ]);
        let path = self.root.join("LAPORAN.md");
        fs::write(&path, lines.join("\n"))
            .map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
        self.write_results()?;
        Ok(path)
    }
}

fn finish_child(mut child: Child, limit: Duration) -> Option<i32> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) => {
                if start.elapsed() >= limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }
}

/// Run a command to completion, kill it on timeout. `Ok(None)` = timeout.
fn wait_child(mut cmd: Command, timeout: Duration) -> Result<Option<i32>, String> {
    let mut child = cmd.spawn().map_err(|e| format!("cannot start: {}", e))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.code()),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("wait failed: {}", e)),
        }
    }
}

/// Read width and height from a PNG header. `None` means the file is not a
/// complete PNG header, so the screenshot failed.
pub fn read_png_size(path: &Path) -> Option<(u32, u32)> {
    let data = fs::read(path).ok()?;
    // 8-byte signature, then 4-byte length, "IHDR", then width and height.
    if data.len() < 24 || &data[0..8] != b"\x89PNG\r\n\x1a\n" || &data[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

pub fn read_tail(path: &Path, limit: u64) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > limit {
        file.seek(SeekFrom::Start(size - limit))?;
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

/// Write a whole file and flush it. Test helper only.
#[cfg(test)]
pub fn write_all(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_are_strict() {
        assert!(valid_display(":99"));
        assert!(valid_display(":0.0"));
        assert!(!valid_display("99"));
        assert!(!valid_display(":"));
        assert!(!valid_display(":a"));
        assert!(!valid_display(":99;rm -rf /"));
    }

    #[test]
    fn shot_names_stay_inside_the_folder() {
        assert_eq!(safe_shot_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_shot_name("menu utama"), "menu_utama");
        assert_eq!(safe_shot_name(""), "shot");
        assert_eq!(safe_shot_name("..."), "shot");
    }

    #[test]
    fn png_header_is_checked() {
        let dir = std::env::temp_dir().join(format!("harness-png-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.png");
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0, 0, 0, 13]);
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&1024u32.to_be_bytes());
        bytes.extend_from_slice(&600u32.to_be_bytes());
        bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
        std::fs::write(&good, &bytes).unwrap();
        assert_eq!(read_png_size(&good), Some((1024, 600)));
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"not a png").unwrap();
        assert_eq!(read_png_size(&bad), None);
        let missing = dir.join("missing.png");
        assert_eq!(read_png_size(&missing), None);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tail_reads_only_the_end() {
        let dir = std::env::temp_dir().join(format!("harness-tail-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("log.txt");
        write_all(&path, &"x".repeat(200_000)).unwrap();
        let tail = read_tail(&path, MAX_TAIL).unwrap();
        assert_eq!(tail.len() as u64, MAX_TAIL);
        fs::remove_dir_all(&dir).ok();
    }
}
