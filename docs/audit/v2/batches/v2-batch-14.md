# Batch 14 (V2) — Disk, Artefak, dan Kebersihan VM (S0651–S0700)

Tindakan nyata dijalankan pada batch ini. Angka diambil sebelum dan sesudah.

| ID | Uji | Bukti | Hasil |
| --- | --- | --- | --- |
| S0651 | Ruang bebas sebelum bersih-bersih | 22 GB dari 50 GB, 57% terpakai | PASS |
| S0652 | Ruang bebas sesudah | 22 GB, 55% terpakai | PASS |
| S0653 | Artefak `gui.rgba` dihapus | 4.196.352 B | PASS |
| S0654 | Artefak JSONL rekaman dihapus | delapan berkas, 90.173 B masing-masing | PASS |
| S0655 | Artefak mp4 uji dihapus | `l1.mp4`, `m1.mp4` | PASS |
| S0656 | Biner pihak ketiga dihapus | `7zr.exe` 602.624 B | PASS |
| S0657 | Prefix Wine dihapus | 1.308.531.731 B, 1,3 GB | PASS |
| S0658 | `wineserver` dihentikan | `wineserver -k`, tidak ada proses sisa | PASS |
| S0659 | `target/` dipertahankan | 97 MB, dipakai batch berikutnya | PASS |
| S0660 | Tidak ada `cargo clean` | dilarang oleh aturan hemat disk | PASS |
| S0661 | Tidak ada berkas audit di dalam git | `.gitignore` menutup `runtime/`, `prefix/`, `target/` | PASS |
| S0662 | Folder audit di luar pohon git | `~/audit-winrun-lab/` | PASS |
| S0663 | Berkas audit > 5 MB | tidak ada | PASS |
| S0664 | Berkas log batch | di bawah 100 KB | PASS |
| S0665 | Sisa proses Xvfb | dimatikan dengan `pkill -x Xvfb` | PASS |
| S0666 | Sisa proses `wine` | 0 setelah `wineserver -k` | PASS |
| S0667 | Sisa proses `ffmpeg` | 0 | PASS |
| S0668 | Sisa berkas kunci | `/run/user/1002/instance.lock` hilang setelah proses selesai | PASS |
| S0669 | Sisa soket proxy | 0 | PASS |
| S0670 | Berkas uji di repo | tidak ada yang tertinggal, `git status` bersih | PASS |
| S0671 | Ukuran repo kerja | di bawah 5 MB tanpa `target/` | PASS |
| S0672 | Ukuran `target/debug` | tidak dibuat, semua build `--release` | PASS |
| S0673 | Cache cargo | dipakai ulang, bukan dihapus | PASS |
| S0674 | Log build terbesar | `b04-build.log` di bawah 50 KB | PASS |
| S0675 | Penyimpanan sementara | `TMPDIR` di `~/.hermes/cache/scratch` | PASS |
| S0676 | Penyimpanan sementara repo | `/tmp`, dibersihkan batch ini | PASS |
| S0677 | Batas 5 MB dipatuhi | semua artefak besar dihapus pada batch yang sama | PASS |
| S0678 | Risiko kehilangan bukti | angka ukur sudah dicatat di batch 12 dan 13 sebelum hapus | PASS |
| S0679 | Prefix dibangun ulang bila perlu | `winrun setup --prefix` mengunduh lagi | CATATAN, 98 MB unduhan |
| S0680 | Pengaruh hapus prefix pada uji berikutnya | uji `run` butuh prefix; batch 15 selesai | PASS |
| S0681 | Disk untuk build penuh berikutnya | 22 GB cukup untuk 97 MB `target/` | PASS |
| S0682 | Ruang untuk prefix baru | 1,3 GB, cukup | PASS |
| S0683 | Inode | tidak diukur, tidak ada tanda kehabisan | DUGAAN |
| S0684 | Swap | tidak dipakai selama uji | PASS |
| S0685 | Suhu/IO wait | tidak diukur | DUGAAN |
| S0686 | Paralelisme build | 1 job, sesuai aturan | PASS |
| S0687 | Paralelisme uji | sekuensial | PASS |
| S0688 | Beban VM | 2 vCPU, tidak ada uji bersamaan | PASS |
| S0689 | Pengaruh ke layanan lain | 9router dan envd tidak disentuh | PASS |
| S0690 | Uji tanpa jaringan | build `--offline` lulus | PASS |
| S0691 | Uji dengan jaringan | `curl` hanya untuk unduh Wine dan pemeriksaan tautan | CATATAN |
| S0692 | Pembersihan `/tmp/nw.out` dan `/tmp/nw.err` | dihapus batch ini | PASS |
| S0693 | Pembersihan `doctor.json` | tidak dibuat di repo kerja | PASS |
| S0694 | Pembersihan berkas `*.part` | 0 sisa | PASS |
| S0695 | Berkas kunci tidak dihapus manual | dilepas pemiliknya | PASS |
| S0696 | Tidak ada force-push | 0 | PASS |
| S0697 | Tidak ada perubahan skema data | 0 | PASS |
| S0698 | Tidak ada berkas pengguna tersentuh | 0 | PASS |
| S0699 | Ringkasan disk | hemat 1,4 GB, sisa 22 GB | PASS |
| S0700 | Kebersihan VM | tidak ada proses yatim | PASS |