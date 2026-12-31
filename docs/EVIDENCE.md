# Evidence

Measured 31 December 2026 on Muse, one Linux machine, 1.5 shared CPU,
8 GB RAM, no `/dev/snd`, `/dev/dri`, `/dev/kvm`, or `/dev/vfio`.

Counted scenarios: 16. Pass 9, fail 4, untestable 3.

Pass: package doctor 12 of 12, lavapipe software Vulkan, virtual speaker
and microphone registration, virtual audio tone loopback with WirePlumber
under a D-Bus session, Media Foundation MPEG4 sink creation, and four
app scenarios: version, self-check, list monitors, and H.264 plus AAC
encode with 90 frames and no drops.

Fail: gfxstream and virtio Vulkan ICDs find no GPU, DXGI
`DuplicateOutput` returns `E_NOTIMPL` in Wine, and Windows Graphics
Capture activation returns class not registered in Wine.

Untestable here: QEMU is not installed and the CPU exposes no vmx or svm,
ALSA loopback modules are absent, and there is no sound card, GPU, or
KVM device. QEMU TCG without KVM, Venus, gfxstream, DXVK, and VKD3D do
not create native capture proof on this machine. DXVK and VKD3D translate
rendering, not capture.

## Evidence limits

This lab has only been tried on Muse, on one Linux machine. It has not
been proven on other machines, on real Windows, or on physical hardware.
Real microphone, speaker, GPU capture, Windows Media Foundation,
persistent per-monitor DPI, and laptop performance need real Windows
hardware.

Alternatives checked later on 31 December 2026, five scenarios, five
pass after one fix: FFmpeg x11grab recorded the virtual display,
a 440 Hz tone played to the virtual speaker was recorded from the
virtual microphone at -18.1 dB maximum volume, `winrun capture`
recorded 20 frames at 1024x600 after reading the real display size
from xdpyinfo instead of the config value, and an out-of-range
duration was rejected. No Wine fork, shim, or cloud service found
provides DXGI Desktop Duplication, Windows Graphics Capture, or a
free Windows GPU. See docs/CAPTURE.md.
