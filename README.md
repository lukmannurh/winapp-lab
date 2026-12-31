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
already has. That is the whole point: test a desktop app on an agent
machine, a VPS, or a Linux server. If a test needs real hardware,
manual testing on a real Windows desktop is the right route instead.

![How Windows App Lab fits together](assets/architecture.svg)

Read the table with its contexts. The lab and plain Wine columns are
the test environment on Linux: measured here, or a stated target. The
Windows 11 column is the minimum specification to install the
operating system itself, from Microsoft. It is not an app
requirement. The app under test needs its own RAM and disk on top in
every column.

| Factor | Windows App Lab | Plain Wine | Real Windows 11 |
| --- | --- | --- | --- |
| RAM floor of the test environment | 512 MB target for light apps, not yet proven on a real 512 MB machine. Measured 1 Jan 2027: light app peak RSS 48 MB, Wine process tree about 25 MB PSS, Xvfb 35 to 51 MB PSS, audio only when requested, CLI and `--no-display` runs start no display at all | Same Wine tree, but display, audio, and graphics setup is manual and services stay running once started | 4 GB minimum to install Windows 11 itself, [Microsoft specification](https://www.microsoft.com/windows/windows-11-specifications) |
| Disk for the test environment | About 674 MB installed. Setup skips Wine C headers, man pages, and static libraries (about 172 MB), then hardlinks the 754 prefix DLL copies to the identical runtime files, saving another 305 MB. `--slim` (64-bit apps only) drops the 32-bit DLL set for about 380 MB total. Keep 768 MB free, 512 MB with `--slim` | Wine and prefix only, about 1.15 GB measured untrimmed with both DLL copies kept, no services or evidence tools | 64 GB or larger storage device to install Windows 11 itself, Microsoft specification |
| CPU and GPU | One shared CPU core is enough, no GPU. Measured CPU time 0.6 to 0.7 s per app start. Software Vulkan and llvmpipe on CPU, one thread by default | Same CPU rendering, configured by hand | 1 GHz or faster, 2 or more cores, TPM 2.0, Secure Boot, DirectX 12 graphics, Microsoft specification |
| Setup | One command, `./setup.sh`, pinned Wine, SHA-256 check, rerun safe | Install Wine, prefix, display, audio, and patches by hand | Install Windows, drivers, updates, and a licence on a second machine or partition |
| App start, measured here | Luke Capture `--version` warm median matches plain Wine within noise in the 1 Jan 2027 remeasure, 7.1 s against 7.2 s on a loaded machine. Cold virtual display starts in about 0.12 s, polled, not a fixed 2 s sleep | Same app, same loaded machine, same remeasure: warm median 7.2 s, raw Wine, nothing checked | Not measured here. Native start, no translation layer |
| Display, speaker, microphone | Virtual display, second monitor, PipeWire speaker and microphone with measured loopback | None until you build them | Real display, speaker, and microphone |
| Screen capture | `./winrun capture` records the virtual display. `./winrun vcapture` gives frames, present times, and dirty rectangles, the test data Desktop Duplication and Graphics Capture give on Windows | GDI `BitBlt` inside the app only. GPU content can be black | DXGI Desktop Duplication and Windows Graphics Capture on the GPU |
| Repeatable evidence | `doctor`, `probe`, counted pass, fail, and untestable scenarios, isolated prefix, reset by deleting the prefix | No checks, setup drifts between runs | Manual testing, or a separate automation stack |
| Cost and licence | Free. MIT and LGPL-2.1-or-later. No Windows licence | Free, LGPL | Windows licence required |

The lab wins where an agent works: small spec, one-command setup, no
second machine, no licence, virtual services, and counted evidence on
the Linux machine it already has. Plain Wine and the lab start a warm app in the same time within
noise here, and the lab uses far less disk (about 674 MB against
about 1.15 GB) because setup trims and hardlinks what plain Wine
keeps twice. The lab launcher replaces itself with Wine, so it holds
no RAM while the app runs.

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
- [Tested apps](#tested-apps)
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
- **Virtual duplication capture:** `winrun vcapture` emits frames with present times and dirty rectangles as JSON lines, the test data DXGI Desktop Duplication and Windows Graphics Capture provide on Windows. Virtual framebuffer data, not GPU proof.
- **Local Wine patches:** Media Foundation sink writer support, WinHttp proxy handling, and tray balloon text.
- **Low-resource defaults:** CLI commands start no display or audio. Software rendering uses one thread by default. Setup trims headers, man pages, and static libraries, hardlinks prefix DLLs to the runtime copies, and `--slim` drops the 32-bit DLL set for 64-bit-only testing at about 380 MB total.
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

Disk need is about 768 MB free for Wine and the prefix, or about 512 MB with `./setup.sh --slim` for 64-bit apps only. The pinned Wine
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
./winrun vcapture --frames 30 --fps 10 --out frames.jsonl
```

Stop the Wine server for the test prefix:

```bash
./winrun stop
```

For a small machine, lower the display size and keep one rendering thread:

```bash
WINAPP_RESOLUTION=1024x600 WINAPP_THREADS=1 ./winrun run /path/to/App.exe
```

## Tested apps

Real Windows desktop apps run in the lab on 1 January 2027, one at a time
on the virtual display. Small apps first, then one large app measured
against plain Wine and the published Windows data.

![Blender 5.3.1 GUI running in the lab on the virtual display](assets/blender-gui.webp)

Blender 5.3.1 GUI in the lab, captured from the virtual display.

| App | Version | Test | Result |
| --- | --- | --- | --- |
| Luke Capture | 2.0.0-rc.15 | `--version`, then `--self-check`: PNG, JPG, and WebP round-trips, monitor detection, complete ID/EN text | Pass |
| Notepad++ | 8.9.9.1 portable x64 | GUI opened a text file, content visible in a display screenshot | Pass |
| SumatraPDF | 3.5.2 64-bit portable | GUI opened a one-page PDF, page 1 of 1 visible in a display screenshot | Pass |
| PuTTY Plink | 0.85 64-bit | `plink -V` printed the release and build platform | Pass |
| Blender | 5.3.1 Windows x64 portable | `--version`, Cycles CPU background render 320x180, GUI on the virtual display with the OpenGL backend | Pass, see the large-app table below |

### Large app: Blender 5.3.1, lab against plain Wine against Windows data

One large app, measured 1 January 2027 on this shared Linux machine
(nice 19, one render thread, machine under other load, so wall times
include startup and load; render time inside Blender is the stable
part). The portable zip is 425,321,584 bytes from the official
release mirror, SHA-256 verified against the official checksum list,
963 MB extracted. That is a hundreds-of-MB download and a near-GB
installed app, not a toy binary.

Workload: Cycles CPU background render of the default scene,
320x180, 8 samples, 1 thread, warm runs. GUI: default scene on the
virtual display.

| Factor | Windows App Lab, measured here | Plain Wine, measured here | Real Windows, published app requirements |
| --- | --- | --- | --- |
| App size on disk | Zip 406 MiB, extracted 963 MB, plus lab about 674 MB | Same zip and extracted size, plus Wine and prefix about 1.15 GB | Same app. Blender lists no disk minimum; the zip is the same 406 MiB |
| RAM, background render | Peak RSS 684 to 705 MB for the process tree. `--no-display` run: 684 MB, no Xvfb at all | Peak RSS 694 to 942 MB across warm runs | Official minimum 8 GB system RAM, recommended 32 GB, [Blender requirements](https://www.blender.org/download/requirements/) |
| RAM, GUI | Blender process about 1.18 GB RSS on the virtual display, screenshot verified | Not measured; same Wine and llvmpipe path | GPU with 2 GB VRAM minimum, 8 GB recommended, OpenGL 4.3 and Vulkan 1.3, Blender requirements |
| CPU | Render CPU time 8.5 to 9.3 s, render itself 3.2 to 3.5 s inside Blender | Render CPU time 8.0 s, render itself 3.4 to 3.7 s | Minimum 4 cores with SSE4.2, recommended 8 cores, Blender requirements |
| Wall time, warm render | 17.4 s with `--no-display`, 20.4 to 22.3 s with display checks, loaded machine | 17.4 to 17.7 s | Not measured here. Public reference only: Blender Open Data median CPU scores on 29 Dec 2026 were 321 samples per minute for a Ryzen 7 9800X3D across 630 runs and 602 for a Ryzen 9 9950X3D across 136 runs, Blender 4.3 benchmark scenes, [Blender Open Data](https://opendata.blender.org/about/). Different workload, not a direct race |
| Start, `--version` | 14.9 to 17.8 s wall, 3.1 s CPU, peak RSS 526 to 529 MB | 12.1 s wall, 3.0 s CPU, peak RSS 499 MB | Not measured here |
| GUI result | Pass with `--gpu-backend opengl` on llvmpipe. The default Vulkan backend exits silently in Wine here | Same Wine limit expected, not retested | Native GPU, Vulkan and OpenGL both supported per requirements |

What the lab adds over plain Wine for a large app is small and
measured: about 0 to 3 s wall and about 0 to 30 MB RSS in these runs,
inside machine noise, and `--no-display` removes the display cost for
background work. What it adds in return is the virtual display,
audio, capture, doctor, and counted evidence. The 8 GB in the Windows
column is Blender's published minimum system RAM for the app, not a
measurement of this workload. The lab ran the same 963 MB app on a shared Linux machine
with no GPU and about 0.7 GB peak RSS for the render, which is the
agent use case: test the large app where the agent already is.

Apps came from their official release pages. The 32-bit 7-Zip standalone
`7zr.exe` did not start in the 64-bit prefix, so 32-bit apps need a 32-bit
prefix or a 64-bit build. A pass proves the app runs in Wine on the virtual
display. It does not prove real Windows or physical hardware.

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
