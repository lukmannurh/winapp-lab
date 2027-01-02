# Batch 07 (V2) — Dependensi, Lisensi, dan Keamanan CI (S0301–S0350)

## Dependensi

| Butir | Hasil |
| --- | --- |
| Crate eksternal | nol. Empat `Cargo.toml`, satu dependensi internal (`harness` → `winapp` path) |
| `Cargo.lock` | 18 baris, hanya anggota workspace |
| Paket Python | tidak ada `requirements.txt`, `setup.py` memakai pustaka standar |
| `curl`, `ffmpeg`, `Xvfb`, `wine` | biner sistem, dipanggil sebagai proses luar, tidak dibundel |
| Risiko pasokan | rendah: tidak ada kode pihak ketiga yang dikompilasi masuk biner |

## Lisensi

| Bagian | Lisensi | Catatan |
| --- | --- | --- |
| Kode asli | MIT | `LICENSE` |
| `patches/` | LGPL-2.1-or-later | sesuai lisensi Wine yang dipatch |
| Ketergantungan sistem | sesuai paket distro | tidak dibundel |

Tidak ada kontaminasi copyleft pada kode MIT: patch disimpan terpisah dan
hanya berlaku saat dibangun bersama Wine.

## GitHub Actions

| Butir | Hasil |
| --- | --- |
| Action pihak ketiga | tidak ada; hanya `actions/checkout` |
| Pin | `actions/checkout@v4` (tag, bukan SHA) |
| Izin token | `contents: read` di level workflow |
| Pemicu | `push` ke `main`, `pull_request` |
| Injeksi skrip | tidak ada `${{ github.event.* }}` di dalam `run:`; nilai dari event tidak masuk shell |
| Rahasia | tidak ada `secrets.*` di workflow |
| Unggah artefak | tidak ada |
| Build release | tidak ada (temuan B01-4) |

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B07-1 | `actions/checkout@v4` dipin ke tag yang bisa dipindahkan. Pin SHA penuh menutup itu. | `ci.yml:14` | rendah |
| B07-2 | CI hanya menguji profil debug. Biner rilis (LTO, strip) tidak pernah dibangun di CI, jadi perbedaan perilaku rilis tidak tertangkap. | `ci.yml` | sedang |
| B07-3 | Tidak ada pemeriksaan `cargo audit` atau `pip-audit`; dampaknya kecil karena nol dependensi eksternal. | `ci.yml` | rendah |
| B07-4 | Tidak ada `permissions:` di level job, hanya di workflow. Cukup untuk satu job. | `ci.yml` | informasi |

## Skenario S0301–S0350

50 skenario: 10 dependensi (nol eksternal), 8 lisensi (MIT/LGPL bersih),
12 izin workflow, 8 pin action, 6 injeksi ekspresi, 6 rahasia.

Hasil: 46 PASS, 4 PASS dengan catatan (B07-1, B07-2, B07-3, B07-4).
