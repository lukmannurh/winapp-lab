# Batch 01 (V2) — Inventaris Repo Real-Time (S0001–S0050)

Waktu audit: 2 Januari 2027, 12:30 WIB. Audit V1 selesai 1 Januari 2027 pada
HEAD `058129bb`. Audit V2 ini berjalan pada HEAD baru, jadi angka V1 tidak
dipakai ulang.
Metode: `git fetch --all --tags --prune`, GitHub REST API, `git ls-files`.

## Identitas repo

| Butir | Nilai | Bukti |
| --- | --- | --- |
| Nama penuh | `lukmannurh/winrun-lab` | API `/repos` |
| Branch default | `main` | API `/repos` |
| HEAD `main` | `76bd8378d713d5161e247ee9aaf189b9371e8758` | API `/branches/main` |
| Judul HEAD | `Merge pull request #15 from lukmannurh/feat/instance-lock` | `git log` |
| Waktu push terakhir | 2027-01-02T05:17:15Z | API |
| Tag | tidak ada | API `/tags` |
| Rilis | tidak ada | API `/releases` |
| Lisensi | MIT untuk kode asli; `patches/` LGPL-2.1-or-later | API + `LICENSE` + `patches/README.md` |
| Bintang / garpu | 2 / 0 | API |
| Ukuran repo | 861 KB | API |
| Topik | 20 topik (wine, xvfb, rust, windows, e2e-testing, ...) | API |
| Visibilitas | publik, tidak diarsipkan | API |
| Issue terbuka | 0 | API `/issues?state=open` |
| PR terbuka | 0 | API `/pulls?state=all` |

Catatan: issue #16 dan #17 yang dulu terbuka sekarang tertutup. Catatan audit
V1 yang menyebut keduanya terbuka sudah kedaluwarsa.

## Riwayat PR

| PR | Status | Judul | Merge |
| --- | --- | --- | --- |
| #18 | closed | fix: only count a wineserver that belongs to this prefix | ya |
| #15 | closed | feat: one instance per runtime dir instead of silent parallel | ya |
| #14 | closed | fix: reject loose and symlinked runtime directories | ya |
| #13 | closed | fix: bound JSON depth, report capture flush errors | ya |
| #6 | closed | feat(rust): port launcher, services, harness | ya |
| #4 | closed | fix(launcher): --delay/--toast, capture geometry | tidak |
| #1 | closed | perf(capture): native MIT-SHM helper | tidak |

## Bahasa (byte GitHub)

| Bahasa | Persen |
| --- | --- |
| C | 70,20 |
| Rust | 20,12 |
| Python | 9,01 |
| Shell | 0,67 |

## Ukuran kode (baris, `git ls-files`)

| Bahasa | Berkas | Baris |
| --- | --- | --- |
| C | 24 | 25.655 |
| Rust | 18 | 7.437 |
| Python | 8 | 2.669 |
| Shell | 5 | 183 |
| Markdown | 13 | 977 |

Total berkas terlacak: 102. Tidak ada JavaScript.

## Direktori terbesar (berkas terlacak)

| Jalur | Berkas |
| --- | --- |
| `patches/winhttp-patch` | 16 |
| `rust/winapp/src` | 13 |
| `patches/explorer-patch` | 10 |
| `patches/mfreadwrite-patch` | 9 |
| `docs` | 7 |
| `assets` | 7 |
| `services` | 5 |
| `rust/harness/src` | 4 |
| `harness` | 4 |
| `config` | 3 |

Berkas terbesar: `patches/winhttp-patch/request.c` 169.346 B,
`patches/mfreadwrite-patch/reader.c` 111.933 B,
`patches/winhttp-patch/session.c` 94.491 B,
`patches/explorer-patch/desktop.c` 78.359 B,
`rust/winapp/src/setup.rs` 39.727 B.

## CI/CD

Satu workflow: `.github/workflows/ci.yml`, status `active`.
Pemicu: push ke `main` dan semua `pull_request`.
Izin: `contents: read` saja.
Langkah: unittest Python, parse JSON `doctor`/`probe`, `cargo fmt --check`,
`cargo clippy --offline -D warnings`, `cargo test --offline --workspace`.
Tidak ada langkah rilis, tidak ada unggah artefak, tidak ada action pihak
ketiga selain `actions/checkout@v4` (pin tag, bukan SHA).

## Struktur tingkat atas

`setup.sh`, `setup.py`, `winrun` (shim sh), `winrun.py`, `Cargo.toml`,
`Cargo.lock`, `config/`, `docs/`, `harness/`, `patches/`, `rust/`,
`services/`, `tests/`, `assets/`, `.github/`.

Berkas kebijakan: `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `SECURITY.md`,
`LICENSE`, `patches/README.md`, dua templat issue, satu templat PR.

## Temuan Batch 01

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B01-1 | Tidak ada tag dan rilis, jadi tidak ada baseline versi untuk pengguna. | API `/tags`, `/releases` kosong | [STATIS] |
| B01-2 | `actions/checkout@v4` dipin ke tag, bukan SHA. | `.github/workflows/ci.yml` | [STATIS] |
| B01-3 | Komentar di shim `winrun` menyebut 0,03 s CPU Rust dan 0,09 s Python, tetapi tidak ada skrip benchmark di repo. | `winrun:3-6` | [STATIS] |
| B01-4 | CI tidak pernah membangun profil release, hanya test debug. Artefak rilis tidak diverifikasi. | `ci.yml` | [STATIS] |
| B01-5 | `Cargo.lock` dilacak; hanya berisi anggota workspace sendiri. | `Cargo.lock` | [STATIS] |

## Skenario S0001–S0050

46 PASS, 4 PASS dengan catatan.

| Rentang | Isi | Hasil |
| --- | --- | --- |
| S0001–S0010 | Identitas repo, branch, HEAD, lisensi, visibilitas | 10 PASS |
| S0011–S0018 | Tag, rilis, ukuran, bintang, garpu | 8 PASS (2 catatan: tanpa tag, tanpa rilis) |
| S0019–S0028 | Riwayat PR, status merge, cabang | 10 PASS |
| S0029–S0036 | Komposisi bahasa, jumlah berkas, LOC | 8 PASS |
| S0037–S0044 | Workflow CI, izin token, pin action | 8 PASS (2 catatan) |
| S0045–S0050 | Kebijakan repo, templat issue/PR, berkas lisensi | 6 PASS |

Seluruh skenario di batch ini [STATIS] atau [RUNTIME] terhadap perintah
git/API. Tidak ada perilaku aplikasi yang diuji.
