<div align="center">
  <h1>Wine Patches</h1>
  <p><strong>Small local patches built from Wine source.</strong></p>
  <p><a href="../README.md">WinRun Lab</a> · <a href="../docs/ARCHITECTURE.md">Architecture</a> · <a href="../docs/EVIDENCE.md">Evidence</a></p>
</div>

## Patches

The patches were built from Wine 12.0-rc2 source with MinGW. Each folder holds the changed sources and its build script.

| Folder | Purpose |
| --- | --- |
| `mfreadwrite-patch/` | Sink writer finalize, local AAC encoder, FFmpeg mux |
| `winhttp-patch/` | `AUTOMATIC_PROXY` handling in `WinHttpOpen` |
| `explorer-patch/` | Tray balloon timing and text rendering |

The Media Foundation patch proves the app encoder path with a substitute mux. It does not prove the Windows Media Foundation mux.

## Build notes

Build each patch from the matching Wine source version. Keep the change limited to the folder that owns it. Test the patched DLL or executable in the lab prefix before use.

Do not copy Microsoft DLLs from random DLL sites.

## Scope

This project has only been tried in Muse on one Linux machine. It has not been proven on other machines, on real Windows, or on physical hardware.

Build and test the patches on your own machine before relying on them.

## License

These sources are derived from Wine and remain under the GNU Lesser General Public License version 2.1 or later, the same license as Wine. The MIT license in [../LICENSE](../LICENSE) covers the original WinRun Lab code and does not relicense these files. Wine source and license text: https://www.winehq.org/
