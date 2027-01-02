//! Single entry point for WinRun Lab.

use winapp::{audio, capture, cfg, display, doctor, launch, pe, proxy, setup};

use std::process::Command;

const DOC: &str = "Single entry point for WinRun Lab.

Commands:
  winrun setup [args]      one-command setup: system tools, pinned Wine,
                           isolated prefix, doctor
  winrun doctor [--json]   check package, tools, hardware, services
  winrun run <exe> [args]  run a Windows app in the test prefix
  winrun services audio    start PipeWire virtual speaker and microphone
  winrun services display  start Xvfb, or Xorg dummy dual display with --dual
  winrun probe [--json]    light capability matrix, starts no service
  winrun probe <file> [--json]
                           inspect a Windows binary: architecture,
                           GUI or console, .NET, imported DLLs, route
  winrun capture <out.mp4> [seconds]
  winrun vcapture [--frames N] [--fps N] [--out frames.jsonl]
                           record the virtual display from the Linux side
                           with FFmpeg x11grab (fallback, not DXGI or WGC)
  winrun proxy             local proxy bridge for Wine, port 18080
  winrun stop              stop the Wine server for this prefix

Wine is not Windows. Results prove Wine and substitute services only.";

/// Inspect one Windows file before running it. Exit 0 when this
/// host can run it through Wine, 2 when it cannot.
fn probe_file(file: &str, json: bool) -> i32 {
    let path = std::path::Path::new(file);
    let route = match pe::route(path) {
        pe::Route::Msi => "msiexec",
        pe::Route::Batch => "cmd",
        pe::Route::Start => "start",
        pe::Route::Direct => "direct",
    };
    match pe::inspect(path) {
        Some(info) => {
            let runnable = pe::host_can_run(info.arch) && !info.dll;
            if json {
                let imports: Vec<String> =
                    info.imports.iter().map(|d| format!("\"{}\"", d)).collect();
                println!(
                    "{{\"file\":\"{}\",\"arch\":\"{}\",\"subsystem\":\"{}\",\"dotnet\":{},\"dll\":{},\"route\":\"{}\",\"runnable\":{},\"imports\":[{}]}}",
                    file.replace('\\', "\\\\").replace('"', "\\\""),
                    info.arch,
                    info.subsystem,
                    info.dotnet,
                    info.dll,
                    route,
                    runnable,
                    imports.join(",")
                );
            } else {
                println!("file: {}", file);
                println!("arch: {}", info.arch);
                println!("subsystem: {}", info.subsystem);
                println!("dotnet: {}", info.dotnet);
                println!("route: {}", route);
                println!("runnable: {}", runnable);
                println!("imports: {}", info.imports.join(", "));
            }
            if runnable {
                0
            } else {
                2
            }
        }
        None => {
            if json {
                println!(
                    "{{\"file\":\"{}\",\"pe\":false,\"route\":\"{}\"}}",
                    file.replace('\\', "\\\\").replace('"', "\\\""),
                    route
                );
            } else {
                println!("file: {}", file);
                println!("pe: false (not a Windows PE binary)");
                println!("route: {}", route);
            }
            if route == "direct" {
                2
            } else {
                0
            }
        }
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&argv));
}

