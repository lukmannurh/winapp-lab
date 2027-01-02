# Follow-up 04: server_running() mencocokkan prefix

Tanggal: 2027-01-01
Basis: `main` `8e286ac`
Issue: #17
PR: #18 (commit `6a5e7df`, 1 berkas, +57/-7)

## Temuan

`rust/winapp/src/launch.rs` baris 97 sampai 115 pada `8e286ac`:

```rust
if first.ends_with(b"wineserver") {
    return true;
}
```

Fungsi hanya mencocokkan nama proses. Wineserver dari prefix lain dihitung sebagai server milik prefix ini.

## Akibat

Warmup dilewati saat `server_running()` benar. Bila yang hidup adalah server prefix lain, aplikasi menunggu service Wine start sendiri. Waktu mulai pertama kembali ke jalur lambat.

Tidak merusak data. Perilaku menjadi tidak konsisten dan sulit diukur.

## Perbaikan

- `server_running(prefix: &Path)` memeriksa `WINEPREFIX` di `/proc/<pid>/environ`.
- `prefix_matches(environ: &[u8], want: &Path) -> bool` adalah fungsi murni, tanpa I/O, mudah diuji.
- Path dikanonikkan bila ada. Bila tidak ada, garis miring di ujung dibuang.
- Environ tidak terbaca berarti tidak cocok, sehingga galat menghasilkan satu warmup tambahan, bukan warmup yang terlewat.
- Pemanggil: `let warm = server_running(&cfg.prefix);`

## Uji

- `prefix_match_requires_the_same_prefix`
- `missing_wineprefix_is_not_a_match`
- `trailing_slash_still_matches`
- `cargo test --workspace`: 13 lib, 43 workspace, semua lulus.
- `cargo fmt --check`: 0.
- `cargo clippy --workspace --all-targets`: 0 peringatan.

Batas bukti: uji unit dan pembacaan kode statis. Dua prefix dengan Wine nyata tidak dijalankan pada batch ini.

## Catatan terkait

`wineserver -p` pada `8e286ac` membuat server tetap hidup setelah perintah selesai. Cakupan `wineserver -k` mengikuti `WINEPREFIX`, jadi `winrun stop` tidak mematikan prefix lain. Yang salah hanya deteksi "server siap".
