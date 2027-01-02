# Batch 04 — Logika, bug, error handling, kasus tepi

Dasar: eksekusi 229 kasus unik (`logs/matrix-dedup.jsonl`), 10 kasus berbeda hasil antara biner Python dan Rust, ditambah uji manual.

## Temuan

| Kode | Tingkat | Ringkas | Bukti |
| --- | --- | --- | --- |
| B1 | Sedang | `run` tanpa Wine menulis traceback, bukan pesan | S4 di Batch 03 |
| B2 | Sedang | `--delay '²'` dan `capture ... '²'` → `ValueError` | rc=1, traceback `winrun:252`, `winrun:444` |
| B3 | Sedang | `vcapture --out` galat flush dibuang → rc=0, output kosong | `/dev/full` |
| B4 | Rendah | Argumen berlebih diterima tanpa peringatan | `services audio bogus` rc=0 setelah 10 s; `services display --bogus` rc=0; `capture x.mp4 1 extra` rc=0 |
| B5 | Rendah | Path keluaran kosong dianggap direktori kerja | `capture ''` → ffmpeg menulis ke root repo, rc=234 |
| B6 | Rendah | Kode keluar meneruskan kode mentah ffmpeg | rc=234 pada kasus di atas, bukan 1 atau 2 |
| B7 | Rendah | Angka berspasi diterima Rust, ditolak Python | `--delay +5`: Rust menerima, Python menolak |
| B8 | Rendah | `LAPORAN.md` ditulis tanpa berkas sementara | `app.rs:594` `fs::write` langsung |

## Kasus tepi yang lulus

- `--delay` di luar 0..60, bukan angka, kosong, `1e3`, `0x10`, `60.0`, `-0`, `3٣`, `999999999999999999999`: ditolak rc=2 tanpa crash pada biner Rust.
- `--toast` tanpa judul/isi: rc=2, pesan jelas.
- Spec hilang, bukan JSON, objek kosong, tanpa `steps`, `kind` salah, resolusi salah, judul berisi karakter escape: rc=2, pesan jelas, tidak ada panic.
- Backend media: masukan hilang, durasi/fps/ukuran salah, `area` di luar layar, `trim` dengan jalur sama: rc=1 atau 2, tidak ada berkas rusak.
- `doctor --json --json` (flag ganda): rc=2.
- Nama berkas Unicode dan spasi pada `capture`: lolos.

## Race condition, resource leak, silent failure

- **Anak ffmpeg saat galat tulis:** jalur `writeln!` gagal mematikan anak (`capture.rs`), tetapi jalur flush tidak (B3).
- **Berkas sementara:** `setup.rs` memakai `tmp` lalu `rename`; ada `set_permissions(0o755)` pada `setup.rs:1075`. Tidak ada pembersihan saat gagal di tengah (`.part` tertinggal) — rendang, memberi dampak kecil pada cakram.
- **Handle bocor:** tidak ada bukti. Proses `Xvfb` dijalankan sekali per pemanggilan; `wait_until` dipakai sesudah anak selesai.
- **Instance ganda:** tidak ada kunci. Dua `winrun capture` bersamaan menulis ke layar yang sama (`:99`), hasil bisa bercampur. Tidak ada pengaman; risiko rendah karena sifat alat uji.

## Log

- `.harness-output.log` dibuat ulang tiap run (`File::create`), jadi tidak tumbuh tanpa batas.
- Tidak ada rotasi untuk berkas lain; `LAPORAN.md` dan `results.json` ditimpa.
- Galat ditulis ke `stderr`, hasil ke `stdout`. Pemisahan ini konsisten di kedua biner.
