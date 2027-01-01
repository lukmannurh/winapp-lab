//! FFmpeg substitute backend for Wine app flow testing.
//!
//! Replaces the incomplete Media Foundation parts in Wine: record the
//! virtual screen, preview, trim, export video, edit photos, and open or
//! edit video files sent by the user. Results prove the flow with a
//! substitute backend, never the app's own Windows encoder.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use winapp::json;

const MIN_OUTPUT: u64 = 1000;

fn ffmpeg(args: &[String], timeout: Duration) -> bool {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    matches!(run_child(cmd, timeout), Ok(Some(0)))
}

fn run_child(mut cmd: Command, timeout: Duration) -> Result<Option<i32>, String> {
    let mut child = cmd.spawn().map_err(|e| format!("cannot start: {}", e))?;
    let start = std::time::Instant::now();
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

/// Run ffprobe with a hard timeout and return its standard output.
///
/// The output goes to a file, not a pipe: nobody drains a pipe here and a
/// corrupt file can make the probe hang.
fn capture(args: &[&str], timeout: Duration) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("wine-harness-probe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let sink = dir.join("stdout.json");
    let file = std::fs::File::create(&sink).ok()?;
    let mut cmd = Command::new("ffprobe");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(Stdio::null());
    let code = run_child(cmd, timeout).ok()?;
    let text = std::fs::read_to_string(&sink).ok();
    let _ = std::fs::remove_dir_all(&dir);
    if code != Some(0) {
        return None;
    }
    text
}

pub fn ok(path: &Path, min_size: u64) -> bool {
    std::fs::metadata(path)
        .map(|m| m.len() > min_size)
        .unwrap_or(false)
}

pub fn finite(value: f64, low: f64, high: f64) -> bool {
    value.is_finite() && value >= low && value <= high
}

/// Remove a stale output so an old file cannot pass as a new result.
///
/// Refuses to delete an input file when `out` points at the same path.
/// Returns false when the output cannot be made fresh safely.
pub fn fresh(out: &Path, inputs: &[&Path]) -> bool {
    let out_real = match out.canonicalize() {
        Ok(p) => p,
        Err(_) => out.to_path_buf(),
    };
    for src in inputs {
        if let Ok(src_real) = src.canonicalize() {
            if src_real == out_real {
                return false;
            }
        }
    }
    if std::fs::symlink_metadata(out).is_ok() {
        if std::fs::remove_file(out).is_err() {
            return false;
        }
    }
    true
}

pub fn probe(path: &Path) -> Option<String> {
    let text = capture(
        &[
            "-v",
            "error",
            "-show_entries",
            "format=duration,size:stream=codec_type,codec_name,width,height,r_frame_rate",
            "-of",
            "json",
            &path.to_string_lossy(),
        ],
        Duration::from_secs(30),
    )?;
    let parsed = json::parse(&text).ok()?;
    Some(parsed.to_pretty(1))
}

pub struct RecordRequest {
    pub display: String,
    pub out: PathBuf,
    pub seconds: f64,
    pub area: Option<(u32, u32, u32, u32)>,
    pub fps: u32,
    pub resolution: (u32, u32),
}

/// Record the virtual screen. `area` is (x, y, w, h) for an area recording.
pub fn record_screen(req: &RecordRequest) -> bool {
    if !finite(req.seconds, 0.1, 3600.0) || !(1..=60).contains(&req.fps) {
        return false;
    }
    let (w, h) = req.resolution;
    if !(2..=7680).contains(&w) || !(2..=4320).contains(&h) {
        return false;
    }
    let mut vf: Vec<String> = Vec::new();
    if let Some((x, y, aw, ah)) = req.area {
        // yuv420p needs an even crop size, and the crop must stay on screen.
        if aw < 2 || ah < 2 || aw % 2 != 0 || ah % 2 != 0 {
            return false;
        }
        if x + aw > w || y + ah > h {
            return false;
        }
        vf.push("-vf".to_string());
        vf.push(format!("crop={}:{}:{}:{}", aw, ah, x, y));
    }
    if !fresh(&req.out, &[]) {
        return false;
    }
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-f".into(),
        "x11grab".into(),
        "-framerate".into(),
        req.fps.to_string(),
        "-video_size".into(),
        format!("{}x{}", w, h),
        "-i".into(),
        req.display.clone(),
        "-t".into(),
        format!("{}", req.seconds),
    ];
    args.extend(vf);
    args.extend([
        "-c:v".into(),
        "libx264".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-preset".into(),
        "ultrafast".into(),
        "-threads".into(),
        "1".into(),
        req.out.to_string_lossy().to_string(),
    ]);
    let timeout = Duration::from_secs(req.seconds as u64 + 60);
    ffmpeg(&args, timeout) && ok(&req.out, MIN_OUTPUT)
}

