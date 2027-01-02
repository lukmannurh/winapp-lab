# Batch 18 (V2) — Kesetaraan Dua Jalur Peluncur (S0851–S0900)

Dua jalur: `winrun.py` (aktif di host ini) dan `rust/winapp` (aktif bila
`services/winrun-rs` ada).

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0851 | Daftar perintah Python | run, stop, services, setup, doctor, probe, capture, vcapture | PASS |
| S0852 | Daftar perintah Rust | run, stop, services, setup, doctor, probe, capture, vcapture | PASS |
| S0853 | Kunci untuk `run` | kedua jalur memakai | PASS |
| S0854 | Kunci untuk `capture` | Python: ikut sesi; Rust: eksklusif | FAIL, F-09-1 |
| S0855 | Kunci untuk `vcapture` | sama seperti capture | FAIL, F-09-1 |
| S0856 | Kunci untuk `setup` | kedua jalur eksklusif | PASS |
| S0857 | Kunci untuk `services` | Python: ikut; Rust: eksklusif | FAIL, F-09-1 |
| S0858 | `WINRUN_PARALLEL=1` | kedua jalur melewati | PASS |
| S0859 | Arti kode keluar 2 | kedua jalur: salah pakai | PASS |
| S0860 | Arti kode keluar 1 | kedua jalur: galat runtime | PASS |
| S0861 | Pesan `Wine is not installed` | sama di kedua jalur | PASS |
| S0862 | Nama biner yang dicari | `services/winrun-rs` | PASS |
| S0863 | Lokasi biner setelah build | `target/release/winrun`, tidak disalin | FAIL, F-11-6 |
| S0864 | `WINAPP_PYTHON=1` | hanya di skrip pembungkus | PASS |
| S0865 | `--delay` | hanya jalur Python memakai jeda sebelum luncur | CATATAN |
| S0866 | `--no-display` | kedua jalur | PASS |
| S0867 | `--prefix` | kedua jalur | PASS |
| S0868 | Env `WINEPREFIX` | kedua jalur menyetel | PASS |
| S0869 | Env `WINESERVER` | kedua jalur | PASS |
| S0870 | Berkas kunci | `XDG_RUNTIME_DIR/instance.lock` | PASS |
| S0871 | Nama perintah di kunci | `run`, `setup`, `capture` | PASS |
| S0872 | Format keluaran `doctor --json` | `{tool,total,checks}` | PASS |
| S0873 | Format keluaran `probe --json` | `{command,rows}` | PASS |
| S0874 | Format `capture` JSONL | kunci sama, `frame`, `changed`, `rects`, `present_time_ms` | PASS |
| S0875 | Jumlah uji Python | 38 | PASS |
| S0876 | Jumlah uji Rust | 64 | PASS |
| S0877 | Uji silang keluaran | tidak ada | FAIL, F-16-2 |
| S0878 | Dokumentasi menyebut dua jalur | ya | PASS |
| S0879 | Dokumentasi menyebut mana yang aktif | tidak jelas | FAIL, F-11-6 |
| S0880 | Beban Python saat mulai | 34,9 ms median `--help` | PASS |
| S0881 | Beban Rust saat mulai | 0,6 ms median `--help` | PASS |
| S0882 | Kode bersama | tidak ada, dua implementasi | CATATAN |
| S0883 | Risiko pergeseran perilaku | tinggi, sudah terjadi (F-09-1) | PASS |
| S0884 | Satu sumber kebenaran daftar perintah | tidak ada | FAIL, F-18-1 |
| S0885 | Perintah baru harus diubah dua kali | ya | FAIL, F-18-1 |
| S0886 | Berkas konfigurasi dibaca kedua jalur | `config/default.json` | PASS |
| S0887 | Bawaan dipakai bila konfigurasi hilang | kedua jalur | PASS |
| S0888 | Kunci `wine` di konfigurasi | `runtime/wine/bin/wine` | PASS |
| S0889 | Jalur cadangan bila `runtime/wine` tidak ada | tidak ada, pesan `setup` | FAIL, F-18-2 |
| S0890 | `wineserver` dicari di PATH | ya bila konfigurasi kosong | PASS |
| S0891 | Pesan saat konfigurasi menunjuk biner hilang | `Wine is not installed` | CATATAN, menyesatkan |
| S0892 | Uji jalur cadangan | tidak ada | CATATAN |
| S0893 | Perilaku `stop` | kedua jalur memanggil `wineserver -k` | PASS |
| S0894 | Perilaku `services display` | kedua jalur memakai `-displayfd` | PASS |
| S0895 | Perilaku `setup` unduhan | kedua jalur memakai curl | PASS |
| S0896 | Pin protokol curl | Rust setelah PR #22; Python belum diperiksa | CATATAN |
| S0897 | Uji Python untuk pin curl | tidak ada | CATATAN |
| S0898 | Kesimpulan | dua implementasi, satu daftar perintah, tanpa penguji kesetaraan | FAIL, F-18-1 |
| S0899 | Usulan | tabel perintah dalam satu berkas data, dibaca kedua jalur | PASS |
| S0900 | Usulan alternatif | pensiunkan salah satu jalur setelah Rust setara | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-18-1 | `winrun.py:140-200` lawan `rust/winapp/src/main.rs:40-120` | daftar perintah dan aturan kunci ditulis dua kali | pergeseran perilaku tidak terdeteksi (F-09-1) |
| F-18-2 | `rust/winapp/src/cfg.rs:300-340` | konfigurasi menunjuk `runtime/wine/bin/wine`; tidak ada cadangan ke PATH | pesan `Wine is not installed` muncul walau Wine sistem ada |
