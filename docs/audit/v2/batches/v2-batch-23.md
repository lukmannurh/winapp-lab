# Batch 23 (V2) — Roadmap P0 sampai P3 (S1201–S1250)

Urutan berdasarkan risiko dan biaya, bukan berdasarkan selera.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S1201 | P0-1 | Hapus `|| true` pada langkah doctor di CI | PASS |
| S1202 | P0-2 | Tambah uji unit `parse_args` dan `dirty_rect` di `capture-rs` | PASS |
| S1203 | P0-3 | Satukan daftar perintah dan aturan kunci (RFC 0001, opsi A) | PASS |
| S1204 | P0-4 | Perbaiki angka README dan badge CI | PASS |
| S1205 | Alasan P0-1 | CI hijau walau lingkungan rusak, F-19-1 | PASS |
| S1206 | Alasan P0-2 | satu-satunya crate tanpa uji, F-16-1 | PASS |
| S1207 | Alasan P0-3 | pergeseran perilaku sudah terukur, F-09-1 | PASS |
| S1208 | Alasan P0-4 | pembaca menerima angka salah, F-11-1 sampai F-11-8 | PASS |
| S1209 | Biaya P0-1 | 1 baris | PASS |
| S1210 | Biaya P0-2 | sekitar 120 baris uji, tanpa X11 | PASS |
| S1211 | Biaya P0-3 | satu berkas data, dua pembaca, satu uji | PASS |
| S1212 | Biaya P0-4 | satu PR dokumentasi | PASS |
| S1213 | P1-1 | Mode `0700` untuk direktori prefix, F-10-2 | PASS |
| S1214 | P1-2 | Cadangan ke `wine` di PATH bila `runtime/wine` hilang, F-18-2 | PASS |
| S1215 | P1-3 | Tolak ekstensi keluaran `capture` yang tidak dikenal ffmpeg, F-17-1 | PASS |
| S1216 | P1-4 | `--help` mengembalikan 0 di `capture-rs`, F-17-2 | PASS |
| S1217 | P1-5 | Pemindaian rahasia di CI, F-19-2 | PASS |
| S1218 | P1-6 | `cargo build --release` di CI | PASS |
| S1219 | Alasan P1-1 | data aplikasi terbaca grup | PASS |
| S1220 | Alasan P1-2 | pesan menyesatkan saat Wine sistem tersedia | PASS |
| S1221 | Alasan P1-5 | kunci tak sengaja bisa masuk tanpa tertahan | PASS |
| S1222 | Biaya P1 | setiap butir di bawah 20 baris | PASS |
| S1223 | P2-1 | Pensiunkan jalur Python setelah Rust setara untuk `capture` | PASS |
| S1224 | P2-2 | Uji kesetaraan dua jalur di CI | PASS |
| S1225 | P2-3 | Uji beban 10.000 bingkai dan pemeriksaan RSS | PASS |
| S1226 | P2-4 | Uji regresi keluaran capture dengan berkas pembanding | PASS |
| S1227 | P2-5 | Pin versi Rust lewat `rust-toolchain.toml` | PASS |
| S1228 | P2-6 | Cache cargo di CI | PASS |
| S1229 | Alasan P2-1 | menghapus sumber pergeseran, bukan menambal | PASS |
| S1230 | Alasan P2-2 | mencegah pergeseran berikutnya | PASS |
| S1231 | Biaya P2-1 | sedang, satu jalur jadi jalur utama | PASS |
| S1232 | Risiko P2-1 | jalur Python adalah jalur yang berjalan hari ini | PASS |
| S1233 | P3-1 | Dukungan DXGI/WGC di Windows asli | [B] |
| S1234 | P3-2 | Baseline Blender dan Vulkan di Windows 10 LTSC | [B] |
| S1235 | P3-3 | Audio loopback tanpa pustaka eksternal | [B] |
| S1236 | P3-4 | Port C++20/23 | ditolak, tanpa keuntungan ukur |
| S1237 | P3-5 | Plugin GStreamer | tidak diusulkan |
| S1238 | Alasan P3-1 | tanpa Windows asli, klaim tidak dapat diuji | [B] |
| S1239 | Alasan P3-4 | PoC menunjukkan selisih 0,16 ms dan 10,7% loop | PASS |
| S1240 | Prasyarat P0 | tidak ada, dapat dikerjakan hari ini | PASS |
| S1241 | Prasyarat P1 | P0 selesai agar CI menangkap regresi | PASS |
| S1242 | Prasyarat P2 | P1 selesai agar perilaku sama sebelum jalur dihapus | PASS |
| S1243 | Prasyarat P3 | mesin Windows 10 LTSC, Core i3 Gen 2, RAM 8 GB | [B] |
| S1244 | Urutan waktu P0 | 1 sampai 2 hari | DUGAAN |
| S1245 | Urutan waktu P1 | 1 hari | DUGAAN |
| S1246 | Urutan waktu P2 | 3 sampai 5 hari | DUGAAN |
| S1247 | Ukuran keberhasilan P0 | CI merah saat doctor gagal, 2 uji baru lulus | PASS |
| S1248 | Ukuran keberhasilan P2 | satu biner, satu jalur, 0 pergeseran terukur | PASS |
| S1249 | Yang tidak masuk roadmap | tulis ulang ke C++, plugin baru, GUI baru | PASS |
| S1250 | Ringkasan | 4 butir P0, 6 butir P1, 6 butir P2, 3 butir P3 yang tertahan | PASS |
## Urutan kerja

1. P0-1 dan P0-4 dalam satu PR dokumentasi dan CI.
2. P0-2 dalam satu PR berisi uji saja, tanpa perubahan perilaku.
3. P0-3 memakai RFC 0001 sebagai acuan.
4. P1 dikerjakan satu butir satu PR.
5. P2 menunggu P1 selesai.
