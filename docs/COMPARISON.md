<div align="center">
  <p><a href="../README.md">WinRun Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-resource profile</a></p>
</div>

# How WinRun Lab compares

Checked on GitHub on 1 January 2027. Star counts move; the point is
what each project is for. WinRun Lab is not a replacement for any of
them. It fills one gap: counted test evidence for a Windows desktop
app on a Linux agent machine, VPS, or server with no display, no
sound card, and no GPU, without Docker and without a Windows licence.

| Project | Stars, 1 Jan 2027 | What it does well | Where WinRun Lab differs |
| --- | ---: | --- | --- |
| [WinApps](https://github.com/winapps-org/winapps) | 16,289 | Runs real Windows in a VM and shows its apps as native Linux windows | No VM, no Windows install, no licence. Wine plus virtual test services, about 673 MB installed |
| [Bottles](https://github.com/bottlesdevs/Bottles) | 9,192 | Friendly GUI to manage Wine prefixes, runners, and games | Headless and agent-first: CLI, JSON doctor and probe, screenshots, frame JSON, counted scenarios |
| [Lutris](https://github.com/lutris/lutris) | 10,510 | Game library and installers for many runners | Built for testing one desktop app and proving what it did, not for playing games |
| [WineBot](https://github.com/SemperSupra/WineBot) | 1 | Container harness, headless and interactive modes, noVNC automation | No container needed. Lazy services start only when a test needs them; virtual audio loopback and a Vulkan compat layer are included |
| [docker-wine-headless](https://github.com/benjymous/docker-wine-headless) | 8 | Small Docker image: Wine32 plus Xvfb for headless tests | One-command setup on the host, 64-bit apps, virtual display and audio, capture with dirty rectangles, doctor and probe |
| Plain Wine | n/a | The base everything here stands on | Same base plus the missing test services: display, audio, capture, evidence, about 673 MB against about 1.15 GB measured |

Name note: this project was renamed from `winapp-lab` to
`winrun-lab` on 1 January 2027. WinApps, Microsoft WinAppDriver, and
Microsoft winappCli already own the "winapp" name in search results.
The command was always `winrun`, so the repository now matches it.
Environment variables keep their `WINAPP_` prefix for compatibility.

Choose WinApps when you need real Windows. Choose Bottles or Lutris
to run apps and games day to day. Choose WinRun Lab when an agent or
a CI job on Linux must run a Windows desktop app and return evidence:
exit codes, screenshots, frame data, and a pass or fail count.
