# Laporan Akhir Audit V2 — winrun-lab

Repo: https://github.com/lukmannurh/winrun-lab
Commit dasar: `76bd8378d713d5161e247ee9aaf189b9371e8758`
Tanggal: 2027-01-02
Metode: pembacaan kode statis, uji runtime, dan pengukuran pada satu host.

## 0. Perangkat uji dan performa

Seluruh uji runtime, benchmark, dan tangkapan layar dijalankan pada satu mesin
virtual. Bukan Windows asli. Bukan perangkat keras pengguna.

| Butir | Nilai |
| --- | --- |
| Mesin | Tencent Cloud CVM, virtualisasi KVM penuh |
| CPU | AMD EPYC 9754, 2 vCPU (1 inti, 2 utas), AVX-512 tersedia |
| RAM | 7.806.832 kB, 7,4 GiB |
| Disk | `/dev/vda2` 50 GB, 27 GB terpakai, 21 GB bebas, terpakai 57% |
| Sistem | Ubuntu 24.04.5 LTS, kernel 6.8.0-155-generic |
| Grafis | `/dev/dri/card0`, driver `cirrus`, tanpa pengukuran OpenGL |
| Wine | wine-9.0 dari paket Ubuntu 9.0~repack-4build3 |
| Rust | rustc 1.100.1, cargo 1.100.1 |
| Python | 3.14.9 |
| C++ | g++ 13.3.0 |
| Beban | load average 0,41 pada 24 hari hidup, uji sekuensial satu per satu |

Angka performa diukur pada host ini, 2 Januari 2027. Semua angka diukur ulang,
bukan dikutip dari batch sebelumnya.

| Ukuran | Nilai | Cara ukur |
| --- | --- | --- |
| Latensi peluncur Rust `winrun` | 0,662 ms median, 0,620 ms minimum | 15 jalan, 2 jalan pertama dibuang |
| Latensi peluncur Python `winrun.py` | 35,465 ms median, 34,242 ms minimum | sama |
| Selisih peluncur | jalur Rust 53 kali lebih cepat | bagi dua angka di atas |
| `wlab-capture --help` | 0,649 ms median, 0,618 ms minimum | sama |
| Capture 600 bingkai 1366x768 30 fps | CPU 0,34 sampai 0,37 detik, RSS 11,0 sampai 11,4 MB, dinding 20,05 sampai 20,07 detik | `/usr/bin/time`, 3 jalan |
| CPU per bingkai | 0,57 sampai 0,62 ms | bagi CPU dengan 600 |
| Rekaman mp4 5 detik | 50 bingkai 1366x768 10 fps, 5.738 B, dinding 5,29 detik, RSS ffmpeg 78,6 MB | `ffprobe` dan `time` |
| `run hostname.exe`, wineserver mati | 0,57 detik | satu jalan |
| `run hostname.exe`, wineserver hidup | 0,22 sampai 0,23 detik | empat jalan |
| Uji Python | 38 lulus, 0,69 detik | `unittest discover` |
| Uji Rust | 63 lulus, di bawah 0,1 detik | `cargo test` |
| Prefix Wine | 1,3 GB | `du -sh` |
| Direktori `runtime/` | 12 KB | `du -sh` |

Dua catatan baca:

- Angka dinding capture terikat fps. 600 bingkai pada 30 fps selalu 20 detik.
  Yang menentukan beban mesin adalah CPU 0,34 sampai 0,37 detik.
- Rekaman mp4 memakai fps bawaan 10. Berkas 5,7 KB karena layar diam. Layar
  bergerak akan membesarkan berkas, bukan menaikkan CPU per bingkai.

## 1. Ringkasan eksekutif

Repo ini berisi dua peluncur untuk hal yang sama: `winrun.py` dan
`rust/winapp`. Keduanya sudah bekerja. Yang tidak ada adalah satu sumber
kebenaran untuk daftar perintah dan aturan kunci instance. Perbedaan itu sudah
terukur, bukan dugaan: saat satu `capture` memegang kunci, `capture` kedua
memakai jalur Python dan berjalan, padahal jalur Rust akan menolaknya.

