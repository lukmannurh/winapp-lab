<div align="center">
  <h1>Capture, GPU, and Audio</h1>
  <p><strong>What works on a headless Linux machine, and what needs real Windows.</strong></p>
  <p><a href="../README.md">Windows App Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

## Scope

Checked 31 December 2026. This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

## DXGI and Windows Graphics Capture

No stock Wine, Wine Staging, Proton, CrossOver, or Bottles build found implements `IDXGIOutput1::DuplicateOutput` or the `Windows.Graphics.Capture.GraphicsCaptureItem` activation class.

In this lab, `DuplicateOutput` returns `E_NOTIMPL`. Graphics Capture activation returns class not registered.

DXVK and vkd3d-proton translate Direct3D rendering to Vulkan. They do not create desktop capture. A GPU alone does not create the Windows desktop compositor that both APIs read from.

A shim could feed the Xvfb framebuffer into those interfaces. It would need D3D11 texture interop, frame synchronisation, resize handling, cursor handling, and multi-monitor support. That is a large compatibility project. It is not included.

## Capture fallback

Record the virtual display from the Linux side:

```bash
./winrun capture out.mp4 3
```

The command uses FFmpeg `x11grab`, 10 frames per second, and one encoder thread. It proves what the app drew on the virtual display. It does not prove DXGI or Windows Graphics Capture behaviour inside the app.

GDI `BitBlt` and `PrintWindow` are in-app fallbacks under Wine. GPU-composited content can return black through those paths.

## GPU alternatives

- **Mesa lavapipe:** software Vulkan on CPU. It works here with one thread by default. It is not a GPU and proves no GPU timing.
- **WineD3D with llvmpipe:** Direct3D rendering in software.
- **DXVK with lavapipe:** Direct3D rendering through software Vulkan when versions and features match.
- **gfxstream, Venus, and virtio-gpu 3D:** these need a host GPU and a device this machine does not have.
- **GitHub Actions Windows:** standard runners are real Windows without a GPU. The hosted Windows GPU runner is a paid larger runner for Team or Enterprise organisations.
- **Linux GPU services:** Linux compute cannot prove a Windows desktop capture API.

No free, safe, automatable Windows GPU service was found for this lab.

## Virtual microphone and speaker

Start the audio service:

```bash
./winrun services audio
```

PipeWire, WirePlumber under a D-Bus session, and pipewire-pulse create a null sink named `war_speaker` and a virtual source named `war_mic`. The microphone is fed from the speaker monitor.

A 440 Hz tone played to the virtual speaker was recorded from the virtual microphone at -18.1 dB maximum volume. These are virtual devices. They prove app audio paths, not a real microphone or speaker.
