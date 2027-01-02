# Batch 01 — Pemetaan repositori

Tanggal: 2027-01-01. Sumber: git lokal, GitHub REST API, berkas di `work/winrun-lab`.

## Identitas

- Repo: `lukmannurh/winrun-lab` (publik, MIT). Rename dari `winapp-lab`; remote lama mengarah ke repo yang sama.
- Default branch: `main`. HEAD saat audit: `058129bb` (`perf: strip Wine ELF symbols, opt-in Wine sync, MIT license detection`, 2027-01-01T03:48:19Z).
- Commit: 42. Rentang: 2026-12-31 sampai 2027-01-01. Tag: 0. Release: 0.
- Ukuran repo di API: 572 KB. Working tree: 1,1 MB termasuk `.git`.
- Topics: ai-agents, automation, ci, claude, codex, desktop-testing, e2e-testing, headless, lavapipe, linux, pipewire, python, rust, testing, ui-testing, vps, vulkan, windows, wine, xvfb.

## Bahasa (git ls-files, dihitung per baris)

| Ekstensi | Berkas | Baris | Ukuran |
| --- | ---: | ---: | ---: |
| .c | 24 | 25.655 | 806,9 KB |
| .rs | 18 | 6.731 | 212,8 KB |
| .py | 7 | 1.604 | 60,0 KB |
| .md | 13 | 937 | 46,9 KB |
| .h | 7 | 758 | 23,6 KB |
| .sh | 5 | 183 | 7,3 KB |
| .idl | 1 | 192 | 5,8 KB |

Kesimpulan awal: 74% baris adalah C di `patches/` (salinan sumber DLL Wine). Kode milik proyek sendiri: 6.731 baris Rust, 1.604 Python, 183 shell.

## Struktur

- `winrun` (Python, 490 baris): entry point CLI utama.
- `setup.py` (Python): pemasangan sistem, Wine, prefix.
- `rust/winapp`: biner `winrun` (Rust).
- `rust/harness`: biner `wine-harness` (skenario, backend media, setup Wine).
- `services/`: `capture-rs` (Rust), `vcapture.c`, `vcapture.py`, `proxy_bridge.py`.
- `patches/`: 24 berkas C + 7 header untuk Wine.
- `docs/`: ARCHITECTURE, CAPTURE, COMPARISON, EVIDENCE, LOW-RESOURCE, RESOURCE-AUDIT, SETUP.
- `tests/`: 15 test Python. `config/`: `default.json`, `xorg-dummy.conf`.
- `.github/workflows/ci.yml`: satu job `launcher`, tiga langkah.

## CI

- Pemicu: push ke `main`, dan semua pull request. Izin: `contents: read` saja.
- Langkah: `python3 -m unittest discover -s tests -v`; `doctor --json` + `probe --json` lalu parse JSON; `cargo test --offline --workspace`.
- Tidak ada: `cargo fmt --check`, `cargo clippy`, audit dependensi, matriks OS, cache Cargo.

## Riwayat issue dan PR (semua tertutup)

| Nomor | Jenis | Keadaan | Judul |
| --- | --- | --- | --- |
| #6 | PR | merged 01:41:45Z | feat(rust): port launcher, services, harness, and setup to Rust |
| #5 | Issue | closed | Audit migrasi C++/Rust: 93 persen kode adalah patch DLL Wine dalam C |
| #4 | PR | closed | fix(launcher): hubungkan --delay/--toast dan capture pada ukuran layar hidup |
| #3 | Issue | closed | winrun is a Python process on every call: 16 MB and 0.03 s |
| #2 | Issue | closed | Capture: damage tracking needs the app window, not the root |
| #1 | PR | merged | perf(capture): native MIT-SHM capture helper replaces the ffmpeg pipe |

Jumlah issue/PR terbuka: 0. Tidak ada CI yang berjalan: 0 check run pada commit terakhir (repo tidak punya runner aktif untuk commit ini; lihat Batch 11).

## Fitur utama

1. Jalankan aplikasi Windows lewat Wine pada mesin Linux tanpa layar fisik (Xvfb atau Xorg dummy dual-head).
2. Layanan virtual: layar, audio PipeWire, jembatan proxy.
3. Bukti terukur: screenshot PNG, frame JSONL, MP4, laporan `LAPORAN.md` dengan hitungan PASS/FAIL/UNTESTABLE.
4. `doctor` dan `probe` dengan keluaran JSON.
5. Harness skenario: `cli`, `gui`, `click`, `type`, `shot`.

## Pemeriksaan kondisi berhenti

- Akses repo: OK (`lukmannurh`, izin admin pada repo sendiri).
- Rahasia di riwayat git: 0 temuan. `git grep` seluruh revisi untuk pola `ghp_`, `github_pat_`, `AKIA`, `BEGIN ... PRIVATE KEY`, `password = "..."` mengembalikan kosong.
- Konflik pekerjaan aktif: tidak ada PR/issue terbuka.
