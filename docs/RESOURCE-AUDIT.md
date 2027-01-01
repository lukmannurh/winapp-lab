# Resource audit: capture path

This note records what the harness spends on RAM, CPU, and disk. It also
records which part this change fixes and which part no rewrite can fix.

Method: numbers below come from this repository on Ubuntu 24.04, 2 vCPU,
Xvfb, and the Wine build that `setup.py` downloads. Each command ran on
the same idle desktop. No number is an estimate.

## 1. Capture cost, 1366x768, 300 frames at 30 fps

Both rows ran through `./winrun vcapture --frames 300 --fps 30`.

| Path | Wall | CPU user+sys | Peak RSS |
| --- | --- | --- | --- |
| ffmpeg x11grab through `services/vcapture` | 10.13 s | 2.65 s | 90.7 MB |
| `services/wlab-capture` (Rust, MIT-SHM) | 10.09 s | 0.22 s | 16.3 MB |

The Rust peak comes from `winrun` itself, which is Python. The capture
binary alone peaks at 7.5 MB. CPU drops 92 percent and peak RAM drops
82 percent.

At 1024x600 on a static screen, 300 frames:

| Path | CPU | RSS |
| --- | --- | --- |
| `services/vcapture.py` (ffmpeg pipe) | 1.57 s | 77.1 MB |
| `services/vcapture.c` (ffmpeg pipe) | 1.52 s | 71.6 MB |
| `services/wlab-capture` | 0.11 s | 7.5 MB |

Why: the old path moves every frame twice. The X server copies the
framebuffer into ffmpeg, then ffmpeg writes it to a pipe, then Python
reads it. The new path maps one shared memory segment. The X server
copies each frame into this process, and the compare runs on that buffer.

## 2. Byte equality with ffmpeg

`services/capture-rs/verify.sh` captures one frame twice and compares
the bytes. The first frame is byte-identical to
`ffmpeg -f x11grab -pix_fmt bgra -draw_mouse 0`. SHA-256 matched on the
full 800x600 and 1024x600 frames.

One trap: `ffmpeg` writes alpha 255 for every pixel, and Xvfb leaves the
alpha byte at 0. Before the fill, 393,534 of 614,400 alpha bytes differed,
while every BGR byte matched. The helper now fills alpha 255 unless
`--keep-alpha` is passed. Any future capture path must do the same, or
downstream code sees transparent frames.

Second trap: the first frame must report the full item as dirty.
`services/vcapture.py` does that, because it has no previous frame. An
early build of the helper reported an empty list and looked "quiet" for
one frame. Fixed; `verify.sh` fails if it comes back.

Third trap: `XShmGetImage` returns `BadMatch` when the requested image is
larger than the drawable, and the Xlib error handler then kills the
process. BadMatch is not catchable from Rust. The helper now reads the
root geometry with `XGetGeometry`, and exits 4 with a plain message when
the request is too large. `winrun` falls back to the ffmpeg path on exit
3 (no MIT-SHM) and exit 4 (size mismatch).

## 3. Disk

Measured after `python3 setup.py --skip-system --keep-tar`:

| Item | Size |
| --- | --- |
| `runtime/wine` | 643 MB |
| `prefix` (unique blocks) | 32 MB |
| `.setup-cache` (tar kept by `--keep-tar`) | 94 MB |
| Repository without runtime | 1.7 MB |
| Rust helper binary | 0.33 MB |

The prefix holds 1,812 hardlinked files. Dedupe saves 590 MB. Without
the kept tar, the tree is about 676 MB.

Conclusion, stated plainly: a rewrite cannot make this project small.
Wine is 95 percent of the disk. The Rust helper adds 0.33 MB, which is
0.05 percent of the tree. Disk reductions must come from `--slim`, from
deleting `.setup-cache`, and from dropping Wine components that a given
app never loads. Those options are not measured here.

Build artifacts are removed after the copy. A cargo build of this crate
leaves 0.4 MB of `target/`, and `setup.py` deletes it.

## 4. Process costs outside capture

| Process | RAM | CPU |
| --- | --- | --- |
| `winrun` (Python CLI) per call | 16.3 MB | 0.03 s |
| Wine session with notepad.exe | 57 MB | 0.04 s per 5 s idle |

`winrun` is Python and starts for every command. Moving it to Rust would
save about 15 MB per invocation. That is a separate change and is not
part of this pull request.

## 5. What damage tracking cannot do here

The helper has no damage mode in this change. Reason, from measurement:
`XDamage` on the root window does not report drawing inside child
windows. Moving `xeyes` for 5 s produced 0 damage events on the root.
`xsetroot -solid` changes on the root produced events. A real Wine app
draws into its own window, so root damage would stay silent and the
capture would miss frames.

A correct damage path needs the app window, not the root: `Composite`
redirect of that window plus `XDamageCreate` on it. That is measurable
work and a separate change. Until it is measured, the fixed-rate path
stays, and this note makes no claim about it.

## 6. Limits of these numbers

- The app under test was `notepad.exe` from the Wine tree. A heavier app
  changes the total, mostly through `llvmpipe`, which renders in software
  on this host.
- The host has no GPU. GPU numbers would differ.
- The comparison measures capture and frame diff only. `winrun record`
  still uses ffmpeg with `libx264` and is unchanged.
