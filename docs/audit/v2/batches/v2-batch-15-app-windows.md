# Batch 15 (V2) — Uji Aplikasi Windows Nyata (S0701–S0750, bagian 1)

Host: Ubuntu 24.04, 2 vCPU, 7,6 GB, tanpa GPU. Wine sistem 9.0. Prefix dibuat
dengan `wineboot -i` di `prefix/` (1,3 GB). Toolchain Rust 1.9x.

## Aplikasi uji

| Aplikasi | Jenis | Ukuran | Asal |
| --- | --- | --- | --- |
| `notepad.exe` | GUI Win32 (Wine builtin PE) | bagian prefix | Wine 9.0 |
| `hostname.exe` | CLI PE (Wine builtin) | bagian prefix | Wine 9.0 |
| `7zr.exe` 26.04 | CLI PE32 pihak ketiga | 602.624 B | 7-zip.org |

`7zr.exe` dipilih karena biner pihak ketiga nyata, kecil, dan tidak butuh GUI
atau GPU. Berkas tidak di-commit; hanya dipakai sebagai data uji.

## Uji 1: CLI, tanpa layar

```
./winrun run /tmp/7zr.exe --no-display a C:\audit\out.7z C:\audit\hello.txt
```

Keluaran:

```
Add new data to archive: 1 file, 29 bytes (1 KiB)
Files read from disk: 1
Archive size: 155 bytes (1 KiB)
Everything is Ok
```

`rc=0`. Hasil di disk: `prefix/drive_c/audit/hello.txt` 29 B,
`prefix/drive_c/audit/out.7z` 155 B. Bukti: [RUNTIME].

Artinya: launcher Rust menjalankan PE 32-bit pihak ketiga lewat Wine, argumen
Windows (`C:\...`) diteruskan apa adanya, dan proses tulis ke prefix berhasil.

## Uji 2: CLI, bantuan

```
./winrun run /tmp/7zr.exe --no-display
```

Keluaran baris pertama: `7-Zip (r) 26.04 (x86) : Igor Pavlov : Public domain : 2026-10-05`.
`rc=0`. Bukti: [RUNTIME].

## Uji 3: GUI, tangkapan layar nyata

```
./winrun run prefix/drive_c/windows/system32/notepad.exe &
target/release/wlab-capture --display :99 --size 1366x768 --frames 40 --fps 10 \
    --out /tmp/gui.jsonl --raw-frame /tmp/gui.rgba
```

Keluaran capture:

```
wlab-capture 40 frames, 9 changed, 1366x768 virtual, MIT-SHM, not DXGI or WGC
```

31 bingkai `dirty_rects: []`, 9 bingkai dengan kotak kotor. Bingkai 0:
`[[0, 0, 1366, 768]]` (layar penuh berubah saat jendela muncul).

Berkas mentah 4.196.352 B = 1366 x 768 x 4, cocok byte per piksel.
Konversi: `ffmpeg -f rawvideo -pix_fmt rgba -s 1366x768 -i /tmp/gui.rgba -frames:v 1 /tmp/gui.png`.
Isi gambar (`/tmp/gui.png`, 12.629 B): jendela Notepad dengan menu File, Edit,
Search, View, Help; area teks putih; scrollbar; status bar "Ln 1, Col 1".
Latar hitam karena jendela tidak memenuhi layar. Bukti: [RUNTIME] + [VISION].

## Uji 4: `hostname.exe` langsung

```
wine prefix/drive_c/windows/system32/hostname.exe
```

Keluaran `LOCALHOST`, `rc=0`. Bukti: [RUNTIME].

## Kesimpulan bagian ini

Rantai `winrun` -> Wine -> PE Windows -> tangkapan X11 terbukti bekerja pada
host ini untuk GUI dan CLI. Yang dibuktikan adalah Wine 9.0 dan layanan
pengganti, bukan Windows asli.

## Kebersihan

Prefix 1,3 GB dibuat khusus audit dan dihapus setelah Batch 24. Berkas uji
`/tmp/7zr.exe` 602.624 B dan `/tmp/gui.*` dihapus setelah laporan.
`config/default.json` dikembalikan ke isi git setelah uji (biner sistem
dipakai sementara karena `runtime/wine` belum dipasang).
