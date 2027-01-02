# Batch 06 — UX, aksesibilitas, lokalisasi, distribusi

Bentuk produk: CLI dan automation. Tidak ada GUI milik `winrun-lab`; jendela yang diuji adalah aplikasi Windows di dalam Wine.

## Temuan CLI

| Kode | Tingkat | Temuan | Bukti |
| --- | --- | --- | --- |
| U1 | Sedang | Tidak ada `--version` | `winrun --version` → `unknown command: --version`, rc=2 (Python dan Rust) |
| U2 | Sedang | Pesan campur bahasa | Python Indonesia (`winrun:252`, `250`, `262`), Rust Inggris untuk perintah yang sama |
| U3 | Rendah | Flag asing diterima tanpa peringatan | `services display --bogus` rc=0; `services audio bogus` rc=0 setelah 10 s |
| U4 | Rendah | Kode keluar tidak seragam untuk galat anak | `capture ''` rc=234, bukan 1 |
| U5 | Rendah | README menyatakan `proxy` ada di biner Python | `python3 winrun proxy` → `unknown command: proxy`, rc=2; README baris 354 |

## Yang sudah baik

- `--help` memuat semua perintah, satu baris ringkas per perintah, dan kalimat penutup yang jujur ("Wine is not Windows").
- Pemisahan aliran: hasil ke `stdout`, galat ke `stderr`. Diuji pada 229 eksekusi; tidak ada pesan galat yang muncul di `stdout`.
- Kode keluar teratur: 2 untuk salah pakai, 1 untuk galat runtime, 0 untuk sukses. Rust mematuhi pola ini pada 43 kasus `--delay`.
- Mode non-interaktif: semua perintah dapat dijalankan tanpa TTY; tidak ada prompt tersembunyi, kecuali `sudo` pada `setup.py` (lihat Batch 03).
- `doctor --json` dan `probe --json` memberi keluaran mesin-terbaca, cocok untuk CI.
- `--no-display` menghemat 65 MB RAM untuk pekerjaan tanpa jendela. Ini terukur, bukan klaim.

## Aksesibilitas dan DPI

- `config/default.json` mengatur `resolution`. Uji `1366x768` berjalan; `1024x768` belum dijalankan pada audit ini.
- DPI Wine diatur di dalam prefix, bukan oleh `winrun`; tidak ada flag DPI. Untuk target `100%/125%/150%` pengguna harus memakai `winecfg` di prefix. Ini celah dokumentasi, bukan bug.
- Tidak ada elemen visual milik proyek, sehingga rasio kontras WCAG tidak berlaku untuk CLI.

## Lokalisasi

- Tidak ada sistem pesan terpusat. Semua teks ditulis langsung di kode.
- Campuran bahasa Indonesia dan Inggris pada biner Python membuat keluaran tidak konsisten. Rust seluruhnya Inggris.
- Tidak ada placeholder, plural, atau pemotongan teks dinamis yang berisiko.

## Dokumentasi dan distribusi

- `README.md` panjang dan berbasis bukti angka. Baris 354 keliru soal `proxy` pada biner Python.
- `docs/SETUP.md` cocok dengan `setup.py`: `--slim`, `--force`, `--keep-tar` ada di argparse dan di `setup.sh`.
- Tidak ada `CHANGELOG.md`. Tidak ada rilis atau tag di GitHub, sehingga pengguna tidak punya titik unduh resmi.
- Tidak ada installer. Distribusi berupa klon repo + `./winrun setup`. Untuk Linux ini wajar; tidak ada uninstaller, pembersihan prefix harus manual.
