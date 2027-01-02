# Batch 02 — Arsitektur dan baseline

Commit diaudit: `058129bb`. Host audit: Ubuntu 24.04 x86_64, 2 vCPU, Wine tidak terpasang, layar fisik tidak ada. Semua angka di bawah hasil eksekusi di host ini, bukan perkiraan.

## Peta modul

| Lapis | Berkas | Peran |
| --- | --- | --- |
| CLI Python | `winrun` (490 baris) | dispatch perintah, validasi flag, panggil Wine |
| Setup Python | `setup.py` (619 baris) | pasang paket sistem, unduh Wine terpin, buat prefix |
| CLI Rust | `rust/winapp/src/main.rs` | port `winrun`; modul `cfg`, `display`, `proc`, `launch`, `capture`, `audio`, `doctor`, `proxy`, `setup`, `json`, `sha256` |
| Harness Rust | `rust/harness/src/{main,app,backend,winesetup}.rs` | skenario JSON, backend media, unduh dan ekstrak Wine |
| Capture native | `services/capture-rs/src/main.rs` | MIT-SHM, tulis frame JSONL |
| Capture C | `services/vcapture.c` | jalur MIT-SHM lama |
| Jembatan proxy | `services/proxy_bridge.py` | HTTP proxy lokal port 18080 |
| Patch Wine | `patches/*.c` | 24 berkas, 25.655 baris |

## Entry point dan alur

1. `winrun <cmd>` memuat `config/default.json`, membuat `DISPLAY=:99`, `XDG_RUNTIME_DIR=/tmp/xdg-runtime`, lalu menjalankan Xvfb, PipeWire, atau Wine sesuai perintah.
2. `winrun run App.exe` memvalidasi `--delay`/`--toast`, menyalakan layar, menyetel `WINEPREFIX`, lalu `os.execvpe(wine, ...)`.
3. `wine-harness run --spec file.json` membaca spec, menjalankan langkah `cli`, `gui`, `click`, `type`, `shot`, menulis `LAPORAN.md` dan bukti.
4. `wlab-capture` membaca layar lewat MIT-SHM, menulis satu baris JSON per frame.

## Interaksi sistem operasi

- Win32/COM: hanya di dalam `patches/` (kode Wine). Tidak ada FFI Win32 di Rust.
- Filesystem: prefix Wine, `runtime/`, `/tmp/xdg-runtime`, `/tmp/.X11-unix`.
- Subprocess: `Xvfb`, `wine`, `wineserver`, `pipewire`, `ffmpeg`, `tar`, `curl`, `sudo apt-get`.
- Jaringan: `curl` untuk unduh Wine, `proxy_bridge.py` untuk WinHttp.

## Baseline build dan uji

| Langkah | Perintah | Hasil terukur |
| --- | --- | --- |
| Build release | `cargo build --offline --release --workspace` | rc=0, 0 warning, 13,19 s, maxrss 224.024 KB |
| Uji Rust | `cargo test --offline --workspace` | 37 lulus, 0 gagal, 3,42 s |
| Uji Python | `python3 -m unittest discover -s tests` | 12 lulus, 0 gagal (sebelumnya dicatat) |
| Format | `cargo fmt --check` | **rc=1**, ada diff (mis. `rust/winapp/src/cfg.rs:155`) |
| Lint | `cargo clippy --offline --workspace --all-targets` | **rc=101**, 1 error `erasing_op` di `rust/winapp/src/capture.rs:456`, 8 warning |
| Lint Python | `python3 -m py_compile` | lolos; `pyflakes` tidak terpasang |

Ukuran biner release:

| Biner | Ukuran |
| --- | ---: |
| `winrun` | 679.176 B |
| `wine-harness` | 554.304 B |
| `wlab-capture` | 336.984 B |

## Baseline runtime (5 ulangan, median)

| Perintah | Waktu | RAM puncak |
| --- | --- | ---: |
| `winrun --help` (Python) | 30 ms | 15.744 KB |
| `winrun --help` (Rust) | < 10 ms | 2.176 KB |
| `winrun doctor --json` (Python) | 30 ms | 16.128 KB |
| `winrun doctor --json` (Rust) | < 10 ms | 2.560 KB |

Selisih: RAM proses 7 kali lebih kecil, latensi startup minimal 3 kali lebih cepat. Angka Python berlaku untuk satu impor modul; biaya sesungguhnya muncul saat `setup.py` dan `proxy_bridge.py` dijalankan.

## Cakupan uji

- Tidak ada alat cakupan di repo (`tarpaulin`, `llvm-cov`, `coverage.py` tidak dipakai, tidak ada di CI).
- 37 unit test Rust dan 12 test Python. Tidak ada test integrasi yang menjalankan Wine sungguhan di CI.
