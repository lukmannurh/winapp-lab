//! Display capture: encoded video, and frame dumps in the shape of
//! DXGI_OUTDUPL_FRAME_INFO.

use crate::cfg::Config;
use crate::display;
use crate::json::Value;
use crate::proc;
use std::io::{BufWriter, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

const MAX_ANIM: usize = 3_840 * 2_160 * 4;

pub fn capture_mp4(cfg: &Config, out: &Path, seconds: u32) -> i32 {
    let _owned = match display::ensure_display_owned(cfg, false) {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("winrun: {}", e);
            return 1;
        }
    };
    let (w, h) = display::display_size(cfg);
    let size = format!("{}x{}", w, h);
    let out_abs = std::path::absolute(out)
        .unwrap_or_else(|_| out.to_path_buf())
        .to_string_lossy()
        .to_string();
    let seconds_text = seconds.to_string();
    let mut cmd = Command::new("nice");
    cmd.args([
        "-n",
        "19",
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "x11grab",
        "-framerate",
        "10",
        "-video_size",
        &size,
        "-i",
        &cfg.display,
        "-t",
        &seconds_text,
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-threads",
        "1",
        "-pix_fmt",
        "yuv420p",
        "-y",
        &out_abs,
    ]);
    for (k, v) in &cfg.base_env() {
        cmd.env(k, v);
    }
    match cmd.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("winrun capture: cannot start ffmpeg: {}", e);
            1
        }
    }
}

pub struct VcaptureArgs {
    pub display: String,
    pub width: usize,
    pub height: usize,
    pub frames: usize,
    pub fps: usize,
    pub out: String,
}

pub fn parse_vcapture(args: &[String], cfg: &Config) -> Result<VcaptureArgs, String> {
    let mut display_name = cfg.display.clone();
    let mut size = format!("{}x{}", cfg.resolution.0, cfg.resolution.1);
    let mut frames: usize = 30;
    let mut fps: usize = 10;
    let mut out = "-".to_string();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let value = |i: usize| -> Result<String, String> {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("{} needs a value", args[i]))
        };
        match a.as_str() {
            "--display" => {
                display_name = value(i)?;
                i += 2;
            }
            "--size" => {
                size = value(i)?;
                i += 2;
            }
            "--frames" => {
                frames = value(i)?
                    .parse()
                    .map_err(|_| "--frames must be an integer".to_string())?;
                i += 2;
            }
            "--fps" => {
                fps = value(i)?
                    .parse()
                    .map_err(|_| "--fps must be an integer".to_string())?;
                i += 2;
            }
            "--out" => {
                out = value(i)?;
                i += 2;
            }
            other => return Err(format!("unknown option: {}", other)),
        }
    }
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<usize>().ok()?, h.parse::<usize>().ok()?)))
        .ok_or_else(|| "size must be WxH".to_string())?;
    let display_ok = display_name.starts_with(':')
        && display_name[1..]
            .split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && display_name[1..]
            .split('.')
            .next()
            .map(|s| !s.is_empty())
            .unwrap_or(false);
    if !display_ok {
        return Err("display must be :99".to_string());
    }
    if w == 0 || h == 0 || w > 3_840 || h > 2_160 {
        return Err("size maximum 3840x2160".to_string());
    }
    if frames == 0 || frames > 600 {
        return Err("frames 1..600".to_string());
    }
    if fps == 0 || fps > 30 {
        return Err("fps 1..30".to_string());
    }
    Ok(VcaptureArgs {
        display: display_name,
        width: w,
        height: h,
        frames,
        fps,
        out,
    })
}

/// Bounding box of changed pixels between two BGRA frames.
pub fn dirty_rect(
    prev: Option<&[u8]>,
    cur: &[u8],
    w: usize,
    h: usize,
) -> Option<(usize, usize, usize, usize)> {
    if cur.len() != w * h * 4 {
        return None;
    }
    let prev = match prev {
        None => return Some((0, 0, w, h)),
        Some(p) => p,
    };
    if prev.len() != cur.len() || prev == cur {
        return None;
    }
    let stride = w * 4;
    let mut top: Option<usize> = None;
    let mut bottom = 0;
    let mut left = w;
    let mut right = 0;
    for y in 0..h {
        let a = &prev[y * stride..(y + 1) * stride];
        let b = &cur[y * stride..(y + 1) * stride];
        if a == b {
            continue;
        }
        if top.is_none() {
            top = Some(y);
        }
        bottom = y;
        let mut first = 0;
        while first < w && a[first * 4..first * 4 + 4] == b[first * 4..first * 4 + 4] {
            first += 1;
        }
        let mut last = w;
        while last > first && a[(last - 1) * 4..last * 4] == b[(last - 1) * 4..last * 4] {
            last -= 1;
        }
        left = left.min(first);
        right = right.max(last);
    }
    top.map(|t| (left, t, right - left, bottom - t + 1))
}

