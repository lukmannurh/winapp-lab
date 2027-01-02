# Batch 08 — Evaluasi bahasa dan arsitektur optimal

Dasar: angka Batch 02, 05, 07 dan temuan Batch 03, 04, 06. Tidak ada klaim tanpa pengukuran atau pembacaan kode.

## Diagnosis sumber kendala

1. **Bottleneck sebenarnya bukan bahasa.** Capture 300 frame memakai 0,16 s CPU. Batas 10 s berasal dari laju frame, bukan dari runtime.
2. **Biaya bahasa muncul di startup dan distribusi.** Python memuat 15,7 MB dan 30 ms per panggilan; Rust 2,2 MB dan di bawah 10 ms. Skrip yang memanggil `winrun` 200 kali membayar 6 s dan 3 GB alokasi kumulatif pada jalur Python.
3. **Kendala ketahanan berasal dari validasi, bukan tipe data.** Tiga cacat terukur (kedalaman JSON, `isdigit`, flush) ada di kode yang ditulis tangan, dan dua di antaranya ada di jalur Rust juga.
4. **Sebagian besar kode bukan milik proyek.** 74 persen baris adalah patch Wine dalam C (`patches/`). Bahasa pilihan proyek hanya menyentuh 26 persen baris.

## Perbandingan lima opsi

| Parameter | A: pertahankan Python | B: hibrida (Rust inti, Python tipis) | C: Rust penuh | D: C++20/23 | E: Go |
| --- | --- | --- | --- | --- | --- |
| Startup CLI (terukur) | 30 ms, 15,7 MB | di bawah 10 ms, 2,2 MB | di bawah 10 ms, 2,2 MB | sekitar 3 ms, 3 MB (perkiraan) | sekitar 5 ms, 4 MB (perkiraan) |
| CPU capture 300 frame | 0,16 s (native) / 1,68 s (ffmpeg) | 0,16 s | 0,16 s | 0,16 s | 0,16 s lewat helper C |
| Keamanan memori | penuh (GC) | penuh pada inti | penuh | risiko manual | penuh |
| Akses API OS native | lewat `ctypes`/X11 | langsung di modul native | langsung, `x11` crate atau FFI | paling langsung (Win32/COM/X11) | FFI wajib untuk X11 |
| Ukuran paket | 16 MB interpreter + 1,6 MB skrip | 1,57 MB | 1,57 MB | sekitar 1,5 MB + glibc dinamis | 2 MB statis |
| Waktu build | 0 (skrip) | 6 detik tambahan per ubahan inti | 6 detik | sekitar 20 detik | sekitar 8 detik |
| Dukungan CI | mudah | mudah, dua toolchain | satu toolchain | mudah bila CMake disiapkan | mudah |
| Estimasi usaha sisa | 0 | 3 sampai 4 hari (port `setup.py`) | 5 sampai 7 hari | 10 sampai 14 hari | 8 sampai 10 hari |
| Risiko regresi | rendah | rendah (kontrak CLI teruji) | sedang (`proxy`, `vcapture` sudah pindah) | tinggi (penulisan ulang penuh) | tinggi (FFI baru) |
| Pemeliharaan | dua bahasa selamanya | dua bahasa, batas jelas | satu bahasa | satu bahasa, disiplin manual | satu bahasa, ekosistem Windows lemah |

## Rekomendasi tegas

**Opsi B, hibrida, dengan arah menuju C.** Skor 9/10.

Alasan berbasis bukti:

1. Inti sudah Rust dan terukur lebih murah: startup 3 kali lebih cepat, RAM 7 kali lebih kecil, dan seluruh 43 kasus `--delay` berperilaku sama dengan Python.
2. Sisa Python tinggal dua berkas: `winrun` (490 baris) dan `setup.py` (619 baris). `services/proxy_bridge.py` dan `vcapture.py` sudah punya pengganti Rust.
3. C++ tidak memberi keuntungan terukur di sini: tidak ada kebutuhan SIMD, COM, atau Windows API langsung pada host Linux. Biaya pemeliharaan dan risiko memory safety naik tanpa manfaat.
4. Rust penuh menuntut port `setup.py` (619 baris, logika unduh dan tar) yang belum punya uji regresi. Itu pekerjaan nyata, bukan satu hari.

Skor opsi lain: A 4/10 (startup dan RAM tetap mahal), C 8/10 (benar, tetapi butuh port `setup.py` dulu), D 4/10, E 3/10.

## Rencana bertahap (strangler)

| Tahap | Isi | Kriteria go |
| --- | --- | --- |
| 1 | Kunci paritas CLI: `tests/test_parity.py` membandingkan `stdout`, `stderr`, rc Python vs Rust untuk 30 perintah | 30/30 sama |
| 2 | Port `setup.py` ke `winrun setup` (unduh, verifikasi sha256, ekstrak) | `doctor` sama; arsip jahat ditolak; rc sama |
| 3 | Hapus `winrun` Python; `setup.sh` memanggil biner Rust | 0 referensi Python di README dan `setup.sh` |
| 4 | Hapus `services/proxy_bridge.py` dan `vcapture.py` setelah `proxy` diuji penuh | `proxy` lulus 10 kasus uji |
| Kriteria no-go | Selisih keluaran tak terjelaskan pada tahap 1, atau `setup-wine` gagal pada arsip sah | kembali ke Opsi B |

Kontrak antar komponen: CLI saja (`argv`, rc, `stdout`/`stderr`). Tidak ada ABI bersama, tidak ada library yang di-load silang. Batas ini menjaga dua bahasa tetap terpisah dan dapat diuji sendiri-sendiri.
