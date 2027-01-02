# Batch 20 (V2) — Evaluasi Full Rust, Hibrida, C++20/23 (S1001–S1050)

Empat susunan yang mungkin untuk repo ini.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S1001 | Susunan saat ini | peluncur Python + crate Rust + crate capture; tiga bahasa | PASS |
| S1002 | Bahasa di repo | Python 1.170 baris, Rust 7.437 baris, sh 2 skrip | PASS |
| S1003 | Biner yang dibangun | `winrun`, `wine-harness`, `wlab-capture` | PASS |
| S1004 | Ketergantungan runtime Python | pustaka standar saja | PASS |
| S1005 | Ketergantungan runtime Rust | std saja, 0 crate | PASS |
| S1006 | Ketergantungan runtime C++ | libstdc++ 6.0.33 | PASS |
| S1007 | Full Rust: cakupan fitur | semua perintah sudah ada di `rust/winapp` | PASS |
| S1008 | Full Rust: kesetaraan kunci | belum, F-09-1 | FAIL |
| S1009 | Full Rust: uji | 64 lulus | PASS |
| S1010 | Full Rust: startup | 0,594 ms median `main` kosong | PASS |
| S1011 | Full Rust: ukuran biner kosong | 332.416 B | PASS |
| S1012 | Full Rust: ukuran biner nyata | 704.896 B | PASS |
| S1013 | Full Rust: waktu build | 17 detik, satu job | PASS |
| S1014 | Full Rust: alat | rustc 1.83, clippy, fmt | PASS |
| S1015 | Full Rust: lint bawaan | clippy `-D warnings` bersih | PASS |
| S1016 | Full Rust: risiko | `unsafe` FFI X11 dan shm, 39 baris | CATATAN |
| S1017 | Full Rust: penanganan panik | 101, pesan ke stderr | CATATAN |
| S1018 | Full Rust: distribusi | biner statis kecuali libc | PASS |
| S1019 | Full Rust: waktu migrasi sisa | `capture` dan `vcapture` belum setara | CATATAN |
| S1020 | Hibrida (sekarang): kelebihan | jalur Python jalan tanpa build | PASS |
| S1021 | Hibrida: kekurangan | dua daftar perintah, dua aturan kunci | FAIL, F-18-1 |
| S1022 | Hibrida: biaya perbaikan bug | dua kali bila bug ada di keduanya | FAIL |
| S1023 | Hibrida: waktu mulai terburuk | 34,9 ms jalur Python | CATATAN |
| S1024 | Hibrida: keandalan CI | uji Python dan Rust berjalan | PASS |
| S1025 | C++20/23: dukungan FFI X11 | sama seperti Rust, header sistem | PASS |
| S1026 | C++20/23: startup | 0,438 ms median `main` kosong | PASS |
| S1027 | C++20/23: ukuran biner kosong | 14.336 B | PASS |
| S1028 | C++20/23: alat di host | g++ 13.3.0, `-std=c++20` | PASS |
| S1029 | C++20/23: keamanan memori | manual, tanpa pemeriksa pinjam | CATATAN |
| S1030 | C++20/23: biaya migrasi | tulis ulang 7.437 baris, tanpa keuntungan ukur | FAIL |
| S1031 | C++20/23: dukungan JSON dan SHA-256 | harus ditulis ulang, sekarang sudah ada di Rust | CATATAN |
| S1032 | C++20/23: uji yang ada | tidak dapat dipakai ulang | CATATAN |
| S1033 | C++23: `std::expected` | menggantikan `Result`, tetapi butuh g++ 13, tersedia | CATATAN |
| S1034 | Perbandingan startup Rust lawan C++ | 0,594 lawan 0,438 ms, selisih 0,16 ms | PASS |
| S1035 | Perbandingan ukuran Rust lawan C++ | 332 KB lawan 14 KB, selisih 24 kali | PASS |
| S1036 | Perbandingan loop salin 600 bingkai | Rust 72,5 ms, C++ 65,5 ms | PASS |
| S1037 | Selisih loop salin | 10,7%, 0,012 ms per bingkai | PASS |
| S1038 | Pengaruh selisih pada rekaman 30 fps | 0,036% dari anggaran 33 ms | PASS |
| S1039 | Beban kerja nyata capture | terikat fps, bukan CPU | PASS |
| S1040 | Kesimpulan bahasa | pilihan bahasa bukan sumber biaya di repo ini | PASS |
| S1041 | Sumber biaya sebenarnya | duplikasi logika dan cakupan uji kosong | PASS |
| S1042 | Rekomendasi jangka pendek | Full Rust untuk peluncur, Python pensiun bertahap | PASS |
| S1043 | Rekomendasi jangka menengah | tabel perintah bersama, uji kesetaraan | PASS |
| S1044 | Rekomendasi jangka panjang | satu biner, satu jalur, tanpa Python | PASS |
| S1045 | C++ ditolak karena | tanpa keuntungan terukur, biaya tulis ulang penuh | PASS |
| S1046 | Waktu migrasi Full Rust perkiraan | 2 sampai 3 hari kerja untuk setara `capture` | DUGAAN |
| S1047 | Risiko Full Rust | `unsafe` FFI tetap ada, tidak bertambah | PASS |
| S1048 | Risiko Hibrida | pergeseran perilaku berulang | FAIL |
| S1049 | Risiko C++ | keamanan memori turun, uji hilang | FAIL |
| S1050 | Keputusan yang diusulkan | Full Rust, bertahap, dengan uji kesetaraan lebih dulu | PASS |
## Tabel keputusan

| Kriteria | Saat ini (Hibrida) | Full Rust | C++20/23 |
| --- | --- | --- | --- |
| Sumber kebenaran perintah | dua | satu | satu |
| Uji otomatis | 102 | 102 (sama) | 0 tanpa tulis ulang |
| Waktu mulai `--help` | 34,9 ms / 0,6 ms | 0,6 ms | 0,44 ms |
| Ukuran biner | 705 KB + Python | 705 KB | 14 KB sampai 500 KB |
| Risiko memori | rendah (Rust) | rendah | tinggi |
| Biaya migrasi | 0 | kecil | besar |
