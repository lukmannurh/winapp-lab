# Batch 08 (V2) — Audit Statis dan Uji `capture-rs` (S0351–S0400)

Ruang lingkup: `services/capture-rs/src/main.rs` (657 baris), jalur tulis
keluaran, manajemen resource X11, dan klaim "seluruh workspace teruji".

Bukti: [STATIS] pembacaan kode, [RUNTIME] eksekusi `wlab-capture` di `:99`.

## Matriks

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0351 | Hitung LOC Rust tiga crate | 7473 baris (wc -l) | PASS |
| S0352 | Hitung `unwrap`/`expect` di winapp | 54 titik | FAIL, lihat F-08-1 |
| S0353 | Hitung baris `unsafe` | 39 baris, semua FFI X11/shm/select | PASS |
| S0354 | Uji unit crate capture-rs | target uji 0 | FAIL, lihat F-08-2 |
| S0355 | `--fps 0` | `rc=2`, `fps 1..30` | PASS |
| S0356 | `--size 0x0` | `rc=2`, `size maksimum 3840x2160` | PASS |
| S0357 | Batas `--frames` | `rc=2` di luar `1..600` | PASS |
| S0358 | Tulis `--raw-frame` gagal | `let _ = fs::write` menelan galat | FAIL, lihat F-08-5 |
| S0359 | Flush setiap baris JSONL | flush per bingkai | FAIL, lihat F-08-6 |
| S0360 | Salin bingkai referensi | salin penuh tiap bingkai | FAIL, lihat F-08-7 |
| S0361 | Format JSONL stabil setelah patch | 600 baris identik (present_time_ms dibuang) | PASS |
| S0362 | Jumlah bingkai tepat | 600 dari 600 | PASS |
| S0363 | `dirty_rects` pada layar diam | 1 berubah dari 600 | PASS |
| S0364 | Rect bingkai pertama | `[[0, 0, W, H]]` | PASS |
| S0365 | Rect dalam batas layar | klamp lewat `min/max` + `a.height` | PASS |
| S0366 | `accumulated_frames` bernilai 0/1 | ikut nilai rect | PASS |
| S0367 | `source` tetap `virtual-xvfb` | konstan | PASS |
| S0368 | `item.width/height` sama dengan argumen | dicek 1024x600 dan 1366x768 | PASS |
| S0369 | Penggunaan CPU 600 bingkai 1024x600 | 0,19 detik sebelum, 0,17 detik sesudah | PASS |
| S0370 | Penggunaan CPU 600 bingkai 1366x768 | 0,37 detik sebelum, lihat Batch 12 | PASS |
| S0371 | RSS capture 1024x600 | 7.680 KB | PASS |
| S0372 | RSS capture 1366x768 | 11.264 KB | PASS |
| S0373 | Ukuran keluaran 600 bingkai | 90.173 B | PASS |
| S0374 | Tulis ke stdout (`--out -`) | flush per baris dipertahankan | PASS |
| S0375 | Tulis ke berkas | flush akhir + pesan galat | PASS |
| S0376 | `--raw-frame` menulis tepat W*H*4 | 4.196.352 B untuk 1366x768 | PASS |
| S0377 | `--raw-frame` hanya bingkai pertama | flag `dumped` | PASS |
| S0378 | Galat tulis `--raw-frame` terlihat | `eprintln` + kode keluar tetap 0 | CATATAN |
| S0379 | Kebocoran shm | `shmctl(IPC_RMID)` dipanggil | PASS |
| S0380 | Kebocoran Display X11 | `close_display` dipanggil | PASS |
| S0381 | Kebocoran Image X11 | `x.free(img)` dipanggil | PASS |
| S0382 | Jalur galat setelah `XShmCreateImage` gagal | dibersihkan lalu keluar 1 | PASS |
| S0383 | `select` dengan fd besar | slot >= 16 jatuh ke sleep | CATATAN |
| S0384 | Waktu tunggu `select` negatif | tidak mungkin dari `next` | PASS |
| S0385 | Panjang path keluaran | tidak dibatasi, `fs::write` yang menolak | CATATAN |
| S0386 | Argumen tak dikenal | ditolak `parse_args` dengan pesan | PASS |
| S0387 | `--help` | `rc=2`, teks `pakai:` | CATATAN |
| S0388 | Kode keluar bila display mati | 1 + pesan | PASS |
| S0389 | Kode keluar bila MIT-SHM tidak ada | fallback `XGetImage` | PASS |
| S0390 | Path keluaran di luar direktori kerja | diterima apa adanya | CATATAN |
| S0391 | Nama berkas dengan spasi | aman, argv tidak lewat shell | PASS |
| S0392 | Injeksi shell lewat `--out` | tidak ada shell | PASS |
| S0393 | Nol `unsafe` baru di patch | patch hanya std | PASS |
| S0394 | Nol crate eksternal baru | Cargo.toml tidak berubah | PASS |
| S0395 | Format `cargo fmt` | lulus | PASS |
| S0396 | `clippy -D warnings` | lulus (semua crate) | PASS |
| S0397 | Uji workspace | 13 + 50 lulus | PASS |
| S0398 | Build release | 17,06 detik, `CARGO_BUILD_JOBS=1` | PASS |
| S0399 | Ukuran biner `wlab-capture` | 337.064 B | PASS |
| S0400 | Regresi keluaran setelah patch | identik, bukan hanya mirip | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-08-1 | `rust/winapp/src/*.rs` | 54 `unwrap`/`expect` pada jalur yang bisa gagal | proses panik, bukan pesan galat |
| F-08-2 | `services/capture-rs` | tidak ada satu pun uji unit | regresi tidak tertangkap `cargo test` |
| F-08-5 | `main.rs:611` | `let _ = fs::write(...)` | `--raw-frame` gagal senyap |
| F-08-6 | `main.rs` loop | `sink.flush()` tiap bingkai | syscall sia-sia, CPU naik |
| F-08-7 | `main.rs` loop | salin bingkai penuh tiap bingkai | 2,4 MB per bingkai untuk layar diam |

