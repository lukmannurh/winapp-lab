<div align="center">
  <h1>Setup</h1>
  <p><strong>One command installs every requirement.</strong></p>
  <p><a href="../README.md">Windows App Lab</a> · <a href="ARCHITECTURE.md">Architecture</a> · <a href="CAPTURE.md">Capture</a> · <a href="EVIDENCE.md">Evidence</a> · <a href="LOW-RESOURCE.md">Low-Resource</a></p>
</div>

## Scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

## One command

```bash
git clone https://github.com/lukmannurh/winapp-lab.git
cd winapp-lab
./setup.sh
```

`./winrun setup` runs the same setup.

## What setup does

| Step | Action | Skipped when |
| --- | --- | --- |
| Bootstrap | Install Python 3 and CA certificates | Python 3 is present |
| System tools | Install missing Xvfb, FFmpeg, xdotool, PipeWire, WirePlumber, pipewire-pulse, Mesa lavapipe, and helpers with apt, dnf, pacman, apk, or zypper | Every tool is present |
| Wine | Download the pinned portable build, about 98 MB, from the official Kron4ek Wine-Builds release | `runtime/wine/bin/wine` exists |
| Verify | Check the archive SHA-256 before extraction; a mismatch stops setup | Never |
| Extract | Extract to `runtime/wine`, then delete the archive | Never |
| Prefix | Create the isolated prefix with `wineboot`, remove the `z:` drive mapping | `prefix/system.reg` exists |
| Doctor | Run `./winrun doctor` and report every check | Never |

Root or sudo is used only to install missing system packages. Recommended package extras stay off where the package manager supports it, to save disk.

No large binary is stored in the repository. Wine, the prefix, test apps, and reports stay local and out of git.

## Options

```bash
./setup.sh --check        # report what is missing, change nothing
./setup.sh --skip-system  # do not install system packages
./setup.sh --system-wine  # link Wine from PATH instead of downloading
./setup.sh --keep-tar     # keep the downloaded Wine archive
./setup.sh --force        # continue with low free disk
```

## Requirements and limits

- Linux on x86_64 for the pinned Wine build, glibc 2.27 or newer.
- About 1 GB free disk for Wine and the prefix.
- On ARM or another architecture, install Wine from the distribution and run `./setup.sh --system-wine`.
- On Fedora, FFmpeg comes from the RPM Fusion repository. Setup reports the failure instead of adding third-party repositories.
- Wine is not Windows. Setup success proves the Wine and substitute-service path only. Real GPU, microphone, speaker, DXGI Desktop Duplication, and Windows Graphics Capture still need real Windows hardware.
