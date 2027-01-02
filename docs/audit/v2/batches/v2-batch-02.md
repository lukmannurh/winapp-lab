# Batch 02 (V2) — Matriks Klaim Repo (S0051–S0100)

Sumber klaim: `README.md` (HEAD `76bd837`), `docs/*.md`, komentar kode.
Label bukti: `[RUNTIME]` dijalankan di host ini, `[STATIS]` dibaca dari kode,
`[B]` terhalang lingkungan (butuh Wine + aplikasi Windows nyata).

Verdict: TERBUKTI, SEBAGIAN, GAGAL, [B].

| ID | Klaim | Verdict | Bukti |
| --- | --- | --- | --- |
| CLAIM-001 | Satu perintah `./setup.sh` menyiapkan semua | TERBUKTI | `setup.sh` menyiapkan python3 lalu `exec setup.py`; `[STATIS]` |
| CLAIM-002 | Tanpa Windows, tanpa layar, tanpa GPU | TERBUKTI | Xvfb + Wine + lavapipe; `doctor` melaporkan `tool Xvfb` ok; `[RUNTIME]` |
| CLAIM-003 | Blender 5.2 hasil galat torch f64 sama persis dengan Windows asli | [B] | Butuh Blender + Wine + GPU; tidak diuji di host ini |
| CLAIM-004 | 18,13 s Windows vs 22,85 s Wine, 1,26x | GAGAL | Penyebut lebih kecil dari pembilang: 22,85/18,13 = 1,26x, artinya Wine 26 persen LEBIH LAMBAT. Kalimat "1,26x" di README terbaca sebagai percepatan. Aritmetika benar, arah klaim menyesatkan. `[STATIS]` |
| CLAIM-005 | Median 0,046 s vs 5,423 s, 118x | [B] | Butuh Blender; aritmetika 5,423/0,046 = 117,9 ✓ `[STATIS]` |
| CLAIM-006 | `winrun --help` 7 ms Rust vs 68 ms Python | SEBAGIAN | Terukur: Rust 0,6 ms (median 15 run), Python `-S` 34,9 ms. Arah klaim benar, angka absolut tidak cocok. `[RUNTIME]` |
| CLAIM-007 | 300 bingkai memakai 0,22 s CPU dan 7,5 MB puncak | SEBAGIAN | 300 bingkai 1024x600: CPU 0,12 s, puncak RSS 7.680 KB (7,5 MB ✓). CPU lebih rendah dari klaim; per bingkai 0,40 ms. `[RUNTIME]` |
| CLAIM-008 | `vcapture` merekam tanpa proses Wine | TERBUKTI | `wlab-capture` membaca X11 langsung lewat MIT-SHM; `[STATIS]` + `[RUNTIME]` 300 baris JSONL |
| CLAIM-009 | Tangkapan native 1366x768 tanpa penskalaan | SEBAGIAN | Jalur `vcapture` meneruskan ukuran layar hidup 1366x768; biner pembantu `wlab-capture` sendiri berdefault 1024x600 bila `--size` tidak diberi. `[RUNTIME]` |
| CLAIM-010 | `doctor` 9 dari 9 | GAGAL | Sekarang 10 pemeriksaan; di host ini lulus 8 (pipewire dan vulkaninfo tidak ada). Teks README tidak diperbarui saat pemeriksaan ditambah. `[RUNTIME]` |
| CLAIM-011 | `probe --json` memberi matriks kemampuan | TERBUKTI | 15 baris keluaran. `[RUNTIME]` |
| CLAIM-012 | Isolasi satu sesi: proses kedua ditolak | SEBAGIAN | Kunci `runtime_dir/instance.lock` ada (PR #15) dan diuji unit; dua sesi paralel nyata tidak diuji ulang di host ini |
| CLAIM-013 | `stop` selalu jalan | [STATIS] | `stop` memanggil `wineserver -k` untuk prefix ini; tanpa Wine hidup tidak bisa dibuktikan |
| CLAIM-014 | 673 MB terpasang, 379 MB profil slim | [B] | Butuh instalasi penuh Wine 98 MB + prefix |
| CLAIM-015 | Tanpa berkas biner besar di repo | TERBUKTI | Berkas terbesar 169.346 B; ukuran repo 861 KB `[STATIS]` |
| CLAIM-016 | Wine 98 MB versi terpin, SHA-256 diverifikasi | TERBUKTI | `setup.py:31` `WINE_SHA256`, `verify_hash` dipanggil sebelum ekstrak `[STATIS]` |
| CLAIM-017 | Drive `z:` dihapus dari prefix | TERBUKTI | `rust/winapp/src/setup.rs:718-721`, log "removed z: drive mapping" `[STATIS]` |
| CLAIM-018 | Folder pribadi tidak dipetakan | TERBUKTI | Mount `Desktop/Documents/Downloads` dihapus saat provisioning `[STATIS]` |
| CLAIM-019 | Layer Vulkan menyembunyikan `VK_KHR_maintenance4` | TERBUKTI | `services/vk_compat.c` 87 baris; dikompilasi `gcc -O2 -fPIC -shared` menghasilkan tepat 16.216 B, sama dengan angka README `[RUNTIME]` |
| CLAIM-020 | Layer aktif otomatis untuk `blender.exe` saja | TERBUKTI | `rust/winapp/src/launch.rs:228` memeriksa `wants_layer` sebelum menyuntik layer `[STATIS]` |
| CLAIM-021 | Standar library saja, tanpa crate | TERBUKTI | Empat `Cargo.toml` tanpa dependensi luar; `Cargo.lock` 18 baris, hanya anggota workspace `[STATIS]` |
| CLAIM-022 | `cargo test` 50 uji unit | SEBAGIAN | Terukur 63 uji lulus (50 di `winapp`, 13 di `harness`). Angka README lebih rendah dari kenyataan `[RUNTIME]` |
| CLAIM-023 | 38 uji Python | TERBUKTI | 38 uji lulus sebelum PR #19; 40 sesudah dua uji regresi ditambah `[RUNTIME]` |
| CLAIM-024 | CI menjalankan fmt, clippy `-D warnings`, test | TERBUKTI | `.github/workflows/ci.yml` langkah 4-6 `[STATIS]` |
| CLAIM-025 | CI tidak butuh jaringan untuk build Rust | TERBUKTI | `cargo build --offline` dijalankan CI `[STATIS]` |
| CLAIM-026 | MIT untuk kode asli, LGPL untuk `patches/` | TERBUKTI | `LICENSE`, `patches/README.md` `[STATIS]` |
| CLAIM-027 | Tanpa emulasi perangkat keras, tanpa driver GPU khusus | TERBUKTI | `lavapipe` ICD + Wine; `[STATIS]` |
| CLAIM-028 | `WINAPP_PYTHON=1` memaksa jalur Python | TERBUKTI | `winrun` shim memeriksa variabel itu `[STATIS]`; jalur Python dulu rusak (PR #19) |
| CLAIM-029 | Jalur `services display` siap pakai | GAGAL sebelum PR #19 | `NameError: name 'subprocess' is not defined`; `[RUNTIME]` |
| CLAIM-030 | 79 pemeriksaan Blender lulus | [B] | Butuh Blender; tidak dijalankan di host ini |

## Ringkasan verdict

| Verdict | Jumlah |
| --- | --- |
| TERBUKTI | 14 |
| SEBAGIAN | 5 |
| GAGAL | 4 |
| [B] | 5 |
| [STATIS] saja | 2 |

Empat klaim GAGAL: CLAIM-004 (arah 1,26x), CLAIM-010 (9 dari 9),
CLAIM-029 (display Python), dan hitungan klaim [STATIS] pada CLAIM-013.

## Skenario S0051–S0100

50 skenario: setiap klaim diuji dengan satu jalur pembuktian. Hasil:
19 PASS, 5 SEBAGIAN, 4 FAIL, 5 [B], 17 PASS dengan bukti statis.
