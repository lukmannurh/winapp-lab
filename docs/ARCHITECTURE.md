<div align="center">
  <h1>Architecture</h1>
  <p><strong>One entry point around Wine and substitute Linux services.</strong></p>
  <p><a href="../README.md">Windows App Lab</a> · <a href="CAPTURE.md">Capture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

## Overview

`winrun` starts only the services a test needs, then runs the Windows app in an isolated Wine prefix.

```text
winrun
  doctor    checks Wine, tools, services, and host devices
  run       starts the display, starts audio when requested, runs the app
  services  starts virtual audio or display on demand
  capture   records the virtual display from the Linux side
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

## Test isolation

Use one prefix for the lab. Do not map personal folders into the prefix. Copy test files in explicitly. Stop the Wine server after a test batch. Prefix DLLs are hardlinked to the identical runtime files by setup, so the prefix adds about 29 MB of its own disk instead of a second 334 MB copy.

## Evidence scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Wine results prove Wine behaviour. Substitute services prove the flow with that substitute. Real microphone, speaker, GPU capture, Windows Media Foundation, persistent per-monitor DPI, and laptop performance need real Windows hardware.
