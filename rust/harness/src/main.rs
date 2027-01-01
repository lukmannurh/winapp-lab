//! Wine test harness CLI and FFmpeg substitute backend.
//!
//! Subcommands:
//!   setup-wine   download, verify, extract a portable Wine
//!   backend      record, probe, preview, trim, resize, webm, gif, photo
//!   run          run a scenario spec (JSON) against one Windows app
//!
//! Every result states the evidence level: Wine, substitute backend, or
//! untestable on this machine.

mod app;
mod backend;
mod winesetup;

use app::{Harness, Status};
use std::path::{Path, PathBuf};
use std::time::Duration;
use winapp::json::{self, Value};

const USAGE: &str = "\
wine-harness setup-wine --dest DIR [--tar FILE] [--url URL] [--sha256 HEX]

wine-harness backend record --display :99 --out FILE [--seconds 3] [--fps 15]
                            [--size 1366x768] [--area x,y,w,h]
wine-harness backend probe FILE
wine-harness backend preview --video FILE --at SECONDS --out FILE
wine-harness backend trim --video FILE --start S --seconds S --out FILE
wine-harness backend resize --video FILE --width W --height H --out FILE
wine-harness backend webm --video FILE --out FILE
wine-harness backend gif --video FILE --out FILE
wine-harness backend photo --src FILE --vf FILTER --out FILE

wine-harness run --spec SPEC.json";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&argv);
    std::process::exit(code);
}

fn run(argv: &[String]) -> i32 {
    match argv.first().map(|s| s.as_str()) {
        None | Some("-h") | Some("--help") | Some("help") => {
            println!("{}", USAGE);
            0
        }
        Some("setup-wine") => setup_wine(&argv[1..]),
        Some("backend") => backend_cmd(&argv[1..]),
        Some("run") => harness_cmd(&argv[1..]),
        Some(other) => {
            eprintln!("unknown command: {}", other);
            eprintln!("{}", USAGE);
            2
        }
    }
}

/// Very small flag reader: `--name value`, `--name=value`, `--flag`.
struct Flags {
    pairs: Vec<(String, String)>,
    rest: Vec<String>,
}

impl Flags {
    fn parse(args: &[String]) -> Flags {
        let mut pairs = Vec::new();
        let mut rest = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            if let Some(name) = arg.strip_prefix("--") {
                if let Some((key, value)) = name.split_once('=') {
                    pairs.push((key.to_string(), value.to_string()));
                    i += 1;
                    continue;
                }
                if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                    pairs.push((name.to_string(), args[i + 1].clone()));
                    i += 2;
                    continue;
                }
                pairs.push((name.to_string(), String::new()));
                i += 1;
                continue;
            }
            rest.push(arg.clone());
            i += 1;
        }
        Flags { pairs, rest }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn need(&self, key: &str) -> Result<&str, String> {
        match self.get(key) {
            Some(v) if !v.is_empty() => Ok(v),
            _ => Err(format!("--{} is required", key)),
        }
    }

    fn number(&self, key: &str, default: f64) -> f64 {
        self.get(key)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(default)
    }

    fn integer(&self, key: &str, default: u32) -> u32 {
        self.get(key)
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(default)
    }
}

fn setup_wine(args: &[String]) -> i32 {
    let flags = Flags::parse(args);
    let dest = match flags.need("dest") {
        Ok(d) => PathBuf::from(d),
        Err(message) => {
            eprintln!("{}", message);
            return 2;
        }
    };
    let request = winesetup::SetupRequest {
        tar: flags.get("tar").map(PathBuf::from),
        url: flags.get("url").map(|s| s.to_string()),
        sha256: flags.get("sha256").map(|s| s.to_string()),
        dest,
    };
    match winesetup::run(&request) {
        Ok(value) => {
            println!("{}", value.to_string());
            0
        }
        Err(message) => {
            eprintln!("{}", message);
            1
        }
    }
}

