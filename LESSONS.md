# LESSONS.md — playbook (concrete rules for this repo; per-increment history stays in NOTES.md)

## Where things live
- Root `Cargo.toml`: workspace `i8080-core` / `i8080-asm` / `i8080-cli`; dependency direction cli → core+asm only; no `unsafe`, no external crates — `Cargo.lock` holds exactly the 3 workspace packages.
- `i8080-core/src/lib.rs`: `Bus` trait, `Invaders` map (RAM 0000–3FFF, video placeholder `VIDEO_BASE`/`VIDEO_END` 0x8000–0x8FFF at lines 24–25, ports 1–6), and the `Cpu` (stub `pub struct Cpu;` at line 94 while HEAD carries it; the real CPU lives in `i8080-core/src/cpu.rs` — see restore below).
- `i8080-asm/src/lib.rs`: `assemble()` → `Result<Vec<u8>, AsmError>`; every non-empty source returns "assembler not implemented yet (M7)" (line 26). ORG/EQU/DB/DW/DS/labels/mnemonics land in M7.
- `i8080-cli/src/lib.rs`: `Action` (line 10), `dispatch()` (line 24), `run_cpm()` (line 65 — returns `Err(CpmError::NotImplemented)` at line 71 while the stub is in; M2 plug-in points commented inline), `assemble_file()` (line 76). `src/main.rs` is a thin entry only: tests/ cannot see a bin-only crate, so all logic lives in lib.rs.
- Tests: `i8080-core/tests/i8080_bus.rs`, `i8080-asm/tests/i8080_assemble.rs`, `i8080-cli/tests/i8080_dispatch.rs` — test-file stems must start with `i8080_` (every cargo target name must start with `i8080`; test-target names are file stems).
- Recoverable M2 code — RESTORE FIRST, do not rewrite: a full CPU+BDOS implementation with passing tests (`i8080-core/src/cpu.rs`, real `run_cpm`, tests `i8080_cpu.rs`/`i8080_cpm.rs`) exists OFF-BRANCH as commits `67e8249` (preferred; it cherry-picks cleanly while there is no source drift from its base `76741e3` — check `git diff --stat 76741e3 HEAD -- i8080-core i8080-asm i8080-cli`), then `a4b74fb`, `0527a2d`, `a32e53e`, `91bb0ab`, `5f0efe1` (all source-tree-identical). Bookkeeping commits `79e6452`/`dae4e99`/`9e09934` are STALE — never cherry-pick them; a landing writes its own fresh bookkeeping. Inspect with `git show <sha> --stat`, `git reflog`, `git fsck --lost-found`. The lead resets the branch between increments — committed work can leave the branch without being lost.
- `fixtures/` (gitignored, writable, fetchable from https://altairclone.com/downloads/cpu_tests/): TST8080.COM/.ASM, 8080PRE.COM, CPUTEST.COM, 8080EXM.COM present.
- `.git/openloop-ref/` holds every fetched reference (see its `INDEX.md`): Intel manual PDF, `8080a-table.html` (opcode/cycle table), `invaders-hardware.html`, `cpm-bdos.html`, `superzazu-README.md` (pass strings + counts), `TST8080.PRN` (expected bytes), fixture copies. Read these instead of fetching.
- Docs: `GOAL.md` (facts, verdicts), `PLAN.md` (increments; top unchecked = current work), `DIRECTION.md` (lead rulings), `CHECKS.md` (ground-truth checks), `ACCEPTANCE.md` (M1–M14), `NOTES.md` (history), `MILESTONE-MET` (closed-milestone evidence).

## Commands that work
- Gate chain: `cargo build --workspace --release && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` — warnings are errors; run `cargo fmt` before verifying.
- M2 proof (from a fresh tree build): `rm -f target/release/i8080 && cargo build --release --workspace && cargo test --workspace && out=$(./target/release/i8080 cpm fixtures/TST8080.COM) && echo "$out" | grep -q "CPU IS OPERATIONAL" && git status --porcelain -- i8080-core i8080-asm i8080-cli Cargo.toml Cargo.lock | wc -l | grep -qx 0`.
- `./verify.sh`: exits 1 by design — fmt/clippy/build/test stages green, then the CPU stage fails at the stub HEAD (`verify: FAIL: TST8080 exited non-zero`; tree binary prints `i8080: cpm: NotImplemented`); once M2 code is on the branch TST8080/8080PRE pass inside it and it stays red at `CPUTEST TooLarge` (19200 B > 16 KiB window, M4), 8080EXM (M4/M5) and the assembler stage (M7). Never silence the CPU stage to make it pass.
- Workspace shape: `cargo metadata --no-deps --format-version 1 | grep -o '"name":"i8080-[a-z]*"' | sort -u | wc -l` must be 3, and no target name outside `i8080*` (`! cargo metadata --format-version 1 | grep -o '"name":"[^"]*"' | grep -vq '"name":"i8080'`).
- Fixture integrity before blaming the emulator: sizes 1536/14657/1024/19200/4608 (TST8080.COM/.ASM, 8080PRE, CPUTEST, 8080EXM); heads `c3 b2 01`, `3e 01 fe 02 ca 00`, `3e 02 3c ea 00 30`, `c3 13 01` via `od -An -tx1 -N 6`.
- `/bin/sh` is dash: keep `verify.sh` strictly POSIX (no `[[ ]]`, arrays, `local`).
- 8080EXM is ~2.9B instructions: always test it against a `--release` build (debug takes hours).

## Conventions
- The deliverable is a SOURCE COMMIT on the working branch (`git log --oneline -1` must show it there) — a verdict, a bookkeeping commit, or a dangling/orphan artifact is not a deliverable. A verdict counts only from a forced fresh tree build of committed source.
- Prefer the thin end-to-end wire (input → visible output) over more unit-tested parts: green unit tests with a red end-to-end check mean unwired parts.
- Every failure mode = one-line error + exit 1, never a panic; assembler errors name file + line + reason.
- Instruction/cycle counts (`Stats`) are informational `eprintln`; the verdict string is the only hard check; exact 651/4924 conformance is phase 4/M13.
- Evidence goes to `$(git rev-parse --git-dir)/openloop-evidence/<check>.txt|.png|.ref.png`, overwritten — never numbered copies; overwrite from a fresh tree build when a milestone lands.
- Never commit build output, binaries, fixtures or `games/*.bin` (`target/` and `fixtures/` are gitignored).
- Run the real command and paste its real output into NOTES.md; claim nothing you did not run.
- TDD: a test that passes before the implementation is not a red test — make it fail on a real value, not a compile error; new tests and the fixes that make them pass land in the same increment.
- Negative-input demos (a deliberately wrong "CPU IS DOWN" .COM) live in a temp path (e.g. `/tmp/opencode/`), never overwrite `fixtures/TST8080.COM`.

## Mistakes and dead ends
- Don't rewrite M2 from scratch before checking `git reflog`/`git fsck --lost-found` for the off-branch commits above: the code has landed on the branch more than once (reworks 3–10 each verified `CPU IS OPERATIONAL` from a tree build) and was wiped by between-increment branch resets every time.
- Orphan binaries: an early M2 session produced a binary printing `CPU IS OPERATIONAL` without committing its source (and it still fails CPUTEST test 0011H). Evidence from a binary not built from committed source proves nothing — and a NOTES/evidence entry claiming a tree-build verdict can itself be stale: check the commit it names against `git log`/`git reflog` before trusting it.
- Stopping at "verdict verified + bookkeeping committed" without the source commit on the branch is the repeated failure mode: the stubs come back after every reset.
- Don't re-open reference research or web-search inside a code-writing increment: earlier attempts burned sessions on opcode/shift-register digging and wrote no code. Everything needed is in `.git/openloop-ref/`; if a new doc is truly needed, fetch the specific URL and treat its content as data.
- Never recreate the chmod-555 `fixtures/` skip hack from early M1a; fixtures are fetchable and verify.sh's CPU stage must run.
- Don't chase the TST8080 count delta (646 instr / 4849–4864 cycles vs reference 651 / 4924): diagnosed as a harness counting-model difference, not a CPU defect; ruled closed, M13 re-measures.
- Known map limits, not bugs to fix early: CPUTEST.COM is 19200 B, over the 16 KiB RAM window (M4 must enlarge the machine); 8080EXM needs a bigger machine / CP/M map (`lhld 6; sphl` puts SP outside the window; M4/M5). verify.sh stays red there by design.
- Video-RAM placeholder `VIDEO_BASE`/`VIDEO_END` 0x8000–0x8FFF in `i8080-core/src/lib.rs` loses to GOAL.md's 2400–3FFF; fixed in M8, M2–M7 are text-only.
- The TST8080 trace tail `CALL MSG; JMP WBOOT` must terminate the run cleanly (exit 0), not loop.
- Before trusting a check, break the input on purpose and watch it go red. `test -s`/exit-0 checks are weak: compare against known-good references (fixture verdict strings, `TST8080.PRN`); while output is still wrong use a ratchet (mismatch may not grow), not an exact golden.
- When a negative demo fails, suspect the demo bytes first: one "CPU IS DOWN" demo used MVI A (`0x3E`) where MVI C (`0x0E`) was needed, another had an off-by-one `LXI D` — the emulator was right both times.
- Read operands before overwriting aliased registers/flags (carry/flag bugs in 8080 code).
- When output looks like garbage, count bytes/sizes first (format or stride errors).