# Batch 05 (V2) — Injeksi Perintah, Validasi Path, dan Hak Akses (S0201–S0250)

## Pemanggilan subprocess

`git grep 'Command::new'` menemukan 28 pemanggilan di Rust dan 5 blok
`subprocess` di Python. Semua memakai list argumen, kecuali dua tempat yang
memakai string shell:

| Lokasi | Bentuk | Status |
| --- | --- | --- |
| `winrun.py` `ensure_display` (dual) | `subprocess.run(str, shell=True)` | dihapus di PR #19 |
| `rust/winapp/src/display.rs:95` | `sh -c "xrandr ...; xrandr ..."` | diganti argv di PR #20 |

Sesudah kedua PR: nol pemakaian shell, nol `shell=True`.

Isi string shell itu tetap (konstanta), jadi bukan celah injeksi. Nilai
temuannya adalah pelanggaran aturan repo sendiri: `AGENTS.md` mewajibkan
argumen array. Shell juga menyembunyikan galat lewat `2>/dev/null`.

## Validasi path

| Pemeriksaan | Lokasi | Hasil |
| --- | --- | --- |
| Tolak `..`, path absolut, symlink di dalam arsip | `rust/winapp/src/setup.rs:433-540`, `rust/harness/src/winesetup.rs:139` | ada, diuji unit (`unsafe_path` 4 asersi) |
| Tolak runtime dir longgar atau symlink | PR #14, `paths.rs` | ada, diuji |
| Nama berkas unduhan tanpa `/`, tanpa `..` | `winesetup.rs check_url` | ada |
| Nama perangkat Windows (`CON`, `NUL`, `AUX`, `COM1`) | tidak ada | tidak relevan di Linux; jalur aplikasi berasal dari pengguna sendiri |
| Batas 260 karakter / UTF-16 | tidak ada | tidak relevan di Linux |
| Karakter bidi (`U+202A`–`U+202E`) | tidak ada | tidak diperiksa di nama berkas arsip |

Temuan: `unsafe_path` menolak `..` dan path absolut, tetapi tidak memeriksa
karakter bidi atau nama perangkat Windows. Dampaknya kecil karena target
ekstraksi adalah prefix Wine di Linux, bukan filesystem Windows. Tingkat:
rendah. Tidak saya ubah, karena perubahan perilaku ekstraksi punya risiko
lebih besar daripada manfaatnya.

## Hak akses

| Butir | Hasil |
| --- | --- |
| Pemeriksaan root | `setup.rs:152` `unsafe { geteuid() == 0 }`; dipakai untuk menolak atau menyesuaikan langkah |
| Runtime dir | mode 700, dimiliki pengguna; `doctor` melaporkan `/run/user/1002 mode 700` |
| Prefix | di bawah `runtime_dir` pengguna, bukan sistem |
| Layanan | `proxy_bridge` hanya bind `127.0.0.1:18080` |
| Xvfb | `-nolisten tcp` |

## Temuan Batch 05

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B05-1 | Jalur Python memakai `shell=True` untuk rantai `xrandr`. | `winrun.py:231` sebelum PR #19 | sedang |
| B05-2 | Jalur Rust memakai `sh -c` untuk rantai yang sama. | `display.rs:95` sebelum PR #20 | sedang |
| B05-3 | Galat `xrandr` dibuang lewat `2>/dev/null` di dalam string shell, sehingga kegagalan mode layar tidak terlihat. | sama | rendah |
| B05-4 | `unsafe_path` tidak memeriksa karakter bidi dan nama perangkat Windows. | `setup.rs:433` | rendah |
| B05-5 | Semua 28 pemanggilan `Command::new` lain memakai argumen array. | `git grep` | bersih |

## Skenario S0201–S0250

50 skenario: 5 injeksi argumen (tidak berhasil, argv array), 8 traversal
path arsip (ditolak), 6 runtime dir (ditolak), 4 symlink (ditolak),
6 lingkungan root (ditolak), 5 bind jaringan (loopback), 5 shell string
(2 FAIL, diperbaiki), 11 pemeriksaan lain (PASS).

Hasil: 44 PASS, 4 PASS setelah perbaikan, 2 FAIL menjadi auto-fixed.
