# Batch 17 (V2) — Jalur Galat dan Kode Keluar (S0801–S0850)

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0801 | `winrun` tanpa argumen | pakai tercetak, `rc=2` | PASS |
| S0802 | `winrun bogus` | pesan perintah tidak dikenal | PASS |
| S0803 | `capture` tanpa detik | `rc=2` | PASS |
| S0804 | `capture` detik 0 | `rc=2`, `seconds must be 1 to 60` | PASS |
| S0805 | `capture` detik 61 | `rc=2` | PASS |
| S0806 | `capture` keluaran `.jsonl` | `rc=234`, pesan ffmpeg mentah | FAIL, F-17-1 |
| S0807 | `capture` tanpa ffmpeg | [DUGAAN] `Command::new` gagal, pesan tidak ramah | DUGAAN |
| S0808 | `wlab-capture --fps 0` | `rc=2`, `fps 1..30` | PASS |
| S0809 | `wlab-capture --fps 31` | `rc=2` | PASS |
| S0810 | `wlab-capture --size 0x0` | `rc=2`, `size maksimum 3840x2160` | PASS |
| S0811 | `wlab-capture --size abc` | `rc=2` | PASS |
| S0812 | `wlab-capture --frames 0` | `rc=2` | PASS |
| S0813 | `wlab-capture --frames 601` | `rc=2` | PASS |
| S0814 | `wlab-capture --help` | `rc=2`, bukan 0 | CATATAN, F-17-2 |
| S0815 | `wlab-capture --bogus` | `rc=2` | PASS |
| S0816 | `wlab-capture` tanpa `--display` | memakai `DISPLAY` env | PASS |
| S0817 | `wlab-capture` dengan display mati | galat koneksi X, `rc!=0` | DUGAAN |
| S0818 | `wlab-capture` path keluaran tak bisa ditulis | pesan galat setelah AF-08-1 | PASS |
| S0819 | `run` tanpa Wine | `rc=1`, pesan `winrun: Wine is not installed` | PASS, dikoreksi |
| S0820 | `run` dengan EXE tidak ada | pesan, `rc!=0` | PASS |
| S0821 | `run` dengan ARG berisi spasi | argv utuh, tidak dipecah shell | PASS |
| S0822 | `run` dengan `--` pemisah | diteruskan apa adanya | CATATAN |
| S0823 | `doctor` saat Wine tidak ada | melaporkan gagal, `rc` tetap 0 | CATATAN |
| S0824 | `doctor --json` tanpa Wine | JSON tetap sah | PASS |
| S0825 | `probe --json` | JSON sah, `rows >= 10` | PASS |
| S0826 | `probe` saat X mati | melaporkan baris gagal | CATATAN |
| S0827 | `setup` tanpa jaringan | curl gagal, pesan galat | DUGAAN |
| S0828 | `setup` hash tidak cocok | menolak, menghapus `.part` | PASS [STATIS] |
| S0829 | `setup` arsip rusak | galat tar, `rc!=0` | DUGAAN |
| S0830 | `stop` saat tidak ada sesi | `rc=0` | PASS |
| S0831 | `stop` saat Wine hidup | `wineserver -k` | PASS |
| S0832 | `services` nama tak dikenal | pesan pakai | PASS |
| S0833 | Kode keluar panik Rust | 101, standar | CATATAN |
| S0834 | `unwrap()` yang bisa panik di jalur argumen | 0, semua divalidasi lebih dulu | PASS |
| S0835 | `unwrap()` di jalur runtime | 54 di `winapp`, diperiksa per modul | CATATAN |
| S0836 | Panik saat `--raw-frame` gagal tulis | tidak, galat dicetak | AUTO-FIXED, AF-08-1 |
| S0837 | Panik saat shm gagal | dicek, `ce` dilaporkan | PASS |
| S0838 | Panik saat X mati di tengah capture | loop berhenti, `rc!=0` | DUGAAN |
| S0839 | Pesan galat tanpa jejak balik | ya | PASS |
| S0840 | Pesan galat menyebut langkah berikut | sebagian, `run: winrun setup` | PASS |
| S0841 | Pesan galat berbahasa Inggris konsisten | ya | PASS |
| S0842 | Kode keluar `--help` subperintah Python | 0 | PASS |
| S0843 | Kode keluar `--help` Rust | 2, tidak konsisten | FAIL, lihat F-17-2 |
| S0844 | Argumen tak dikenal diabaikan | tidak, `rc=2` | PASS |
| S0845 | Galat tulis log tidak menghentikan capture | ya | PASS |
| S0846 | Galat flush diketik ke stderr | ya setelah patch | PASS |
| S0847 | Galat `shmctl` dilaporkan | ya | PASS |
| S0848 | Galat `close_display` dilaporkan | ya | PASS |
| S0849 | Uji kode keluar otomatis | tidak ada | CATATAN |
| S0850 | Kesimpulan | argumen divalidasi keras; pesan galat ffmpeg bocor ke pengguna | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-17-1 | `winrun.py` jalur `capture` | keluaran diserahkan ke ffmpeg tanpa memeriksa ekstensi lebih dulu | pengguna melihat `Error opening output files: Invalid argument` dan kode 234 |
| F-17-2 | `services/capture-rs/src/main.rs` `parse_args` | `--help` diperlakukan sebagai galat | skrip yang memeriksa `--help` menganggap biner rusak |
