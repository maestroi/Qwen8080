# CHECKS.md — ground-truth checks (i8080)

Round 5 (2026-12-12). Each check run once; exit 0 = pass. Evidence goes to `$(git rev-parse --git-dir)/openloop-evidence/<check>.png / <check>.ref.png / <check>.txt` (LESSONS.md); overwrite, never keep numbered copies.

## Passing now (round 5, 2026-12-12)

- **fixtures-intact** (test inputs for M2–M7): `cd fixtures && wc -c TST8080.COM TST8080.ASM 8080PRE.COM CPUTEST.COM 8080EXM.COM && for f in TST8080.COM 8080PRE.COM CPUTEST.COM 8080EXM.COM; do od -An -tx1 -N 6 "$f"; done` — sizes must be 1536 / 14657 / 1024 / 19200 / 4608 and heads `c3 b2 01` (JP 01B2h + "MIC"), `3e 01 fe 02 ca 00`, `3e 02 3c ea 00 30`, `c3 13 01`; all matched again in round 5 against the live gitignored `fixtures/` (fetched during the M2 session, dir writable — fetchability is resolved). Proves the five test programs are the known-good files ACCEPTANCE.md recorded, so any later M2–M7 failure is an emulator bug, not corrupted test data.
- **m6-missing-file** (M6, partial): `out=$(./target/release/i8080 cpm fixtures/missing.com 2>&1); rc=$?; test "$rc" -eq 1 && test "$(printf '%s' "$out" | grep -c .)" -eq 1` — passes today (one-line error `i8080: cpm: cannot read fixtures/missing.com: No such file or directory (os error 2)`, exit 1, no panic). Weak/partial: covers the missing-file case only, not the invalid-file case, and the runner is still a stub — the M6 item stays unchecked until the invalid-file case and the blind `[ux]` review close it.

## Red now — by design, each covered by an unchecked PLAN item (round 5, run once each)

- **verify-gate** (M1b/M13): `./verify.sh > /tmp/m1b-verify.log 2>&1 && grep -q "OK: all checks passed" /tmp/m1b-verify.log` — **exit 1 today**: the fmt/clippy/build/test stages are green (10x "test result: ok") and the release build is fine, but the CPU stage now RUNS (fixtures present + fetchable; the chmod-555 SKIP no longer applies) and fails at `verify: FAIL: TST8080 exited non-zero` — the tree binary prints `i8080: cpm: NotImplemented`. M1b's `[x]` is not contradicted (its scope was the gate + skip-while-absent; round 4 predicted this exact red as the progression toward M13); the check returns to passing when M2–M7 land. Never recreate the chmod-555 skip.
- **M2–M5 CPU verdicts** (TST8080 / 8080PRE / CPUTEST / 8080EXM): each check fails with `i8080: cpm: NotImplemented`, exit 1 — M2 is the top unchecked increment (opcode semantics in `i8080-core/src/lib.rs` + BDOS 0/2/9 in `i8080-cli/src/lib.rs` `run_cpm`); M3–M5 share that root cause.
- **M7 assembler byte-compare**: `i8080 asm fixtures/TST8080.ASM -o target/verify/t.bin` fails with `i8080: asm: fixtures/TST8080.ASM:1: assembler not implemented yet (M7)`, exit 1 — covered by the M7 item (it queues after the CPU verdicts per the standing order).
- **M8–M12 game track / M14 release**: cannot run today (no `games/invaders.bin`, no `scripts/acceptance.sh`, GitHub-side) — covered by their unchecked items; the loop-log probes "M8 headless frame / M10 play diff / M13 gate / M14 release" stay expected-red until those land.

## Stale evidence — do not trust

- `.git/openloop-evidence/m2-tst8080.txt` (claims `check-exit=0`, "CPU IS OPERATIONAL") was recorded from the ORPHAN binary (sha256 94a030dd…, source exists nowhere in the repo; it fails CPUTEST test 0011H), not the tree build (sha256 50b8093b…, prints `NotImplemented`). It must be overwritten from a tree build when M2 lands (LESSONS.md: overwrite, never keep numbered copies).

## Planned checks — weak spots flagged now (so later sessions judge the check, not just the exit code)

- **M8 headless frame**: `./target/release/i8080 play --headless --frames 30 --screenshot /tmp/m8.png games/invaders.bin && test -s /tmp/m8.png` — weak: proves only a non-empty file; should assert start-screen content against a known-good reference frame.
- **M10 play diff**: `... && ! cmp -s /tmp/m10-start.png /tmp/m10-play.png` — weak: proves the screen changed, not that enemies die or the score changes (PLAN already carries a `fix:` item to strengthen this).
- **M12 rate**: 600 headless frames in 8–13 s wall — a timing range; reasonable as a rate proof, keep.
- **M13 gate**: `grep -q "OK: all checks passed" /tmp/verify.log` — string only; only as strong as the checks inside verify.sh (those compare against the fixtures' verdict strings — good).
- **M14 release**: `gh release view "v$v" --json assets -q '.assets | length' | grep -qx 1` — count only; confirm the asset is the linux x86_64 binary.
- Evidence files must be named `<check>.png / <check>.ref.png / <check>.txt` under `$(git rev-parse --git-dir)/openloop-evidence/` (LESSONS.md); the plan's current /tmp paths must be reconciled with this when the acceptance harness (PLAN item right after M2) lands.
