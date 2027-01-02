<div align="center">
  <h1>Evidence</h1>
  <p><strong>Counted results from one Linux machine.</strong></p>
  <p><a href="../README.md">WinRun Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="CAPTURE.md">Capture</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

## Test machine

Measured 31 December 2026 in Muse on one Linux machine with 1.5 shared CPU and 8 GB RAM. The machine had no `/dev/snd`, `/dev/dri`, `/dev/kvm`, or `/dev/vfio`.

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Context: measured figures are the Linux test environment and the app workload named in each row. WinRun Lab does not install Windows. Published figures for a Windows PC are the app publisher's requirements, not a measurement here and not an operating-system install specification.

## Counted scenarios

| Batch | Scenarios | Pass | Fail | Untestable |
| --- | ---: | ---: | ---: | ---: |
| Service and capture alternatives | 16 | 9 | 4 | 3 |
| Capture and audio follow-up | 5 | 5 | 0 | 0 |
| Low-resource profile | 6 | 5 | 1 | 0 |
| Alternatives follow-up | 8 | 6 | 2 | 0 |

## Passing evidence

- Package doctor: 12 of 12 checks passed.
- Mesa lavapipe exposed a software Vulkan device.
- PipeWire registered a virtual speaker and microphone.
- A 440 Hz tone played to the virtual speaker was recorded from the virtual microphone.
- A Media Foundation MPEG4 sink was created with two streams.
- Four app scenarios passed: version, self-check, list monitors, and H.264 plus AAC encode with 90 frames and no drops.
- FFmpeg `x11grab` recorded the virtual display.
- `winrun capture` recorded 20 frames at 1024x600.
- An out-of-range capture duration was rejected.
- `winrun probe` printed a 13-row capability matrix and started no service.
- GDI `BitBlt` succeeded at 1024x600 under Wine. The centre pixel was black on the empty virtual desktop.
- Virtual audio became the default sink and source. A 440 Hz loopback tone recorded at -18.1 dB maximum volume.
- `winrun capture` recorded 10 frames at 1024x600 in one second.
- Prefix dedupe, 1 Jan 2027: 754 prefix files hash-identical to the runtime, hardlinked, 305 MB saved. Runtime plus prefix unique disk fell from 1,150 MB to 843 MB before the header and static-library trim; with that trim the installed total is about 673 MB, and about 379 MB with `--slim`.
- GUI Notepad++ tree measured about 25 MB PSS for Wine plus 35 to 51 MB PSS for Xvfb at 1024x600.

## Failing evidence

- gfxstream and virtio Vulkan ICDs found no GPU.
- DXGI `DuplicateOutput` returned `E_NOTIMPL` in Wine.
- Windows Graphics Capture activation returned class not registered in Wine.

## Untestable on this machine

- QEMU hardware virtualisation. QEMU was not installed and the CPU exposed no vmx or svm flag.
- ALSA loopback. The required modules were absent.
- Real sound, GPU, and KVM devices. The device nodes were absent.

QEMU TCG without KVM, Venus, gfxstream, DXVK, and VKD3D do not create native Windows capture proof on this machine. DXVK and VKD3D translate rendering, not capture.

## Launcher tests, 2 January 2027

Counted on the lab machine after the 2 January merges: 49 Python
tests pass and 82 Rust tests pass, with no Wine, display, or network
needed for either suite. CI on `main` runs the same suites in the
`launcher` job, plus `secret-scan` and `release-build`. These counts
prove launcher logic only. They do not prove a Windows app, real
Windows, or physical hardware.

## Evidence classes

Keep these classes separate in every report:

1. Proven in Wine.
2. Proven with a substitute service.
3. Inferred from code.
4. Needs real Windows hardware.