fn backend_cmd(args: &[String]) -> i32 {
    let op = match args.first() {
        Some(o) => o.as_str(),
        None => {
            eprintln!("{}", USAGE);
            return 2;
        }
    };
    let flags = Flags::parse(&args[1..]);
    let ok = match op {
        "probe" => {
            let path = match flags.rest.first() {
                Some(p) => PathBuf::from(p),
                None => {
                    eprintln!("backend probe FILE");
                    return 2;
                }
            };
            match backend::probe(&path) {
                Some(text) => {
                    println!("{}", text);
                    true
                }
                None => false,
            }
        }
        "record" => match (flags.need("display"), flags.need("out")) {
            (Ok(display), Ok(out)) => {
                let size = flags
                    .get("size")
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "1366x768".to_string());
                let resolution = match parse_size(&size) {
                    Ok(r) => r,
                    Err(message) => {
                        eprintln!("{}", message);
                        return 2;
                    }
                };
                let area = match flags.get("area") {
                    None => None,
                    Some(text) => match parse_area(text) {
                        Ok(a) => Some(a),
                        Err(message) => {
                            eprintln!("{}", message);
                            return 2;
                        }
                    },
                };
                let request = backend::RecordRequest {
                    display: display.to_string(),
                    out: PathBuf::from(out),
                    seconds: flags.number("seconds", 3.0),
                    area,
                    fps: flags.integer("fps", 15),
                    resolution,
                };
                backend::record_screen(&request)
            }
            (Err(message), _) | (_, Err(message)) => {
                eprintln!("{}", message);
                return 2;
            }
        },
        "preview" => match (flags.need("video"), flags.need("out")) {
            (Ok(video), Ok(out)) => {
                backend::preview_frame(Path::new(video), flags.number("at", 0.0), Path::new(out))
            }
            _ => {
                eprintln!("backend preview --video FILE --at S --out FILE");
                return 2;
            }
        },
        "trim" => match (flags.need("video"), flags.need("out")) {
            (Ok(video), Ok(out)) => backend::trim(
                Path::new(video),
                flags.number("start", 0.0),
                flags.number("seconds", 1.0),
                Path::new(out),
            ),
            _ => {
                eprintln!("backend trim --video FILE --start S --seconds S --out FILE");
                return 2;
            }
        },
        "resize" => match (flags.need("video"), flags.need("out")) {
            (Ok(video), Ok(out)) => backend::export_resize(
                Path::new(video),
                flags.integer("width", 0),
                flags.integer("height", 0),
                Path::new(out),
            ),
            _ => {
                eprintln!("backend resize --video FILE --width W --height H --out FILE");
                return 2;
            }
        },
        "webm" => match (flags.need("video"), flags.need("out")) {
            (Ok(video), Ok(out)) => backend::export_webm(Path::new(video), Path::new(out)),
            _ => {
                eprintln!("backend webm --video FILE --out FILE");
                return 2;
            }
        },
        "gif" => match (flags.need("video"), flags.need("out")) {
            (Ok(video), Ok(out)) => backend::export_gif(Path::new(video), Path::new(out)),
            _ => {
                eprintln!("backend gif --video FILE --out FILE");
                return 2;
            }
        },
        "photo" => match (flags.need("src"), flags.need("out"), flags.need("vf")) {
            (Ok(src), Ok(out), Ok(vf)) => backend::photo_edit(Path::new(src), Path::new(out), vf),
            _ => {
                eprintln!("backend photo --src FILE --vf FILTER --out FILE");
                return 2;
            }
        },
        other => {
            eprintln!("unknown backend operation: {}", other);
            eprintln!("{}", USAGE);
            return 2;
        }
    };
    if ok {
        0
    } else {
        1
    }
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("size must look like 1366x768, got {}", text))?;
    let w: u32 = w
        .trim()
        .parse()
        .map_err(|_| format!("bad width: {}", text))?;
    let h: u32 = h
        .trim()
        .parse()
        .map_err(|_| format!("bad height: {}", text))?;
    Ok((w, h))
}

