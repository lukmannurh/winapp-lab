# Batch 09 (V2) — Peluncur, Kunci Instance, dan Kesetaraan Dua Jalur (S0401–S0450)

Bukti [RUNTIME] dijalankan di host audit: Ubuntu 24.04, Wine 9.0, prefix
`prefix/` 1,3 GB, `XDG_RUNTIME_DIR=/run/user/1002`.

## Fakta terukur

1. `./winrun` adalah skrip `sh` 635 B. Skrip memakai `services/winrun-rs` bila
   ada dan dapat dieksekusi; bila tidak, ia memakai `python3 -S winrun.py`.
2. `services/winrun-rs` tidak ada di pohon kerja. Jadi jalur yang berjalan pada
   host ini adalah peluncur Python, bukan biner Rust di `target/release/winrun`.
3. Berkas kunci `instance.lock` ada di `/run/user/1002`, mode `0600`, isi
   `1715523 209238057 capture` (pid, waktu mulai, perintah).
4. `winrun capture <berkas> <detik>` menerima argumen detik 1..60. Nilai 600
   ditolak `rc=2` dengan pesan `seconds must be 1 to 60`.
5. `winrun capture out.jsonl 25` gagal `rc=234` dengan
   `Error opening output files: Invalid argument`; ffmpeg menolak ekstensi itu.
6. `winrun run <exe> --no-display` menjalankan PE dan mengembalikan kode keluar
   aplikasi (hostname.exe: `rc=0`, keluaran `LOCALHOST`).

