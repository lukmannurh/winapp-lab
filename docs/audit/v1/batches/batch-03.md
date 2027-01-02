# Batch 03 — Audit keamanan dan ketahanan

Metode: pembacaan kode statis, eksekusi biner, inspeksi keadaan host. Setiap temuan memuat `file:baris` dan bukti perintah.

## Ringkasan tingkat

| Kode | Tingkat | Ringkas |
| --- | --- | --- |
| S1 | Sedang | `XDG_RUNTIME_DIR` ditulis mati ke `/tmp/xdg-runtime`, mode 0775, tanpa cek pemilik |
| S2 | Rendah | Unduhan `curl` tanpa batas ukuran dan tanpa batas waktu |
| S3 | Sedang | Parser JSON tanpa batas kedalaman: proses abort (SIGABRT) |
| S4 | Rendah | `winrun run` tanpa Wine menulis traceback Python penuh |
| S5 | Sedang | `vcapture --out` mengabaikan galat flush; keluar 0 dengan berkas kosong |

## S1 — XDG_RUNTIME_DIR tetap dan dapat ditulis grup

- `rust/winapp/src/cfg.rs:20`: `pub const XDG: &str = "/tmp/xdg-runtime";`
- `rust/winapp/src/cfg.rs:113`: variabel itu dipaksa ke setiap anak (`("XDG_RUNTIME_DIR", XDG.to_string())`).
- Keadaan nyata host: `drwxrwxr-x agentuser agentuser /tmp/xdg-runtime`; berkas penanda `winapp-audio-ready` mode `-rw-rw-r--`.
- XDG Base Directory Specification mewajibkan direktori milik pengguna dengan mode `0700`.
- Dampak pada host multi-pengguna: pengguna lain dapat membuat isi direktori itu sebelum program berjalan, termasuk direktori `pulse` dengan soket `native` palsu. Proses Wine lalu berbicara dengan soket milik penyerang, bukan PipeWire pengguna.
- Perbaikan: hormati `XDG_RUNTIME_DIR` bila ada dan milik uid sendiri; jika tidak ada, buat `$TMPDIR/winrun-<uid>` dengan `0700`, tolak direktori yang bukan milik uid atau berupa symlink.

## S2 — Unduhan tanpa batas

- `rust/winapp/src/setup.rs`: `curl -fL https://dl.winehq.org/...` tanpa `--max-time`, tanpa `--max-filesize`, tanpa `--proto-redir =https`.
- `curl -L` mengikuti pengalihan ke skema lain; integritas isi tetap dijaga `sha256` sesudah unduh, tetapi cakram dapat dipenuhi lebih dulu.
- `setup.py` tidak punya batas ukuran pada aliran unduhan.
- Perbaikan: `--max-time 1800 --max-filesize <batas> --proto =https --proto-redir =https`.

## S3 — Kedalaman JSON memicu abort

- Bukti: `python3 -c "...200000 tanda '['..."` lalu `wine-harness run --spec /tmp/deep.json`.
- Hasil: `thread 'main' has overflowed its stack / fatal runtime error: stack overflow, aborting`; rc=134.
- Pembanding: `json.load` Python memberi `RecursionError` yang tertangkap.
- Kedalaman 10.000 masih aman (rc=2, "spec has no exe").
- Perbaikan: batas kedalaman `64` di `json.rs` dan galat `"spec too deeply nested"`, ditambah unit test.

## S4 — Traceback Python saat Wine tidak ada

- Bukti: `WINRUN_WINE=/nonexistent/wine python3 -S winrun run --no-display /tmp/x.exe --delay 0` → rc=1 dengan `FileNotFoundError: ... runtime/wine/bin/wine`.
- `winrun:446` memanggil `os.execvpe` tanpa `try`.
- Perbaikan: tangkap `FileNotFoundError`, cetak `winrun: Wine belum terpasang. Jalankan: winrun setup`, rc=2.

## S5 — Galat flush dibuang pada `vcapture`

- `rust/winapp/src/capture.rs` (`ffmpeg_pipe`): `writer.flush().ok();`
- Bukti: `winrun vcapture --frames 30 --out /dev/full` (biner Rust) → rc=0, pesan `vcapture 30 frames ...`, tidak ada galat.
- Pembanding Python: rc=1 dengan `Broken pipe` dan traceback.
- Dampak: pengguna menerima kode sukses padahal berkas bukti tidak berisi apa pun.
- Perbaikan: periksa hasil `flush`, cetak `vcapture: output closed`, matikan anak, rc=1.

## Butir lain yang diperiksa dan bersih

1. **Command injection.** Tidak ada `shell=True`, `eval`, atau `os.system` di `winrun`, `setup.py`, `services/`. Pemanggilan `sh -c` di `display.rs` memakai string tetap. Argumen pengguna selalu masuk sebagai elemen `argv`.
2. **Validasi nama anggota tar.** `setup.rs` menolak path absolut, `..`, dan `\0`; `setup.py` punya `safe_members`. Uji dengan arsip jahat (anggota symlink ke `/tmp/wsd/outside` lalu anggota di dalamnya): `tar` GNU menolak tulis lewat symlink, `setup-wine` rc=1. Tidak ada berkas bocor keluar.
3. **UAC/manifest, registry, service, scheduled task.** Tidak berlaku: sasaran Linux. Semua tulisan registry terjadi di dalam prefix Wine.
4. **Kredensial.** Tidak ada token atau kata sandi di kode, config, maupun riwayat git (0 temuan pada seluruh revisi). Tidak ada telemetri.
5. **Unsafe Rust.** Nol blok `unsafe` di `rust/winapp`. `services/capture-rs` memakai `unsafe` untuk X11/MIT-SHM; hasil dipakai setelah cek `null`.
6. **GitHub Actions.** `permissions: contents: read`; `actions/checkout@v4` memakai tag, bukan SHA (risiko rantai pasok rendah).
