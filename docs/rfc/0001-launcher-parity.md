# RFC 0001: One command table for both launcher paths

Status: parity test implemented 2 January 2027; shared table still proposed
Scope: `winrun.py`, `rust/winapp`

Update, 2 January 2027: the lock behaviour now matches. Both
launchers guard `setup`, `run`, `services`, `capture`, and
`vcapture`; `capture`, `vcapture`, and `services` join a live run
and refuse while `setup` owns the lock; `stop` stays unlocked. A
Python test compares the guarded command table in both launchers,
which is option C below. The shared data table in option A is still
the longer-term proposal. The problem statement below is the
original record from before that fix.

## Problem

The repository ships two launchers. `./winrun` prefers
`services/winrun-rs` and falls back to `python3 -S winrun.py`.

Both list the same commands. Both decide which commands run under the
instance lock. The two lists are written separately and already disagree:

| Command | `winrun.py` | `rust/winapp` |
| --- | --- | --- |
| `run` | takes the lock | takes the lock |
| `setup` | takes the lock | takes the lock |
| `capture` | joins a live session | takes the lock |
| `vcapture` | joins a live session | takes the lock |
| `services` | joins a live session | takes the lock |

Measured consequence: with a capture running, a second `winrun capture out.mp4 3`
returned `rc=0` and ran, because the active path was the Python one.

No test runs both paths and compares results, so the drift stays invisible.

## Options

### A. Shared table, two readers

Move the command name, the lock mode and the usage line into one data file
(for example `config/commands.json`). Both launchers read it. Add a test that
runs both paths for every command with bad arguments and compares exit codes.

Cost: small. Risk: low. Does not remove the duplicate implementations, but
removes the source of divergence.

### B. Retire the Python path

Ship only the Rust binary, keep `winrun.py` as a shim that execs it. Removes
the divergence by deleting one side.

Cost: medium (documents, setup steps, CI). Risk: medium, because the Python
path is the one that runs today when `services/winrun-rs` is absent.

### C. Keep both, add a parity test only

Add a test that compares outputs and exit codes, leave the two lists alone.

Cost: small. Risk: the test tells you about divergence after the fact but does
not prevent it.

## Recommendation

Option C is done. Do A next, then B in a later release. A is cheap, and it turns an implicit
contract into data that a test can read. B removes maintenance cost only after
the Rust path handles `capture` for a session that already runs.

## Notes

The measured startup cost of the two paths differs more than the command table
does: `winrun --help` took 0.6 ms as Rust and 34.9 ms as Python (median of 15
runs). That number supports B eventually, but not before the lock behaviour is
equal.

Method: static reading of both launchers and runtime checks on Ubuntu 24.04
with Wine 9.0.
