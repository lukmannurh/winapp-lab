# Follow-up 03: kunci instance

Tanggal: 2027-01-01. Repo `lukmannurh/winrun-lab`. Basis `main` `a8c090d`
(PR #14 sudah digabung). Branch `feat/instance-lock`, commit `3af836e`.
PR #15.

## Temuan

Dua proses `winrun` berjalan bersamaan tanpa saling tahu. Tiga sumber daya
dipakai bersama:

1. Display `:99` dipaku di `config/default.json`. Validator capture menolak
   display lain, sehingga rekaman satu instance memuat jendela instance lain.
2. Port proxy `18080` dipaku. Bukti: instance kedua gagal dengan
   `cannot bind 127.0.0.1:18080: Address already in use (os error 98)`.
   Instance kedua tetap menyetel `http_proxy` ke port itu, sehingga lalu
   lintasnya masuk ke proxy instance pertama beserta kredensial upstream-nya.
3. Prefix `~/.wine` bersama. `winrun stop` menjalankan `wineserver -k` dan
   mematikan aplikasi instance lain.

## Perbaikan

`cfg::lock_instance(cmd)` dan `winrun.lock_instance(cmd)`:

- Berkas `instance.lock` di runtime dir, mode 0600, dibuat `O_CREAT|O_EXCL`.
- Isi: pid, waktu mulai proses (field 22 `/proc/<pid>/stat`), nama perintah.
- Pid dipakai ulang tidak dihitung sebagai pemilik hidup; rekaman basi
  dihapus lalu kunci diambil ulang, maksimum tiga percobaan.
- Kunci dilepas saat proses selesai; berkas dihapus hanya bila isinya masih
  rekaman milik proses itu.
- `stop` tidak memakai kunci; `stop` adalah jalan keluar.
- `WINRUN_PARALLEL=1` melewati kunci.

Perintah berkunci: `setup`, `run`, `services`, `capture`, `vcapture`.

## Uji

- Rust: 13 lulus (lib), 43 lulus (workspace). Tiga uji baru di `cfg.rs`.
- Python: 31 lulus, naik dari 27. Empat uji baru di `tests/test_winrun.py`.
- `rustfmt --check` bersih. `cargo clippy --workspace --all-targets` 0 peringatan.
- Eksekusi nyata: instance pertama `capture` memegang kunci
  `1250565 199238683 capture`; instance kedua `rc=1` dengan pesan
  `another instance is running (pid 1250565, command capture)`.
- Lintas bahasa: peluncur Rust memegang kunci, `WINAPP_PYTHON=1 ./winrun capture`
  ditolak `rc=1`; setelah Rust selesai, `rc=0`.

## Sisa

Kunci mencegah tabrakan, bukan memberi ruang paralel.

- Display masih tetap `:99`; alokasi `:99` sampai `:120` belum ada.
- Port proxy masih tetap; port bebas dan `proxy.port` belum ada.
- Prefix masih bersama untuk instance paralel.
