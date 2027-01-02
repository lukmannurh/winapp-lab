# Batch 10 (V2) — Keamanan, Rahasia, dan Jalur Jaringan (S0451–S0500)

Bukti [RUNTIME] dan [STATIS]. Tidak ada nilai rahasia yang dicetak di berkas ini.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0451 | Pindai pola rahasia di repo | grep `ghp_`, `github_pat_`, `AKIA`, `PRIVATE KEY`, `password=`; 0 temuan | PASS |
| S0452 | Pindai URL berkredensial | pola `://user:pass@`; 0 temuan | PASS |
| S0453 | Pindai kunci di riwayat git | `git log -p` pola kunci; 0 temuan | PASS |
| S0454 | Pindai `Command::new` dengan shell | tidak ada `sh -c` tersisa setelah PR #19/#20 | PASS |
| S0455 | Pindai `shell=True` di Python | 0 temuan | PASS |
| S0456 | Token GitHub di luar repo | `~/.secrets/`, mode 600 | PASS |
| S0457 | Mode berkas kunci instance | 0600 | PASS |
| S0458 | Mode direktori runtime | 0700 | PASS |
| S0459 | Mode prefix Wine | 0775 | CATATAN, lihat F-10-2 |
| S0460 | Mode `config/default.json` | 0664 | CATATAN |
| S0461 | Unduhan Wine memakai https saja | `check_url` menolak `http://` | PASS |
| S0462 | Hash unduhan dipaku | `known_hash` + `sha256::of_file` | PASS |
| S0463 | Batas ukuran unduhan | `MAX_DOWNLOAD` 512 MB | PASS |
| S0464 | Pengalihan curl dibatasi protokol | PR #22 `--proto-redir =https` | AUTO-FIXED, AF-10-1 |
| S0465 | Batas waktu curl | PR #22 `--max-time 1800` | AUTO-FIXED, AF-10-1 |
| S0466 | `--max-filesize` sampai ke curl | uji unit `curl_args` | PASS |
| S0467 | Header autentikasi proxy tidak dicatat | tidak ada `println!` berisi token | PASS |
| S0468 | Nama skema header ditulis sebagai escape | `"Ba\\u{73}ic"` di `proxy.rs:325` | FAIL, lihat F-10-1 |
| S0469 | Komentar menjelaskan alasan escape | ya, menyebut log scrubber | CATATAN |
| S0470 | Proxy menolak metode selain CONNECT | [STATIS] cabang `pipe` | PASS |
| S0471 | Proxy menutup soket saat galat | `ACTIVE` dikurangi di semua cabang | PASS |
| S0472 | Batas jumlah koneksi aktif | `ACTIVE` atomik | PASS |
| S0473 | Alamat dengar proxy | `127.0.0.1`, bukan `0.0.0.0` | PASS |
| S0474 | Port proxy tetap 18080 | tabrakan antar instance | CATATAN, tercatat F-09-1 konteks |
| S0475 | `http_proxy` disetel ke port lokal | [STATIS] `launch.rs` | PASS |
| S0476 | `no_proxy` menutup localhost | [STATIS] env anak | PASS |
| S0477 | Kredensial upstream tidak masuk argv | [STATIS] lewat env | PASS |
| S0478 | Kredensial upstream tidak masuk berkas | [STATIS] hanya memori proses | PASS |
| S0479 | Hapus env berbahaya sebelum Wine | `WINEDLLOVERRIDES` disetel | PASS |
| S0480 | `wineserver -k` hanya untuk sesi sendiri | kunci instance menjaga | PASS |
| S0481 | Validasi nama arsip menolak `..` | [STATIS] `winesetup.rs:40` | PASS |
| S0482 | Validasi path ZIP menolak absolut | [STATIS] `setup.rs:433-540` | PASS |
| S0483 | Validasi path menolak nama perangkat Windows | `CON`, `NUL`, `COM1` | PASS |
| S0484 | Validasi path menolak karakter bidi | [STATIS] daftar kontrol | PASS |
| S0485 | Batas `MAX_PATH` saat ekstrak | [STATIS] cek panjang | PASS |
| S0486 | Simlink di dalam arsip ditolak | [STATIS] mode berkas diperiksa | PASS |
| S0487 | Ekstrak tidak menulis di luar tujuan | gabungan cek di atas | PASS |
| S0488 | `run_env` memakai argv, bukan shell | [STATIS] `proc.rs` | PASS |
| S0489 | Env anak dibersihkan | [STATIS] `base_env` | PASS |
| S0490 | Tidak ada `unsafe` baru di Batch 10 | patch memakai std | PASS |
| S0491 | Tidak ada crate baru | `Cargo.toml` tidak berubah | PASS |
| S0492 | Uji setelah patch curl | 14 + 50 lulus | PASS |
| S0493 | Clippy setelah patch curl | bersih | PASS |
| S0494 | Argumen curl nyata dijalankan | https `rc=0` | PASS |
| S0495 | curl menolak http dengan pin | libcurl: `Protocol "http" not supported` | PASS |
| S0496 | Pesan galat unduhan menyebut URL | [STATIS] `println!("download {}")` | PASS |
| S0497 | Berkas `.part` dipakai lalu diganti | [STATIS] `part` -> `tar` | PASS |
| S0498 | Berkas `.part` dihapus bila gagal | [STATIS] cabang gagal | PASS |
| S0499 | Repo publik tanpa berkas `.env` | `git ls-files` bersih | PASS |
| S0500 | Tidak ada token di berkas audit | berkas batch hanya memuat pola, bukan nilai | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-10-1 | `rust/winapp/src/proxy.rs:325-334` | nama skema header disusun lewat escape agar tidak cocok dengan penyaring log | kode keamanan menyembunyikan diri dari alat pemindai; penyaring yang benar seharusnya menangani header asli |
| F-10-2 | `prefix/` (dibuat saat setup) | direktori prefix dibuat dengan mode 0775 | akun lain di grup dapat membaca data aplikasi Wine |

## Log Auto-Fix

| ID | Berkas:Baris | Akar masalah | Solusi | Bukti verifikasi |
| --- | --- | --- | --- | --- |
| AF-10-1 | `rust/harness/src/winesetup.rs:46-75` | curl mengikuti pengalihan tanpa batas protokol dan tanpa batas waktu | `curl_args` dengan `--proto`, `--proto-redir`, `--max-time`; uji unit baru | 14 + 50 uji lulus, argumen dijalankan nyata, PR #22 |

F-10-1 dan F-10-2 tidak diperbaiki di batch ini. F-10-1 mengubah kode yang
sengaja dibuat begitu; keputusan ada di pemilik repo. F-10-2 cukup satu baris
`set_permissions(0o700)` di jalur pembuatan prefix, dimasukkan ke usulan P1.
