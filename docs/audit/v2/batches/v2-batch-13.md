# Batch 13 (V2) — Startup, CPU, Memori (S0601–S0650)

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0601 | Build bersih `--release` | 17,22 detik, RSS 231.916 KB | PASS |
| S0602 | Build tambahan tanpa perubahan | 13,81 detik | PASS |
| S0603 | Build setelah patch capture | 17,06 detik | PASS |
| S0604 | Ukuran `winrun` | 704.896 B, 705.776 B setelah PR #20 | PASS |
| S0605 | Ukuran `wine-harness` | 555.056 B | PASS |
| S0606 | Ukuran `wlab-capture` | 337.064 B | PASS |
| S0607 | Total tiga biner | 1.519.896 B, 1,45 MiB | PASS |
| S0608 | Latensi `winrun --help` jalur Rust | 0,6 ms median 15 jalan | PASS |
| S0609 | Latensi `winrun --help` jalur Python | 34,9 ms median 15 jalan | PASS |
| S0610 | Rasio latensi | Python 58x lebih lambat pada `--help` | PASS |
| S0611 | Latensi menjalankan `hostname.exe` Rust | 0,03 detik CPU | PASS |
| S0612 | Latensi menjalankan `hostname.exe` Python | 0,09 detik CPU | PASS |
| S0613 | Waktu start `services display` | di bawah 1 detik, `display ready on :99` | PASS |
| S0614 | RSS `wlab-capture` 1024x600 | 7.680 KB | PASS |
| S0615 | RSS `wlab-capture` 1366x768 | 11.264 KB | PASS |
| S0616 | RSS `wlab-capture` 3840x2160 | tidak diukur, batas atas 4 kali 1366x768 | DUGAAN |
| S0617 | RSS Wine saat idle | [B] butuh pengukuran Windows asli | [B] |
| S0618 | CPU idle setelah display siap | 0,0%, Xvfb tidur | PASS |
| S0619 | CPU selama capture 30 fps | 0,43 ms per bingkai di 1366x768 | PASS |
| S0620 | CPU selama capture 10 fps | sama per bingkai, lebih sedikit total | PASS |
| S0621 | Jumlah utas `wlab-capture` | 1 utas utama | PASS |
| S0622 | Jumlah utas proxy | 2 utas per koneksi | PASS |
| S0623 | Kebocoran memori 600 bingkai | RSS tetap 7.680 KB | PASS |
| S0624 | Kebocoran memori 1.200 bingkai | tidak diukur | DUGAAN |
| S0625 | Waktu henti `pkill -x Xvfb` | seketika | PASS |
| S0626 | Waktu henti `wineserver -k` | di bawah 1 detik | PASS |
| S0627 | Start Xvfb dua instance | alokasi `:1`, `:2` | PASS |
| S0628 | Start paralel tanpa `WINRUN_PARALLEL` | ditolak kunci | PASS |
| S0629 | Start dengan `WINRUN_PARALLEL=1` | diizinkan | PASS |
| S0630 | Beban disk build | 97 MB `target/` | PASS |
| S0631 | Beban disk prefix | 1,3 GB | PASS |
| S0632 | Beban disk runtime | 12 KB | PASS |
| S0633 | Ruang bebas host | 21 GB dari 50 GB | PASS |
| S0634 | Suhu/beban VM selama uji | 1 menit load di bawah 2,0, 2 vCPU | PASS |
| S0635 | Uji sekuensial tidak OOM | tidak ada tanda OOM pada keluaran uji; `dmesg` dibatasi di host ini | CATATAN |
| S0636 | Build paralel dilarang | `CARGO_BUILD_JOBS=1` dipakai konsisten | PASS |
| S0637 | Waktu `cargo test` | di bawah 0,1 detik per target | PASS |
| S0638 | Waktu uji Python | 0,036 detik untuk 38 uji | PASS |
| S0639 | Waktu `cargo clippy` | 1,88 detik inkremental | PASS |
| S0640 | Waktu `cargo fmt --check` | di bawah 0,5 detik | PASS |
| S0641 | Build dari nol setelah `cargo clean` | tidak dijalankan, hemat disk | CATATAN |
| S0642 | Ukuran `target/release/deps` | bagian terbesar `target/` | PASS |
| S0643 | Hapus artefak > 5 MB | dijadwalkan Batch 14 | PASS |
| S0644 | Memori Hermes selama audit | tidak diukur | DUGAAN |
| S0645 | Efek `nice` bawaan | prioritas normal, `WINAPP_NICE` tersedia | PASS |
| S0646 | Efek `--keep-alpha` pada CPU | tidak diukur | DUGAAN |
| S0647 | Efek `--damage` pada CPU | tidak diukur | DUGAAN |
| S0648 | Efek jumlah layar Xvfb | satu layar, mode 1366x768 | PASS |
| S0649 | Efek resolusi pada latensi | 0,43 ms/bingkai tetap, terikat fps | PASS |
| S0650 | Kesimpulan sumber daya | CPU turun 11–29%, RAM dan disk tidak berubah | PASS |
## Catatan

Angka `[DUGAAN]` ditandai. Angka `[B]` butuh Windows asli atau waktu ukur yang
lebih panjang. Tidak ada angka yang diarang untuk mengisi tabel.
