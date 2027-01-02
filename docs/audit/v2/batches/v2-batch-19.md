# Batch 19 (V2) — CI dan Gerbang Mutu (S0951–S1000)

Sumber: `.github/workflows/ci.yml`, 29 baris, satu job.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0951 | Jumlah job | 1, nama `launcher` | PASS |
| S0952 | Pemicu | `push` ke `main` dan semua PR | PASS |
| S0953 | Izin token | `contents: read` | PASS |
| S0954 | Checkout | `actions/checkout@v4` | PASS |
| S0955 | Uji Python | `unittest discover -s tests -v` | PASS |
| S0956 | Uji Rust | `cargo test --offline --workspace` | PASS |
| S0957 | Gerbang format | `cargo fmt --all --check` | PASS |
| S0958 | Gerbang clippy | `-D warnings` | PASS |
| S0959 | Pemeriksaan `doctor --json` | ada, dengan `|| true` | FAIL, F-19-1 |
| S0960 | Pemeriksaan `probe --json` | ada, tanpa `|| true` | PASS |
| S0961 | Build `--release` | tidak ada | CATATAN |
| S0962 | Uji GUI/Xvfb | tidak ada | FAIL, F-19-1 |
| S0963 | Uji jalur Wine | tidak ada | [B] di runner tanpa Wine |
| S0964 | Versi Rust dipaku | tidak ada `rust-toolchain.toml` | CATATAN |
| S0965 | Versi Python dipaku | tidak, `ubuntu-latest` | CATATAN |
| S0966 | Cache cargo | tidak ada | CATATAN |
| S0967 | Waktu CI | diukur dari riwayat PR #19/#20, sukses | PASS |
| S0968 | Status CI PR #19 | success, bersih | PASS |
| S0969 | Status CI PR #20 | success, bersih | PASS |
| S0970 | Status CI PR #21 | diperiksa Batch 22 | CATATAN |
| S0971 | Status CI PR #22 | diperiksa Batch 22 | CATATAN |
| S0972 | Gerbang ukuran biner | tidak ada | CATATAN |
| S0973 | Gerbang lisensi | tidak ada | CATATAN |
| S0974 | Gerbang `cargo deny`/`audit` | tidak ada, nihil dependensi | CATATAN |
| S0975 | Gerbang pemindaian rahasia | tidak ada | FAIL, F-19-2 |
| S0976 | Gerbang `unsafe` | tidak ada, hanya dipantau manual | CATATAN |
| S0977 | Gerbang cakupan uji | tidak ada | CATATAN |
| S0978 | Artefak CI | tidak disimpan | CATATAN |
| S0979 | Matriks OS | hanya `ubuntu-latest` | CATATAN |
| S0980 | Matriks versi | tidak ada | CATATAN |
| S0981 | Pemberitahuan gagal | bawaan GitHub | PASS |
| S0982 | Waktu tunggu job | bawaan 360 menit | CATATAN |
| S0983 | `permissions` sempit | ya | PASS |
| S0984 | Aksi pihak ketiga | hanya `actions/checkout` | PASS |
| S0985 | Pin aksi ke SHA | tidak, memakai tag `v4` | CATATAN |
| S0986 | Job terpisah untuk Rust dan Python | tidak, satu job | CATATAN |
| S0987 | Urutan langkah | Python lalu Rust | PASS |
| S0988 | Kegagalan Python menghentikan job | ya | PASS |
| S0989 | Kegagalan clippy menghentikan job | ya | PASS |
| S0990 | `|| true` pada doctor | menyembunyikan kegagalan doctor | FAIL, F-19-1 |
| S0991 | `doctor.json` tetap diperiksa | ya, `json.load` gagal bila kosong | PASS |
| S0992 | `probe` membutuhkan X | [DUGAAN] tidak, `probe` membaca Wine/prefix | DUGAAN |
| S0993 | CI tanpa prefix Wine | `doctor` melaporkan gagal tetapi `|| true` menutupi | FAIL, F-19-1 |
| S0994 | CI tidak menguji `capture` | benar, capture-rs tanpa uji | FAIL, F-16-1 |
| S0995 | Badge CI di README | 404 saat diperiksa | FAIL, F-11-8 |
| S0996 | Nama job mencerminkan isi | tidak, isinya seluruh repo | CATATAN |
| S0997 | Log CI tersedia | ya | PASS |
| S0998 | Waktu tunggu PR | di bawah 3 menit | PASS |
| S0999 | Usulan gerbang tambahan | `cargo build --release`, pemindai rahasia, `--help` smoke | PASS |
| S1000 | Kesimpulan | gerbang dasar kuat; gerbang rilis dan jalur Windows tidak ada | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-19-1 | `.github/workflows/ci.yml:20` | `./winrun doctor --json > doctor.json \|\| true` menutupi kegagalan doctor | CI hijau walau peluncur melaporkan lingkungan rusak |
| F-19-2 | `.github/workflows/ci.yml` | tidak ada pemindaian rahasia | kunci yang tidak sengaja masuk tidak tertahan |

## Usulan perbaikan CI

1. Hapus `|| true`, ganti dengan pemeriksaan `rc` yang disengaja.
2. Tambah `cargo build --release` supaya jalur rilis benar-benar dikompilasi.
3. Tambah langkah `grep` pola rahasia.
4. Tambah `rust-toolchain.toml` agar versi kompilator tetap.
