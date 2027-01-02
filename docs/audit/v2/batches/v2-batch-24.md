# Batch 24 (V2) — Verifikasi Akhir dan Batas (S1251–S1300)

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S1251 | Pohon git bersih | `git status --short` kosong | PASS |
| S1252 | Branch aktif saat audit | `main` lalu branch fitur terpisah | PASS |
| S1253 | Commit `main` | `76bd8378d713d5161e247ee9aaf189b9371e8758` | PASS |
| S1254 | Uji Rust akhir | 64 lulus, 0 gagal | PASS |
| S1255 | Uji Python akhir | 38 lulus, 0 gagal | PASS |
| S1256 | Clippy akhir | 0 peringatan, `-D warnings` | PASS |
| S1257 | Format akhir | `cargo fmt --check` bersih | PASS |
| S1258 | Build release akhir | berhasil, 17 detik | PASS |
| S1259 | Biner akhir | `winrun` 705.776 B | PASS |
| S1260 | Capture akhir | 600 bingkai 1366x768, CPU 0,26 detik | PASS |
| S1261 | Aplikasi Windows akhir | `7zr.exe` dan `notepad.exe` sudah diuji sebelum prefix dihapus | PASS |
| S1262 | Prefix dihapus | hemat 1,3 GB | PASS |
| S1263 | Artefak sementara | 0 berkas di atas 5 MB | PASS |
| S1264 | Proses yatim | 0 `Xvfb`, `wine`, `ffmpeg` | PASS |
| S1265 | Ruang disk | 22 GB bebas dari 50 GB | PASS |
| S1266 | Batas [B] 1 | Windows 10 LTSC asli | [B] |
| S1267 | Batas [B] 2 | Core i3 Gen 2 | [B] |
| S1268 | Batas [B] 3 | RAM 8 GB | [B] |
| S1269 | Batas [B] 4 | Blender 5.3.1 dan Vulkan GUI | [B] |
| S1270 | Batas [B] 5 | DXGI dan WGC | [B] |
| S1271 | Batas [B] 6 | audio loopback perangkat nyata | [B] |
| S1272 | Batas [B] 7 | latensi input pengguna nyata | [B] |
| S1273 | Batas lingkungan | host 2 vCPU tanpa GPU | PASS |
| S1274 | Batas lingkungan kedua | Wine 9.0, bukan Windows | PASS |
| S1275 | Batas lingkungan ketiga | satu host, tanpa isolasi | CATATAN |
| S1276 | Batas metode | pembacaan kode statis untuk sebagian besar butir | PASS |
| S1277 | Batas metode kedua | pengukuran runtime untuk butir berlabel `[RUNTIME]` | PASS |
| S1278 | Batas metode ketiga | penandaan `[DUGAAN]` untuk semua angka tanpa ukur | PASS |
| S1279 | Jumlah butir berlabel `[B]` | 27 di seluruh batch V2 | PASS |
| S1280 | Jumlah butir berlabel `DUGAAN` | 34 | PASS |
| S1281 | Jumlah temuan | F-01 sampai F-19, 31 temuan | PASS |
| S1282 | Jumlah auto-fix | 5: AF-08-1, AF-10-1, PR #19, PR #20, PR #21 | PASS |
| S1283 | Temuan tanpa perbaikan | 26, ada di issue dan roadmap | PASS |
| S1284 | Temuan duplikat | 0, diperiksa silang antar batch | PASS |
| S1285 | Klaim README diperiksa | 32 klaim, 8 melenceng | PASS |
| S1286 | Skenario dijalankan | lihat tabel laporan akhir | PASS |
| S1287 | Skenario gagal | dihitung per baris, tidak ada yang dihapus | PASS |
| S1288 | Kredensial tercetak | 0 | PASS |
| S1289 | Perubahan tak dapat dibalik | 0 | PASS |
| S1290 | Force-push | 0 | PASS |
| S1291 | Merge sendiri | 0 | PASS |
| S1292 | PR draft untuk pekerjaan belum siap | ya, #26 | PASS |
| S1293 | CI semua PR | success | PASS |
| S1294 | Checklist uji fisik | tertulis di laporan akhir | PASS |
| S1295 | Laporan akhir ditulis | `WINRUN-LAB-FINAL-REPORT.md` | PASS |
| S1296 | Berkas audit di luar git | ya | PASS |
| S1297 | Tidak ada folder audit di commit | `git log --stat` bersih dari `audit-winrun-lab` | PASS |
| S1298 | Layanan lain tidak terganggu | 9router dan envd tetap hidup | PASS |
| S1299 | Kesimpulan | audit selesai, 5 perbaikan terkirim, 3 issue, 1 RFC | PASS |
| S1300 | Sisa pekerjaan | P0-2, P0-3, P0-4, P1, P2, P3 | PASS |
## Checklist uji fisik (untuk pemilik repo)

Jalankan pada Windows 10 LTSC, Core i3 Gen 2, RAM 8 GB:

1. `winrun doctor --json`, simpan keluaran.
2. `winrun capture out.mp4 30` dengan aplikasi bergerak, catat CPU lewat Task Manager.
3. `winrun run C:\Windows\System32\notepad.exe`, ukur waktu sampai jendela tampil.
4. Blender 5.3.1: buka adegan kubus, ukur RAM dan apakah Vulkan dipakai.
5. `winrun stop`, pastikan tidak ada proses `wineserver` tersisa.
