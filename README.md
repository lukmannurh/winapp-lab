# Windows App Lab

A small lab for testing Windows desktop applications on Linux with Wine.
Built for Muse and other agents that need counted, honest test evidence
instead of a single smoke run.

One entry point runs the app. Substitute services cover the parts a
headless Linux machine does not have: a virtual display, a second dummy
monitor, a virtual speaker and microphone, software Vulkan, and local
Wine patches for Media Foundation encoding, WinHttp proxy handling, and
tray balloon text.

## Quick start

Requirements: Linux, Python 3, Wine, Xvfb, FFmpeg, PipeWire with
pipewire-pulse, xdotool, and Mesa lavapipe for software Vulkan.

```bash
./winrun doctor
./winrun run /path/to/App.exe
./winrun services audio
./winrun services display --dual
./winrun capture out.mp4 3
./winrun stop
```

No portable Wine build is included. Install Wine from your distribution,
or place a verified portable build at `runtime/wine/bin/wine`.
`harness/setup_wine.py` extracts a portable Wine archive only after its
SHA-256 matches a known or supplied value.

## Architecture

```text
winrun                  single entry point: doctor, run, services, stop
config/                 display and runtime configuration
harness/                counted scenario harness, FFmpeg backend, probes
services/               proxy bridge and XEmbed tray host
patches/                local Wine patches, built from Wine source
  mfreadwrite-patch/    sink writer finalize, AAC encoder, FFmpeg mux
  winhttp-patch/        AUTOMATIC_PROXY handling for WinHttpOpen
  explorer-patch/       tray balloon timing and text rendering
docs/                   architecture notes and evidence limits
runtime/  prefix/       local Wine build and test prefix, not in git
apps/     reports/      local test apps and results, not in git
```

Each app gets its own Wine prefix. Do not share a prefix between apps.
Do not map personal folders into a prefix. Copy test files in explicitly.

## What it proves, and what it does not

Wine is not Windows. A pass here proves behaviour in Wine and in the
substitute services. It does not prove real Windows.

Proven in this lab: app startup, CLI and GUI flows, screenshots, virtual
display and dual dummy monitors, per-session monitor DPI values, virtual
speaker and microphone through PipeWire, software Vulkan through
lavapipe, H.264 plus AAC encode through the patched sink writer with an
FFmpeg mux, WinHttp through a local proxy bridge, and tray balloon text
through the patched explorer.

Not proven here: a real microphone or speaker, real GPU capture through
Windows Graphics Capture or DXGI Desktop Duplication, the Windows Media
Foundation mux, persistent per-monitor DPI, and performance on a real
laptop. Those need real Windows hardware. A machine without `/dev/snd`,
`/dev/dri`, or `/dev/kvm` cannot create that proof from inside, and no
tool in this repository claims otherwise.

Count every scenario. Report pass, fail, and untestable with a reason.
Separate four evidence classes: proven in Wine, proven with a substitute
backend, inferred from code, and needs real Windows.

## Security

Wine is not a full sandbox. Do not run untrusted binaries. Never take
Microsoft DLLs from random DLL sites. The patches in `patches/` are built
locally from Wine source with MinGW. The proxy bridge reads upstream
proxy credentials from environment variables and never prints them.
Nothing in this repository contains credentials or personal data.

## License

Original scripts and documentation are MIT licensed. The Wine-derived
sources under `patches/` stay under the GNU Lesser General Public
License version 2.1 or later, the same license as Wine. See `LICENSE`.

## Test scope

This lab has only been tried on Muse, on one Linux machine. It has not
been proven on other machines, on real Windows, or on physical hardware.
Treat every result here as evidence from that one machine until you run
the same checks on your own machine and on real Windows hardware.
