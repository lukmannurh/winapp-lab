# WinRun Lab for agents

You are on Linux with no Windows, display, sound card, or GPU.
WinRun Lab runs a Windows desktop app through Wine and returns
evidence you can count.

## Fast path

```bash
./setup.sh
./winrun doctor --json
./winrun probe --json
./winrun run /path/to/App.exe
./winrun vcapture --frames 30 --fps 10 --out frames.jsonl
./winrun stop
```

## Rules

- One `setup` or `run` owns the session at a time. `capture`,
  `vcapture`, and `services` join the live session. A second `run`
  needs `WINRUN_PARALLEL=1`, and then both sessions share the display,
  the proxy port, and the prefix.
- Read `doctor --json` and `probe --json` before claiming a
  capability. `ABSENT` and `WINE-NO` rows are facts, not bugs to hide.
- Count scenarios. Record pass, fail, and untestable with a reason.
  A live process alone is not a pass; keep the screenshot or frame
  data that proves the app drew what you claim.
- Virtual display, virtual audio, lavapipe, and vcapture prove Wine
  and substitute-service behaviour. They do not prove real Windows,
  a real GPU, DXGI Desktop Duplication, Windows Graphics Capture,
  or a real microphone and speaker.
- Keep it light: CLI mode when possible, `--no-display` for
  background work, one render thread, audio only when needed.
- Never run an untrusted binary. Wine is not a sandbox.
- `capture` output ends in `.mp4`, `.mkv`, or `.mov`, for 1 to 60
  seconds. A command that starts the display server stops it; a
  display that was already running is left alone.
