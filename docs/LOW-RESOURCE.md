# Low-resource profile

Tested only on Muse, one Linux machine, no GPU, no sound card, no KVM.
Not proven on other machines, real Windows, or physical hardware.

## Changes

- CLI commands `--version`, `--help`, and `-h` start no display and no audio.
- Audio starts only for record, self-check, encode, or explicit `--audio`.
- Software rendering threads default to 1. Set `WINAPP_THREADS` to change.
- Display resolution can be lowered with `WINAPP_RESOLUTION=1024x600`.
- Xvfb does not listen on TCP.
- Wine debug output stays off. Apps run with `nice -n 19`.

## Measured 31 December 2026

Counted scenarios: 6. Pass 5, fail 1.

Pass: doctor 12 of 12, version with no display or audio service,
display service, audio service, lavapipe CPU Vulkan device.
Fail: DXGI and WGC native capture in Wine, known from probe evidence.

Version child peak RSS was 39.1 MB. Display and audio services together
used about 78 MB PSS at 1024x600. Skipping them for CLI saves that memory.
Local package disk: runtime 817 MB, prefix 334 MB, apps 217 MB.
The public repo stays about 1.1 MB because Wine, prefix, and apps are not
committed.

## 1 GB RAM target

Use CLI mode when possible. Use one display only. Lower resolution.
Keep threads at 1. Start audio only when needed. Stop wineserver after tests.
Software GPU is lavapipe or llvmpipe on CPU. It is not a real GPU.
DXGI Desktop Duplication and WGC need real Windows or a future Wine
implementation. Real microphone and speaker need real audio hardware.
