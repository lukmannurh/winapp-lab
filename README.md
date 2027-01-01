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

The table compares the same tested apps three ways. Windows App Lab
does not install Windows. It runs the app on Linux through Wine and
adds the missing test services. Plain Wine is the same base without
those services. A real Windows PC is a separate machine used for
manual testing.

Lab and plain Wine numbers were measured on this Linux machine on
1 January 2027. Real Windows was not measured here. Its column gives
published app requirements where they exist, and says not measured
where they do not. The app under test needs its own RAM and disk in
every column. Full scenario detail is under
[Tested apps](#tested-apps).

| Tested app | Windows App Lab on Linux, measured | Plain Wine on Linux | Real Windows PC |
| --- | --- | --- | --- |
| Blender 5.3.1, 406 MiB zip, 963 MB extracted | Pass. Cycles CPU render 320x180: wall 17.4 s with `--no-display`, peak RSS 684 to 705 MB, render 3.2 to 3.5 s inside Blender. GUI pass with OpenGL and default Vulkan on lavapipe, about 1.18 GB RSS, screenshot verified | Render pass: wall 17.4 to 17.7 s, peak RSS 694 to 942 MB, render 3.4 to 3.7 s. Default Vulkan GUI exits silently, same Wine crash, no compat layer | Not measured here. Blender published minimum: 8 GB system RAM, GPU 2 GB VRAM, OpenGL 4.3 and Vulkan 1.3, 4 cores with SSE4.2. Recommended: 32 GB RAM, 8 GB VRAM, 8 cores |
| Luke Capture 2.0.0-rc.15 | Pass. `--version` warm median 7.1 s on a loaded machine, light app peak RSS 48 MB. `--self-check` pass: PNG, JPG, and WebP round-trips, monitor detection, complete ID/EN text | `--version` warm median 7.2 s, same app and machine. Difference within noise. No virtual display, audio, capture, or evidence services | Not measured here. The app runs natively, without Wine |
| Notepad++ 8.9.9.1 portable x64 | Pass. GUI opened a text file on the virtual display, content visible in a screenshot. Wine tree about 25 MB PSS, Xvfb 35 to 51 MB PSS at 1024x600 | Not measured separately. Same Wine base, but no virtual display or screenshot service until you build them | Not measured here |
| SumatraPDF 3.5.2 64-bit portable | Pass. GUI opened a one-page PDF on the virtual display, page 1 of 1 visible in a screenshot | Not measured separately. Same Wine base, no display service | Not measured here |
| PuTTY Plink 0.85 64-bit | Pass. `plink -V` printed the release and build platform. CLI runs start no display and no audio | Not measured separately. Same Wine base | Not measured here |
| Test environment itself | About 674 MB installed, or about 380 MB with `--slim` for 64-bit apps. One command setup, pinned Wine, SHA-256 check. 512 MB RAM target for light apps, not yet proven on a real 512 MB machine. One shared CPU core, no GPU | About 1.15 GB measured for untrimmed Wine and prefix. Install and configure Wine, prefix, display, audio, and patches by hand | Windows is already on that PC. Its disk and RAM use are not counted or measured here. Windows licence on that PC |

Against plain Wine, the lab advantage is disk, setup, services, and
evidence, not raw app start speed. It uses about 674 MB against
about 1.15 GB because setup trims unused Wine files and hardlinks
identical prefix DLLs. The launcher replaces itself with Wine, so it
holds no RAM while the app runs.

Against a real Windows PC, the advantage is place: the agent tests
on its Linux machine, with no second machine. The goal is repeatable
evidence, not a Windows replacement. Count every scenario. Record
pass, fail, and untestable results with a reason. DXGI Desktop
Duplication, Windows Graphics Capture, and real GPU, microphone, and
speaker behaviour still need real Windows hardware, and this lab
does not claim them.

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
- **Software graphics:** Mesa lavapipe provides a CPU Vulkan device. WineD3D can use llvmpipe for Direct3D rendering. A small Vulkan compat layer (`services/vk_compat.c`, built by setup when a C compiler is present) hides `VK_KHR_maintenance4`, whose entry point crashes in Wine; that is what lets the Blender GUI run its default Vulkan backend here.
- **Display capture fallback:** FFmpeg `x11grab` records what the app drew on the virtual display.
- **Virtual duplication capture:** `winrun vcapture` emits frames with present times and dirty rectangles as JSON lines, the test data DXGI Desktop Duplication and Windows Graphics Capture provide on Windows. Virtual framebuffer data, not GPU proof. When `cargo` is present, setup builds `services/wlab-capture`, which reads the framebuffer through MIT-SHM in one process and drops the ffmpeg pipe: 0.22 s CPU and 16 MB peak RAM for 300 frames against 2.65 s and 91 MB. See [docs/RESOURCE-AUDIT.md](docs/RESOURCE-AUDIT.md).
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
against plain Wine. Blender published requirements give the Windows PC context.

![Blender 5.3.1 GUI running in the lab on the virtual display](assets/blender-gui.webp)

Blender 5.3.1 GUI in the lab, captured from the virtual display.

| App | Version | Test | Result |
| --- | --- | --- | --- |
| Luke Capture | 2.0.0-rc.15 | `--version`, then `--self-check`: PNG, JPG, and WebP round-trips, monitor detection, complete ID/EN text | Pass |
| Notepad++ | 8.9.9.1 portable x64 | GUI opened a text file, content visible in a display screenshot | Pass |
| SumatraPDF | 3.5.2 64-bit portable | GUI opened a one-page PDF, page 1 of 1 visible in a display screenshot | Pass |
| PuTTY Plink | 0.85 64-bit | `plink -V` printed the release and build platform | Pass |
| Blender | 5.3.1 Windows x64 portable | `--version`, Cycles CPU background render 320x180, GUI on the virtual display with the OpenGL and Vulkan backends | Pass, see the large-app table below |

### Large app: Blender 5.3.1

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

The first two columns were measured here. The third column was not
measured here. It lists Blender published requirements for running
the app on a Windows PC. Those requirements are for Blender, not
for installing Windows.

| Factor | Windows App Lab, measured here | Plain Wine, measured here | Windows PC, Blender published requirements |
| --- | --- | --- | --- |
| App size on disk | Zip 406 MiB, extracted 963 MB, plus lab about 674 MB | Same zip and extracted size, plus Wine and prefix about 1.15 GB | Same app. Blender lists no disk minimum; the zip is the same 406 MiB |
| RAM, background render | Peak RSS 684 to 705 MB for the process tree. `--no-display` run: 684 MB, no Xvfb at all | Peak RSS 694 to 942 MB across warm runs | Official minimum 8 GB system RAM, recommended 32 GB, [Blender requirements](https://www.blender.org/download/requirements/) |
| GUI and graphics | Blender process about 1.18 GB RSS on the virtual display, screenshot verified | Not measured; same Wine and llvmpipe path | GPU with 2 GB VRAM minimum, 8 GB recommended, OpenGL 4.3 and Vulkan 1.3, Blender requirements |
| CPU | Render CPU time 8.5 to 9.3 s, render itself 3.2 to 3.5 s inside Blender | Render CPU time 8.0 s, render itself 3.4 to 3.7 s | Minimum 4 cores with SSE4.2, recommended 8 cores, Blender requirements |
| Wall time, warm render | 17.4 s with `--no-display`, 20.4 to 22.3 s with display checks, loaded machine | 17.4 to 17.7 s | Not measured here |
| Start, `--version` | 14.9 to 17.8 s wall, 3.1 s CPU, peak RSS 526 to 529 MB | 12.1 s wall, 3.0 s CPU, peak RSS 499 MB | Not measured here |
| GUI result | Pass with OpenGL and with the default Vulkan backend on lavapipe, screenshot verified. Vulkan needs the lab compat layer: Wine crashes in `vkGetDeviceBufferMemoryRequirementsKHR` (`VK_KHR_maintenance4`, exception `0xc0000005` in the Wine unix call, traced 1 Jan 2027), so `services/vk_compat.c` hides that one extension and Blender uses the older memory-requirements path. Layer is 16,216 bytes compiled, auto-enabled for `blender.exe`, opt in elsewhere with `WINAPP_VULKAN_COMPAT=1` | Default Vulkan GUI exits silently in plain Wine here, same crash, no compat layer | Native GPU, Vulkan and OpenGL both supported per requirements |

For this large app, lab overhead against plain Wine was about 0 to
3 s wall time and about 0 to 30 MB RSS, inside machine noise.
`--no-display` removes the display cost for background work. The lab
adds the virtual display, audio, capture, doctor, and counted
evidence. It ran the 963 MB app on a shared Linux machine with no
GPU and about 0.7 GB peak RSS for the render.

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
services/               proxy bridge, tray host, capture helpers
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
- [Resource audit: capture path](docs/RESOURCE-AUDIT.md)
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
