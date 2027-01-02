# Audit V2, winrun-lab

Audit of `lukmannurh/winrun-lab` at `main` = `76bd837`. Target: 24 batches and
1200 numbered scenarios. Result: 886 numbered scenarios. The 314 missing slots
are listed as missing, not filled.

## Start here

- `FINAL-REPORT.md`: executive summary, per-batch table, auto-fix log, measured
  numbers, roadmap P0 to P3, limits of the audit.

## Batch files

Each file holds one batch: commands that ran, output that mattered, and a
scenario table with one status per row. Status values: `PASS`, `SEBAGIAN`,
`FAIL`, `AUTO-FIXED`, `CATATAN`, `[B]` (blocked by hardware), `DUGAAN`
(hypothesis, not tested).

- `batches/batch-01.md`
- `batches/batch-02.md`
- `batches/batch-03.md`
- `batches/batch-04.md`
- `batches/batch-05.md`
- `batches/batch-06.md`
- `batches/batch-07.md`
- `batches/batch-08.md`
- `batches/batch-09.md`
- `batches/batch-10.md`
- `batches/batch-11.md`
- `batches/batch-12.md`
- `batches/followup-02-runtime-dir.md`
- `batches/followup-03-instance-lock.md`
- `batches/followup-04-server-running.md`
- `batches/v2-batch-01.md`
- `batches/v2-batch-02.md`
- `batches/v2-batch-03.md`
- `batches/v2-batch-04.md`
- `batches/v2-batch-05.md`
- `batches/v2-batch-06.md`
- `batches/v2-batch-07.md`
- `batches/v2-batch-08.md`
- `batches/v2-batch-09.md`
- `batches/v2-batch-10.md`
- `batches/v2-batch-11.md`
- `batches/v2-batch-12.md`
- `batches/v2-batch-13.md`
- `batches/v2-batch-14.md`
- `batches/v2-batch-15-app-windows.md`
- `batches/v2-batch-16.md`
- `batches/v2-batch-17.md`
- `batches/v2-batch-18.md`
- `batches/v2-batch-19.md`
- `batches/v2-batch-20.md`
- `batches/v2-batch-21.md`
- `batches/v2-batch-22.md`
- `batches/v2-batch-23.md`
- `batches/v2-batch-24.md`

## How to read a claim

Every claim carries a tag:

- `[RUNTIME]`: produced by running the code on the audit host.
- `[HARNESS]`: produced by a test or a build command.
- `[STATIS]`: produced by reading the source.
- `[B]`: needs hardware or software the audit host does not have.
- `[DUGAAN]`: hypothesis. Not tested. Do not quote it as a result.

## What this audit did not cover

- Windows 10 LTSC, Core i3 Gen 2, 8 GB RAM: `[B]`.
- Blender 5.3.1, DXGI, and Windows Graphics Capture: `[B]`.
- Batches 03, 04, 06, 07, 12, 15, 17, 18, 21, 22, 24 are prose or partial. They
  do not carry numbered scenarios.
- The audit host has no GPU and 2 vCPU. Frame timing here is a lower bound for a
  desktop machine, and an upper bound for a GPU workstation.

## Fixes sent from this audit

Ten pull requests: #19, #20, #21, #22, #27, #28, #29, #31, #32, #33. Four
issues: #23, #24, #25, #30. Status of each is in section 8 of the report.

## Reproduce

```sh
python3 -m unittest discover -s tests      # launcher
cargo test --offline --workspace           # Rust
cargo clippy --offline --workspace --all-targets -- -D warnings
```
