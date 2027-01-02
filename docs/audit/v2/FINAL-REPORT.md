# Laporan Akhir Audit V2 — winrun-lab

Repo: https://github.com/lukmannurh/winrun-lab
Commit dasar: `76bd8378d713d5161e247ee9aaf189b9371e8758`
Tanggal: 2027-01-02
Metode: pembacaan kode statis, uji runtime, dan pengukuran pada satu host.

## 1. Ringkasan eksekutif

Repo ini berisi dua peluncur untuk hal yang sama: `winrun.py` dan
`rust/winapp`. Keduanya sudah bekerja. Yang tidak ada adalah satu sumber
kebenaran untuk daftar perintah dan aturan kunci instance. Perbedaan itu sudah
terukur, bukan dugaan: saat satu `capture` memegang kunci, `capture` kedua
memakai jalur Python dan berjalan, padahal jalur Rust akan menolaknya.

Delapan perbaikan dikirim sebagai tujuh PR kode dan satu PR dokumen. Tujuh PR
lulus CI. Tidak ada yang di-merge. Empat issue mencatat temuan yang butuh
keputusan pemilik repo.

Angka besar: 830 skenario bernomor, 52 `FAIL`, 5 `SEBAGIAN`, 5 `AUTO-FIXED`,
22 `[B]`, 19 `DUGAAN`, 90 `CATATAN`, 637 `PASS`. Target prompt 1.200 skenario
tidak tercapai. Sisa 370 slot kosong dan tidak diisi dengan karangan.

## 2. Tabel skenario

Berkas batch 01 sampai 07 berisi pembacaan mendalam, bukan tabel bernomor.
Batch 15 menguji aplikasi Windows nyata dan buktinya dikutip di Batch 08 sampai
24. Karena itu hitungan di bawah memisahkan keduanya.

| Batch | Topik | Jumlah | PASS | SEBAGIAN | FAIL | AUTO-FIXED | CATATAN | [B] | DUGAAN |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 01 | inventaris repo | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 02 | matriks klaim | 30 | 17 | 5 | 3 | 0 | 1 | 4 | 0 |
| 08 | crate capture, argumen | 50 | 40 | 0 | 5 | 0 | 5 | 0 | 0 |
| 09 | peluncur dan kunci | 50 | 43 | 0 | 5 | 0 | 2 | 0 | 0 |
| 10 | keamanan dan jaringan | 50 | 43 | 0 | 1 | 2 | 4 | 0 | 0 |
| 11 | klaim dokumentasi | 50 | 34 | 0 | 7 | 0 | 7 | 2 | 0 |
| 12 | optimasi capture | 50 | 43 | 0 | 0 | 1 | 6 | 0 | 0 |
| 13 | startup, CPU, memori | 50 | 42 | 0 | 0 | 0 | 2 | 1 | 5 |
| 14 | disk dan kebersihan | 50 | 46 | 0 | 0 | 0 | 2 | 0 | 2 |
| 16 | cakupan uji | 50 | 26 | 0 | 6 | 1 | 15 | 2 | 0 |
| 17 | jalur galat | 50 | 35 | 0 | 2 | 1 | 7 | 0 | 5 |
| 18 | kesetaraan dua jalur | 50 | 34 | 0 | 10 | 0 | 6 | 0 | 0 |
| 19 | CI dan gerbang mutu | 50 | 23 | 0 | 7 | 0 | 18 | 1 | 1 |
| 20 | evaluasi bahasa | 50 | 35 | 0 | 6 | 0 | 8 | 0 | 1 |
| 21 | PoC benchmark | 50 | 43 | 0 | 0 | 0 | 5 | 0 | 2 |
| 22 | publikasi dan CI | 50 | 49 | 0 | 0 | 0 | 1 | 0 | 0 |
| 23 | roadmap | 50 | 42 | 0 | 0 | 0 | 0 | 5 | 3 |
| 24 | verifikasi akhir | 50 | 42 | 0 | 0 | 0 | 1 | 7 | 0 |
| **Total** | | **830** | **637** | **5** | **52** | **5** | **90** | **22** | **19** |

Batch 01 berisi inventaris, bukan skenario. Batch 15 berisi uji aplikasi nyata
dan buktinya dikutip ulang di batch lain, jadi tidak dihitung dua kali.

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

### Log Auto-Fix

| ID | Berkas:Baris | Akar masalah | Solusi | Bukti verifikasi |
| --- | --- | --- | --- | --- |
| AF-08-1 | `services/capture-rs/src/main.rs:355-420` | galat tulis `--raw-frame` ditelan `let _ =`; flush per bingkai; salinan bingkai penuh | galat ke stderr; flush hanya untuk stdout; salin baris di kotak kotor saja | 600 bingkai identik, CPU 1366x768 0,37 ke 0,26 detik, PR #21 |
| AF-08-2 | `rust/winapp/src/display.rs:95` | `sh -c` untuk `xrandr` | empat argv lewat `proc::run_env` | `display ready on :99`, `xdpyinfo` 1366x768, PR #20 |
| AF-08-3 | `winrun.py:235` | `NameError: subprocess` di jalur display | `import subprocess` lokal, argv | uji `services display` lulus, PR #19 |
| AF-10-1 | `rust/harness/src/winesetup.rs:46-75` | curl mengikuti pengalihan tanpa pin protokol dan tanpa batas waktu | `curl_args` dengan `--proto`, `--proto-redir`, `--max-time` | 64 uji lulus, argumen dijalankan nyata, PR #22 |
| AF-12-1 | `capture-rs/src/main.rs` | salinan referensi 4 MB per bingkai | salin hanya baris yang berubah | JSONL identik, hemat 11% sampai 29% CPU |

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

