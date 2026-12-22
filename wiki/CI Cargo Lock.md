# CI Cargo Lock

- **verified**: `cargo build --release --locked -p i8080-cli` fails rc 101 with `error: cannot update the lock file ... because --locked was passed` when a merged `Cargo.lock` pins a workspace-inheriting member at a stale version (merged origin/main f01c738/8af8e54 added `z80-asm` at 0.4.0; the merged workspace version is 0.5.0). Evidence: fresh clone, `setsid`, no TERM, stdin from /dev/null, before fix rc 101 (exact CI log text), after fix rc 0.
- **verified**: regenerating the lock minimally (plain `cargo build --release -p i8080-cli`, no `--locked`) changed only `z80-asm` 0.4.0→0.5.0; `cargo generate-lockfile` was rejected because it also bumped unrelated `libc`/`smallvec`. `openloop ci` -> green after the fix.
- **ruled out**: warm/incremental `--locked` passes prove nothing — the two preceding `- [x]` regression [ci] items closed that way with no Cargo.lock change and the failure recurred twice. Reproduce only in a fresh clone of the merged state.
- Do not weaken the workflow or drop `--locked`; the fix is a committed, in-step Cargo.lock.
