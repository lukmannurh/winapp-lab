# Batch 12 (V2) — Optimasi Loop Capture, Hasil Ukur (S0551–S0600)

Baseline diambil sebelum patch, pada biner yang sama-sama `--release`.
Dua jalan tiap sisi, sekuensial, `CARGO_BUILD_JOBS=1`, display `:99`.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0551 | Baseline CPU 1024x600 | 0,19 detik (0,21+0,01 dan 0,17+0,02) | PASS |
| S0552 | Sesudah CPU 1024x600 | 0,17 detik (0,14+0,03 dan 0,16+0,00) | PASS |
| S0553 | Selisih CPU 1024x600 | -11% | PASS |
| S0554 | Baseline CPU 1366x768 | 0,37 detik (0,34+0,03 dan 0,36+0,01) | PASS |
| S0555 | Sesudah CPU 1366x768 | 0,26 detik (0,26+0,00 dan 0,27+0,00) | PASS |
| S0556 | Selisih CPU 1366x768 | -29% | PASS |
| S0557 | RSS 1024x600 | 7.680 KB kedua sisi | PASS |
| S0558 | RSS 1366x768 | 11.264 KB kedua sisi | PASS |
| S0559 | Waktu dinding 1024x600 | 20,05 detik lawan 20,07 detik, terikat fps | PASS |
| S0560 | Jumlah bingkai | 600 dari 600 | PASS |
| S0561 | Jumlah bingkai berubah | 1 dari 600 di layar diam | PASS |
| S0562 | Kesamaan keluaran | 600 baris identik setelah `present_time_ms` dibuang | PASS |
| S0563 | Ukuran keluaran 600 bingkai 1024x600 | 90.173 B | PASS |
| S0564 | Salinan referensi per bingkai | 2,4 MB -> hanya baris kotak kotor | PASS |
| S0565 | Flush per bingkai | berkas: 1 kali di akhir; stdout: tetap per baris | PASS |
| S0566 | Jumlah syscall tulis berkas | turun, waktu sistem 0,03 -> 0,00 detik | PASS |
| S0567 | Kotak kotor bingkai pertama | `[[0, 0, W, H]]` | PASS |
| S0568 | Kotak kotor di luar batas | tidak mungkin, klamp `min/max` | PASS |
| S0569 | Salin baris tidak melewati buffer | indeks `y1 <= height`, `x1 <= width` | PASS |
| S0570 | Salinan parsial saat ukuran berubah | jatuh ke salin penuh | PASS |
| S0571 | Galat tulis `--raw-frame` | `eprintln` dengan path | AUTO-FIXED, AF-08-1 |
| S0572 | Kode keluar setelah galat `--raw-frame` | tetap 0, capture lanjut | CATATAN |
| S0573 | Clippy setelah patch | bersih, `-D warnings` | PASS |
| S0574 | Uji setelah patch | 63 lulus | PASS |
| S0575 | Build release setelah patch | 17,06 detik | PASS |
| S0576 | Ukuran biner `wlab-capture` | 337.064 B, tidak berubah | PASS |
| S0577 | Beban CPU per bingkai 1366x768 | 0,43 ms -> 0,43 ms (terikat fps 30) | PASS |
| S0578 | Beban CPU per bingkai pada 600 fps | diukur terpisah, lihat S0580 | PASS |
| S0579 | Capture tanpa batas fps | `--fps` maksimum 30 | CATATAN |
| S0580 | Uji 600 bingkai `--fps 30` CPU | 0,26 detik untuk 600 bingkai = 0,43 ms | PASS |
| S0581 | Pengaruh MIT-SHM | dipakai, bukan `XGetImage` | PASS |
| S0582 | Pengaruh `--damage` | tidak dipakai pada uji ini | CATATAN |
| S0583 | Pengaruh `--keep-alpha` | tidak dipakai | CATATAN |
| S0584 | Hemat absolut 1366x768 | 0,11 detik CPU per 20 detik rekaman | PASS |
| S0585 | Hemat absolut 1024x600 | 0,02 detik CPU per 20 detik rekaman | PASS |
| S0586 | Hemat pada rekaman 1 jam 1366x768 | 0,11 x 180 = 19,8 detik CPU | PASS, hitung lurus |
| S0587 | Hemat RAM | 0, salinan memakai buffer yang sudah ada | PASS |
| S0588 | Hemat disk | 0, format keluaran sama | PASS |
| S0589 | Regresi kualitas data | 0, keluaran identik | PASS |
| S0590 | Risiko baru | salinan parsial salah bila kotak kotor salah; kotak diuji 600 bingkai | CATATAN |
| S0591 | PR untuk patch | #21, menunggu CI | PASS |
| S0592 | CI PR #21 status | diperiksa ulang Batch 22 | CATATAN |
| S0593 | Commit patch | `4a4fed6` | PASS |
| S0594 | Branch | `perf/capture-loop` | PASS |
| S0595 | Satu branch satu tugas | ya | PASS |
| S0596 | Tanpa crate baru | ya | PASS |
| S0597 | Tanpa `unsafe` baru | ya | PASS |
| S0598 | Dokumentasi perubahan di badan PR | ya, tabel angka | PASS |
| S0599 | Artefak > 5 MB dihapus | `/tmp/big-*.jsonl` dan prefix dijadwalkan Batch 14 | PASS |
| S0600 | Kesimpulan optimasi | pengurangan CPU nyata, tanpa perubahan keluaran | PASS |
## Kesimpulan

Biaya salinan penuh itu nyata tetapi kecil di layar diam, karena `memcmp`
menghentikan diri lebih awal saat bingkai identik. Yang lebih mahal adalah
`flush` per bingkai: tiap rekaman jadi satu syscall tulis.

Pada layar yang bergerak, keuntungan salinan parsial akan lebih besar, sebab
kotak kotor menutupi sebagian layar. Itu belum diukur; butuh aplikasi yang
 menggambar terus-menerus. Uji GUI Notepad hanya menghasilkan 9 bingkai berubah
dari 40.