fn parse_area(text: &str) -> Result<(u32, u32, u32, u32), String> {
    let parts: Vec<&str> = text.split(',').map(|p| p.trim()).collect();
    if parts.len() != 4 {
        return Err("area must be x,y,w,h".to_string());
    }
    let nums: Vec<u32> = parts
        .iter()
        .map(|p| p.parse::<u32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("area must be four non-negative numbers: {}", text))?;
    Ok((nums[0], nums[1], nums[2], nums[3]))
}

enum Step {
    Cli {
        group: String,
        name: String,
        args: Vec<String>,
        timeout: u64,
        expect: i32,
    },
    Gui {
        group: String,
        name: String,
        args: Vec<String>,
        wait: u64,
        shot: String,
    },
    Click {
        group: String,
        name: String,
        x: i64,
        y: i64,
    },
    Type {
        group: String,
        name: String,
        text: String,
    },
    Shot {
        group: String,
        name: String,
    },
}

fn text_field(value: &Value, key: &str, default: &str) -> String {
    value
        .str_field(key)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn string_list(value: &Value) -> Vec<String> {
    value
        .get("args")
        .and_then(|a| a.as_arr())
        .map(|rows| {
            rows.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_steps(spec: &Value) -> Result<Vec<Step>, String> {
    let rows = spec
        .get("steps")
        .and_then(|s| s.as_arr())
        .ok_or_else(|| "spec has no steps array".to_string())?;
    let mut steps = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let kind = row
            .str_field("kind")
            .ok_or_else(|| format!("step {} has no kind", index))?;
        let group = text_field(row, "group", "scenario");
        let name = text_field(row, "name", &format!("step {}", index));
        let step = match kind.as_str() {
            "cli" => Step::Cli {
                group,
                name,
                args: string_list(row),
                timeout: row
                    .get("timeout")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(60)
                    .clamp(1, 1800) as u64,
                expect: row.get("expectExit").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            },
            "gui" => Step::Gui {
                shot: text_field(row, "shot", &name),
                group,
                name,
                args: string_list(row),
                wait: row
                    .get("wait")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(6)
                    .clamp(0, 120) as u64,
            },
            "click" => {
                let x = row
                    .get("x")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| format!("click step {} has no x", index))?;
                let y = row
                    .get("y")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| format!("click step {} has no y", index))?;
                Step::Click { group, name, x, y }
            }
            "type" => Step::Type {
                text: text_field(row, "text", ""),
                group,
                name,
            },
            "shot" => Step::Shot { group, name },
            other => return Err(format!("unknown step kind: {}", other)),
        };
        steps.push(step);
    }
    Ok(steps)
}

fn harness_cmd(args: &[String]) -> i32 {
    let flags = Flags::parse(args);
    let spec = match flags.get("spec") {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => match json::parse(&text) {
                Ok(value) => value,
                Err(message) => {
                    eprintln!("spec is not valid JSON: {}", message);
                    return 2;
                }
            },
            Err(e) => {
                eprintln!("cannot read {}: {}", path, e);
                return 2;
            }
        },
        None => {
            eprintln!("wine-harness run --spec SPEC.json");
            return 2;
        }
    };
    let exe = match spec.str_field("exe") {
        Some(e) => e,
        None => {
            eprintln!("spec has no exe");
            return 2;
        }
    };
    let root = match spec.str_field("root") {
        Some(r) => r,
        None => {
            eprintln!("spec has no root");
            return 2;
        }
    };
    let wine_dir = spec
        .str_field("wineDir")
        .unwrap_or_else(|| "runtime/wine".to_string());
    let winver = spec
        .str_field("winver")
        .unwrap_or_else(|| "win10".to_string());
    let size_text = spec
        .str_field("resolution")
        .unwrap_or_else(|| "1366x768".to_string());
    let resolution = match parse_size(&size_text) {
        Ok(r) => r,
        Err(message) => {
            eprintln!("{}", message);
            return 2;
        }
    };
    let display = spec
        .str_field("display")
        .unwrap_or_else(|| ":99".to_string());
    let steps = match parse_steps(&spec) {
        Ok(s) => s,
        Err(message) => {
            eprintln!("{}", message);
            return 2;
        }
    };

    let mut harness = match Harness::new(
        Path::new(&root),
        Path::new(&exe),
        Path::new(&wine_dir),
        &winver,
        resolution,
        &display,
    ) {
        Ok(h) => h,
        Err(message) => {
            eprintln!("{}", message);
            return 2;
        }
    };
    if !harness.init_prefix() {
        eprintln!("prefix init failed");
        return 1;
    }
    for step in steps {
        match step {
            Step::Cli {
                group,
                name,
                args,
                timeout,
                expect,
            } => {
                harness.run_cli(&group, &name, &args, Duration::from_secs(timeout), expect);
            }
            Step::Gui {
                group,
                name,
                args,
                wait,
                shot,
            } => {
                harness.run_gui(&group, &name, &args, wait, &shot);
            }
            Step::Click { group, name, x, y } => {
                harness.click(&group, &name, x, y);
            }
            Step::Type { group, name, text } => {
                harness.type_text(&group, &name, &text);
            }
            Step::Shot { group, name } => {
                let shot = harness.shot(&name);
                let status = if shot.is_some() {
                    Status::Pass
                } else {
                    Status::Fail
                };
                harness.record(&group, &name, status, &format!("shot={}", shot.is_some()));
            }
        }
    }
    harness.stop_xvfb();
    let title = spec
        .str_field("title")
        .unwrap_or_else(|| "Uji aplikasi Windows di Wine".to_string());
    match harness.write_report(&title) {
        Ok(path) => println!("report: {}", path.display()),
        Err(message) => {
            eprintln!("{}", message);
            return 1;
        }
    }
    let (pass, fail, untestable, total) = harness.summary();
    println!(
        "total {} pass {} fail {} untestable {}",
        total, pass, fail, untestable
    );
    if fail == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_read_both_forms() {
        let args: Vec<String> = [
            "--exe",
            "app.exe",
            "--root",
            "/tmp/x",
            "--seconds=4",
            "--fps",
            "10",
            "extra",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let flags = Flags::parse(&args);
        assert_eq!(flags.get("exe"), Some("app.exe"));
        assert_eq!(flags.number("seconds", 0.0), 4.0);
        assert_eq!(flags.integer("fps", 0), 10);
        assert_eq!(flags.rest, vec!["extra".to_string()]);
    }

    #[test]
    fn size_and_area_parsing() {
        assert_eq!(parse_size("1024x600").unwrap(), (1024, 600));
        assert!(parse_size("1024").is_err());
        assert_eq!(parse_area("1,2,3,4").unwrap(), (1, 2, 3, 4));
        assert!(parse_area("1,2,3").is_err());
        assert!(parse_area("-1,2,3,4").is_err());
    }

    #[test]
    fn spec_steps_are_validated() {
        let spec = json::parse(
            r#"{"exe":"a.exe","root":"/tmp/a","steps":[
                 {"kind":"cli","group":"g","name":"n","args":["--version"],"expectExit":0},
                 {"kind":"gui","name":"main","wait":3},
                 {"kind":"click","name":"ok","x":10,"y":20},
                 {"kind":"type","name":"field","text":"hello"},
                 {"kind":"shot","name":"after"}]}"#,
        )
        .unwrap();
        let steps = parse_steps(&spec).unwrap();
        assert_eq!(steps.len(), 5);
        match &steps[0] {
            Step::Cli {
                timeout,
                expect,
                args,
                ..
            } => {
                assert_eq!(*timeout, 60);
                assert_eq!(*expect, 0);
                assert_eq!(args.len(), 1);
            }
            _ => panic!("first step must be cli"),
        }
        match &steps[2] {
            Step::Click { x, y, .. } => {
                assert_eq!((*x, *y), (10, 20));
            }
            _ => panic!("third step must be click"),
        }
    }

    #[test]
    fn unknown_step_kind_is_rejected() {
        let spec = json::parse(r#"{"exe":"a.exe","root":"/tmp/a","steps":[{"kind":"teleport"}]}"#)
            .unwrap();
        assert!(parse_steps(&spec).is_err());
    }
}
