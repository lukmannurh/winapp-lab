<div align="center">
  <h1>Capture, GPU, and Audio</h1>
  <p><strong>What works on a headless Linux machine, and what needs real Windows.</strong></p>
  <p><a href="../README.md">WinRun Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

## Scope

Checked 31 December 2026, updated 2 January 2027. This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

## DXGI and Windows Graphics Capture

No stock Wine, Wine Staging, Proton, CrossOver, or Bottles build found implements `IDXGIOutput1::DuplicateOutput` or the `Windows.Graphics.Capture.GraphicsCaptureItem` activation class.

In this lab, `DuplicateOutput` returns `E_NOTIMPL`. Graphics Capture activation returns class not registered.

DXVK and vkd3d-proton translate Direct3D rendering to Vulkan. They do not create desktop capture. A GPU alone does not create the Windows desktop compositor that both APIs read from.

A shim inside Wine could feed the Xvfb framebuffer into those
interfaces. It would need D3D11 texture interop, frame
synchronisation, resize handling, cursor handling, and multi-monitor
support. That is a large compatibility project. It is not included.

## Virtual duplication capture

`winrun vcapture` is the virtual alternative built for this lab. It
reads the Xvfb framebuffer with FFmpeg `x11grab`, one thread, one
frame held at a time, and writes one JSON line per frame: frame
number, present time in milliseconds, item width and height, dirty
rectangles against the previous frame, and accumulated frame count.
That is the test data Desktop Duplication frame info and a
Graphics Capture item give a test on Windows, supplied from the
Linux side instead.

Measured 1 January 2027 on the Muse machine, 1024x600 at 10 fps:
30 frames in 3.56 s, 3 changed frames. A 300x200 window changing
colour produced dirty rectangle `[100, 80, 300, 200]`, exactly the
window. Moving the window produced the correct bounding box.
Synthetic dirty-rectangle checks also passed.

This proves what the app drew on the virtual display and when it
changed. It does not prove DXGI, Graphics Capture, GPU texture
sharing, cursor composition, or real monitor behaviour.

## Capture fallback

Record the virtual display from the Linux side:

```bash
./winrun capture out.mp4 3
```

The command uses FFmpeg `x11grab`, 10 frames per second, and one encoder thread. It proves what the app drew on the virtual display. It does not prove DXGI or Windows Graphics Capture behaviour inside the app.

Output must end in `.mp4`, `.mkv`, or `.mov`, and the duration is
1 to 60 seconds. The Python launcher rejects another suffix before
the display starts. The native `wlab-capture` helper treats
`--help` and `-h` as a request: usage on stdout, exit code 0.

Since 2 January 2027 the capture loop syncs only the frame rows that
changed into its reference frame. Measured on the lab machine at
1366x768, capture CPU fell from about 0.37 s to about 0.26 s for the
same run. Stdout output is flushed every frame; a file reader that
waits for live data can receive the last rows only when the process
ends.

GDI `BitBlt` and `PrintWindow` are in-app fallbacks under Wine. GPU-composited content can return black through those paths. The probe in `harness/probe_capture.c` proved `BitBlt` succeeds at 1024x600 under Wine on 31 December 2026. The centre pixel was black because the virtual desktop was empty.

Run `./winrun probe` for a light capability matrix. It starts no display, audio, or Wine process.

## GPU alternatives

- **Mesa lavapipe:** software Vulkan on CPU. It works here with one thread by default. It is not a GPU and proves no GPU timing.
- **WineD3D with llvmpipe:** Direct3D rendering in software.
- **DXVK with lavapipe:** Direct3D rendering through software Vulkan when versions and features match.
- **gfxstream, Venus, and virtio-gpu 3D:** these need a host GPU and a device this machine does not have.
- **GitHub Actions Windows:** standard runners are real Windows without a GPU. The hosted Windows GPU runner is a paid larger runner for Team or Enterprise organisations.
- **Linux GPU services:** Linux compute cannot prove a Windows desktop capture API.
- **SwiftShader:** a software Vulkan and OpenGL ES rasterizer. Published server benchmarks put it behind llvmpipe on Linux, so lavapipe and llvmpipe stay the defaults here.
- **QEMU with virtio-gpu, Venus, or vgpu3d:** these forward guest graphics to a host GPU and need KVM. This machine has neither `/dev/kvm` nor a GPU. QEMU TCG emulation with a legal Windows evaluation image is possible in theory, but it is very slow and far above this lab's 512 MB RAM target.
- **Looking Glass, Sunshine, and OBS capture hooks:** these capture a real Windows desktop or a real GPU framebuffer. They do not create one on a GPU-less Linux machine.

No free, safe, automatable Windows GPU service was found for this lab.

## Virtual microphone and speaker

Start the audio service:

```bash
./winrun services audio
```

PipeWire, WirePlumber under a D-Bus session, and pipewire-pulse create a null sink named `war_speaker` and a virtual source named `war_mic`. The microphone is fed from the speaker monitor.

A 440 Hz tone played to the virtual speaker was recorded from the virtual microphone at -18.1 dB maximum volume. The service also sets `war_speaker` and `war_mic` as the default sink and source so Wine apps pick them up. These are virtual devices. They prove app audio paths, not a real microphone or speaker.
