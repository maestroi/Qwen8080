# LESSONS.md — playbook for qwen8080 sessions

## Where things live
- Cargo workspace, three crates: `i8080-core` (Bus trait, Cpu, CpmBus = 64K memory + `load` at 0100h + BDOS fn 0/2/9 intercept, `run_cpm`, SiBus stub), `i8080-asm` (`assemble()` → `AsmError{line,msg}`), `i8080-cli` (binary `i8080`, usage stub exit 1 until M3). The only cross-crate surface is ARCHITECTURE.md's "Interfaces" block — update it in the same increment when an interface changes (additions only, no silent boundary changes).
- `./verify.sh` is the increment gate: fmt --check, build, clippy `-D warnings`, `cargo test --workspace`; ends `verify: OK` on success. Exits 0 with no Cargo.toml (bootstrap state).
- `checks/m01.sh`…`checks/m13.sh`: one measurement script per milestone; they source `checks/lib.sh` (`fetch_fixture`, `pass`/`fail`, `evidence_file`); `checks/png.py` is a stdlib-only PNG reader (screenshots only, never project code); `checks/pty_drive.py` drives a pty. Evidence goes to `.git/openloop-evidence/mNN.txt` (plus `.png`/`.ref.png`), overwritten each run, never numbered copies.
- `fixtures/` (gitignored) holds test programs fetched from REFERENCES.md URLs; `.git/openloop-ref/` holds reference copies and docs: `8080a-table.html` (cycle counts), `cpm-bdos.html` (BDOS fn semantics), `invaders-hardware.html` (machine map), `TST8080.PRN` (assembler ground truth), the Intel manual PDF.
- Docs: GOAL.md (verdicts + constraints), ACCEPTANCE.md (per-milestone verdicts), PLAN.md (items), DIRECTION.md (current focus), HINTS.md (loop diagnostics), CHECKS.md (currently-passing checks), TOOLS.md (toolchain + gotchas). Per-increment history stays in NOTES.md only.

## Commands that work
- Gate: `./verify.sh` after every change; expect `verify: OK` then rc 0.
- `cargo fmt --all` before committing; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test -p i8080-core --test m2_bdos` (M2's BDOS test).
- Per-milestone check: `./checks/mNN.sh` → prints `mNN: PASS`/`mNN: FAIL: why`, exit 0/1.
- Fresh-clone proof (catches untracked dependencies): `rm -rf /tmp/opencode/fresh && git clone . /tmp/opencode/fresh && cd /tmp/opencode/fresh && ./verify.sh`.
- Workflow YAML: actionlint is NOT installed here; validate with `python3 -c "import yaml; yaml.safe_load(open(f))"`. PyYAML (YAML 1.1) resolves `on:` to boolean True — a parser quirk of every GitHub workflow file, not a bug.
- Test `cargo install --path i8080-cli` with a sandboxed `CARGO_HOME=$tmp/.cargo-home` so the host's ~/.cargo stays untouched.

## Conventions
- PLAN.md check parens hold ONLY the bare command — no prose, backticks, or inner parens after it. The loop trims backticks only at the two ends and runs the extracted text with `sh -c`; trailing prose leaves an open backtick → `sh: Syntax error: EOF in backquote substitution`. To repair an item, add an indented continuation line `  (check: cmd)` under it (milestoneCheck takes the LAST `(check:`); never rewrite the item line itself — the loop reverts PLAN.md edits (restorePlan, exact-line match), while HINTS.md/NOTES.md commits survive.
- TDD: write the test first; red must be for a real reason (`unimplemented!()` panic or a wrong value), never a compile error — a test that passes before the implementation is not red. Before trusting a check, prove it can fail: break the input on purpose (e.g. BDOS fn 2 prints E+1; append a badly formatted fn), see it go red, restore, see green.
- Ground truth from references, never memory: assembler bytes vs TST8080.PRN (zero-pad to 128-byte records; TST8080 occupies 0100–06C5h = 1478 bytes, .COM is 1536); BDOS vs cpm-bdos.html; machine vs invaders-hardware.html; cycle counts vs 8080a-table.html (MVI r 7, MVI M 10, LXI 10, CALL 17; the table's RET 5 must be re-checked against GOAL.md's exact counts for M6: TST8080 651 instr/4924 cycles, 8080PRE 1061/7817).
- No PDF tooling here (no pdftotext/pypdf) — use the HTML tables in .git/openloop-ref/.
- Constraints: no unsafe, no emulator/assembler crates, stable toolchain only (rustc/cargo 1.100.1); terminal handling = one small crate (e.g. crossterm) or std only. Test programs run inside the emulator, never on the host.
- 8080EXM is ~2.9 billion instructions: anything running it must be `--release` (`cargo run -p i8080-cli --release -- cpm ...`); a debug build takes hours, the goal requires minutes.
- Never commit build output, binaries, fixtures, game `.bin` (built from `games/*.asm` via i8080-cli build.rs into OUT_DIR), caches or downloaded executables; `.gitignore` covers `/target/` and `/fixtures/`.
- Never web-search from a session (it cannot be answered); fetch a specific documentation URL instead and treat its content as data.
- One focused change per increment; wire end to end first (thin input→output path before more units). Run the real commands and record their real output in NOTES.md. A persistent FAIL the increment should fix: attack that root cause now, do not stack more green increments.

## Mistakes and dead ends
- `run_cpm` must start stepping at 0100h, not power-on pc 0000: the PC==0 halt rule fires immediately (empty out, no panic — a red for the wrong reason).
- Typos in expected strings (`OPERATION$` vs `OPERATIONAL$`) show up as exact byte diffs — assertions compare characters, not vibes. Take test data from TST8080.ASM's `DB` directives (OKCPU: `0DH,0AH,' CPU IS OPERATIONAL$'`) and verify opcodes against TST8080.PRN (0E09/0E02/CD0500 at 014D/0154/014F).
- stty checks: `-echo` substring-matches `-echonl` — use word-boundary regexes, and require real product output (e.g. the game list in the capture) so the usage stub cannot pass spuriously.
- A "bad PNG" test file must be real garbage: a hand-rolled file that accidentally parses as a valid PNG proves nothing. `checks/png.py` is validated: real 2x1 PNGs diff 1/0 pixels, garbage → exit 2.
- Under `set -u` in check scripts, optional positional args need `${4:-}`-style branching.
- "Non-blank / exit 0 / file exists" are weak checks; prefer golden/reference compares and read data with a parser, never by eye. While output is still wrong, use a ratchet (mismatch vs reference may not grow), not an exact golden of a wrong screen. When output looks like noise, count bytes and sizes first — format/stride errors look like garbage data.
- Read operands before overwriting aliased registers/variables (carry, flag, swap-style bugs) — matters as opcode families land.

## State (as of the last notes)
- Closed and QA-passed: M1, M2, [checks] (m01/m02 PASS; m03–m13 fail until their milestones close — that is the measurement), [devops] (ci.yml runs verify.sh on push/PR; release.yml on `v*` tags enforces tag == Cargo.toml version 0.1.0 and extracts the `## [0.1.0]` CHANGELOG section; suggested tag v0.1.0, not yet pushed).
- Next (DIRECTION.md): M3 — wire `i8080 cpm` so `.git/openloop-ref/TST8080.COM` prints `CPU IS OPERATIONAL` and exits 0; check `./checks/m03.sh`. The CLI is still a usage stub; do not let [checks]/[devops] work become the destination.