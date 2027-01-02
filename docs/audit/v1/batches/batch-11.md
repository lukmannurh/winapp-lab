# Batch 11 — Pull request dan pemantauan CI

## PR yang diajukan

| Nomor | Judul | Branch | Isi |
| --- | --- | --- | --- |
| #13 | fix: bound JSON depth, report capture flush errors, reject non-ASCII digits | `fix/robustness-bounds` | 4 berkas, +74 / -7, commit `341f57f` |

Tautan issue: `Refs #7, #8, #9, #10, #11, #12` (rujukan, bukan `Fixes`, karena issue tersebut belum ditutup oleh PR ini).

## Verifikasi sebelum push

```
cargo build --offline --release --workspace    rc=0, 0 warning
cargo test --offline --workspace               52 passed, 0 failed
python3 -m unittest discover -s tests          17 tests, OK
rustfmt --check rust/winapp/src/json.rs        rc=0
cargo clippy --offline --release -p winapp     6 warning lama, 0 baru
```

## Uji manual sesudah perbaikan

```
wine-harness run --spec /tmp/deep.json          rc=2, "nesting deeper than 64"
winrun vcapture --frames 5 --out /dev/full      rc=1, "cannot flush output"
winrun run --delay '²'                          rc=2, pesan tanpa traceback
winrun run dengan WINRUN_WINE=/nonexistent      rc=1, "Wine belum terpasang"
```

## Status CI

| Commit | Workflow | Hasil |
| --- | --- | --- |
| `341f57f` | CI, job `launcher` | success |

Diperiksa lewat API `actions/runs` sesudah job selesai. Tidak ada kegagalan yang perlu diperbaiki.

## Aturan yang dipatuhi

- Tidak ada merge. Penggabungan menunggu persetujuan pemilik repo.
- Tidak ada perubahan pada `main`.
- Tidak ada penulisan langsung ke cabang `main` atau `feat/*` yang sedang dipakai.
