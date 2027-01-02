# Follow-up 02 — runtime dir (PR #14)

Tanggal: 2027-01-01. Basis: `main` `c05ee90`.

## Keadaan repo saat mulai

- `main` bergerak dari `db43ec2` ke `c05ee90` selama pekerjaan. Pemilik repo sudah menambah `runtime_dir()` sendiri.
- Issue #7–#12 ditutup. PR #13 merged. Hanya PR #14 dari pekerjaan ini yang terbuka.
- Launcher Python pindah dari `winrun` (berkas tanpa ekstensi) ke `winrun.py`; `winrun` kini shim 13 baris.

Akibat: branch lama `fix/xdg-runtime-dir` konflik (`mergeable_state=dirty`). Branch di-reset ke `origin/main`, perubahan disusun ulang di atas kode baru.

## Celah yang tetap ada di `c05ee90`

1. `cfg.rs`: kandidat `XDG_RUNTIME_DIR` hanya dicek `m.uid() == uid`. Mode tidak dicek. Direktori `0777` milik uid yang sama lolos.
2. `cfg.rs`: `if path.is_symlink() { return path; }` pada fallback. Symlink yang ditanam di `/tmp` dikembalikan apa adanya.
3. `cfg.rs` dan `winrun.py`: fallback milik uid lain dikembalikan tanpa galat.
4. `runtime_dir()` mengembalikan `PathBuf`. Pemanggil tidak bisa membedakan direktori sah dari direktori gagal. `doctor` tidak memeriksa direktori ini.

## Perubahan PR #14

6 berkas, +217/−35:

- `rust/winapp/src/cfg.rs`: `runtime_dir() -> io::Result<PathBuf>`; `is_private_dir()` memakai `symlink_metadata` (direktori nyata, uid cocok, `mode & 0o077 == 0`); fallback buat, chmod `0700`, cek ulang, tolak symlink dan uid lain; `base_env()` melewati `XDG_RUNTIME_DIR` bila resolusi gagal.
- `rust/winapp/src/audio.rs`, `display.rs`: teruskan galat, bukan `let _ =`.
- `rust/winapp/src/doctor.rs`: baris `runtime dir` berisi path dan mode.
- `winrun.py`: `private_dir()`; kandidat environment wajib `0700`; impor tidak gagal lagi (`XDG = None` + `RUNTIME_DIR_ERROR`); `base_env()` hapus variabel bila gagal; `doctor` baris `runtime dir`.
- `tests/test_winrun.py`: 6 uji baru.

## Bukti

`./target/release/winrun doctor`:

```
PASS runtime dir - /run/user/1002 mode 700
```

`env -u XDG_RUNTIME_DIR`, `XDG_RUNTIME_DIR=/tmp`, dan `XDG_RUNTIME_DIR=/tmp/loose-xdg` (0777) memberi hasil sama:

```
PASS runtime dir - <scratch>/winrun-1002 mode 700
```

`/tmp/xdg-runtime`: tidak ada. Tidak dibuat ulang.

## Uji

- `cargo test --offline --workspace`: 13 + 40, 0 gagal.
- `python3 -m unittest discover -s tests`: 27, 0 gagal.
- `cargo build --offline --release`: 0 warning.
- `cargo clippy --offline --release --workspace`: 0 warning.
- `rustfmt --check` bersih: `cfg.rs`, `audio.rs`, `display.rs`, `doctor.rs`.

## Sisa

- PR #14 belum di-merge. CI `34626f2` success, `mergeable=true`, `clean`.
- Uji symlink pada kandidat environment (bukan fallback) belum ada di Rust.
- `uid` dari `/proc/self/status`; tanpa `/proc` kandidat environment selalu ditolak.
