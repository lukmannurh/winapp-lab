# Audit reports, winrun-lab

Two audits ran against `lukmannurh/winrun-lab`. Each has its own folder. Batch
files are the evidence. The report is the summary.

## V2, 2 January 2027, `main` = `76bd837`

- `v2/FINAL-REPORT.md`: executive summary, per-batch table, auto-fix log,
  measured numbers, roadmap P0 to P3, limits.
- `v2/batches/`: 24 batch files, one followup file per extra probe, and the
  Windows application test batch.

Result: 800 numbered scenarios against a 1200 target. The 400 unused slots are
listed as unused, not filled. Status counts: PASS 618, FAIL 49, AUTO-FIXED 5,
CATATAN 89, [B] 18, DUGAAN 19, 2 roadmap decisions.

## V1, 1 January 2027

- `v1/batches/batch-01.md` to `batch-12.md`: the first pass. Prose form, no
  numbered scenario table. Superseded by V2 where the two disagree.

## How to read a claim

Each claim carries a tag:

- `[RUNTIME]`: produced by running the code on the audit host.
- `[HARNESS]`: produced by a test or a build command.
- `[STATIS]`: produced by reading the source.
- `[B]`: needs hardware or software the audit host does not have.
- `[DUGAAN]`: hypothesis. Not tested. Do not quote it as a result.

## What the audit did not cover

- Windows 10 LTSC, Core i3 Gen 2, 8 GB RAM: `[B]`.
- Blender 5.3.1, DXGI, Windows Graphics Capture: `[B]`.
- V2 batches 03, 04, 06, 07, 12, 17, 18, 21, 22, 24 are partial. They do not
  carry a full numbered table.
- The audit host has no GPU and 2 vCPU.

## Fixes sent from V2

Ten code pull requests: #19, #20, #21, #22, #27, #28, #29, #31, #32, #33, plus
the RFC 0001 draft #26. Four issues: #23, #24, #25, #30. Section 8 of `v2/FINAL-REPORT.md` holds the status of
each one.

## Reproduce the gates

```sh
python3 -m unittest discover -s tests
cargo test --offline --workspace
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo fmt --all --check
```