/// Dump frames as JSON lines. Native MIT-SHM helper first when it is
/// built, FFmpeg pipe otherwise.
pub fn vcapture(cfg: &Config, args: &[String]) -> i32 {
    let mut parsed = match parse_vcapture(args, cfg) {
        Ok(p) => p,
        Err(message) => {
            eprintln!("vcapture: {}", message);
            return 2;
        }
    };
    let _owned = match display::ensure_display_owned(cfg, false) {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("winrun: {}", e);
            return 1;
        }
    };
    // Capture the live screen unless the caller asked for an exact size.
    if !args.iter().any(|a| a == "--size") {
        let live = display::display_size(cfg);
        parsed.width = live.0 as usize;
        parsed.height = live.1 as usize;
    }
    let size = format!("{}x{}", parsed.width, parsed.height);
    let shm = cfg.root.join("services/wlab-capture");
    if proc::is_executable(&shm) {
        let mut child = Command::new(&shm);
        child.arg("--display").arg(&cfg.display);
        child.arg("--size").arg(&size);
        for a in args {
            child.arg(a);
        }
        for (k, v) in &cfg.base_env() {
            child.env(k, v);
        }
        if std::env::var("WINAPP_CAPTURE_FALLBACK")
            .map(|v| v == "1")
            .unwrap_or(false)
        {
            match child.status() {
                Ok(status) => {
                    let code = status.code().unwrap_or(1);
                    if code != 3 && code != 4 {
                        return code;
                    }
                    eprintln!("wlab-capture: native path unusable here, using ffmpeg path");
                }
                Err(e) => {
                    eprintln!("wlab-capture: cannot start: {}", e);
                }
            }
        } else {
            let err = child.exec();
            eprintln!("wlab-capture: cannot start: {}", err);
            return 1;
        }
    }
    ffmpeg_pipe(
        cfg,
        parsed.width,
        parsed.height,
        parsed.frames,
        parsed.fps,
        &parsed.out,
    )
}

