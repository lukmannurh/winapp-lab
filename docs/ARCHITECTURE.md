<div align="center">
  <h1>Architecture</h1>
  <p><strong>One entry point around Wine and substitute Linux services.</strong></p>
  <p><a href="../README.md">WinRun Lab</a> · <a href="CAPTURE.md">Capture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

## Overview

`winrun` starts only the services a test needs, then runs the Windows app in an isolated Wine prefix.

```text
winrun
  setup     installs tools, pinned Wine, and the isolated prefix
  doctor    checks Wine, tools, services, and host devices
  probe     prints the capability matrix, starts no service
  run       starts the display, starts audio when requested, runs the app
  services  starts virtual audio or display on demand
  capture   records the virtual display from the Linux side
  vcapture  emits frame times and dirty rectangles as JSON lines
  stop      stops the Wine server for the prefix
```

## Services

| Service | Purpose |
| --- | --- |
| Xvfb | One virtual display |
| Xorg dummy | Two virtual monitors |
| PipeWire | Virtual speaker and microphone |
| Mesa lavapipe | Software Vulkan device on CPU |
| Proxy bridge | Local CONNECT bridge for WinHttp |
| XEmbed tray host | Tray icon and balloon message support |

## Wine patches

Patches are built locally from Wine source.

| Patch | Purpose |
| --- | --- |
| `mfreadwrite` | Sink writer finalize, AAC encoder, FFmpeg mux |
| `winhttp` | `AUTOMATIC_PROXY` handling |
| `explorer` | Tray balloon timing and text |

See [patches/README.md](../patches/README.md).

## Session lock and display ownership

`setup` and `run` own the instance lock. `capture`, `vcapture`, and
`services` join a live run so the running app can be recorded, but
they refuse while `setup` owns the lock because setup rewrites the
runtime and prefix. `stop` stays unlocked. `WINRUN_PARALLEL=1` is the
explicit opt-out; `WINRUN_PARALLEL=0` keeps the lock.

The lock record holds the owner pid, its kernel start time, and the
command, so a recycled pid does not look like a live owner. The
Python and Rust launchers guard the same command table, and a test
compares both tables.

Display ownership follows the same rule: a command that starts the
display server stops it when the command ends. A display that was
already running belongs to its owner and is left alone. PID plus
kernel start time identifies the owner, not the pid alone.

## Launchers

The Rust launcher is preferred when setup could build it.
`winrun.py` is the fallback and `WINAPP_PYTHON=1` forces it. When
the bundled Wine pair is missing, the Rust launcher falls back to
`wine` and `wineserver` from one system install directory, never a
mix of two installs.

## CI gates

CI runs three jobs: `launcher` (Python tests, doctor and probe JSON
agreement with exit codes, `cargo fmt`, clippy with warnings denied,
Rust tests), `secret-scan` (credential-shaped text), and
`release-build` (every binary built in release mode and answering
`--help`). The `launcher` job is the required status check on
`main`, with strict up-to-date branches, no force-push, and no
branch deletion.

## Test isolation

Use one prefix for the lab. Do not map personal folders into the prefix. Copy test files in explicitly. Stop the Wine server after a test batch. Prefix DLLs are hardlinked to the identical runtime files by setup, so the prefix adds about 29 MB of its own disk instead of a second 334 MB copy.

## Evidence scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Wine results prove Wine behaviour. Substitute services prove the flow with that substitute. Real microphone, speaker, GPU capture, Windows Media Foundation, persistent per-monitor DPI, and laptop performance need real Windows hardware.
