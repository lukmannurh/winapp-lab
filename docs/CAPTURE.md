# Capture, GPU, and audio alternatives

Checked 31 December 2026. This lab has only been tried on Muse, on
one Linux machine. It has not been proven on other machines, on real
Windows, or on physical hardware.

## DXGI Desktop Duplication and Windows Graphics Capture

No stock Wine, Wine Staging, Proton, CrossOver, or Bottles build found
implements `IDXGIOutput1::DuplicateOutput` or the
`Windows.Graphics.Capture.GraphicsCaptureItem` activation class. In
this lab the first returns `E_NOTIMPL` and the second returns class
not registered. DXVK and vkd3d-proton translate Direct3D rendering to
Vulkan; they do not create desktop capture. A GPU alone does not
create the Windows desktop compositor that both APIs read from.

A shim that feeds the Xvfb framebuffer into those interfaces is
possible in theory. It is a large compatibility project: D3D11
texture interop, frame synchronisation, resize, cursor, and
multi-monitor handling. It is not included. Building it for one test
lab would be over engineering.

## Fallback that works here

`./winrun capture out.mp4 [seconds]` records the virtual display from
the Linux side with FFmpeg `x11grab`, 10 frames per second, one
encoder thread. It proves what the app drew on the virtual display.
It does not prove DXGI or WGC behaviour inside the app. GDI `BitBlt`
and `PrintWindow` inside Wine are the in-app fallback; GPU-composited
content can come back black there.

## GPU alternatives

- Mesa lavapipe: software Vulkan on CPU. Works here, one thread by
  default in this lab. It is not a GPU and proves no GPU timing.
- WineD3D to llvmpipe, or DXVK to lavapipe when versions match:
  Direct3D rendering in software.
- gfxstream, Venus, and virtio-gpu 3D need a host GPU and a device
  this machine does not have. Their ICDs find no GPU here.
- GitHub Actions Windows runners are real Windows without a GPU on
  the standard labels. The hosted Windows GPU runner (Tesla T4) is a
  paid larger runner for Team or Enterprise organisations. There is
  no free, safe, automatable Windows GPU service found for this lab.
  Kaggle and Modal free GPU time is Linux compute, not a Windows
  desktop, so it cannot prove DXGI or WGC either.

## Virtual microphone and speaker

PipeWire provides both. `winrun services audio` starts PipeWire,
WirePlumber under a D-Bus session, and pipewire-pulse, then creates a
null sink `war_speaker` and a virtual source `war_mic` fed from the
speaker monitor. Audio played to the speaker can be recorded from the
microphone. Tone loopback was measured in this lab: a 440 Hz tone
played to the virtual speaker was recorded from the virtual
microphone at -18.1 dB maximum volume. These are virtual devices.
They prove app audio paths, not a real microphone or speaker.
