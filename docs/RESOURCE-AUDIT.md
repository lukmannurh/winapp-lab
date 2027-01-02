# Resource audit: capture path

Numbers from this repository on the lab Linux machine, Xvfb, no GPU.
Each command ran on the same host. No number is an estimate.

## Capture cost, 1366x768, 300 frames at 30 fps

| Path | Wall | CPU user+sys | Peak RSS |
| --- | --- | --- | --- |
| ffmpeg x11grab through `services/vcapture` | 10.13 s | 2.65 s | 90.7 MB |
| `services/wlab-capture` (Rust, MIT-SHM) | 10.09 s | 0.22 s | 7.5 MB |

At 1024x600 on a static screen, 300 frames: `services/vcapture.py`
1.57 s CPU and 77.1 MB, `services/vcapture.c` 1.52 s and 71.6 MB,
`services/wlab-capture` 0.11 s and 7.5 MB.

Why: the ffmpeg path moves every frame twice, X server to ffmpeg and
ffmpeg to a pipe. The Rust helper maps one shared memory segment. The
X server copies each frame into the helper, and the dirty-rect compare
runs on that buffer. `winrun vcapture` execs into the helper, so the
Python launcher does not stay in RAM during capture.

## Byte equality with ffmpeg

`services/capture-rs/verify.sh` captures one frame both ways and
compares bytes. The first frame is byte-identical to
`ffmpeg -f x11grab -pix_fmt bgra -draw_mouse 0`.

Traps this path must keep handling:

- ffmpeg writes alpha 255 for every pixel. Xvfb leaves alpha at 0.
  The helper fills alpha 255 unless `--keep-alpha` is passed.
- The first frame reports the full item as dirty, same as
  `services/vcapture.py`.
- `XShmGetImage` fails when the image is larger than the drawable.
  The helper reads the root geometry first and exits 4 with a plain
  message. Exit 3 means MIT-SHM is missing. With
  `WINAPP_CAPTURE_FALLBACK=1`, `winrun` then uses the ffmpeg path.

## Disk

Wine is most of the tree: about 673 MB installed, about 379 MB with
`--slim`. The Rust helper binary adds 0.33 MB. Setup deletes the cargo
build directory after copying the binary. No cargo means no helper and
the ffmpeg path stays. Nothing is installed for this.

## Launcher cost

Measured 1 January 2027, median of interleaved runs. `winrun
--help`: about 7 ms wall and CPU through the Rust launcher, about
68 ms through the Python fallback. A later run on 2 January 2027
measured about 0.75 ms against about 38 ms, median of 15 runs on
another VM; the README speed section names that host. The capture
loop also changed on 2 January 2027: it syncs only changed frame
rows into the reference frame, and capture CPU at 1366x768 fell
from about 0.37 s to about 0.26 s for the same run on the lab
machine. A small CLI app
(`hostname.exe`) through the full run path: median CPU 0.031 s in
plain Wine, 0.034 s in the lab with the Rust launcher, 0.092 s in
the lab with the Python launcher. The Python gap was interpreter
startup, not the virtual services: Xvfb and PipeWire are native
daemons that idle near zero CPU, and the proxy bridge and capture
helper run from the Rust binary. Long commands exec into Wine or
the capture helper, so the launcher holds no RAM while the app
runs.

Wine synchronisation defaults to fsync on kernels 5.16 and newer
(`WINAPP_SYNC=off` forces server sync). The Vulkan compat layer
loads only for GUI runs; background and CLI runs skip it.

## 2 January 2027 upgrade pass

- Capture: alpha is masked in the dirty compare and filled only for a
  raw dump. The old per-frame alpha fill touched the whole 4.2 MB
  frame at 1366x768. Static screen, 150 frames at 30 fps, interleaved
  old/new: CPU about 0.114/0.106 s before, about 0.058/0.065 s after,
  peak RSS unchanged at about 11.3 MB.
- Warm run: a marker pid proves persistence was already asserted, so
  the launcher skips the `wineserver -p` spawn and the full `/proc`
  scan. Interleaved `hostname.exe` medians on the same resident
  server: WinRun about 24.0 ms, plain Wine about 21.0 ms. Before the
  marker the same comparison showed about 5.8 ms overhead.
- Disk: setup trims older portable runtimes in place (headers, man
  pages, `.a` files, build tools). `setup --check` on the lab runtime
  reported 178 MB reclaimable. Fresh extracts now also skip the
  build tools, about 2 MB.
- Xvfb starts with `-noreset`.

## Damage tracking

`XDamage` on the root window does not report drawing inside child
windows: moving `xeyes` for 5 s gave 0 events on the root, while
`xsetroot -solid` gave events. So `--damage` targets the app window:
Composite redirect plus `XDamageCreate` on the largest child window,
`XDamageSubtract` after each drain, one heartbeat frame per second on
a static screen. Measured 1 January 2027 with a 300x200 window
redrawing every 250 ms: frames arrived on each redraw with dirty rect
exactly `[10, 10, 300, 200]`. On a static screen, 3 frames took
1.13 s instead of capturing at 30 fps. Default stays fixed rate.
No app window or no Damage/Composite extension exits 5.
