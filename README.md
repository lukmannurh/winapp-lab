<div align="center">
  <img src="assets/logo.svg" alt="WinRun Lab logo" width="96" height="96">
  <h1>WinRun Lab</h1>
  <p><strong>Test Windows desktop apps on a Linux agent, VPS, or server. No Windows, no display, no GPU.</strong></p>
  <p>Wine plus the missing test services: virtual display, virtual audio, software Vulkan, frame capture, and counted evidence an agent can parse.</p>
  <p>
    <a href="https://github.com/lukmannurh/winrun-lab/actions/workflows/ci.yml"><img src="https://github.com/lukmannurh/winrun-lab/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <a href="https://github.com/lukmannurh/winrun-lab/stargazers"><img src="https://img.shields.io/github/stars/lukmannurh/winrun-lab?style=flat-square" alt="GitHub stars"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20and%20LGPL--2.1--or--later-333333?style=flat-square" alt="License: MIT and LGPL-2.1 or later"></a>
    <img src="https://img.shields.io/badge/platform-Linux-333333?style=flat-square" alt="Platform: Linux">
  </p>
  <p>
    <a href="#why-winrun-lab">Why</a> ·
    <a href="#features">Features</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#usage">Usage</a> ·
    <a href="docs/COMPARISON.md">Comparison</a> ·
    <a href="AGENTS.md">For agents</a> ·
    <a href="#contributing">Contributing</a>
  </p>
</div>

```bash
git clone https://github.com/lukmannurh/winrun-lab.git
cd winrun-lab
./setup.sh
./winrun doctor --json
./winrun run /path/to/App.exe
```

Proven on this machine, 1 January 2027: Blender 5.3.1 GUI on OpenGL
and Vulkan, Notepad++, SumatraPDF, Everything, and PuTTY Plink.
About 673 MB installed, 379 MB in the slim profile. Renamed from
`winapp-lab` so it is not confused with WinApps or WinAppDriver; the
command was always `winrun`. If this saves you a Windows machine,
a star helps other agent builders find it.

## Why WinRun Lab

This lab is for an agent on a Linux machine with no Windows, no
display, no sound card, and no GPU. That machine cannot start a
Windows app, click its GUI, hear it, record it, or prove what it did.
WinRun Lab supplies those missing test services around Wine, so
the agent can run the app and collect evidence on the machine it
already has. That is the whole point: test a desktop app on an agent
machine, a VPS, or a Linux server. If a test needs real hardware,
manual testing on a real Windows desktop is the right route instead.

![How WinRun Lab fits together](assets/architecture.svg)