pub fn preview_frame(video: &Path, at: f64, out: &Path) -> bool {
    if !finite(at, 0.0, 86400.0) || !fresh(out, &[video]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-ss".into(),
        format!("{}", at),
        "-i".into(),
        video.to_string_lossy().to_string(),
        "-frames:v".into(),
        "1".into(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(30)) && ok(out, MIN_OUTPUT)
}

pub fn trim(video: &Path, start: f64, seconds: f64, out: &Path) -> bool {
    if !finite(start, 0.0, 86400.0) || !finite(seconds, 0.1, 3600.0) {
        return false;
    }
    if !fresh(out, &[video]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-ss".into(),
        format!("{}", start),
        "-i".into(),
        video.to_string_lossy().to_string(),
        "-t".into(),
        format!("{}", seconds),
        "-c:v".into(),
        "libx264".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-preset".into(),
        "ultrafast".into(),
        "-threads".into(),
        "1".into(),
        "-an".into(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(90)) && ok(out, MIN_OUTPUT)
}

pub fn export_resize(video: &Path, width: u32, height: u32, out: &Path) -> bool {
    // yuv420p needs even dimensions.
    if !(2..=7680).contains(&width) || !(2..=4320).contains(&height) {
        return false;
    }
    if width % 2 != 0 || height % 2 != 0 || !fresh(out, &[video]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        video.to_string_lossy().to_string(),
        "-vf".into(),
        format!("scale={}:{}", width, height),
        "-c:v".into(),
        "libx264".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-preset".into(),
        "ultrafast".into(),
        "-threads".into(),
        "1".into(),
        "-an".into(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(90)) && ok(out, MIN_OUTPUT)
}

pub fn export_webm(video: &Path, out: &Path) -> bool {
    if !fresh(out, &[video]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        video.to_string_lossy().to_string(),
        "-c:v".into(),
        "libvpx-vp9".into(),
        "-b:v".into(),
        "400k".into(),
        "-threads".into(),
        "1".into(),
        "-an".into(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(120)) && ok(out, MIN_OUTPUT)
}

pub fn export_gif(video: &Path, out: &Path) -> bool {
    if !fresh(out, &[video]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        video.to_string_lossy().to_string(),
        "-vf".into(),
        "fps=8,scale=480:-1".into(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(90)) && ok(out, MIN_OUTPUT)
}

/// Photo edit. `vf` examples: crop, scale, transpose, hue=s=0, eq=brightness=0.1.
pub fn photo_edit(src: &Path, out: &Path, vf: &str) -> bool {
    if vf.is_empty() || vf.len() > 512 {
        return false;
    }
    if !fresh(out, &[src]) {
        return false;
    }
    let args: Vec<String> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        src.to_string_lossy().to_string(),
        "-vf".into(),
        vf.to_string(),
        out.to_string_lossy().to_string(),
    ];
    ffmpeg(&args, Duration::from_secs(60)) && ok(out, 500)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_refuses_to_delete_the_input() {
        let dir = std::env::temp_dir().join(format!("backend-fresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("same.mp4");
        std::fs::write(&file, b"data").unwrap();
        assert!(!fresh(&file, &[&file]));
        assert!(file.exists());
        let other = dir.join("other.mp4");
        std::fs::write(&other, b"data").unwrap();
        assert!(fresh(&other, &[&file]));
        assert!(!other.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn number_limits_match_the_python_backend() {
        assert!(finite(3.0, 0.1, 3600.0));
        assert!(!finite(0.0, 0.1, 3600.0));
        assert!(!finite(f64::NAN, 0.1, 3600.0));
        assert!(!finite(f64::INFINITY, 0.1, 3600.0));
    }

    #[test]
    fn min_size_check() {
        let dir = std::env::temp_dir().join(format!("backend-ok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let small = dir.join("small.bin");
        std::fs::write(&small, b"x").unwrap();
        assert!(!ok(&small, MIN_OUTPUT));
        let big = dir.join("big.bin");
        std::fs::write(&big, vec![0u8; (MIN_OUTPUT + 1) as usize]).unwrap();
        assert!(ok(&big, MIN_OUTPUT));
        std::fs::remove_dir_all(&dir).ok();
    }
}
