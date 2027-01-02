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
manual testing.

![Installed size compared with plain Wine, and the five apps tested in the lab](assets/comparison.svg)

**118x faster repeated trial start. Blender GUI runs. No Windows PC.**

|  | WinRun Lab | Plain Wine | Real Windows PC |
| --- | --- | --- | --- |
| Setup | **One command, about 673 MB.** Display, audio, capture, doctor included | Manual, about 1.15 GB. No test services | Separate PC, manual setup |
| Blender 5.3.1 | **GUI OpenGL + Vulkan pass**, about 1.18 GB RSS, screenshot verified | Vulkan GUI exits silently | Published minimum: 8 GB RAM, GPU with 2 GB VRAM |
| Light apps | Notepad++, SumatraPDF, Everything, Plink: **all pass**, GUI screenshot-verified | Same Wine base, no screenshot service | Native baseline |
| Repeated trial start | **0.046 s** median (`hostname.exe`) | 5.423 s median | Manual, every trial |
| Capture | Alpha-masked compare, no per-frame fill; CPU about **45% lower** at 1366x768 | No capture service | Manual observation |

Latest, 2 January 2027: **140 tests pass** (52 Python + 88 Rust).
CI is green on `launcher`, `secret-scan`, and `release-build`.

**Counted Windows scenarios, 2 January 2027: 2,500 of 2,500 pass.**
One real `cmd.exe` batch, each scenario checked and counted:
arithmetic 600, division and modulo 200, bitwise 200, strings 400,
comparisons 300, loops 100, files 300, environment 100, hostname
and exit codes 100. Notepad GUI also ran on the virtual display,
screenshot verified. Warm-cache recheck the same day: resident trial
start 0.065 s against 0.717 s cold plain Wine for `hostname.exe`
(11.1x), and 0.215 s against 0.837 s for `cmd.exe /c echo` (3.9x).
The 118x figure above is the 1 January cold measurement; the warm
cache makes cold Wine faster, so the ratio is smaller. Same cause:
session boot is paid once. One honest limit found: Wine `fc /b`
is broken (exit 2); text-mode `fc` works.

Why it is fast:

- **Boot paid once.** The Wine server stays resident between trials.
  First run after `winrun stop` pays about 2.3 to 4.9 s warmup.
  Idle resident server: about 43 MB RSS. `WINAPP_PERSIST=0` opts out.
  Warm runs check one marker pid instead of spawning `wineserver -p`
  and scanning all of `/proc`: overhead over plain Wine on the same
  resident server fell to about 1.5 to 3 ms per run (2 January 2027).
- **Rust launcher.** `winrun --help` about 0.75 ms against about
  38 ms for the Python fallback (median of 15, 2 January 2027).
  The launcher execs into Wine, so it holds no RAM while the app runs.
- **Light by default.** About 673 MB installed against about
  1.15 GB; setup also trims older installs in place (178 MB
  reclaimable measured on the lab runtime, 2 January 2027). Capture
  compares colour only and fills alpha once for a raw dump, not per
  frame: 150 static frames at 1366x768 cost about 0.06 s CPU against
  about 0.11 s before. One software-render
  thread (lavapipe `vkcube` 1920x1080: about 87 fps against about
  70 fps with two or four threads on this CPU quota).

Measured 1 January 2027 on this Linux machine (AMD EPYC 9D64,
4 vCPU visible, 1.5 CPU quota, 8 GB RAM, no GPU, sound card, or KVM),
interleaved so load drift hits both sides. Full numbers:
[docs/EVIDENCE.md](docs/EVIDENCE.md) and
[docs/RESOURCE-AUDIT.md](docs/RESOURCE-AUDIT.md).

Not a Windows replacement. DXGI Desktop Duplication, Windows
Graphics Capture, and real GPU, microphone, and speaker behaviour
still need real Windows hardware. This lab does not claim them.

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
- **Any Windows file kind:** before launch the PE header is read. `.exe` runs direct, `.msi` goes to `msiexec /i`, `.bat`/`.cmd` to `cmd /c`, shortcuts to `wine start`, and a bare name (`notepad.exe`) resolves as a Wine builtin. A console-subsystem app skips the virtual display on its own; a GUI app gets one. Imported DLLs missing beside the app and in the prefix are named before launch, with the runtime they belong to (Visual C++, DirectX, .NET). A foreign-CPU binary (ARM64 on x86_64) and a DLL passed as an app are rejected with a clear message, not a cryptic Wine failure. `winrun probe <file> [--json]` prints architecture, GUI or console, .NET, imports, and route without running anything.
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
2 January 2027 the suites counted 49 Python tests and 82 Rust tests:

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

Compatibility matrix, 2 January 2027, through the new PE-aware launcher:
13 of 14 real cases pass. Console apps (cmd, hostname, whoami, ipconfig,
tasklist, findstr, reg, xcopy, attrib, certutil) run with no display
started. A `.bat` file routes through `cmd /c`. A bad `.msi` reaches
`msiexec` and fails there with its own code. Real third-party binaries
run: FFmpeg 9.1 `-version` and Luke Capture rc.15 `--version`. A GUI app
(winemine) draws on the virtual display, vcapture-verified. An ARM64
binary is rejected before launch with the reason. The one failure is
32-bit: this Wine build leaves `syswow64` empty and refuses a 32-bit
binary, so the launcher now warns before trying. Kernel drivers,
anti-cheat, and real GPU, DXGI, WGC, microphone, and speaker behaviour
stay outside Wine; no launcher change can add them.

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
