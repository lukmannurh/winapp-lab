# Wine patches

Local patches built from Wine 12.0-rc2 source with MinGW. Each folder
holds the changed sources and its build script.

- `mfreadwrite-patch/` sink writer finalize, a local AAC encoder, and an
  FFmpeg mux at finalize. Proves the app encoder path with a substitute
  mux. It does not prove the Windows Media Foundation mux.
- `winhttp-patch/` WinHttpOpen treats AUTOMATIC_PROXY like
  DEFAULT_PROXY, so the configured proxy is actually used.
- `explorer-patch/` tray balloon shows without the two second delay and
  survives icon deletion, so balloon text renders.

These sources are derived from Wine and stay under LGPL-2.1 or later.

## Evidence limits

These patches have only been tried on Muse, on one Linux machine. They
have not been proven on other machines, on real Windows, or on physical
hardware. Build and test them on your own machine before relying on them.
