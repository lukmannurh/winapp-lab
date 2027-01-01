//! Capability checks: doctor and probe.

use crate::cfg::{self, Config};
use crate::json::Value;
use crate::proc;
use std::path::Path;

pub fn doctor(cfg: &Config, as_json: bool) -> i32 {
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let mut info: Vec<(String, String, String)> = Vec::new();
    let mut add = |name: &str, ok: bool, detail: String| {
        if !as_json {
            println!("{} {} - {}", if ok { "PASS" } else { "FAIL" }, name, detail);
        }
        checks.push((name.to_string(), ok, detail));
    };

    let wine_path = if cfg.wine.exists() {
        cfg.wine.to_string_lossy().to_string()
    } else {
        proc::which("wine")
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "not found".to_string())
    };
    add(
        "wine",
        cfg.wine.exists() || proc::which("wine").is_some(),
        wine_path,
    );
    {
        let detail = if cfg.prefix_ready() {
            "ready"
        } else {
            "will be created on first run"
        };
        if !as_json {
            println!("INFO prefix {} {}", cfg.prefix.display(), detail);
        }
        info.push((
            "prefix".into(),
            cfg.prefix.display().to_string(),
            detail.into(),
        ));
    }
    for dll in ["mfreadwrite.dll", "winhttp.dll"] {
        let path = cfg.prefix.join("drive_c/windows/system32").join(dll);
        let detail = if path.exists() {
            "present"
        } else {
            "not built, see patches/"
        };
        if !as_json {
            println!("INFO patch {} {}", dll, detail);
        }
        info.push(("patch".into(), dll.to_string(), detail.into()));
    }
    let explorer = cfg
        .root
        .join("runtime/wine/lib/wine/x86_64-windows/explorer.exe");
    {
        let detail = if explorer.exists() {
            "present"
        } else {
            "not built, see patches/explorer-patch"
        };
        if !as_json {
            println!("INFO explorer balloon patch {}", detail);
        }
        info.push((
            "explorer balloon patch".into(),
            "explorer.exe".into(),
            detail.into(),
        ));
    }
    {
        use std::os::unix::fs::MetadataExt;
        match cfg::runtime_dir() {
            Ok(path) => {
                let mode = std::fs::symlink_metadata(&path)
                    .map(|m| m.mode() & 0o777)
                    .unwrap_or(0);
                add(
                    "runtime dir",
                    mode == 0o700,
                    format!("{} mode {:o}", path.display(), mode),
                );
            }
            Err(e) => add("runtime dir", false, e.to_string()),
        }
    }
    for tool in [
        "ffmpeg",
        "ffprobe",
        "Xvfb",
        "xdotool",
        "xdpyinfo",
        "pipewire",
        "pactl",
        "vulkaninfo",
    ] {
        let found = proc::which(tool)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "not found".to_string());
        add(
            &format!("tool {}", tool),
            proc::which(tool).is_some(),
            found,
        );
    }
    for dev in ["/dev/snd", "/dev/dri", "/dev/kvm"] {
        let detail = if Path::new(dev).exists() {
            "present"
        } else {
            "absent, native proof is not possible here"
        };
        if !as_json {
            println!("INFO hardware {} {}", dev, detail);
        }
        info.push(("hardware".into(), dev.to_string(), detail.into()));
    }
    let passed = checks.iter().filter(|(_, ok, _)| *ok).count();
    if as_json {
        let out = Value::Obj(vec![
            ("tool".into(), Value::Str("winrun-lab".into())),
            ("command".into(), Value::Str("doctor".into())),
            ("passed".into(), Value::Num(passed as f64)),
            ("total".into(), Value::Num(checks.len() as f64)),
            (
                "checks".into(),
                Value::Arr(
                    checks
                        .iter()
                        .map(|(n, ok, d)| {
                            Value::Obj(vec![
                                ("name".into(), Value::Str(n.clone())),
                                ("ok".into(), Value::Bool(*ok)),
                                ("detail".into(), Value::Str(d.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "info".into(),
                Value::Arr(
                    info.iter()
                        .map(|(k, n, d)| {
                            Value::Obj(vec![
                                ("kind".into(), Value::Str(k.clone())),
                                ("name".into(), Value::Str(n.clone())),
                                ("detail".into(), Value::Str(d.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]);
        println!("{}", out.to_string());
    } else {
        println!("doctor {}/{} passed", passed, checks.len());
    }
    if passed == checks.len() {
        0
    } else {
        1
    }
}

/// Light capability matrix. Starts no display, audio, or Wine.
pub fn probe(cfg: &Config, as_json: bool) -> i32 {
    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut add = |name: &str, status: &str, detail: &str| {
        if !as_json {
            println!("{:<9} {} - {}", status, name, detail);
        }
        rows.push((name.to_string(), status.to_string(), detail.to_string()));
    };

    for (dev, label) in [
        ("/dev/dri", "GPU device"),
        ("/dev/snd", "sound device"),
        ("/dev/kvm", "KVM device"),
    ] {
        add(
            label,
            if Path::new(dev).exists() {
                "PRESENT"
            } else {
                "ABSENT"
            },
            dev,
        );
    }
    let icd_dir = Path::new("/usr/share/vulkan/icd.d");
    let mut icds: Vec<String> = std::fs::read_dir(icd_dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    icds.sort();
    add(
        "lavapipe Vulkan (software)",
        if icds.iter().any(|i| i == "lvp_icd.json") {
            "PRESENT"
        } else {
            "ABSENT"
        },
        "CPU rasterizer, not a GPU",
    );
    add(
        "Vulkan compat layer",
        if cfg.root.join("services/libvk_compat.so").exists() {
            "PRESENT"
        } else {
            "ABSENT"
        },
        "hides VK_KHR_maintenance4; Blender GUI Vulkan in Wine, auto for blender.exe",
    );
    add(
        "native MIT-SHM capture",
        if proc::is_executable(&cfg.root.join("services/wlab-capture")) {
            "PRESENT"
        } else {
            "ABSENT"
        },
        "services/wlab-capture, built by setup when cargo is present; ffmpeg path otherwise",
    );
    add(
        "gfxstream/virtio ICD",
        if icds
            .iter()
            .any(|i| i.contains("gfxstream") || i.contains("virtio"))
        {
            "PRESENT"
        } else {
            "ABSENT"
        },
        "needs a host GPU device to work",
    );
    add(
        "DXGI DuplicateOutput",
        "WINE-NO",
        "E_NOTIMPL in Wine; virtual alternative: winrun vcapture",
    );
    add(
        "Windows Graphics Capture",
        "WINE-NO",
        "class not registered in Wine; virtual alternative: winrun vcapture",
    );
    add(
        "GDI BitBlt/PrintWindow",
        "FALLBACK",
        "in-app capture under Wine; GPU content can be black",
    );
    for tool in ["pipewire", "pactl", "ffmpeg", "Xvfb"] {
        let found = proc::which(tool)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "not found".to_string());
        add(
            &format!("tool {}", tool),
            if proc::which(tool).is_some() {
                "PRESENT"
            } else {
                "ABSENT"
            },
            &found,
        );
    }
    add(
        "virtual mic/speaker",
        "VIRTUAL",
        "PipeWire war_speaker/war_mic via winrun services audio",
    );
    if as_json {
        let out = Value::Obj(vec![
            ("tool".into(), Value::Str("winrun-lab".into())),
            ("command".into(), Value::Str("probe".into())),
            (
                "rows".into(),
                Value::Arr(
                    rows.iter()
                        .map(|(n, s, d)| {
                            Value::Obj(vec![
                                ("name".into(), Value::Str(n.clone())),
                                ("status".into(), Value::Str(s.clone())),
                                ("detail".into(), Value::Str(d.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "note".into(),
                Value::Str("virtual and software paths are not real hardware".into()),
            ),
        ]);
        println!("{}", out.to_string());
    } else {
        println!(
            "probe {} rows; virtual and software paths are not real hardware",
            rows.len()
        );
    }
    0
}
