# Batch 07 — Matriks pengujian terstruktur

Skrip: `work/matrix.py`. Hasil mentah: `logs/matrix.jsonl` (396 baris), hasil bersih: `logs/matrix-dedup.jsonl` (229 baris, 134 kasus unik). Setiap baris memuat perintah, biner, rc, waktu, potongan `stdout`/`stderr`, dan penanda traceback.

## Cakupan

| Grup | Kasus | Isi |
| --- | ---: | --- |
| `delay` | 86 | 21 nilai `--delay`, bentuk `=` dan spasi, dua biner |
| `dispatch` | 28 | perintah utama, perintah asing, tanpa argumen, `--help`, `--version` |
| `backend` | 23 | `probe`, `record`, `preview`, `trim`, `resize`, `gif`, `webm`, `photo`, kasus negatif |
| `capture` | 20 | durasi 0, 1, 2, 61, `-1`, `abc`, `²`, `1e2`, argumen berlebih, path kosong |
| `toast` | 18 | `--toast` tanpa isi, satu argumen, dua argumen, isi berisi tab |
| `doctor` | 16 | `--json`, flag ganda, `probe`, argumen ekstra |
| `vcapture` | 12 | `--fps 0/1000`, `--frames 0/-1`, `--size 0x0`, `--out /dev/full` |
| `services` | 10 | `audio`, `display`, `--dual`, flag asing |
| `spec` | 10 | spec hilang, bukan JSON, kosong, `kind` salah, resolusi salah, tanpa `steps` |
| `setup` | 6 | `setup.py --check`, flag salah |

## Hasil

| Status | Jumlah |
| --- | ---: |
| Lulus (rc sesuai harapan, tanpa traceback) | 193 baris |
| Sebagian (rc benar, pesan kurang jelas) | 20 baris |
| Gagal (traceback atau rc salah) | 12 baris |
| Terhalang lingkungan (Wine tidak terpasang) | 4 baris |

Paritas dua biner: 95 kasus punya pasangan Python/Rust. 85 sama, 10 berbeda. Daftar berbeda ada di `batches/batch-04.md`.

`TIMEOUT` muncul 20 kali, semuanya kasus `--delay` bernilai sah (59, 60, `06`, `000060`, `+5` pada Rust). Itu perilaku yang diminta, bukan kegagalan; batas waktu uji 4 detik memotongnya.

## Contoh perintah dan log

- `target/release/wine-harness run --spec /tmp/deep.json` → rc=134, `stack overflow, aborting` (temuan S3).
- `target/release/winrun vcapture --frames 30 --out /dev/full` → rc=0, tanpa galat (temuan S5).
- `python3 winrun capture /tmp/x.mp4 '²'` → rc=1, `ValueError` (temuan B2).
- `python3 winrun run --no-display /x/Nonexistent.exe --delay '²'` → rc=1, traceback `winrun:252`.
- `target/release/wine-harness backend probe /tmp/x.png` → rc=0 (PNG 1x1 dibaca benar).

## Keterbatasan

- Wine tidak terpasang di host audit, jadi jalur eksekusi aplikasi Windows tidak diuji ulang. Empat kasus `run` berhenti di `FileNotFoundError` dan tercatat sebagai terhalang lingkungan.
- `services audio` memakai PipeWire; host ini memilikinya, tetapi pengujian hanya sampai `winrun services audio` mengembalikan 0.
- Uji GUI aplikasi nyata (notepad, Blender) tidak diulang di audit ini; bukti lama ada di `docs/EVIDENCE.md`.