- `PASS` 637, `SEBAGIAN` 5, `FAIL` 52, `AUTO-FIXED` 5, `[B]` 22,
  `DUGAAN` 19, `CATATAN` 90.
- Duplikat antar batch: 0. Setiap ID muncul sekali.
- Uji otomatis: Rust 64 lulus (50 `winapp`, 14 `harness`), Python 38 lulus.
- Clippy `-D warnings`: 0 temuan. `cargo fmt --check`: bersih.
- Penomoran ID tidak kontinu: Batch 15 memakai bentuk prosa, dan slot
  S1101–S1150 tidak dipakai. Itu akibat penggabungan batch, bukan skenario
  yang hilang tanpa catatan.

## 5. Perbandingan sumber daya

| Ukuran | Nilai | Bukti |
| --- | --- | --- |
| Build release bersih | 17,22 detik, RSS 231.916 KB | [RUNTIME] |
| Build bertahap | 13,81 detik | [RUNTIME] |
| Biner `winrun` | 705.776 B | [RUNTIME] |
| Biner `wine-harness` | 555.056 B | [RUNTIME] |
| Biner `wlab-capture` | 337.064 B | [RUNTIME] |
| `--help` jalur Rust | 0,594 ms median 200 jalan | [RUNTIME] |
| `--help` jalur Python | 34,9 ms median 15 jalan | [RUNTIME] |
| CPU capture 30 fps 1366x768 | 0,26 detik per 600 bingkai | [RUNTIME] |
| Disk `target/` | 97 MB | [RUNTIME] |
| Disk prefix Wine | 1,3 GB, dihapus | [RUNTIME] |
| Disk bebas sesudah bersih-bersih | 22 GB dari 50 GB | [RUNTIME] |

## 6. Kesimpulan dan perbandingan susunan

| Kriteria | Saat ini (hibrida) | Full Rust | C++20/23 |
| --- | --- | --- | --- |
| Sumber kebenaran perintah | dua | satu | satu |
| Uji | 102 | 102 tanpa tulis ulang | 0 tanpa tulis ulang |
| Waktu mulai | 0,6 ms atau 34,9 ms | 0,594 ms | 0,438 ms |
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

P2:

1. Pensiunkan jalur Python setelah Rust setara.
2. Uji kesetaraan dua jalur di CI.
3. Uji beban 10.000 bingkai dan RSS.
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
| PR #19 | https://github.com/lukmannurh/winrun-lab/pull/19 | terbuka, CI success |
| PR #20 | https://github.com/lukmannurh/winrun-lab/pull/20 | terbuka, CI success |
| PR #21 | https://github.com/lukmannurh/winrun-lab/pull/21 | terbuka, CI success |
| PR #22 | https://github.com/lukmannurh/winrun-lab/pull/22 | terbuka, CI success |
| PR #26 | https://github.com/lukmannurh/winrun-lab/pull/26 | draft, dokumen RFC |
| PR #27 | https://github.com/lukmannurh/winrun-lab/pull/27 | terbuka, uji `capture-rs` 11 butir, CI success |
| PR #28 | https://github.com/lukmannurh/winrun-lab/pull/28 | terbuka, gerbang doctor di CI, CI success |
| PR #29 | https://github.com/lukmannurh/winrun-lab/pull/29 | terbuka, tolak ekstensi keluaran asing |
| Issue #23 | https://github.com/lukmannurh/winrun-lab/issues/23 | terbuka |
| Issue #24 | https://github.com/lukmannurh/winrun-lab/issues/24 | terbuka |
| Issue #25 | https://github.com/lukmannurh/winrun-lab/issues/25 | terbuka |
| Issue #30 | https://github.com/lukmannurh/winrun-lab/issues/30 | terbuka |

Tidak ada PR yang di-merge oleh audit. Tidak ada force-push. Tidak ada
perubahan skema data.

## 9. Batas lingkungan [B]

1. Windows 10 LTSC asli tidak tersedia. Semua uji Windows memakai Wine 9.0.
2. Core i3 Gen 2 tidak tersedia. Host audit 2 vCPU tanpa GPU.
3. RAM 8 GB tidak tersedia. Host 7,6 GB.
4. Blender 5.3.1 tidak dipasang. Angka 684 sampai 705 MB tidak diukur.
5. DXGI dan WGC tidak dapat diuji tanpa Windows.
6. Audio loopback perangkat nyata tidak diuji.
7. Latensi input pengguna nyata tidak diukur.

Uji yang berhasil pada Wine: `7zr.exe` 26.04 membuat arsip (`Everything is
Ok`, `rc=0`), `hostname.exe` mencetak `LOCALHOST`, `notepad.exe` tampil dan
tertangkap 40 bingkai 1366x768, dengan 9 bingkai berubah.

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
- Tidak ada `Xvfb`, `wine`, atau `ffmpeg` yatim.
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

1. Target 1.200 skenario tidak tercapai. Tercatat 830.
2. Batch 03 sampai 07 dan 15 berbentuk prosa, tanpa nomor skenario. Batch 01 hanya inventaris.
3. `capture-rs` tidak punya uji otomatis sampai hari ini.
4. Perbandingan performa hanya satu host, tanpa `perf stat`.
