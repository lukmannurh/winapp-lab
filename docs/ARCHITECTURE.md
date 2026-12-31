# Architecture

Windows App Lab has one entry point, `winrun`. It starts the services a
headless Linux machine lacks, then runs the Windows app in an isolated
Wine prefix.

```text
winrun
  doctor    checks Wine, tools, and host devices
  run       starts display and audio, then runs the app with Wine
  services  starts virtual audio or display on demand
  stop      stops the Wine server for the prefix

services
  Xvfb or Xorg dummy     virtual display, optional second monitor
  PipeWire               virtual speaker and microphone
  lavapipe               software Vulkan device
  proxy bridge           local CONNECT bridge for WinHttp
  tray host              XEmbed tray for balloon messages

patches, built locally from Wine source
  mfreadwrite   sink writer finalize, AAC encoder, FFmpeg mux
  winhttp       AUTOMATIC_PROXY handling
  explorer      tray balloon timing and text
```

## Evidence limits

This lab has only been tried on Muse, on one Linux machine. It has not
been proven on other machines, on real Windows, or on physical hardware.
Wine results prove Wine behaviour. Substitute services prove the flow
with that substitute. Real microphone, speaker, GPU capture, Windows
Media Foundation, persistent per-monitor DPI, and laptop performance
need real Windows hardware.