fn run(argv: &[String]) -> i32 {
    let cmd = match argv.first() {
        None => {
            println!("{}", DOC);
            return 0;
        }
        Some(c) => c.as_str(),
    };
    if cmd == "--version" || cmd == "version" {
        println!("winrun-lab {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    if cmd == "-h" || cmd == "--help" || cmd == "help" {
        println!("{}", DOC);
        return 0;
    }
    let rest: Vec<String> = argv[1..].to_vec();

    // The proxy bridge needs no project config: it reads https_proxy.
    if cmd == "proxy" {
        return match proxy::serve() {
            Ok(()) => 0,
            Err(message) => {
                eprintln!("{}", message);
                1
            }
        };
    }

    let cfg = match cfg::Config::load() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("winrun: {}", message);
            return 2;
        }
    };

    // Commands below share the display, the prefix, and the capture target.
    // Two of them at once mixed windows and traffic, so they take one lock.
    let _instance = match cmd {
        // stop stays unlocked: it is the way out when an instance holds the lock.
        "setup" | "run" | "services" | "capture" | "vcapture" => match cfg::lock_instance(cmd) {
            Ok(guard) => guard,
            Err(message) => {
                eprintln!("winrun: {}", message);
                return 1;
            }
        },
        _ => None,
    };

    match cmd {
        "setup" => setup::run(&cfg, &rest),
        "doctor" | "probe" => {
            let json = rest.iter().any(|a| a == "--json");
            let files: Vec<&String> = rest.iter().filter(|a| *a != "--json").collect();
            if cmd == "probe" && files.len() == 1 {
                return probe_file(files[0], json);
            }
            if !files.is_empty() {
                eprintln!("winrun {} [--json]", cmd);
                return 2;
            }
            if cmd == "doctor" {
                doctor::doctor(&cfg, json)
            } else {
                doctor::probe(&cfg, json)
            }
        }
        "run" => {
            // Lab flags may come before or after the exe:
            // winrun run --no-display App.exe -b ... works like
            // winrun run App.exe --no-display -b ...
            let mut lab_flags: Vec<String> = Vec::new();
            let mut idx = 0;
            while idx < rest.len()
                && ["--no-display", "--dual", "--audio"].contains(&rest[idx].as_str())
            {
                lab_flags.push(rest[idx].clone());
                idx += 1;
            }
            let exe = match rest.get(idx) {
                Some(e) => e,
                None => {
                    eprintln!("winrun run [--no-display] <exe> [args]");
                    return 2;
                }
            };
            // A bare name is a Wine builtin (notepad.exe, cmd.exe):
            // Wine resolves it in the prefix. Making it absolute
            // pointed Wine at a file that does not exist.
            let exe_path = if !exe.contains('/') && !std::path::Path::new(exe).exists() {
                exe.into()
            } else {
                std::path::absolute(exe).unwrap_or_else(|_| exe.into())
            };
            let mut args = lab_flags;
            args.extend_from_slice(&rest[idx + 1..]);
            launch::run_app(&cfg, &exe_path, &args)
        }
        "services" => match rest.first().map(|s| s.as_str()) {
            Some("audio") => match audio::ensure_audio(&cfg) {
                Ok(()) => {
                    println!("virtual audio ready: war_speaker and war_mic");
                    0
                }
                Err(message) => {
                    eprintln!("winrun: {}", message);
                    1
                }
            },
            Some("display") => {
                let dual = rest.iter().any(|a| a == "--dual");
                match display::ensure_display(&cfg, dual) {
                    Ok(_) => {
                        println!("display ready on {}", cfg.display);
                        0
                    }
                    Err(message) => {
                        eprintln!("winrun: {}", message);
                        1
                    }
                }
            }
            _ => {
                eprintln!("winrun services audio|display [--dual]");
                2
            }
        },
        "capture" => {
            let out = match rest.first() {
                Some(o) => o,
                None => {
                    eprintln!("winrun capture <out.mp4> [seconds]");
                    return 2;
                }
            };
            let seconds_text = rest.get(1).cloned().unwrap_or_else(|| "3".to_string());
            let seconds: u32 = match seconds_text.parse() {
                Ok(s) if (1..=60).contains(&s) => s,
                _ => {
                    eprintln!("winrun capture: seconds must be 1 to 60");
                    return 2;
                }
            };
            capture::capture_mp4(&cfg, std::path::Path::new(out), seconds)
        }
        "vcapture" => capture::vcapture(&cfg, &rest),
        "stop" => {
            let env = cfg.base_env();
            let mut cmd = Command::new(&cfg.wineserver);
            cmd.arg("-k");
            for (k, v) in &env {
                cmd.env(k, v);
            }
            cmd.output().ok();
            if display::stop_spawned() {
                println!("display server stopped");
            }
            println!("wine server stopped");
            0
        }
        other => {
            eprintln!("unknown command: {}", other);
            eprintln!("{}", DOC);
            2
        }
    }
}
