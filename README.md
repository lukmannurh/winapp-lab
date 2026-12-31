<div align="center">
  <img src="assets/logo.svg" alt="Windows App Lab logo" width="96" height="96">
  <h1>Windows App Lab</h1>
  <p><strong>Test Windows desktop applications on Linux with Wine.</strong></p>
  <p>One entry point, virtual services, local Wine patches, and counted evidence for Muse and other agents.</p>
  <p>
    <a href="https://github.com/lukmannurh/winapp-lab"><img src="https://img.shields.io/badge/platform-Linux-333333?style=flat-square" alt="Platform: Linux"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20and%20LGPL--2.1--or--later-333333?style=flat-square" alt="License: MIT and LGPL-2.1 or later"></a>
  </p>
  <p>
    <a href="#why-windows-app-lab">Why</a> ·
    <a href="#features">Features</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#usage">Usage</a> ·
    <a href="#documentation">Documentation</a> ·
    <a href="#contributing">Contributing</a>
  </p>
</div>

## Why Windows App Lab

This lab is for an agent on a Linux machine with no Windows, no
display, no sound card, and no GPU. That machine cannot start a
Windows app, click its GUI, hear it, record it, or prove what it did.
Windows App Lab supplies those missing test services around Wine, so
the agent can run the app and collect evidence on the machine it
already has.

| Agent task on Linux, no Windows | Without this lab | With Windows App Lab |
| --- | --- | --- |
| Install the test runtime | Manual Wine, display, audio, and graphics setup | One command, `./setup.sh`, pinned Wine with SHA-256 check, rerun safe |
| Start a Windows app and CLI flows | No Windows desktop to run them on | `./winrun run App.exe` in an isolated prefix |
| See and record the GUI | Headless, nothing to capture | Virtual display, optional second monitor, `./winrun capture` records what the app drew |
| Test speaker and microphone paths | No sound card | PipeWire virtual speaker and microphone, loopback measured |
| Run graphics code with no GPU | No GPU device | Software Vulkan through lavapipe and llvmpipe on CPU, one thread by default |
| Repeat a test the same way | Hand-built setup drifts between runs | Lazy services, low-resource defaults, `doctor` checks, counted pass, fail, and untestable scenarios |

The goal is repeatable evidence, not a Windows replacement. Count
every scenario. Record pass, fail, and untestable results with a
reason. Keep Wine results separate from real Windows results: DXGI
Desktop Duplication, Windows Graphics Capture, and real GPU,
microphone, and speaker behaviour still need real Windows hardware,
and this lab does not claim them.

## Table of contents