The lab does not install Windows. It runs the app on Linux through
Wine and adds the missing test services. Plain Wine is the same base
without those services. A real Windows PC is a separate machine for
manual testing. Lab and plain Wine numbers below were measured on
this Linux machine on 1 January 2027. Full scenario detail is under
[Tested apps](#tested-apps).

![Installed size compared with plain Wine, and the five apps tested in the lab](assets/comparison.svg)

|  | WinRun Lab | Plain Wine | Real Windows PC |
| --- | --- | --- | --- |
| Setup and services | One command, about 673 MB installed. Virtual display, audio, capture, doctor, counted evidence | Manual install and setup, about 1.15 GB with prefix. No test services included | Reference run: separate PC, manual setup and observation for each trial |
| Blender 5.3.1, 406 MiB zip, 963 MB extracted | Background render peak RSS 684 to 705 MB, CPU time about 8.3 to 8.6 s with the Rust launcher. GUI OpenGL and Vulkan pass at about 1.18 GB RSS, screenshot verified | Render peak RSS 694 to 942 MB, CPU time about 8.0 to 8.3 s. Vulkan GUI exits silently, no compat layer | Blender published minimum: 8 GB RAM, 4 cores with SSE4.2, GPU with 2 GB VRAM, OpenGL 4.3 and Vulkan 1.3 |
| Notepad++, SumatraPDF, Everything, Plink | All pass. GUI apps screenshot-verified on the virtual display | Same Wine base, no display or screenshot service | Reference result: native execution baseline for behaviour comparison |
| Repeated trial start (`hostname.exe`, median wall) | 0.046 s. The Wine server stays resident between trials, so session boot is paid once | 5.423 s. Every run pays full session boot and shutdown | Reference run: separate PC, manual setup and observation for each trial |

Speed, measured 1 January 2027 on this Linux machine (AMD EPYC
9D64, 4 vCPU visible with a 1.5 CPU quota, 8 GB RAM, no GPU, sound
card, or KVM), interleaved runs so load drift hits both sides. The
launcher is Rust when setup could build it: `winrun --help` takes
about 0.75 ms against about 38 ms for the Python fallback, median of 15
runs on 2 January 2027 on the tencent VM (AMD EPYC 9754, 2 vCPU,
7.4 GiB, Wine 9.0), and a
small CLI app (`hostname.exe`) costs a median 0.033 s CPU in both.
Wall time is where the lab pulls away: the launcher keeps the Wine
server and its services resident between trials (`wineserver -p`
plus one detached warmup), so a repeated trial starts in a median
0.046 s wall against 5.423 s for plain Wine, which pays full
session boot and shutdown on every run. That is about 118 times
faster per repeated trial, measured over 15 lab runs and 9 plain
runs in alternating blocks. The first lab run after `winrun stop`
pays the warmup once, about 2.3 to 4.9 s here. The resident server
holds about 43 MB RSS while idle; `winrun stop` ends it and
`WINAPP_PERSIST=0` opts out. Wine synchronisation uses fsync
by default on kernels 5.16 and newer, so waits stay in the kernel
instead of round-tripping the wineserver. Where the lab is faster is time to a usable test:
one setup command at about 673 MB installed against about 1.15 GB,
virtual display and audio already wired, a Vulkan GUI that runs
instead of exiting, and capture at about 0.22 ms per frame. The
launcher replaces itself with Wine, so it holds no RAM while the
app runs. Apps run at normal priority; set `WINAPP_NICE=19` on a
shared machine to be polite. One software-render thread stays the
default because it measured fastest here: lavapipe `vkcube` at
1920x1080 ran about 87 fps with one thread against about 70 fps
with two or four on this CPU quota.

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
- [Comparison](docs/COMPARISON.md)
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
- **Virtual duplication capture:** `winrun vcapture` emits frames with present times and dirty rectangles as JSON lines, the test data DXGI Desktop Duplication and Windows Graphics Capture provide on Windows. Virtual framebuffer data, not GPU proof. When `cargo` is present, setup builds `services/wlab-capture`, a Rust MIT-SHM helper that drops the ffmpeg pipe: 0.22 s CPU and 7.5 MB peak RAM for 300 frames at 1366x768 against 2.65 s and 91 MB. The launcher execs into the helper, so Python does not stay in RAM during capture. See [docs/RESOURCE-AUDIT.md](docs/RESOURCE-AUDIT.md).
- **Local Wine patches:** Media Foundation sink writer support, WinHttp proxy handling, and tray balloon text.
- **Low-resource defaults:** CLI commands start no display or audio. The Vulkan compat layer loads only for GUI runs, not background work. Wine sync uses fsync on kernels 5.16 and newer. Software rendering uses one thread by default. Setup trims headers, man pages, and static libraries, strips Wine ELF symbols (about 1.5 MB), hardlinks prefix DLLs to the runtime copies, and `--slim` drops the 32-bit DLL set for 64-bit-only testing at about 379 MB total.
- **Isolated prefix:** test apps run in a dedicated Wine prefix. Personal folders are not mapped by default.
- **One session at a time:** `setup` and `run` own the session lock. `capture`, `vcapture`, and `services` join a live run, but refuse while setup owns the lock. `stop` stays unlocked. A display server started by a command is stopped by that command; a display that was already running is left alone.
- **Bounded setup download:** the pinned Wine archive is fetched over HTTPS only, redirects must stay on HTTPS, the transfer stops after 30 minutes or 256 MB, and the SHA-256 is verified before extraction.
- **System Wine fallback (Rust launcher):** when the bundled Wine pair is missing, the Rust launcher uses `wine` and `wineserver` from one system install directory. It never mixes the two binaries from different installs.

## Installation

One command installs everything:

```bash
git clone https://github.com/lukmannurh/winrun-lab.git
cd winrun-lab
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

Check the host and required tools. Add `--json` when an agent or CI
job reads the result; `probe --json` works the same way:

```bash
./winrun doctor
./winrun doctor --json
./winrun probe --json
```

`doctor` runs ten checks: Wine, the runtime directory, `ffmpeg`,
`ffprobe`, `Xvfb`, `xdotool`, `xdpyinfo`, `pactl`, PipeWire and
`vulkaninfo`. A missing optional tool fails only its own check; the rest
still report. On the discovery VM, without PipeWire and `vulkaninfo`,
eight of the ten passed. The three patch DLLs are reported as `INFO`,
not as checks, because they are optional.

Run a Windows application:

```bash
./winrun run /path/to/App.exe
```

Two launcher options apply to GUI runs. Winrun removes both from the
argument list, so the Windows application never sees them:

- `--delay N` waits N seconds (0 to 60) before the application starts.
- `--toast TITLE BODY` sends a desktop notification when the application starts.

```bash
./winrun run /path/to/App.exe --delay 5 --toast "Blender" "GUI test started"
```

Run the launcher tests without Wine, Xvfb, or a network. On
2 January 2027 the suites counted 49 Python tests and 81 Rust tests:

```bash
python3 -m unittest discover -s tests
cargo test --offline --workspace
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

`capture` writes `.mp4`, `.mkv`, or `.mov` and runs for 1 to 60
seconds. The native `wlab-capture` helper treats `--help` and `-h`
as a request: usage on stdout, exit code 0.

One session owns the display, the proxy port, and the prefix at a time.
A second `setup` or `run` is refused while one is live. `capture`,
`vcapture`, and `services` join the live session, so recording the
running app keeps working. They refuse while `setup` runs. Set
`WINRUN_PARALLEL=1` only when two sessions must share those resources
on purpose. `stop` always runs.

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

![Blender 5.3.1 building a scene in the lab on the virtual display](assets/blender-gui.webp)

Blender 5.3.1 in the lab, building a scene: house, torus, spheres,
text, and a subdivided Suzanne in material preview, captured from
the virtual display.

![Notepad++ editing a text file in the lab on the virtual display](assets/notepadpp.webp)

Notepad++ with a text file open in the lab, captured from the virtual display.

![SumatraPDF showing page 1 of 1 in the lab on the virtual display](assets/sumatrapdf.webp)

SumatraPDF with a one-page PDF open in the lab, page 1 of 1.

![Everything search window in the lab on the virtual display](assets/everything.webp)

Everything search window in the lab, typed query visible. The Wine
prefix has no NTFS index, so the result list stays empty.

| App | Version | Test | Result |
| --- | --- | --- | --- |
| Everything | 1.4.1.1032 x64 portable | GUI opened, typed search query visible in the search box, screenshot-verified; no NTFS index in the Wine prefix, so no results | Pass |
| Notepad++ | 8.9.9.1 portable x64 | GUI opened a text file, content visible in a display screenshot | Pass |
| SumatraPDF | 3.5.2 64-bit portable | GUI opened a one-page PDF, page 1 of 1 visible in a display screenshot | Pass |
| PuTTY Plink | 0.85 64-bit | `plink -V` printed the release and build platform | Pass |
| Blender | 5.3.1 Windows x64 portable | 79 counted feature checks, see below | Pass |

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

Measured numbers are in the comparison table near the top.
Blender recommended specs: 32 GB RAM, 8 GB VRAM, 8 cores
([requirements](https://www.blender.org/download/requirements/)).

Warm render wall time was 17.4 s in the lab with `--no-display`
against 17.4 to 17.7 s in plain Wine. Lab overhead was about 0 to
3 s wall time and about 0 to 30 MB RSS, inside machine noise.
Vulkan needs the lab compat layer: Wine crashes in
`vkGetDeviceBufferMemoryRequirementsKHR` (`VK_KHR_maintenance4`),
so `services/vk_compat.c` hides that one extension and Blender
uses the older memory-requirements path. The layer is 16,216 bytes
compiled, auto-enabled for `blender.exe`, opt in elsewhere with
`WINAPP_VULKAN_COMPAT=1`.
`--no-display` removes the display cost for background work. The lab
adds the virtual display, audio, capture, doctor, and counted
evidence. It ran the 963 MB app on a shared Linux machine with no
GPU and about 0.7 GB peak RSS for the render.

Retested 1 January 2027 after the capture merge, same five apps, one
at a time: doctor passed every check it ran, Notepad++ and SumatraPDF GUI screenshots pass,
Everything GUI screenshot passes,
Plink 0.85 prints its release, Blender `--version` passes, the Cycles
render above repeats at 687 MB peak RSS (33.3 s wall on a loaded
machine including first denoising-kernel load, 7.16 s inside Blender),
and the Blender GUI passes on both the OpenGL and Vulkan backends,
screenshot-verified. The retest found and fixed three lab bugs: a
stale X socket after a machine restart made GUI apps quit on a dead
display, lab flags before the exe (`winrun run --no-display App.exe`)
failed, and a missing `xdpyinfo` crashed display startup instead of
starting Xvfb. `winrun vcapture` repeats at 30 frames, 1366x768.

Feature test, 1 January 2027, Blender 5.3.1 portable from the official
mirror, SHA-256 verified, run in the lab in small batches, one at a
time: 79 of 79 checks pass. Modeling 39: mesh, curve, text, camera and
light objects, transforms, ten modifiers plus evaluated Boolean,
Principled material nodes, UV smart project, edit and sculpt modes,
vertex colors, collections, parenting. Animation and simulation 15:
keyframes, armature and pose bones, constraints, shape keys, drivers,
NLA, markers, Grease Pencil, rigid body, particles, cloth, geometry
nodes. Render 9: Workbench, Cycles CPU, Eevee, compositor nodes, video
sequencer strip, color management, world nodes, three-frame animation
render. Files 14: save and reopen `.blend`, export OBJ, FBX, glTF,
STL, PLY and USD, import OBJ and STL back, text block, image save,
undo. GUI 2: OpenGL and Vulkan on the virtual display,
screenshot-verified. The same run counted 24 lab code checks: help,
bad arguments, doctor passing every check it ran, probe, setup check, display service,
vcapture, capture, stop, and service files present, all pass. Two test
bugs were fixed on the way: undo needs `undo_push` in background mode,
and an empty scene has no world until one is created. A machine restart
had dropped the system tools; `./winrun setup` restored them and doctor
reported every check as passing again before the render and GUI batches.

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
docs/                   architecture, capture, evidence, low-resource notes, RFCs
tests/                  Python launcher tests, including lock parity
runtime/  prefix/       local Wine build and prefix, not in git
apps/     reports/      local test apps and results, not in git
```

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the service layout.

## Rust port

The entry point, the services, the harness, and the setup script now have a
Rust implementation in `rust/`. It uses the standard library only: no crate
download, no network at build time, and no license risk. Setup builds the
Rust launcher into `services/winrun-rs` when cargo is present, and the
`winrun` shell entry point execs it; without cargo, `winrun.py` stays the
fallback (`WINAPP_PYTHON=1` forces it). The proxy bridge and the capture
helper run from the same native code, so no Python interpreter stays
resident for a virtual service.

```sh
cargo build --offline --release        # winrun, wine-harness, wlab-capture
cargo test --offline --workspace       # 81 unit tests, no Wine, no display
```

| Binary | Replaces | Commands |
| --- | --- | --- |
| `winrun` | `winrun`, `setup.py`, `services/proxy_bridge.py`, `services/vcapture.py` | `setup`, `doctor`, `run`, `services audio`, `services display`, `probe`, `capture`, `vcapture`, `proxy`, `stop` |
| `wine-harness` | `harness/wine_harness.py`, `harness/setup_wine.py`, `harness/ffmpeg_backend.py` | `setup-wine`, `backend <op>`, `run --spec` |
| `wlab-capture` | `services/vcapture.c` | native MIT-SHM capture |

`wine-harness run --spec spec.json` runs counted scenarios: `cli`, `gui`,
`click`, `type`, and `shot`. Each result records its evidence level: Wine,
substitute backend, or untestable on this machine. A live process alone is
not a pass. The screenshot must hold a real PNG header at the expected size.

`wine-harness backend` records the virtual screen, probes the file, takes a
preview frame, trims, resizes, exports WebM or GIF, and edits photos. It
refuses to overwrite its own input, and it refuses odd pixel sizes for
`yuv420p`.

`wine-harness setup-wine` downloads a portable Wine, verifies the SHA-256
before extraction, rejects unsafe archive member names and links, then runs
`wine --version`. Its curl download is pinned to HTTPS, including
redirects, with a 30-minute deadline.

The Python and Rust launchers guard the same commands with the
instance lock. A Python test compares the guarded command table in
both launchers, so lock drift fails the test suite. See
[RFC 0001](docs/rfc/0001-launcher-parity.md) for the longer-term
shared-table proposal.

CI has three jobs. `launcher` runs the Python tests, checks that
`doctor --json` and `probe --json` parse and agree with their exit
codes, then runs `cargo fmt`, clippy with warnings denied, and the
Rust tests. `secret-scan` rejects credential-shaped text in the
tree. `release-build` builds every binary in release mode and checks
that each one prints usage for `--help`. The `launcher` job is the
required status check on `main`.

## Documentation

- [For agents](AGENTS.md)
- [Comparison with WinApps, Bottles, WineBot, and plain Wine](docs/COMPARISON.md)
- [Setup](docs/SETUP.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Capture, GPU, and audio](docs/CAPTURE.md)
- [Evidence](docs/EVIDENCE.md)
- [Low-resource profile](docs/LOW-RESOURCE.md)
- [Resource audit](docs/RESOURCE-AUDIT.md)
- [RFC 0001: launcher parity](docs/rfc/0001-launcher-parity.md)
- [Wine patches](patches/README.md)

## Notes

Wine is not Windows. A pass here proves behaviour in Wine and in the substitute services. It does not prove real Windows.

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Real microphone and speaker tests, real GPU capture, DXGI Desktop Duplication, Windows Graphics Capture, the Windows Media Foundation mux, persistent per-monitor DPI, and laptop performance need real Windows hardware.

Wine is not a full sandbox. Do not run untrusted binaries. Do not download Microsoft DLLs from random DLL sites. Copy test files into the prefix explicitly.

## Contributing

Keep changes small and focused. State the app, command, host, scenario count, pass count, fail count, and untestable count. Separate Wine evidence, substitute-service evidence, code inference, and real Windows evidence.

Do not add a service, framework, or abstraction without a measured need. Keep the default profile light on RAM, CPU, and disk. Full rules: [CONTRIBUTING.md](CONTRIBUTING.md). App reports are welcome through the issue templates, pass or fail.

## Acknowledgements

WinRun Lab builds on Wine, Mesa, PipeWire, FFmpeg, and Xorg. The documentation structure was adapted for this project from the public repository layout of [grapedjuice/aeri](https://github.com/grapedjuice/aeri). No Aeri text or assets are included.

## License

Original code and documentation are MIT licensed, see [LICENSE](LICENSE). Wine-derived sources under `patches/` remain under the GNU Lesser General Public License version 2.1 or later, see [patches/README.md](patches/README.md#license).
