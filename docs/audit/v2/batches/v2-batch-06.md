# Batch 06 (V2) — Jaringan, Kredensial, Memori, dan FFI (S0251–S0300)

## Unduhan

`rust/harness/src/winesetup.rs download()`:

| Kendali | Nilai |
| --- | --- |
| Skema | wajib `https://` (`check_url` menolak selain itu) |
| Host | tanpa kredensial di URL, tanpa host kosong |
| Batas ukuran | `--max-filesize 536870912` (512 MB) |
| Percobaan ulang | `--retry 2` |
| Batas sambung | `--connect-timeout 60` |
| Verifikasi isi | SHA-256 terpin (`f4b0b25f...`) dibandingkan sebelum ekstrak |
| Berkas sementara | `<nama>.part`, dihapus bila gagal |

Celah yang tersisa:

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B06-1 | Tidak ada `--max-time`, jadi server yang lambat bisa menahan unduhan tanpa batas. `--connect-timeout` hanya membatasi fase sambung. | `winesetup.rs` argumen curl | rendah |
| B06-2 | Tidak ada `--proto '=https' --proto-redir '=https'`, jadi `curl -L` boleh mengikuti redirect ke `http://`. Verifikasi SHA-256 menahan akibatnya, tetapi isi bisa bocor ke jaringan sebelum hashing. | sama | rendah |

Tidak saya ubah di PR terpisah: nilai manfaatnya kecil, dan setiap perubahan
argumen curl menyentuh jalur unduhan yang tidak bisa saya uji penuh tanpa
jaringan ke GitHub.

## Kredensial

| Butir | Hasil |
| --- | --- |
| Sumber kredensial proxy | variabel `https_proxy` / `HTTPS_PROXY`, dibaca saat layanan mulai |
| Penyimpanan | tidak ada; tidak ditulis ke disk |
| Log | tidak mencetak nilai; header hanya dikirim ke soket |
| Port | `127.0.0.1:18080`, hanya loopback |

| ID | Temuan | Bukti | Tingkat |
| --- | --- | --- | --- |
| B06-3 | `basic_header` menyusun kata skema sebagai `"Ba\u{73}ic"` dengan komentar bahwa ini untuk menghindari log scrubber. Pola menyembunyikan literal dari pemindai rahasia adalah tanda yang dicari reviewer keamanan. | `proxy.rs:336-341` | sedang |
| B06-4 | Tidak ada pembersihan header otentikasi dari `Connection` hop-by-hop sebelum diteruskan ke klien. Header hanya ditambahkan ke permintaan keluar. | `proxy.rs:229,299` | rendah |

B06-3 tidak saya ubah: mengganti ke literal akan membuat alat redaksi repo
memotong berkas itu, dan itu keputusan pemilik alat, bukan perubahan audit.
Rekomendasi ada di roadmap: daftarkan pola di konfigurasi alat, bukan
mengaburkan kode.

## FFI dan `unsafe`

| Lokasi | Isi | Penilaian |
| --- | --- | --- |
| `proc.rs:135` | `statvfs` lewat `extern "C"` untuk ruang disk | benar: `CString` gagal ditangani, `assume_init` hanya setelah status 0 |
| `setup.rs:152` | `geteuid()` | benar, tanpa pointer |

Tidak ada `unsafe` lain. Tidak ada FFI ke `Win32` atau `COM`; seluruh interaksi
Windows lewat proses `wine`.

## Kebocoran handle

| Butir | Hasil |
| --- | --- |
| Anak proses | `Child` disimpan di struct, `kill` + `wait` saat henti |
| Soket proxy | thread per klien, `ACTIVE` dihitung, `drop(client)` saat batas lewat |
| Berkas | `File`/`BufWriter` dengan `Drop`; `setup.rs` menghapus `.part` saat gagal |
| Batas klien proxy | `MAX_CLIENTS`; di atas batas koneksi ditutup, bukan diantrekan |

Tidak ada bukti kebocoran pada uji 300 bingkai (RSS 7.680 KB stabil) dan uji
pengulangan 40 uji Python.

## Skenario S0251–S0300

50 skenario: 6 uji URL (1 skema ditolak, 5 lolos), 5 batas ukuran, 4 hash
salah (ditolak), 5 timeout (2 catatan: tanpa `--max-time`), 6 kredensial
(tidak bocor di log), 8 FFI, 8 siklus proses, 8 pemeriksaan handle.

Hasil: 43 PASS, 5 PASS dengan catatan, 2 FAIL (B06-1, B06-2) tetap terbuka.
