//! Capability checks: doctor and probe.

use crate::cfg::Config;
use crate::proc;
use std::path::Path;

pub fn doctor(cfg: &Config) -> i32 {
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let mut add = |name: &str, ok: bool, detail: String| {
        println!("{} {} - {}", if ok { "PASS" } else { "FAIL" }, name, detail);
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
    println!(
        "INFO prefix {} {}",
        cfg.prefix.display(),
        if cfg.prefix_ready() {
            "ready"
        } else {
            "will be created on first run"
        }
    );
    for dll in ["mfreadwrite.dll", "winhttp.dll"] {
        let path = cfg.prefix.join("drive_c/windows/system32").join(dll);
        println!(
            "INFO patch {} {}",
            dll,
            if path.exists() {
                "present"
            } else {
                "not built, see patches/"
            }
        );
    }
    let explorer = cfg
        .root
        .join("runtime/wine/lib/wine/x86_64-windows/explorer.exe");
    println!(
        "INFO explorer balloon patch {}",
        if explorer.exists() {
            "present"
        } else {
            "not built, see patches/explorer-patch"
        }
    );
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
        println!(
            "INFO hardware {} {}",
            dev,
            if Path::new(dev).exists() {
                "present"
            } else {
                "absent, native proof is not possible here"
            }
        );
    }
    let passed = checks.iter().filter(|(_, ok, _)| *ok).count();
    println!("doctor {}/{} passed", passed, checks.len());
    if passed == checks.len() {
        0
    } else {
        1
    }
}

/// Light capability matrix. Starts no display, audio, or Wine.
pub fn probe(cfg: &Config) -> i32 {
    let mut rows = 0usize;
    let mut add = |name: &str, status: &str, detail: &str| {
        println!("{:<9} {} - {}", status, name, detail);
        rows += 1;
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
    println!(
        "probe {} rows; virtual and software paths are not real hardware",
        rows
    );
    0
}