## Log Auto-Fix

| ID | Berkas:Baris | Akar masalah | Solusi | Bukti verifikasi |
| --- | --- | --- | --- | --- |
| AF-08-1 | `services/capture-rs/src/main.rs:611` | galat tulis `--raw-frame` ditelan | `eprintln!` dengan path dan sebab | [STATIS] `cargo clippy -D warnings` lulus |
| AF-08-2 | `services/capture-rs/src/main.rs:647` | flush tiap bingkai | flush hanya bila `--out -`, flush akhir setelah loop | [RUNTIME] 600 bingkai identik |
| AF-08-3 | `services/capture-rs/src/main.rs:660` | salin penuh tiap bingkai | salin hanya kotak kotor per baris | [RUNTIME] CPU 0,19 -> 0,17 detik (1024x600) |

F-08-1 dan F-08-2 belum diperbaiki. Alasan: F-08-1 menyentuh 54
titik di 12 berkas dan butuh satu branch khusus; F-08-2 butuh harness X11 tiruan.

Validasi argumen ternyata sudah ada: rentang frames 1..600, fps 1..30, size
maksimum 3840x2160, dan format WxH. Dugaan awal salah, dicatat di sini.

## Catatan metode

`present_time_ms` berubah tiap jalan, jadi perbandingan keluaran membuang medan
itu. Sisa 600 baris dibandingkan penuh dan hasilnya identik.

## Koreksi

Dugaan awal menyebut `--fps 0` dan `--size 0x0` lolos validasi. Uji runtime
membantahnya: keduanya keluar `rc=2` dengan pesan rentang. Baris matriks sudah
dikoreksi. `--help` tidak ada; program mencetak `pakai:` lalu keluar `rc=2`.
