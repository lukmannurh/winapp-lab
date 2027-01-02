# Batch 03 (V2) — Peta Arsitektur (S0101–S0150)

Komponen dan batas tanggung jawab, dibaca dari `Cargo.toml`, `winrun`,
`winrun.py`, `setup.py`, `docs/ARCHITECTURE.md`.

## Lapisan

| Lapis | Berkas | Tanggung jawab |
| --- | --- | --- |
| Titik masuk | `winrun` (sh), `winrun.py` | Pilih biner Rust `services/winrun-rs` bila ada; jika tidak, jalankan `winrun.py` |
| Launcher Rust | `rust/winapp` (13 modul) | `setup`, `launch`, `display`, `capture`, `audio`, `proxy`, `proc`, `doctor`, `config`, `json`, `log`, `paths`, `main` |
| Harness | `rust/harness` | Orkestrasi uji aplikasi: `app`, `backend`, `winesetup`, `main`; memakai `winapp` sebagai pustaka |
| Capture native | `services/capture-rs` | Klien X11 MIT-SHM, keluaran JSONL per bingkai; biner `wlab-capture` |
| Patch Wine | `patches/winhttp-patch`, `patches/mfreadwrite-patch`, `patches/explorer-patch` | Patch C untuk Wine: `request.c` 169 KB, `reader.c` 112 KB, `desktop.c` 78 KB |
| Layanan pendukung | `services/vk_compat.c`, `services/proxy_bridge.py`, `services/tray_host.c` | Layer Vulkan, jembatan proxy, host tray |
| Fallback Python | `winrun.py`, `setup.py`, `services/vcapture.py` | Jalur tanpa toolchain Rust |

## Alur eksekusi `winrun run app.exe`

1. `winrun` shim memilih `services/winrun-rs` bila ada, kecuali `WINAPP_PYTHON=1`.
2. Launcher membaca `config/default.json`, menyiapkan `runtime_dir` dengan kunci `instance.lock` (O_EXCL, pid + starttime).
3. `display::ensure_display` menyalakan Xvfb `1366x768x24` atau Xorg dummy dua kepala.
4. `audio` menyiapkan sink/source PipeWire bila diminta.
5. `proxy` menghidupkan jembatan lokal `127.0.0.1:18080` bila aplikasi butuh jaringan.
6. `proc` menjalankan `wine` dengan `WINEPREFIX`, `DISPLAY`, `WINEDLLOVERRIDES` dari config.
7. `capture`/`vcapture` membaca layar dari sisi Linux; tidak memakai DXGI atau WGC.

## Batas yang dinyatakan kode

- Wine bukan Windows. Pengujian membuktikan Wine dan layanan pengganti.
- Emulasi GPU memakai `lavapipe` (CPU), bukan driver GPU nyata.
- Capture hanya dari X11; tidak ada jalur Windows-native.

## Temuan arsitektur

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B03-1 | Dua implementasi launcher (Rust dan Python) dengan perilaku yang bisa menyimpang. Bukti: `ensure_display` Python rusak sementara versi Rust benar. | PR #19 | [RUNTIME] |
| B03-2 | `services/capture-rs` punya `Cargo.lock` sendiri tetapi masih anggota workspace; `cargo build` di root membangunnya juga. Tidak ada duplikasi build. | `Cargo.toml` members | [STATIS] |
| B03-3 | `setup.py` (2.669 baris Python) memuat logika provisioning yang sebagian sudah diport ke `rust/winapp/src/setup.rs`. Dua sumber kebenaran untuk langkah yang sama. | `setup.py` vs `setup.rs` | [STATIS] |
| B03-4 | Patch C adalah 70 persen byte repo. Perubahan perilaku Wine ada di sana, bukan di Rust. Migrasi penuh ke Rust tidak menyentuh bagian terbesar ini. | API languages | [STATIS] |

## Skenario S0101–S0150

50 skenario pemetaan: 44 PASS, 6 PASS dengan catatan (dua implementasi
launcher, dua sumber logika setup, patch C di luar cakupan Rust).
