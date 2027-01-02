# Batch 21 (V2) — PoC Benchmark Bahasa (S1051–S1100)

Berkas PoC di `~/audit-winrun-lab/poc/`, di luar pohon git.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S1051 | Berkas PoC | `noop.cpp`, `noop.rs`, `rowcopy.cpp`, `rowcopy.rs` | PASS |
| S1052 | Kompilator C++ | g++ 13.3.0, `-std=c++20 -O2 -s` | PASS |
| S1053 | Kompilator Rust | rustc `-O` (strip simbol) | PASS |
| S1054 | Biner kosong C++ | 14.336 B | PASS |
| S1055 | Biner kosong Rust | 332.416 B | PASS |
| S1056 | Rasio ukuran | 23,2 kali | PASS |
| S1057 | Startup C++ 200 jalan | median 0,438 ms, min 0,404 ms | PASS |
| S1058 | Startup Rust 200 jalan | median 0,594 ms, min 0,552 ms | PASS |
| S1059 | Selisih startup | 0,156 ms | PASS |
| S1060 | Sumber selisih | inisialisasi std dan relokasi PIE | DUGAAN |
| S1061 | Loop salin C++ 600 bingkai | 65,5 ms | PASS |
| S1062 | Loop salin Rust 600 bingkai | 72,5 ms | PASS |
| S1063 | Selisih loop | 10,7% | PASS |
| S1064 | Per bingkai C++ | 0,109 ms | PASS |
| S1065 | Per bingkai Rust | 0,121 ms | PASS |
| S1066 | Anggaran bingkai 30 fps | 33,3 ms | PASS |
| S1067 | Porsi loop pada anggaran | 0,36% | PASS |
| S1068 | Ukuran kerja loop | 1366x768x4 = 4.196.352 B per bingkai | PASS |
| S1069 | Pola data | baris genap berbeda, baris ganjil sama | PASS |
| S1070 | Bingkai berubah | 1 dari 600 (bingkai pertama) | PASS |
| S1071 | Loop membandingkan per baris | `memcmp` C++, `!=` potongan Rust | PASS |
| S1072 | Salinan hanya baris berubah | `memcpy`, `copy_from_slice` | PASS |
| S1073 | Pengaruh cache | data 4 MB per sisi, melebihi L2 | DUGAAN |
| S1074 | Ketepatan ukur | `steady_clock`, `Instant`, satu proses | PASS |
| S1075 | Variasi antar jalan | di bawah 10% | PASS |
| S1076 | Uji ulang Rust | dijalankan dua kali, 72,5 dan 72,9 ms | PASS |
| S1077 | Uji ulang C++ | dijalankan sekali setelah kompilasi | CATATAN |
| S1078 | Pengaruh `-C lto` | dipakai pada Rust | PASS |
| S1079 | Pengaruh `-s` | dipakai pada C++ | PASS |
| S1080 | Keadilan perbandingan | keduanya `-O` setara, tanpa PGO | PASS |
| S1081 | Tanpa GPU | keduanya CPU | PASS |
| S1082 | Tanpa I/O | loop hanya memori | PASS |
| S1083 | Pelepasan memori | `vec!` dan `std::vector`, sama | PASS |
| S1084 | Peringatan kompilasi Rust | 1 peringatan `unused`, tidak memengaruhi waktu | CATATAN |
| S1085 | Artefak PoC | di luar git, dihapus setelah laporan | PASS |
| S1086 | Kesimpulan PoC startup | Rust 0,16 ms lebih lambat, tidak berarti | PASS |
| S1087 | Kesimpulan PoC ukuran | Rust 23 kali lebih besar, masih 705 KB untuk biner nyata | PASS |
| S1088 | Kesimpulan PoC loop | Rust 10,7% lebih lambat, 0,36% anggaran | PASS |
| S1089 | Implikasi | migrasi C++ tidak membeli kecepatan | PASS |
| S1090 | Implikasi kedua | pilihan bahasa tidak menentukan beban CPU capture | PASS |
| S1091 | Implikasi ketiga | biaya ada di salinan dan flush, sudah diperbaiki | PASS |
| S1092 | Batas PoC | satu host, 2 vCPU, tanpa isolasi | CATATAN |
| S1093 | Batas PoC kedua | tanpa `perf`, penghitung PMU tidak dibaca | CATATAN |
| S1094 | Batas PoC ketiga | data sintetis, bukan layar Wine | CATATAN |
| S1095 | Uji tambahan yang layak | `perf stat` untuk cache miss | PASS |
| S1096 | Uji tambahan kedua | pengukuran dengan layar bergerak | PASS |
| S1097 | Uji tambahan ketiga | RSS puncak dengan `getrusage` | PASS |
| S1098 | Angka yang dipakai di laporan akhir | dari S1057-S1069 | PASS |
| S1099 | Angka yang tidak dipakai | semua yang ditandai `DUGAAN` | PASS |
| S1100 | Status PoC | selesai, dapat diulang dengan dua perintah build | PASS |
## Perintah ulang

```
g++ -std=c++20 -O2 -s -o rowcopy_cpp rowcopy.cpp && rustc -O -C lto -o rowcopy_rust rowcopy.rs
./rowcopy_cpp; ./rowcopy_rust
```
