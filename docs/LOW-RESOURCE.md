<div align="center">
  <h1>Low-Resource Profile</h1>
  <p><strong>Light defaults for small Linux machines and agents.</strong></p>
  <p><a href="../README.md">WinRun Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="CAPTURE.md">Capture</a> · <a href="EVIDENCE.md">Evidence</a></p>
</div>

## Scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Context: the figures below are the test environment on Linux. WinRun Lab does not install Windows. These figures are not an app requirement. The app under test needs its own RAM and disk on top.

The target is a Linux machine without a GPU, with about 512 MB RAM for light apps, limited CPU, and limited disk. That target has not been proven on a real 512 MB machine. Large apps need their own RAM on top: Blender peaked at about 0.7 GB RSS for a background render here.

## Defaults

- CLI commands `--version`, `--help`, and `-h` start no display and no audio.
- Audio starts only for record, self-check, encode, or explicit `--audio`.
- Software rendering uses one thread by default.
- Display resolution can be lowered with `WINAPP_RESOLUTION=1024x600`.
- Xvfb does not listen on TCP.
- Wine debug output stays off.
- Apps run at normal priority. Set `WINAPP_NICE=19` to be polite on a shared machine.
- The launcher is Rust when setup could build it: `winrun --help` about 7 ms against about 68 ms for the Python fallback, measured 1 Jan 2027. A later run on 2 Jan 2027 measured about 0.75 ms against about 38 ms, median of 15 runs on another VM; see the README speed section for that host. Audio setup is skipped when a marker newer than the Pulse socket proves a previous run already created the virtual devices.
- Setup skips Wine C headers, man pages, and static `.a` libraries, about 172 MB no test app loads.
- Setup hardlinks the prefix DLL copies to the identical runtime files. Measured 1 Jan 2027: 754 files, 305 MB saved, hash-identical before linking.
- `./setup.sh --slim` also drops the 32-bit DLL set (about 294 MB) for 64-bit apps only.
- Wine sync uses fsync by default on kernels 5.16 and newer, esync only with a high file-descriptor limit, server sync otherwise. `WINAPP_SYNC=off` forces server sync. The Vulkan compat layer loads only for GUI runs.
- Setup trims an older portable runtime in place: headers, man pages,
  static `.a` libraries, and Wine build tools. Measured 2 Jan 2027:
  178 MB reclaimable on the lab runtime. System Wine is never touched.
- Warm runs check one marker pid instead of spawning `wineserver -p`
  and scanning all of `/proc`. A stale marker falls back to the full
  path, so the worst case is one cold start.
- Capture compares colour only (ffmpeg forces alpha 255, so alpha
  alone is never dirty) and fills alpha once for a raw dump. Static
  150-frame capture CPU at 1366x768: about 0.11 s before, about
  0.06 s after, measured 2 Jan 2027.
- Xvfb runs with `-noreset`, so the virtual display keeps its state
  between trials instead of resetting on last-client disconnect.
- Setup strips unneeded symbols from Wine ELF files when `strip` is present: 47 files, about 1.5 MB saved, measured 1 Jan 2027. PE DLLs are left alone.
- `winemenubuilder.exe` is disabled; no menu-builder process runs for a test prefix.

## Measured results

Measured 31 December 2026 to 1 January 2027.

| Item | Result |
| --- | --- |
| Counted scenarios | 6 |
| Pass | 5 |
| Fail | 1 |
| Doctor | 12 of 12 |
| Version child peak RSS | 39.1 MB |
| Wine process tree, GUI app | About 25 MB PSS |
| Xvfb at 1024x600 | 35 to 51 MB PSS |
| Display and audio services | About 78 MB PSS at 1024x600 |
| Wine disk, trimmed | About 645 MB (817 MB before trim) |
| Prefix disk after dedupe | About 29 MB extra (334 MB before, 305 MB hardlinked) |
| Installed total, default | About 673 MB, against about 1.15 GB plain Wine measured |
| Installed total, `--slim` | About 379 MB, 64-bit apps only |
| Public repository | About 1.1 MB |

The public repository stays small because Wine, the prefix, and test apps are not committed.

## Small-machine use

Use CLI mode when possible. Use one display. Lower the resolution. Keep `WINAPP_THREADS=1`. Start audio only when needed. Stop the Wine server after tests.

```bash
WINAPP_RESOLUTION=1024x600 WINAPP_THREADS=1 ./winrun run /path/to/App.exe
./winrun stop
```

Software graphics use lavapipe or llvmpipe on CPU. They are not a real GPU. DXGI Desktop Duplication and Windows Graphics Capture need real Windows or a future Wine implementation. A real microphone and speaker need real audio hardware.