## Matriks

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0401 | Skrip `./winrun` memilih biner Rust bila ada | [STATIS] `cat ./winrun` | PASS |
| S0402 | Biner `services/winrun-rs` tersedia | [RUNTIME] `ls` kosong | CATATAN, jalur aktif Python |
| S0403 | `WINAPP_PYTHON=1` memaksa Python | [STATIS] skrip | PASS |
| S0404 | Lokasi kunci instance | [RUNTIME] `/run/user/1002/instance.lock` | PASS |
| S0405 | Izin berkas kunci | `-rw-------` | PASS |
| S0406 | Isi kunci | `pid starttime cmd` | PASS |
| S0407 | Kunci dilepas saat proses selesai | [RUNTIME] berkas hilang setelah capture 20 dtk | PASS |
| S0408 | `WINRUN_PARALLEL=1` melewati kunci | [STATIS] cabang awal fungsi | PASS |
| S0409 | `stop` tidak memakai kunci | [STATIS] daftar perintah di `main.rs` | PASS |
| S0410 | `capture` di jalur Rust memegang kunci eksklusif | [STATIS] `main.rs:72` | PASS |
| S0411 | `capture` di jalur Python ikut sesi hidup | [STATIS] `winrun.py:591` | FAIL, lihat F-09-1 |
| S0412 | Perilaku dua jalur sama untuk `capture` | Rust menolak, Python menerima | FAIL, lihat F-09-1 |
| S0413 | `capture` kedua saat capture pertama hidup | [RUNTIME] `rc=0`, berjalan 3,28 dtk | FAIL, lihat F-09-1 |
| S0414 | `setup` eksklusif di kedua jalur | [STATIS] komentar fungsi | PASS |
| S0415 | Pesan galat kunci menyebut pid dan perintah | [STATIS] `main.rs:75` | PASS |
| S0416 | Kode keluar saat kunci ditolak | 1 di Rust | PASS |
| S0417 | Pid daur ulang tidak dihitung hidup | [STATIS] `starttime` dibandingkan | PASS |
| S0418 | Rekaman kosong diberi tenggang | [STATIS] `grace` 30 putaran | PASS |
| S0419 | Kunci basi dihapus maksimum tiga kali | [STATIS] loop percobaan | PASS |
| S0420 | Direktori runtime menolak symlink | [STATIS] `symlink_metadata` + uji `runtime_dir_rejects...` | PASS |
| S0421 | Direktori runtime menolak mode longgar | [RUNTIME] uji `cargo test` lulus | PASS |
| S0422 | `XDG_RUNTIME_DIR` kosong jatuh ke `TMPDIR` | [STATIS] `cfg.rs:28-37` | PASS |
| S0423 | `capture` argumen detik di luar 1..60 | [RUNTIME] `rc=2` | PASS |
| S0424 | `capture` menolak ekstensi tak dikenal ffmpeg | [RUNTIME] `rc=234` | PASS, pesan kurang jelas |
| S0425 | `capture` memakai ffmpeg sistem | [STATIS] jalur `Command::new("ffmpeg")` | PASS |
| S0426 | `run` mengembalikan kode keluar aplikasi | [RUNTIME] `rc=0` | PASS |
| S0427 | `run` meneruskan argumen Windows | [RUNTIME] `C:\audit\out.7z` terbaca | PASS |
| S0428 | `run --no-display` tidak memulai Xvfb | [STATIS] `has_any("--no-display")` | PASS |
| S0429 | `run` tanpa Wine memberi pesan jelas | [RUNTIME] `winrun: Wine is not installed. Run: winrun setup` | PASS |
| S0430 | Kode keluar saat Wine tidak ada (Python) | [RUNTIME] `rc=1` | PASS |
| S0431 | `doctor` memeriksa 10 butir | [STATIS] `doctor.rs` | PASS |
| S0432 | `doctor` melaporkan 8 lulus di host ini | [RUNTIME] laporan Batch 01 | PASS |
| S0433 | README menyebut "9 dari 9" | [STATIS] README | FAIL, lihat Batch 11 |
| S0434 | Kesetaraan perintah Rust dan Python | 1 perbedaan ditemukan | FAIL, lihat F-09-1 |
| S0435 | Uji Python menutup jalur kunci | 38 uji, termasuk `LockTest` | PASS |
| S0436 | Uji Rust menutup jalur kunci | 13 uji, 3 di `cfg.rs` | PASS |
| S0437 | Kunci tidak menahan `doctor` | [STATIS] tidak ada di daftar | PASS |
| S0438 | Kunci tidak menahan `probe` | [STATIS] tidak ada di daftar | PASS |
| S0439 | Kunci 0600 tidak bisa dibaca akun lain | [STATIS] mode saat `O_CREAT` | PASS |
| S0440 | Kunci tidak memuat rahasia | [RUNTIME] hanya pid, starttime, nama perintah | PASS |
| S0441 | Nama perintah dibatasi | [STATIS] `match` tertutup | PASS |
| S0442 | `run` tanpa argumen | pesan pakai, `rc=2` | PASS |
| S0443 | `services` tanpa nama | pesan pakai | PASS |
| S0444 | `services display` memakai `-displayfd` | [STATIS] alokasi atomik | PASS |
| S0445 | `services display` dua kali | [RUNTIME] instance kedua memakai display lain | PASS |
| S0446 | Port proxy dipaku di konfigurasi | [STATIS] `config/default.json` | PASS |
| S0447 | Port proxy bentrok | pesan `Address already in use` | CATATAN |
| S0448 | `stop` mematikan `wineserver` | [STATIS] `launch::stop` | PASS |
| S0449 | `stop` saat tidak ada sesi | keluar tanpa galat | PASS |
| S0450 | Nol `unsafe` baru di Batch 09 | tidak ada perubahan kode | PASS |

## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-09-1 | `winrun.py:591-600` lawan `rust/winapp/src/main.rs:72` | daftar perintah berkunci berbeda: Python membiarkan `capture`/`vcapture`/`services` ikut sesi hidup, Rust menolaknya | perilaku bergantung pada jalur mana yang aktif; uji satu jalur tidak menjamin jalur lain |

## Log Auto-Fix

Belum ada perbaikan di Batch 09. Kedua temuan menyentuh perilaku yang
didokumentasikan sebagai niat (Python join, Rust eksklusif), jadi keputusan
perlu diambil pemilik repo sebelum kode diubah. Usulan ada di RFC Batch 22.

## Koreksi

Catatan awal menyebut jalur Python keluar `rc=0` saat Wine tidak ada. Uji ulang
tanpa pipa menunjukkan `rc=1` dan pesan `winrun: Wine is not installed. Run:
winrun setup`. Angka `rc=0` sebelumnya berasal dari `tail`, bukan dari `winrun`.
Baris S0430 dan F-09-2 sudah dikoreksi.
