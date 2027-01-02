# Batch 05 — Performa dan sumber daya

Semua angka diukur di host audit: 2 vCPU, Ubuntu 24.04, Xvfb `1366x768x24` pada `:98`.

## Benchmark capture 300 frame, 1366x768, 30 fps

| Jalur | Wall | CPU user | CPU sys | RAM puncak |
| --- | ---: | ---: | ---: | ---: |
| `wlab-capture` (MIT-SHM, Rust) | 10,05 s | 0,16 s | 0,02 s | 11.264 KB |
| `ffmpeg -f x11grab` | 10,12 s | 1,68 s | 0,09 s | 85.256 KB |

Rasio: CPU 10,5 kali lebih kecil, RAM 7,6 kali lebih kecil pada waktu tayang yang sama. Batas bawah wall 10 s berasal dari 300 frame / 30 fps; keduanya menunggu layar, bukan menghitung.

## Startup dan idle

| Perintah | Waktu | RAM |
| --- | ---: | ---: |
| `winrun --help` Python | 30 ms | 15.744 KB |
| `winrun --help` Rust | < 10 ms | 2.176 KB |
| `winrun doctor --json` Python | 30 ms | 16.128 KB |
| `winrun doctor --json` Rust | < 10 ms | 2.560 KB |
| Xvfb `1366x768x24` | tetap hidup | 65.552 KB |

## Analisis hotspot

1. **Layanan layar tetap** menghabiskan 65 MB per sesi. Ini biaya Xvfb, bukan biaya bahasa. `--no-display` pada `winrun run` menghindarinya untuk pekerjaan tanpa jendela.
2. **Capture** sudah dekat batas: 0,16 s CPU untuk 10 s tayang. Sisa biaya ada pada XShmGetImage dan penulisan JSON.
3. **Polling** memakai 20 ms (`proc.rs wait_until`). Tidak ada busy-wait.
4. **Subprocess** per perintah: Python memuat ulang seluruh modul tiap panggilan (15,7 MB), Rust memakai satu biner (2,2 MB). Selisih 7 kali pada setiap pemanggilan CLI, dan ini biaya yang dibayar berulang pada skrip yang memanggil ratusan kali.
5. **Salinan buffer:** `vcapture` memakai satu buffer 2 MB dan `copy_from_slice` ke `prev`; tidak ada alokasi per frame. Tidak ditemukan penyalinan ganda.
6. **Cakram:** `target/release` sekitar 40 MB; tiga biner 1,57 MB. Berkas Wine dan prefix jauh lebih besar (sekitar 673 MB menurut `docs/SETUP.md`).

## Perangkat kelas terbatas

- Dengan 2 vCPU dan RAM 8 GB, jarak CPU capture (0,16 s lawan 1,68 s) berarti satu core tetap bebas pada mesin 2 core.
- Xvfb 65 MB adalah biaya tetap terbesar untuk sesi uji. Pada mesin 8 GB ini 0,8 persen.
- `MALLOC_ARENA_MAX=2`, `LP_NUM_THREADS`, `OMP_NUM_THREADS` sudah dipaksa kecil di `cfg.rs:118`; ini menahan lonjakan thread pada aplikasi Wine yang memakai OpenMP.
- Belum diuji pada Intel Core i3 Gen 2 atau HDD SATA. Batas uji dicatat di Batch 12.
