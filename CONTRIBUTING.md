# Contributing to WinRun Lab

Small, focused changes win. One pull request, one job.

## Before you start

- Check open issues and pull requests first. Do not redo work that is
  already open; complete what is missing instead.
- State the app, command, host, scenario count, pass count, fail
  count, and untestable count in the pull request.
- Separate Wine evidence, substitute-service evidence, code inference,
  and real Windows evidence. A live process alone is not a pass.

## Rules that keep the lab light

- No new service, framework, or abstraction without a measured need.
- Default profile stays small on RAM, CPU, and disk. Services start
  only when a test needs them.
- No large binary in git. Downloads are pinned and SHA-256 verified.
- Python and Rust launchers keep the same commands and output shape.
  Change one, change the other, and say so in the pull request.

## Checks

```bash
python3 -m unittest discover -s tests
cargo test --offline --workspace
./winrun doctor --json
./winrun probe --json
```

CI runs three jobs: `launcher` (the checks above, plus doctor and
probe JSON agreement with their exit codes, `cargo fmt`, and clippy
with warnings denied), `secret-scan`, and `release-build`. The
`launcher` job is the required status check on `main`. A green CI
run proves the launcher logic. It does not prove a Windows app on
real hardware.