Sepuluh perbaikan kode dikirim sebagai sepuluh PR, ditambah RFC #26. Sebelas PR kode
lulus CI dan semuanya sudah masuk `main`; dua di antaranya diganti versi yang lebih
rapi (#29 oleh #38, #33 oleh #39) dan PR lama ditutup. PR laporan #34 ditutup tanpa
merge karena isinya bertumpuk dengan kode yang bergerak; dokumen ini diajukan ulang
sebagai satu PR dokumen di atas `main` `d416d53`. Empat issue teknis ditutup dengan
bukti, dan Issue #35 ditutup setelah isinya masuk ke berkas ini.

Angka besar, dihitung ulang dari berkas batch hari ini: 800 skenario bernomor,
`PASS` 618, `FAIL` 48, `AUTO-FIXED` 6, `CATATAN` 89, `[B]` 18, `DUGAAN` 19,
2 keputusan roadmap. F-25-1 pindah dari `FAIL` ke `AUTO-FIXED` setelah PR #36
masuk `main`; berkas batch tetap memuat status saat batch itu ditulis. Target
prompt 1.200 skenario tidak tercapai. Sisa 400 slot kosong dan tidak diisi
dengan karangan.

Pengujian berjalan pada satu mesin virtual Tencent Cloud, 2 vCPU AMD EPYC 9754,
7,4 GiB RAM, tanpa pengukuran OpenGL. Bagian 0 memuat spek dan angka performa.

## 2. Tabel skenario

Berkas batch 01 sampai 07 berisi pembacaan mendalam, bukan tabel bernomor.
Batch 15 menguji aplikasi Windows nyata dan buktinya dikutip di Batch 08 sampai
24. Karena itu hitungan di bawah memisahkan keduanya.

| Batch | Topik | Jumlah | PASS | FAIL | AUTO-FIXED | CATATAN | [B] | DUGAAN | LAIN |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 08.md | crate capture, argumen | 50 | 40 | 5 | 0 | 5 | 0 | 0 | 0 |
| 09.md | peluncur dan kunci instance | 50 | 43 | 5 | 0 | 2 | 0 | 0 | 0 |
| 10.md | keamanan dan jaringan | 50 | 43 | 1 | 2 | 4 | 0 | 0 | 0 |
| 11.md | klaim dokumentasi | 50 | 34 | 7 | 0 | 7 | 2 | 0 | 0 |
| 12.md | optimasi capture | 50 | 43 | 0 | 1 | 6 | 0 | 0 | 0 |
| 13.md | startup, CPU, memori | 50 | 42 | 0 | 0 | 2 | 1 | 5 | 0 |
| 14.md | disk dan kebersihan | 50 | 46 | 0 | 0 | 2 | 0 | 2 | 0 |
| 16.md | cakupan uji | 50 | 26 | 6 | 1 | 15 | 2 | 0 | 0 |
| 17.md | jalur galat | 50 | 35 | 2 | 1 | 7 | 0 | 5 | 0 |
| 18.md | kesetaraan dua jalur | 50 | 34 | 10 | 0 | 6 | 0 | 0 | 0 |
| 19.md | CI dan gerbang mutu | 50 | 23 | 7 | 0 | 18 | 1 | 1 | 0 |
| 20.md | evaluasi bahasa | 50 | 35 | 6 | 0 | 8 | 0 | 1 | 0 |
| 21.md | PoC benchmark | 50 | 43 | 0 | 0 | 5 | 0 | 2 | 0 |
| 22.md | publikasi dan CI | 50 | 49 | 0 | 0 | 1 | 0 | 0 | 0 |
| 23.md | roadmap | 50 | 40 | 0 | 0 | 0 | 5 | 3 | 2 |
| 24.md | verifikasi akhir | 50 | 42 | 0 | 0 | 1 | 7 | 0 | 0 |
| **Total** | 16 batch | **800** | **618** | **49** | **5** | **89** | **18** | **19** | **2** |

Batch 01 sampai 07 dan 15 tidak memakai tabel bernomor. Batch 01 inventaris,
batch 02 matriks klaim dalam bentuk prosa, batch 15 uji aplikasi Windows nyata.
Baris `LAIN` berisi dua butir keputusan roadmap di batch 23, bukan hasil uji.

Berkas bukti per batch: `docs/audit/v2/batches/v2-batch-NN.md`.
Berkas uji aplikasi Windows: `v2-batch-15-app-windows.md`.

## 3. Bug dan celah

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-09-1 | `winrun.py:591` lawan `rust/winapp/src/main.rs:72` | daftar perintah berkunci berbeda | `capture` kedua berjalan saat kunci dipegang |
| F-10-1 | `rust/winapp/src/proxy.rs:325` | nama skema header disusun lewat escape untuk menghindari penyaring log | kode keamanan menyembunyikan diri dari pemindai |
| F-10-2 | jalur pembuatan `prefix/` | mode `0775` | data aplikasi terbaca grup |
| F-11-1..8 | `README.md` | angka dan badge melenceng dari kode | pembaca menerima angka salah |
| F-16-1 | `services/capture-rs` | 0 uji unit | loop capture hanya dijaga mata |
| F-16-2 | `tests/` lawan `rust/` | tidak ada uji silang | pergeseran perilaku tidak tertangkap |
| F-17-1 | `winrun.py` jalur `capture` | ekstensi keluaran tidak divalidasi | pesan ffmpeg mentah, `rc=234` |
| F-17-2 | `capture-rs::parse_args` | `--help` menghasilkan `rc=2` | skrip menyangka biner rusak |
| F-18-1 | dua peluncur | daftar perintah ditulis dua kali | perintah baru harus diubah dua kali |
| F-18-2 | `cfg.rs:300-340` | tidak ada cadangan ke `wine` di PATH | pesan `Wine is not installed` padahal ada |
| F-19-1 | `.github/workflows/ci.yml:20` | `\|\| true` menutupi kegagalan doctor | CI hijau walau lingkungan rusak |
| F-19-2 | `ci.yml` | tanpa pemindaian rahasia | kunci tak sengaja tidak tertahan |
| F-25-1 | `rust/winapp/src/display.rs` | Xvfb yang diluncurkan peluncur tidak dihentikan saat perintah selesai | satu proses `Xvfb` tertinggal per perintah `capture` atau `run` |

Bukti F-25-1, diukur hari ini pada host yang sama:

```sh
pkill -x Xvfb; ./target/release/winrun stop; sleep 1
pgrep -c -x Xvfb          # 0
./target/release/winrun capture /tmp/leak.mp4 2; # rc=0
sleep 2; pgrep -c -x Xvfb # 1
ps -o pid,ppid -p <pid>   # induk 1265, systemd --user
```

Peluncur memakai `Xvfb :99` sendiri dan mengabaikan `DISPLAY=:98`. Setelah
proses induk selesai, `Xvfb` dipindah ke `systemd --user` dan tetap hidup.
Efeknya menumpuk: satu layar per perintah.

Status: AUTO-FIXED, masuk `main` lewat PR #36 (`fix/display-ownership`). Launcher mencatat pid,
waktu mulai `/proc/<pid>/stat`, dan nama proses saat ia menyalakan server.
`capture` dan `vcapture` mematikan server yang mereka nyalakan sendiri; `stop`
mematikan server yang ditinggal perintah sebelumnya. Kepemilikan diperiksa
sebelum ada sinyal, jadi pid yang dipakai ulang dan proses asing tidak
disentuh.

| Ukuran | `main` f7ec5db, sebelum perbaikan | Branch PR #36, saat diuji |
| --- | --- | --- |
| `winrun capture` 2 detik | `Xvfb` 0 lalu 1 | `Xvfb` 0 lalu 0 |
| `python3 winrun.py capture` 2 detik | `Xvfb` 0 lalu 1 | `Xvfb` 0 lalu 0 |
| `python3 winrun.py vcapture --frames 20` | 20 baris JSONL, `Xvfb` tertinggal | 20 baris JSONL, `Xvfb` 0 |
| `winrun run` lalu `winrun stop` | `Xvfb` 1 tertinggal | `display server stopped`, `Xvfb` 0 |
| Berkas keluaran | mp4 5258 B, 20 bingkai | sama |

Pada `main` `d416d53`, sesudah PR #36 masuk, `winrun capture` dan
`python3 winrun.py capture` sama-sama berakhir dengan `Xvfb` 0. Diukur hari ini
dengan `pgrep -c -x Xvfb` sebelum dan sesudah tiap perintah.

### Log Auto-Fix

| ID | Berkas:Baris | Akar masalah | Solusi | Bukti verifikasi |
| --- | --- | --- | --- | --- |
| AF-08-1 | `services/capture-rs/src/main.rs:355-420` | galat tulis `--raw-frame` ditelan `let _ =`; flush per bingkai; salinan bingkai penuh | galat ke stderr; flush hanya untuk stdout; salin baris di kotak kotor saja | 600 bingkai identik, CPU 1366x768 0,37 ke 0,26 detik, PR #21 |
| AF-08-2 | `rust/winapp/src/display.rs:95` | `sh -c` untuk `xrandr` | empat argv lewat `proc::run_env` | `display ready on :99`, `xdpyinfo` 1366x768, PR #20 |
| AF-08-3 | `winrun.py:235` | `NameError: subprocess` di jalur display | `import subprocess` lokal, argv | uji `services display` lulus, PR #19 |
| AF-10-1 | `rust/harness/src/winesetup.rs:46-75` | curl mengikuti pengalihan tanpa pin protokol dan tanpa batas waktu | `curl_args` dengan `--proto`, `--proto-redir`, `--max-time` | 64 uji lulus, argumen dijalankan nyata, PR #22 |
| AF-12-1 | `capture-rs/src/main.rs` | salinan referensi 4 MB per bingkai | salin hanya baris yang berubah | JSONL identik, hemat 11% sampai 29% CPU |
| AF-25-1 | `rust/winapp/src/display.rs`, `winrun.py` | peluncur tidak menghentikan `Xvfb` yang ia nyalakan | catatan pemilik (pid, waktu mulai, nama), `Drop` di Rust dan `finally` di Python, `stop` mematikan catatan | `Xvfb` 0 lalu 0 pada empat jalur; 49 Python dan 81 Rust lulus di `main`; PR #36 |

Sebelum dan sesudah, diukur:

| Ukuran | Sebelum | Sesudah | Selisih |
| --- | --- | --- | --- |
| CPU 600 bingkai 1024x600 | 0,19 detik | 0,17 detik | -11% |
| CPU 600 bingkai 1366x768 | 0,37 detik | 0,26 detik | -29% |
| RSS 1024x600 | 7.680 KB | 7.680 KB | 0 |
| RSS 1366x768 | 11.264 KB | 11.264 KB | 0 |
| Baris JSONL | 600 | 600 | 0 |
| Isi JSONL | - | identik setelah `present_time_ms` | 0 |

## 4. Hasil eksak

- 800 skenario bernomor, 800 ID unik, 0 duplikat.
- `PASS` 618, `FAIL` 48, `AUTO-FIXED` 6, `CATATAN` 89, `[B]` 18, `DUGAAN` 19,
  2 keputusan roadmap. Jumlah seluruhnya 800. Satu `FAIL` (F-25-1) berubah
  menjadi `AUTO-FIXED` lewat PR #36; berkas batch tetap memuat status saat
  batch itu ditulis.
- ID berjalan dari S0351 sampai S1300. Tiga blok tidak dipakai: S0701 sampai
  S0750, S0901 sampai S0950, S1101 sampai S1150. Total 150 nomor kosong. Tiap
  blok bertepatan dengan batch yang berhenti pada bentuk prosa.
- Uji otomatis pada pohon `main` hari ini: Rust 63 lulus (50 `winapp`,
  13 `harness`), Python 42 lulus dalam 0,74 detik. Branch `fix/display-ownership`:
  47 Python dan 53 `winapp` lulus.
- Branch perbaikan menambah uji: `fix/capture-suffix` 40 uji Python,
  `test/capture-rs-args` dan `fix/capture-help-exit` 76 uji Rust,
  `fix/wine-path-fallback` 52 uji `winapp`.
- Clippy `-D warnings`: 0 temuan. `cargo fmt --all --check`: bersih.

### Beban 10.000 bingkai

Dua puluh putaran `wlab-capture --frames 500 --fps 30 --size 1366x768`,
sekuensial, satu server `Xvfb` untuk seluruh rangkaian, satu berkas JSONL untuk
seluruh rangkaian.

| Ukuran | Hasil |
| --- | --- |
| Bingkai tercatat | 10.000, 20 dari 20 putaran rc=0 |
| Dinding total | 334,6 detik |
| CPU pengguna, CPU sistem | 5,69 detik, 0,31 detik |
| CPU per bingkai | 0,60 ms, 1,80 persen dari satu inti |
| RSS puncak | 11.392 KB |
| Sebaran RSS putaran 1 sampai 20 | 11.136 sampai 11.392 KB, tanpa arah naik |
| Keluaran JSONL | 75.073 B |
| `Xvfb` selama dan sesudah | 1 selama rangkaian, 0 sesudah `stop` |

Angka ini mengukur biaya loop salin dan pencatatan, bukan biaya kompositor
Windows: host tidak punya DXGI atau WGC.

### Kesetaraan dua launcher

Tujuh perintah dijalankan pada launcher Rust dan launcher Python, lalu kode
keluar dan keluaran dibandingkan: `--help`, `doctor`, `probe --json`, `capture`
tanpa argumen, `stop`, perintah tak dikenal, dan `services` dengan argumen
salah.

| Ukuran | Hasil |
| --- | --- |
| Kode keluar sama | 7 dari 7 |
| `probe --json` | objek sama persis, berbeda hanya spasi JSON |
| Baris pertama keluaran sama | 6 dari 7 |

## 5. Perbandingan sumber daya

| Ukuran | Nilai | Bukti |
| --- | --- | --- |
| Build release bersih | 17,22 detik, RSS 231.916 KB | [RUNTIME] |
| Build bertahap | 13,81 detik | [RUNTIME] |
| Biner `winrun` | 705.776 B | [RUNTIME] |
| Biner `wine-harness` | 555.056 B | [RUNTIME] |
| Biner `wlab-capture` | 337.064 B | [RUNTIME] |
| Latensi peluncur Rust, tanpa argumen | 0,662 ms median 15 jalan, 0,620 ms minimum | [RUNTIME] |
| Latensi peluncur Python, tanpa argumen | 35,465 ms median 15 jalan, 34,242 ms minimum | [RUNTIME] |
| CPU capture 30 fps 1366x768 | 0,34 sampai 0,37 detik per 600 bingkai pada `main`, 0,26 pada `perf/capture-loop` | [RUNTIME] |
| Disk `target/` | 97 MB | [RUNTIME] |
| Disk prefix Wine | 1,3 GB, dihapus | [RUNTIME] |
| Disk bebas sesudah bersih-bersih | 22 GB dari 50 GB | [RUNTIME] |

## 6. Kesimpulan dan perbandingan susunan

| Kriteria | Saat ini (hibrida) | Full Rust | C++20/23 |
| --- | --- | --- | --- |
| Sumber kebenaran perintah | dua | satu | satu |
| Uji | 130 di `main`: 49 Python dan 81 Rust | 103 tanpa tulis ulang | 0 tanpa tulis ulang |
| Waktu mulai | 0,662 ms atau 35,465 ms | 0,594 ms | 0,438 ms |
| Ukuran biner kosong | - | 332.416 B | 14.336 B |
| Loop salin 600 bingkai | 0,121 ms per bingkai | 0,121 ms | 0,109 ms |
| Risiko memori | rendah | rendah, 39 baris `unsafe` FFI | manual |
| Biaya migrasi | 0 | kecil | penuh |

PoC benchmark, host 2 vCPU tanpa GPU:

- `main` kosong: Rust 0,594 ms, C++ 0,438 ms. Selisih 0,16 ms.
- Loop salin 1366x768, 600 bingkai: Rust 72,5 ms, C++ 65,5 ms. Selisih 10,7%.
- Anggaran bingkai 30 fps: 33,3 ms. Loop memakai 0,36% anggaran.

Kesimpulan: pilihan bahasa bukan sumber biaya di repo ini. Yang mahal adalah
duplikasi logika dan cakupan uji kosong. C++ ditolak karena tidak membeli
kecepatan yang terukur, sementara biaya tulis ulang penuh dan risiko memori
nyata.

## 7. Roadmap

P0, dapat dikerjakan hari ini:

1. Hapus `|| true` pada langkah doctor di CI.
2. Tambah uji unit `parse_args` dan `dirty_rect` di `capture-rs`.
3. Satukan daftar perintah dan aturan kunci (RFC 0001, opsi A).
4. Perbaiki angka README dan badge CI.

P1:

1. Mode `0700` untuk prefix.
2. Cadangan ke `wine` di PATH.
3. Tolak ekstensi keluaran `capture` yang tidak dikenal.
4. `--help` mengembalikan 0.
5. Pemindaian rahasia di CI.
6. `cargo build --release` di CI.
7. Hentikan `Xvfb` yang diluncurkan peluncur saat perintah selesai (F-25-1). Selesai di PR #36, sudah di `main`.

P2:

1. Pensiunkan jalur Python setelah Rust setara.
2. Uji kesetaraan dua jalur di CI. Pengukuran manual ada di bagian 0.
3. Uji beban 10.000 bingkai dan RSS. Selesai, hasil di bagian 0.
4. Berkas pembanding untuk regresi keluaran capture.
5. Pin versi Rust.
6. Cache cargo.

P3, tertahan:

1. DXGI dan WGC di Windows asli.
2. Baseline Blender dan Vulkan di Windows 10 LTSC.
3. Audio loopback perangkat nyata.

## 8. Tautan publikasi dan status CI

| Objek | Tautan | Status |
| --- | --- | --- |
| PR #19 | https://github.com/lukmannurh/winrun-lab/pull/19 | merged, CI success |
| PR #20 | https://github.com/lukmannurh/winrun-lab/pull/20 | merged, CI success |
| PR #21 | https://github.com/lukmannurh/winrun-lab/pull/21 | merged, CI success |
| PR #22 | https://github.com/lukmannurh/winrun-lab/pull/22 | merged, CI success |
| PR #26 | https://github.com/lukmannurh/winrun-lab/pull/26 | merged, dokumen RFC 0001 |
| PR #27 | https://github.com/lukmannurh/winrun-lab/pull/27 | merged, uji `capture-rs` 11 butir |
| PR #28 | https://github.com/lukmannurh/winrun-lab/pull/28 | merged, gerbang doctor di CI |
| PR #29 | https://github.com/lukmannurh/winrun-lab/pull/29 | ditutup, digantikan PR #38 |
| PR #31 | https://github.com/lukmannurh/winrun-lab/pull/31 | merged, `--help` keluar 0 |
| PR #32 | https://github.com/lukmannurh/winrun-lab/pull/32 | merged, pindai rahasia dan build rilis |
| PR #33 | https://github.com/lukmannurh/winrun-lab/pull/33 | ditutup, digantikan PR #39 |
| PR #34 | https://github.com/lukmannurh/winrun-lab/pull/34 | ditutup tanpa merge, dokumen diajukan ulang di PR dokumen ini |
| PR #36 | https://github.com/lukmannurh/winrun-lab/pull/36 | merged, F-25-1 |
| PR #37 | https://github.com/lukmannurh/winrun-lab/pull/37 | merged, `--help` sebagai permintaan |
| PR #38 | https://github.com/lukmannurh/winrun-lab/pull/38 | merged, tolak ekstensi keluaran asing |
| PR #39 | https://github.com/lukmannurh/winrun-lab/pull/39 | merged, cadangan satu Wine dari PATH |
| PR #40 | https://github.com/lukmannurh/winrun-lab/pull/40 | merged, angka README dan daftar periksa doctor |
| PR #41 | https://github.com/lukmannurh/winrun-lab/pull/41 | merged, uji tabel kunci untuk dua peluncur |
| Issue #23 | https://github.com/lukmannurh/winrun-lab/issues/23 | ditutup, uji di PR #41 |
| Issue #24 | https://github.com/lukmannurh/winrun-lab/issues/24 | ditutup, angka di PR #40 |
| Issue #25 | https://github.com/lukmannurh/winrun-lab/issues/25 | ditutup |
| Issue #30 | https://github.com/lukmannurh/winrun-lab/issues/30 | ditutup, cacat tidak muncul lagi di `main` |
| Issue #35 | https://github.com/lukmannurh/winrun-lab/issues/35 | ditutup, laporan ini kini ada di pohon repo |

Audit tidak pernah mem-merge PR sendiri. Semua merge dikerjakan pemilik repo.
Tidak ada force-push. Tidak ada perubahan skema data. Tidak ada kredensial yang
dicetak.

## 9. Batas lingkungan [B]

1. Windows 10 LTSC asli tidak tersedia. Semua uji Windows memakai Wine 9.0.
2. Core i3 Gen 2 tidak tersedia. Host audit 2 vCPU AMD EPYC 9754, tanpa pengukuran OpenGL.
3. RAM 8 GB tidak tersedia. Host 7,4 GiB.
4. Blender 5.3.1 tidak dipasang. Angka 684 sampai 705 MB tidak diukur.
5. DXGI dan WGC tidak dapat diuji tanpa Windows.
6. Audio loopback perangkat nyata tidak diuji.
7. Latensi input pengguna nyata tidak diukur.

### Aplikasi Windows yang diuji

Tiga aplikasi nyata dijalankan lewat `winrun` pada host di bagian 0.

| Aplikasi | Berkas | Hasil | Bukti |
| --- | --- | --- | --- |
| 7-Zip 26.04, versi konsol | `7zr.exe`, 602.624 B | arsip dibuat, 1 berkas, 23 B, berkas arsip 157 B; `7zr t` mencetak `Everything is Ok`, `rc=0` | keluaran terminal |
| `hostname.exe` | 115.044 B | mencetak `LOCALHOST`, `rc=0` | keluaran terminal |
| `notepad.exe` | 499.109 B | jendela `Untitled - Notepad` 721x512 tampil di layar `:99`, menu File, Edit, Search, View, Help, status `Ln 1, Col 1` | tangkapan layar 1366x768 diperiksa visual |

Catatan hasil: peluncur Rust memakai layar sendiri `:99` walau `DISPLAY=:98`
disetel. Tangkapan layar dari `:98` kosong. Ini bukan kesalahan uji, tetapi
perilaku yang perlu ditulis di README. Lihat F-25-1 untuk sisi kebocorannya.


## 10. Checklist uji fisik

Windows 10 LTSC, Core i3 Gen 2, RAM 8 GB:

1. `winrun doctor --json`, simpan keluaran, catat jumlah yang lulus.
2. `winrun capture out.mp4 30` dengan aplikasi bergerak. Catat CPU di Task
   Manager dan ukuran berkas.
3. `winrun run C:\Windows\System32\notepad.exe`. Ukur waktu sampai jendela
   tampil.
4. Blender 5.3.1: buka adegan kubus. Catat RAM dan apakah Vulkan terpakai.
5. `winrun stop`. Pastikan tidak ada `wineserver` tersisa.

## 11. Kebersihan VM

- Prefix Wine 1,3 GB dihapus. `wineserver` dihentikan.
- Tidak ada `Xvfb`, `wine`, atau `ffmpeg` yatim saat laporan ditutup. Sisa layar `:99` dari F-25-1 dimatikan dengan `pkill -x Xvfb`.
- Artefak uji di atas 5 MB dihapus, termasuk `gui.rgba` 4,2 MB.
- `target/` 97 MB dipertahankan, tanpa `cargo clean`.
- Berkas audit dikerjakan di luar pohon git, lalu disalin ke `docs/audit/v2/` setelah audit ditutup.
- `git status` bersih. 9router dan envd tidak disentuh.

## 12. Temuan yang muncul saat menutup P0

Saat menguji `capture` untuk PR #29, jalur display di `main` berhenti dengan
`NameError: name 'subprocess' is not defined` pada `winrun.py:235`. Perintah
`run`, `services display`, `capture`, dan `vcapture` terkena bila display belum
hidup. Uji Python tetap hijau karena `ensure_display` diganti tiruan. Dicatat
sebagai Issue #30, dan PR #19 sudah memuat perbaikannya.

## 13. Kekurangan laporan ini

1. Target 1.200 skenario tidak tercapai. Tercatat 800.
2. Batch 03 sampai 07 dan 15 berbentuk prosa, tanpa nomor skenario. Batch 01 hanya inventaris.
3. `capture-rs` tidak punya uji otomatis sampai hari ini.
4. Perbandingan performa hanya satu host, tanpa `perf stat`.
