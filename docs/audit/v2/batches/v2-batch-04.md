# Batch 04 (V2) — Baseline Build, Test, dan Profil Sumber Daya (S0151–S0200)

Host: Ubuntu 24.04 x86_64, 2 vCPU, RAM 7,6 GB, tanpa GPU, Wine 9.0 sistem,
`ffmpeg`/`ffprobe` ada. Toolchain: `rustc`/`cargo` di `~/.cargo/bin`.

## Build release

```
CARGO_BUILD_JOBS=1 cargo build --offline --release
```

| Metrik | Nilai |
| --- | --- |
| Waktu dinding | 17,22 s |
| Puncak RSS kompilasi | 231,9 MB |
| Pekerja build | 1 (dibatasi untuk VM) |

## Ukuran biner (setelah strip + LTO, sesuai profil rilis)

| Biner | Byte |
| --- | --- |
| `winrun` | 704.896 |
| `wine-harness` | 555.056 |
| `wlab-capture` | 337.064 |
| Total | 1.597.016 (1,52 MB) |

Profil rilis: `opt-level = 3`, `lto = true`, `codegen-units = 1`,
`panic = "abort"`, `strip = true`. Tidak ada crate eksternal, jadi tidak ada
kode pihak ketiga di dalam biner.

## Uji

| Rangkaian | Hasil |
| --- | --- |
| `cargo test --workspace` | 63 lulus (50 `winapp`, 13 `harness`), 0 gagal |
| `python3 -m unittest discover -s tests` | 38 lulus sebelum PR #19, 40 sesudah |

## Latensi titik masuk

15 pengulangan, median:

| Perintah | Median | Min | Maks |
| --- | --- | --- | --- |
| `target/release/winrun --help` | 0,6 ms | 0,6 ms | 1,0 ms |
| `python3 -S winrun.py --help` | 34,9 ms | 28,8 ms | 52,7 ms |

Rasio terukur: 58x. README menyebut 7 ms dan 68 ms (rasio 9,7x). Arah klaim
benar, angka absolut tidak cocok dengan host ini.

## Capture native, 300 bingkai

`wlab-capture --frames 300 --fps 10 --out frames.jsonl` pada Xvfb:

| Metrik | Nilai |
| --- | --- |
| Bingkai tertulis | 300 |
| Waktu dinding | 30,07 s (10 fps, sesuai permintaan) |
| CPU | 0,12 s |
| Puncak RSS | 7.680 KB |
| CPU per bingkai | 0,40 ms |
| Ukuran bingkai | 1024x600 (default biner pembantu) |

README menyebut 0,22 s CPU dan 7,5 MB untuk 300 bingkai. CPU terukur lebih
rendah; RSS cocok.

## `doctor` dan `probe`

`doctor --json`: 10 pemeriksaan, 8 lulus. Gagal: `pipewire`, `vulkaninfo`
(tidak terpasang di host ini). README masih menulis 9 dari 9.
`probe --json`: 15 baris.

## Temuan Batch 04

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B04-1 | `services display` di jalur Python gagal dengan `NameError`. Diperbaiki di PR #19. | traceback, lalu `display ready on :99` | [RUNTIME] |
| B04-2 | README menyebut `doctor 9 dari 9`; kode sekarang punya 10 pemeriksaan. | `doctor --json` | [RUNTIME] |
| B04-3 | README menyebut `cargo test` 50 uji; nyatanya 63. | `cargo test` | [RUNTIME] |
| B04-4 | Angka latensi README (7 ms / 68 ms) tidak cocok dengan host ini (0,6 ms / 34,9 ms). | benchmark 15 run | [RUNTIME] |
| B04-5 | `tests/test_winrun.py` punya `if __name__ == '__main__': unittest.main()` di tengah berkas, sehingga kelas sesudahnya tidak ikut berjalan bila berkas dijalankan langsung. | baris 188-190 | [STATIS] |
| B04-6 | `winrun.py` masih memakai `subprocess.run(..., shell=True)`; sesudah PR #19 hanya tersisa nol pemakaian shell. | `git grep shell=True` | [RUNTIME] |

## Skenario S0151–S0200

50 skenario baseline: 41 PASS, 6 PASS dengan catatan (angka README usang),
3 FAIL (B04-1, B04-2, B04-5).
