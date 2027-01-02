# Batch 11 (V2) — Rekonsiliasi Klaim Dokumentasi (S0501–S0550)

Setiap baris membandingkan teks publik repo dengan hasil ukur.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0501 | README: `cargo test` 50 uji | kini 63 (13 + 50), 64 setelah PR #22 | FAIL, F-11-1 |
| S0502 | README: doctor `9 dari 9` | 10 pemeriksaan, 8 lulus di host ini | FAIL, F-11-2 |
| S0503 | README: latensi Rust 7 ms | terukur 0,6 ms median 15 jalan | FAIL, F-11-3 |
| S0504 | README: latensi Python 68 ms | terukur 34,9 ms median | FAIL, F-11-3 |
| S0505 | README: rasio 1,26x lebih cepat | arah klaim salah: Wine 26% lebih lambat dari Python | FAIL, F-11-4 |
| S0506 | README: `setup.sh` membangun semuanya | [RUNTIME] skrip berjalan, membangun tiga crate | PASS |
| S0507 | README: tanpa Windows, layar, GPU | [RUNTIME] terpenuhi di host ini | PASS |
| S0508 | README: Blender 5.2 memakai torch f64 | [B] Blender tidak ada di host | [B] |
| S0509 | README: angka 684–705 MB | [B] butuh Windows asli | [B] |
| S0510 | README: tangkapan tanpa DXGI/WGC | [RUNTIME] keluaran capture menyebut MIT-SHM | PASS |
| S0511 | README: `wlab-capture` menulis JSONL | [RUNTIME] 600 baris | PASS |
| S0512 | README: `--frames` sampai 600 | batas keras 600 | PASS |
| S0513 | README: contoh `--fps 30` | diterima, batas 1..30 | PASS |
| S0514 | README: `winrun capture` memakai detik | [RUNTIME] `seconds must be 1 to 60` | PASS |
| S0515 | README: `winrun run App.exe --delay` | `--delay` menunda sebelum luncur, bukan menahan | CATATAN, F-11-5 |
| S0516 | README: build 17 detik | [RUNTIME] 17,06–17,22 detik | PASS |
| S0517 | README: biner di `services/winrun-rs` | [RUNTIME] berkas tidak ada setelah build biasa | FAIL, F-11-6 |
| S0518 | README: `./winrun` memakai Rust | [RUNTIME] jatuh ke Python bila biner tidak ada | CATATAN |
| S0519 | CHANGELOG menyebut PR #15 | ada | PASS |
| S0520 | CHANGELOG menyebut PR #19 | belum, PR masih terbuka | CATATAN |
| S0521 | LICENSE MIT di akar | ada | PASS |
| S0522 | `patches/` LGPL-2.1-or-later | ada, dinyatakan di README | PASS |
| S0523 | Tanpa bundel FFmpeg 7+ | [STATIS] `ffmpeg` dipanggil dari PATH | PASS |
| S0524 | Tanpa bundel Skia | 0 temuan | PASS |
| S0525 | AGENTS.md memuat aturan shell | ada, dua pemakaian lama sudah dihapus | PASS |
| S0526 | Dokumen menyebut tiga crate | `winapp`, `harness`, `wlab-capture` | PASS |
| S0527 | Dokumen menyebut jumlah uji Python | 38 lulus | PASS |
| S0528 | Dokumen menyebut `WINRUN_PARALLEL` | ada di README dan kode | PASS |
| S0529 | Dokumen menjelaskan kunci instance | ada | PASS |
| S0530 | Dokumen menyebut mode kunci 0600 | cocok dengan [RUNTIME] | PASS |
| S0531 | Dokumen menyebut `XDG_RUNTIME_DIR` | cocok dengan kode | PASS |
| S0532 | Dokumen menyebut display `:99` | tetap `:99` secara bawaan | PASS |
| S0533 | Dokumen menyebut alokasi display otomatis | `-displayfd`, dua instance -> `:1`, `:2` | PASS |
| S0534 | Dokumen menyebut port proxy tetap | cocok | PASS |
| S0535 | Dokumen menyebut batas unduhan | 512 MB, cocok | PASS |
| S0536 | Dokumen menyebut hash unduhan | dipaku | PASS |
| S0537 | Dokumen menyebut Wine 9.0 | [RUNTIME] `wine --version` 9.0 | PASS |
| S0538 | Dokumen menyebut tanpa GPU | [RUNTIME] `/dev/dri` hanya berisi `by-path`, tanpa `card0` | PASS |
| S0539 | Dokumen menyebut RSS 231 MB build | [RUNTIME] 231.916 KB | PASS |
| S0540 | Dokumen menyebut ukuran biner | 704.896 / 555.056 / 337.064 B | PASS |
| S0541 | Dokumen menyebut 4 berkas uji Python | sesuai `tests/` | PASS |
| S0542 | Dokumen menyebut target uji capture-rs | 0, tidak disebut | CATATAN |
| S0543 | Dokumen menyebut jalur audit | tidak ada di repo, sesuai aturan | PASS |
| S0544 | Dokumen menyebut instalasi Wine | `setup` mengunduh 98 MB | PASS |
| S0545 | Dokumen menyebut pemakaian `curl` | ada, kini dengan pin protokol | PASS |
| S0546 | Dokumen menyebut izin berkas rahasia | 600 | PASS |
| S0547 | Dokumen menyebut uji fisik Windows 10 LTSC | belum ada berkasnya | CATATAN, masuk Batch 24 |
| S0548 | Semua klaim punya label bukti | tidak, README tanpa label | FAIL, F-11-7 |
| S0549 | Tautan di README hidup | 8 URL unik diperiksa: `aeri` 200, `blender.org` 403 (penolakan bot), badge `shields.io` 400, badge CI 404, `.git` 200 | CATATAN, lihat F-11-8 |
| S0550 | Tidak ada angka tanpa satuan | 3 temuan angka tanpa satuan waktu | CATATAN |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-11-1 | `README.md` | jumlah uji disebut 50, nyatanya 63 | pembaca menyangka cakupan lebih kecil, lalu tidak sadar uji bertambah |
| F-11-2 | `README.md` | "doctor 9 dari 9" padahal 10 pemeriksaan | angka usang |
| F-11-3 | `README.md` | latensi 7 ms dan 68 ms | terukur 0,6 ms dan 34,9 ms median |
| F-11-4 | `README.md` | kalimat "1,26x" menyiratkan Rust lebih cepat, padahal Wine 26% lebih lambat | klaim menyesatkan |
| F-11-5 | `README.md` | `--delay` dijelaskan sebagai penahan jendela | sebenarnya jeda sebelum luncur |
| F-11-6 | `README.md` | menyebut `services/winrun-rs` sebagai lokasi biner | build biasa menaruh di `target/release/winrun` |
| F-11-7 | `README.md` | tidak ada label bukti per klaim | pembaca tidak bisa memisahkan klaim terukur dari klaim pengandaian |
| F-11-8 | `README.md:7` | badge CI memakai `actions/workflows/ci.yml/badge.svg`, permintaan mengembalikan 404 walau berkas `ci.yml` ada | badge rusak, pembaca tidak melihat status CI |

## Log Auto-Fix

Belum ada. Semua butir di atas adalah teks publik; perbaikan menunggu satu PR
dokumentasi tersendiri agar diff tetap satu tugas logis. Draf isi ada di
`audit-winrun-lab/rfc/` Batch 22.

## Catatan

Angka README bukan kebohongan. Angka itu benar pada commit saat ditulis, lalu
berubah ketika uji dan kode bertambah. Yang salah adalah tidak ada mekanisme
yang memaksa angka itu ikut berubah.
