<div align="center">
  <h1>Low-Resource Profile</h1>
  <p><strong>Light defaults for small Linux machines and agents.</strong></p>
  <p><a href="../README.md">Windows App Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="CAPTURE.md">Capture</a> · <a href="EVIDENCE.md">Evidence</a></p>
</div>

## Scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

The target is a Linux machine without a GPU, with about 1 GB RAM, limited CPU, and limited disk. That target has not been proven on a real 1 GB machine.

## Defaults

- CLI commands `--version`, `--help`, and `-h` start no display and no audio.
- Audio starts only for record, self-check, encode, or explicit `--audio`.
- Software rendering uses one thread by default.
- Display resolution can be lowered with `WINAPP_RESOLUTION=1024x600`.
- Xvfb does not listen on TCP.
- Wine debug output stays off.
- Apps run with `nice -n 19`.

## Measured results

Measured 31 December 2026.

| Item | Result |
| --- | --- |
| Counted scenarios | 6 |
| Pass | 5 |
| Fail | 1 |
| Doctor | 12 of 12 |
| Version child peak RSS | 39.1 MB |
| Display and audio services | About 78 MB PSS at 1024x600 |
| Local runtime disk | 817 MB |
| Local prefix disk | 334 MB |
| Local apps disk | 217 MB |
| Public repository | About 1.1 MB |

The public repository stays small because Wine, the prefix, and test apps are not committed.

## Small-machine use

Use CLI mode when possible. Use one display. Lower the resolution. Keep `WINAPP_THREADS=1`. Start audio only when needed. Stop the Wine server after tests.

```bash
WINAPP_RESOLUTION=1024x600 WINAPP_THREADS=1 ./winrun run /path/to/App.exe
./winrun stop
```

Software graphics use lavapipe or llvmpipe on CPU. They are not a real GPU. DXGI Desktop Duplication and Windows Graphics Capture need real Windows or a future Wine implementation. A real microphone and speaker need real audio hardware.
