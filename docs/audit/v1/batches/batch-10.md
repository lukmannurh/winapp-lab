# Batch 10 — Pengajuan issues

## Issues yang diajukan

| Nomor | Judul | Jenis | Tingkat |
| --- | --- | --- | --- |
| #7 | XDG_RUNTIME_DIR tetap di `/tmp/xdg-runtime` dengan akses tulis grup | keamanan | Sedang |
| #8 | Unduhan tanpa batas waktu dan batas ukuran | ketahanan | Rendah |
| #9 | README mencantumkan `proxy` pada launcher Python yang tidak punya perintah itu | dokumentasi | Rendah |
| #10 | Tidak ada `--version`, pesan campur bahasa | UX | Sedang |
| #11 | `cargo fmt` dan `cargo clippy` tidak dijaga CI | mutu | Rendah |
| #12 | RFC arah bahasa dan arsitektur | usulan | - |

Setiap issue memuat lokasi berkas, langkah reproduksi, hasil aktual, hasil yang diharapkan, dan kriteria selesai.

## Temuan yang ditahan

Tidak ada. Tidak ditemukan kredensial aktif di riwayat git (0 temuan pada 121 objek, seluruh revisi), sehingga kondisi berhenti nomor 2 tidak terpenuhi. Tidak ada temuan yang perlu ditahan dari issue publik.

## Temuan yang langsung diperbaiki

Empat cacat dinilai P0/P1 dan berisiko rendah, jadi diperbaiki di branch terpisah, bukan hanya dilaporkan:

| Cacat | Berkas | Uji regresi |
| --- | --- | --- |
| Kedalaman JSON memicu abort | `rust/winapp/src/json.rs` | `rejects_deep_nesting`, `accepts_nesting_below_limit` |
| Galat flush capture dibuang | `rust/winapp/src/capture.rs` | diuji manual pada `/dev/full`, rc=1 |
| `--delay '²'` menulis traceback | `winrun` | `test_delay_rejects_non_ascii_digits` |
| Wine hilang menulis traceback | `winrun` | `test_missing_wine_gives_hint_without_traceback` |

## Tidak diajukan

- Argumen berlebih diterima tanpa peringatan (`services audio bogus`). Perubahan ini dapat memutus skrip pengguna yang ada, jadi hanya dicatat di laporan dan roadmap P2-3.
- Kode keluar meneruskan kode mentah ffmpeg (rc=234). Perbaikan menyentuh kontrak CLI; menunggu keputusan pemilik.
- Tidak ada kunci instance `:99`. Fitur baru, bukan bug.