- [Features](#features)
- [Installation](#installation)
- [Usage](#usage)
- [Architecture](#architecture)
- [Documentation](#documentation)
- [Notes](#notes)
- [Contributing](#contributing)
- [Acknowledgements](#acknowledgements)
- [License](#license)

## Features

- **One entry point:** `winrun` checks the host, starts services, runs an app, records the virtual display, and stops Wine.
- **Virtual display:** Xvfb for one display, Xorg dummy outputs for two monitors.
- **Virtual audio:** PipeWire provides `war_speaker` and `war_mic`. Audio played to the speaker can be recorded from the microphone.
- **Software graphics:** Mesa lavapipe provides a CPU Vulkan device. WineD3D can use llvmpipe for Direct3D rendering.
- **Display capture fallback:** FFmpeg `x11grab` records what the app drew on the virtual display.
- **Local Wine patches:** Media Foundation sink writer support, WinHttp proxy handling, and tray balloon text.
- **Low-resource defaults:** CLI commands start no display or audio. Software rendering uses one thread by default.
- **Isolated prefix:** test apps run in a dedicated Wine prefix. Personal folders are not mapped by default.

## Installation

One command installs everything:

```bash
git clone https://github.com/lukmannurh/winapp-lab.git
cd winapp-lab
./setup.sh
```

Setup does the following, in order:

1. Installs missing system tools with the distribution package manager
   (apt, dnf, pacman, apk, or zypper): Xvfb, FFmpeg, xdotool, PipeWire,
   WirePlumber, pipewire-pulse, Mesa lavapipe, and small helpers.
   Root or sudo is used only for this step, and only for missing tools.
2. Downloads the pinned portable Wine build (about 98 MB) from the
   official Kron4ek Wine-Builds release and verifies its SHA-256
   before extracting anything. The archive is deleted after extraction
   to save disk. No large binary is stored in this repository.
3. Creates the isolated Wine prefix and removes the `z:` drive mapping
   to the Linux filesystem.
4. Runs `./winrun doctor` and reports every check.

Re-running `./setup.sh` is safe. Finished steps are skipped.

Useful options:

```bash
./setup.sh --check        # report what is missing, change nothing
./setup.sh --skip-system  # do not install system packages
./setup.sh --system-wine  # link Wine from PATH instead of downloading
./winrun setup            # same setup through the main entry point
```

Disk need is about 1 GB free for Wine and the prefix. The pinned Wine
build is x86_64 with glibc 2.27 or newer. On other architectures,
install Wine from the distribution and use `--system-wine`.

See [docs/SETUP.md](docs/SETUP.md) for the full setup contract.

## Usage

Check the host and required tools:

```bash
./winrun doctor
```

Run a Windows application:

```bash
./winrun run /path/to/App.exe
```

Start services only when a test needs them:

```bash
./winrun services audio
./winrun services display
./winrun services display --dual
```

Record the virtual display:

```bash
./winrun probe
./winrun capture out.mp4 3
```

Stop the Wine server for the test prefix:

```bash
./winrun stop
```

For a small machine, lower the display size and keep one rendering thread:

```bash
WINAPP_RESOLUTION=1024x600 WINAPP_THREADS=1 ./winrun run /path/to/App.exe
```

## Architecture

```text
setup.sh, setup.py      one-command setup, pinned Wine download
winrun                  setup, doctor, run, services, capture, stop
config/                 display and runtime configuration
harness/                scenario harness, FFmpeg backend, probes
services/               proxy bridge and XEmbed tray host
patches/                local Wine patches
  mfreadwrite-patch/    sink writer, AAC encoder, FFmpeg mux
  winhttp-patch/        AUTOMATIC_PROXY handling
  explorer-patch/       tray balloon timing and text
docs/                   architecture, capture, evidence, low-resource notes
runtime/  prefix/       local Wine build and prefix, not in git
apps/     reports/      local test apps and results, not in git
```

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the service layout.

## Documentation

- [Setup](docs/SETUP.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Capture, GPU, and audio](docs/CAPTURE.md)
- [Evidence](docs/EVIDENCE.md)
- [Low-resource profile](docs/LOW-RESOURCE.md)
- [Wine patches](patches/README.md)

## Notes

Wine is not Windows. A pass here proves behaviour in Wine and in the substitute services. It does not prove real Windows.

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Real microphone and speaker tests, real GPU capture, DXGI Desktop Duplication, Windows Graphics Capture, the Windows Media Foundation mux, persistent per-monitor DPI, and laptop performance need real Windows hardware.

Wine is not a full sandbox. Do not run untrusted binaries. Do not download Microsoft DLLs from random DLL sites. Copy test files into the prefix explicitly.

## Contributing

Keep changes small and focused. State the app, command, host, scenario count, pass count, fail count, and untestable count. Separate Wine evidence, substitute-service evidence, code inference, and real Windows evidence.

Do not add a service, framework, or abstraction without a measured need. Keep the default profile light on RAM, CPU, and disk.

## Acknowledgements

Windows App Lab builds on Wine, Mesa, PipeWire, FFmpeg, and Xorg. The documentation structure was adapted for this project from the public repository layout of [grapedjuice/aeri](https://github.com/grapedjuice/aeri). No Aeri text or assets are included.

## License

Original scripts and documentation are MIT licensed. Wine-derived sources under `patches/` remain under the GNU Lesser General Public License version 2.1 or later. See [LICENSE](LICENSE).
