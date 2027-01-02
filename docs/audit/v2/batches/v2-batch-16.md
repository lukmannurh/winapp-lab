# Batch 16 (V2) — Cakupan Uji dan Celahnya (S0751–S0800)

Sebaran uji dihitung per berkas dengan `grep -c "#\[test\]"`.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0751 | Uji `audio.rs` | 1 | PASS |
| S0752 | Uji `capture.rs` | 5 | PASS |
| S0753 | Uji `cfg.rs` | 9 | PASS |
| S0754 | Uji `display.rs` | 2 | PASS |
| S0755 | Uji `json.rs` | 6 | PASS |
| S0756 | Uji `launch.rs` | 10 | PASS |
| S0757 | Uji `proc.rs` | 4 | PASS |
| S0758 | Uji `proxy.rs` | 6 | PASS |
| S0759 | Uji `setup.rs` | 5 | PASS |
| S0760 | Uji `sha256.rs` | 2 | PASS |
| S0761 | Jumlah `winapp` | 50 | PASS |
| S0762 | Uji `harness/app.rs` | 4 | PASS |
| S0763 | Uji `harness/backend.rs` | 3 | PASS |
| S0764 | Uji `harness/main.rs` | 4 | PASS |
| S0765 | Uji `harness/winesetup.rs` | 3, 4 setelah PR #22 | AUTO-FIXED, AF-08-1 |
| S0766 | Jumlah `harness` | 14 | PASS |
| S0767 | Uji `capture-rs` | 0 | FAIL, F-16-1 |
| S0768 | Uji Python | 38 di `tests/test_winrun.py` | PASS |
| S0769 | Rasio uji per baris Rust | 64 uji / 7.437 baris = 1 per 116 baris | CATATAN |
| S0770 | Modul tanpa uji langsung | `main.rs` winapp diuji lewat `cfg`/`launch` | CATATAN |
| S0771 | Uji argumen `parse_args` capture | 0 | FAIL, F-16-1 |
| S0772 | Uji kotak kotor `dirty_rect` | 0, hanya diuji lewat keluaran 600 bingkai | FAIL, F-16-1 |
| S0773 | Uji `--raw-frame` galat | 0 | FAIL, F-16-1 |
| S0774 | Uji `sha256` vektor | ada, dua uji | PASS |
| S0775 | Uji JSON pelarian | ada | PASS |
| S0776 | Uji jalur ZIP jahat | ada di `setup.rs` | PASS |
| S0777 | Uji proxy auth | ada | PASS |
| S0778 | Uji kunci instance Rust | ada di `cfg.rs` | PASS |
| S0779 | Uji kunci instance Python | ada di `test_winrun.py` | PASS |
| S0780 | Uji display dua instance | tidak ada otomatis, hanya manual | CATATAN |
| S0781 | Uji `wineboot` | tidak ada, butuh Wine | [B] |
| S0782 | Uji aplikasi nyata di CI | tidak ada | FAIL, F-19-1 |
| S0783 | Uji rekaman video | tidak ada, butuh ffmpeg dan Xvfb | [B] |
| S0784 | Uji waktu jalan | tidak ada | CATATAN |
| S0785 | Uji regresi keluaran capture | tidak ada pembanding tetap | CATATAN |
| S0786 | Uji fuzz argumen | tidak ada | CATATAN |
| S0787 | Uji beban 10.000 bingkai | tidak ada | CATATAN |
| S0788 | Uji kebocoran memori berulang | tidak ada, RSS diperiksa manual 600 bingkai | CATATAN |
| S0789 | Uji `SIGINT` saat capture | tidak ada | CATATAN |
| S0790 | Uji `--help` semua subperintah | 3 dari 6 diperiksa manual | CATATAN |
| S0791 | Uji kode keluar galat | sebagian, lihat Batch 17 | CATATAN |
| S0792 | Uji jalur Python dan Rust setara | tidak ada uji silang | FAIL, F-16-2 |
| S0793 | Uji CI memakai Python versi apa | `ubuntu-latest` bawaan, tidak dipaku | CATATAN |
| S0794 | Uji CI memakai Rust versi apa | tidak dipaku lewat `rust-toolchain` | CATATAN |
| S0795 | Uji CI memakai `--offline` | ya | PASS |
| S0796 | Uji CI menjalankan `clippy -D warnings` | ya | PASS |
| S0797 | Uji CI menjalankan `fmt --check` | ya | PASS |
| S0798 | Uji CI membangun `--release` | tidak | CATATAN |
| S0799 | Uji CI menyimpan artefak | tidak | CATATAN |
| S0800 | Kesimpulan cakupan | inti peluncur tertutup; jalur capture dan kesetaraan dua jalur terbuka | PASS |
## Temuan

| Kode | Berkas:Baris | Akar masalah | Dampak |
| --- | --- | --- | --- |
| F-16-1 | `services/capture-rs/src/main.rs` | tidak ada `#[cfg(test)]` sama sekali | perubahan loop capture hanya dijaga oleh mata, bukan uji |
| F-16-2 | `tests/` lawan `rust/` | tidak ada uji yang menjalankan keduanya lalu membandingkan keluaran | perbedaan perilaku (F-09-1) tidak pernah tertangkap otomatis |

## Usulan perbaikan

Uji unit untuk `parse_args` dan `dirty_rect` tidak butuh X11. Keduanya fungsi
murni. Itu P1 termurah dengan hasil terbesar di repo ini.