fn ffmpeg_pipe(cfg: &Config, w: usize, h: usize, frames: usize, fps: usize, out: &str) -> i32 {
    let frame_bytes = w * h * 4;
    if frame_bytes > MAX_ANIM {
        eprintln!("vcapture: frame too large");
        return 2;
    }
    let size = format!("{}x{}", w, h);
    let fps_text = fps.to_string();
    let frames_text = frames.to_string();
    let mut cmd = Command::new("nice");
    cmd.args([
        "-n",
        "19",
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "x11grab",
        "-framerate",
        &fps_text,
        "-video_size",
        &size,
        "-i",
        &cfg.display,
        "-frames:v",
        &frames_text,
        "-pix_fmt",
        "bgra",
        "-f",
        "rawvideo",
        "-",
    ]);
    cmd.stdout(Stdio::piped()).stderr(Stdio::null());
    for (k, v) in &cfg.base_env() {
        cmd.env(k, v);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vcapture: cannot start ffmpeg: {}", e);
            return 1;
        }
    };
    let mut stdout = child.stdout.take().expect("piped stdout");
    let writer: Box<dyn Write> = if out == "-" {
        Box::new(BufWriter::new(std::io::stdout()))
    } else {
        match std::fs::File::create(out) {
            Ok(f) => Box::new(BufWriter::new(f)),
            Err(e) => {
                eprintln!("vcapture: cannot write {}: {}", out, e);
                return 1;
            }
        }
    };
    let mut writer = writer;
    let start = Instant::now();
    let mut prev: Option<Vec<u8>> = None;
    let mut buf = vec![0u8; frame_bytes];
    let mut changed = 0usize;
    for i in 0..frames {
        if let Err(e) = stdout.read_exact(&mut buf) {
            eprintln!("vcapture: short frame {} ({})", i, e);
            let _ = child.kill();
            let _ = child.wait();
            return 1;
        }
        let rect = dirty_rect(prev.as_deref(), &buf, w, h);
        if rect.is_some() {
            changed += 1;
        }
        let dirty = match rect {
            Some((x, y, rw, rh)) => Value::Arr(vec![
                Value::Num(x as f64),
                Value::Num(y as f64),
                Value::Num(rw as f64),
                Value::Num(rh as f64),
            ]),
            None => Value::Null,
        };
        let record = Value::Obj(vec![
            ("frame".to_string(), Value::Num(i as f64)),
            (
                "present_time_ms".to_string(),
                Value::Num(start.elapsed().as_millis() as f64),
            ),
            (
                "item".to_string(),
                Value::Obj(vec![
                    ("width".to_string(), Value::Num(w as f64)),
                    ("height".to_string(), Value::Num(h as f64)),
                ]),
            ),
            (
                "dirty_rects".to_string(),
                if dirty == Value::Null {
                    Value::Arr(vec![])
                } else {
                    Value::Arr(vec![dirty])
                },
            ),
            (
                "accumulated_frames".to_string(),
                Value::Num(if rect.is_some() { 1.0 } else { 0.0 }),
            ),
            ("source".to_string(), Value::Str("virtual-xvfb".to_string())),
        ]);
        if writeln!(writer, "{}", record.to_string()).is_err() {
            eprintln!("vcapture: output closed at frame {}", i);
            let _ = child.kill();
            let _ = child.wait();
            return 1;
        }
        // Copy instead of clone: the same 2 MB buffer is reused, and the
        // next frame must compare against this one, not against nothing.
        match prev.as_mut() {
            Some(cell) if cell.len() == buf.len() => cell.copy_from_slice(&buf),
            _ => prev = Some(buf.clone()),
        }
    }
    if let Err(e) = writer.flush() {
        eprintln!("vcapture: cannot flush output: {}", e);
        drop(writer);
        drop(stdout);
        let _ = child.kill();
        let _ = child.wait();
        return 1;
    }
    drop(writer);
    drop(stdout);
    proc::wait_until(
        || child.try_wait().map(|s| s.is_some()).unwrap_or(true),
        std::time::Duration::from_secs(10),
    );
    let _ = child.kill();
    let _ = child.wait();
    eprintln!(
        "vcapture {} frames, {} changed, {}x{} virtual, not DXGI or WGC",
        frames, changed, w, h
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cfg::Config;

    fn cfg() -> Config {
        let dir = std::env::temp_dir().join(format!("winapp-cap-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config/default.json"),
            r#"{"display": ":99", "dll_overrides": "", "prefix": "p",
                "proxy_local": "http://127.0.0.1:18080", "resolution": [4, 2],
                "vulkan_icd": "/nonexistent", "wine": "w", "wineserver": "ws"}"#,
        )
        .unwrap();
        Config::load_from(&dir).unwrap()
    }

    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn first_frame_is_fully_dirty() {
        let cur = vec![0u8; 4 * 2 * 4];
        assert_eq!(dirty_rect(None, &cur, 4, 2), Some((0, 0, 4, 2)));
    }

    #[test]
    fn identical_frames_are_clean() {
        let a = vec![7u8; 4 * 2 * 4];
        assert_eq!(dirty_rect(Some(&a), &a, 4, 2), None);
    }

    #[test]
    fn box_covers_changed_pixels_only() {
        let w = 4;
        let h = 3;
        let a = vec![0u8; w * h * 4];
        let mut b = a.clone();
        // row 1 starts at byte 16; pixel (1,1) starts at byte 20
        b[20] = 255;
        assert_eq!(dirty_rect(Some(&a), &b, w, h), Some((1, 1, 1, 1)));
    }

    #[test]
    fn box_spans_two_rows() {
        let w = 4;
        let h = 3;
        let a = vec![0u8; w * h * 4];
        let mut b = a.clone();
        b[2 * 4] = 1;
        b[(4 + 3) * 4] = 1;
        assert_eq!(dirty_rect(Some(&a), &b, w, h), Some((2, 0, 2, 2)));
    }

    #[test]
    fn parses_defaults_and_limits() {
        let args = parse_vcapture(&v(&[]), &cfg()).unwrap();
        assert_eq!((args.frames, args.fps), (30, 10));
        assert_eq!(args.out, "-");
        assert!(parse_vcapture(&v(&["--frames", "601"]), &cfg()).is_err());
        assert!(parse_vcapture(&v(&["--fps", "0"]), &cfg()).is_err());
        assert!(parse_vcapture(&v(&["--size", "4000x10"]), &cfg()).is_err());
        assert!(parse_vcapture(&v(&["--display", "localhost"]), &cfg()).is_err());
        assert!(parse_vcapture(&v(&["--bogus"]), &cfg()).is_err());
    }
}
