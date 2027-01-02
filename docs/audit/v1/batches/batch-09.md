# Batch 09 — Roadmap upgrade dan optimasi

Setiap butir memuat masalah, bukti, manfaat, kompleksitas, dan risiko regresi.

## P0 — bug dan keamanan berat

| Butir | Masalah | Bukti | Manfaat | Kompleksitas | Risiko |
| --- | --- | --- | --- | --- | --- |
| P0-1 | `XDG_RUNTIME_DIR` tetap, mode 0775, tanpa cek pemilik | Batch 03 S1; `cfg.rs:20`, `cfg.rs:113` | menutup jalur soket audio palsu di host bersama | Kecil | rendah; `base_env` dipakai semua anak |
| P0-2 | Kedalaman JSON memicu abort | Batch 03 S3; rc=134 | mencegah kegagalan keras pada input tak tepercaya | Kecil | rendah; batas 64 cukup untuk semua spec nyata |
| P0-3 | `--delay '²'` menulis traceback | Batch 04 B2; `winrun:252` | keluaran bersih, rc=2 | Kecil | rendah |

## P1 — ketahanan dan regresi

| Butir | Masalah | Bukti | Manfaat | Kompleksitas | Risiko |
| --- | --- | --- | --- | --- | --- |
| P1-1 | Galat flush `vcapture` dibuang | Batch 03 S5; rc=0 pada `/dev/full` | pengguna tahu capture gagal | Kecil | rendah |
| P1-2 | Unduhan tanpa batas waktu/ukuran | Batch 03 S2 | cegah cakram penuh dan unduhan menggantung | Kecil | rendah |
| P1-3 | `run` tanpa Wine menulis traceback | Batch 04 B1 | pesan perbaikan jelas | Kecil | rendah |
| P1-4 | Tidak ada uji regresi untuk kasus tepi | `tests/` hanya 12 uji | mencegah kemunduran | Sedang | rendah |
| P1-5 | Drift dokumentasi `proxy` | Batch 06 U5; README baris 354 | dokumen cocok perilaku | Kecil | nol |

## P2 — fitur dan operasional

| Butir | Masalah | Manfaat | Kompleksitas | Risiko |
| --- | --- | --- | --- | --- |
| P2-1 | Tidak ada `--version` | otomasi dan pelaporan versi | Kecil | rendah |
| P2-2 | Pesan campur bahasa | keluaran konsisten | Kecil | rendah bila dilakukan per berkas |
| P2-3 | Argumen berlebih diterima diam-diam | salah pakai terdeteksi | Kecil | sedang; pengguna lama mungkin bergantung |
| P2-4 | Tidak ada `CHANGELOG.md` dan rilis | titik unduh resmi | Kecil | nol |
| P2-5 | Clippy gagal dan tidak ada di CI | menjaga mutu Rust | Kecil | rendah |
| P2-6 | Tidak ada kunci instance untuk `:99` | uji paralel aman | Sedang | rendah |

## P3 — jangka panjang

| Butir | Isi | Prasyarat | Kompleksitas |
| --- | --- | --- | --- |
| P3-1 | Port `setup.py` ke Rust (tahap 2 Batch 08) | paritas CLI terkunci | Besar |
| P3-2 | Hapus launcher Python | P3-1 selesai | Kecil |
| P3-3 | `proxy` Rust diuji penuh lalu `proxy_bridge.py` dihapus | 10 kasus uji | Sedang |
| P3-4 | Structured logging (`--json` untuk semua galat) | P2-2 selesai | Sedang |
| P3-5 | Tuning perangkat terbatas: uji Core i3 Gen 2, HDD | akses perangkat | Sedang |

Urutan eksekusi: P0-1..P0-3, lalu P1-1..P1-5, lalu P2. P3 menunggu keputusan pemilik repo.
