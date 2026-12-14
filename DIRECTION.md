# Direction

**Focus:** M1 — wire `--cpu` live from the CLI parser into i8080-core's CPU so `i8080 cpm --cpu z80 fixtures/TST8080.COM` runs; proof is PLAN.md M1's `(check: ...)`: `./target/release/i8080 --help | grep -q -- '--cpu'` plus the one-line unknown-value error rc 1 and TST8080 still operational under `--cpu z80`.

**Parked:** Z80 instruction conformance (M3–M7), ZEXDOC/ZEXALL full runs (M8/M10), A>-prompt and headless (M11/M13), interrupts (M9), done-state CI/release (M14), release play (M15) — all after M1 and the z01–z08 measurement scripts; also do not reopen the old ED-path item (closed 2026-12-14, gate green).

**Watch:** NOTES/log pattern: the closed ED-path fix item burned 4+ sessions re-running a gate that kept reporting "already passes" — the waste was re-running satisfied checks, not broken code. Today's tree is clean at the DONE state with verify.sh, TST8080 and 8080EXM green; the only red check is M1's missing flag. Next sessions work M1 forward, they do not re-run the old gate.

**Rulings:**
- M1's failing probe (no `--cpu` in `--help`, unknown value not a one-line error) is planned work, not a defect: no fix item added; the next session starts at M1.
- M3/M4/M5/M7 (and M11/M13) are not runnable before M1 lands the flag and M3–M7 land the core; running them early only reproduces M1's failure — they are not run as reference checks before then.
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- M6's negative holds today: ZEXDOC under the default 8080 prints the banner then garbles and never reaches `Tests complete`; the formal z06.sh assertion lands with the [checks] item.
- Baseline recorded 2026-12-14, each run once: verify.sh `verify: OK` rc 0; TST8080 `CPU IS OPERATIONAL` rc 0; 8080EXM `Tests complete` rc 0; tree clean at the bootstrap commits (no source change since the previous goal's DONE).
