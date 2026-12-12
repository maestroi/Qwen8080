# Plan archive (finished increments moved out of PLAN.md)

## 1. Walking skeleton (M1–M2) — input → CPU → printed character

- [x] M1 Cargo workspace stands up: i8080-core, i8080-asm, i8080-cli all build clean; a person sees `verify: OK` instead of the "no Cargo.toml yet" bootstrap line (check: `./verify.sh && echo $?` prints "verify: OK" then 0)
  (check: ./verify.sh && echo $?)

## 1. Walking skeleton (M1–M2) — input → CPU → printed character

- [x] M2 A few-instruction 8080 program runs in the emulator and prints via BDOS CALL 5 — i8080-core's `Cpu` + `CpmBus` load embedded machine code at 0100h and execute it, output captured from BDOS fn 2/9; the test is a new integration test file `i8080-core/tests/m2_bdos.rs` that executes embedded 8080 machine code and asserts the exact printed characters, seen red first for a real reason (the unimplemented `Cpu::step` or a wrong character), not a compile error (check: cargo test -p i8080-core --test m2_bdos)

## 2. Early increments — measurement and pipeline, before any MVP work

- [x] [checks] One small script per ACCEPTANCE.md milestone — `checks/m01.sh` … `checks/m13.sh`, each self-contained: fetch any fixture it needs (gitignored `fixtures/`, URLs from REFERENCES.md), run the real product command, compare against the verdict in GOAL.md/ACCEPTANCE.md, print `mNN: PASS` or `mNN: FAIL: why` (exit 0/1); nothing tests PLAN.md or the loop's own files. Later scripts fail until their milestone closes — that is the measurement; each script writes its evidence to `$(git rev-parse --git-dir)/openloop-evidence/` as `mNN.txt` (or `mNN.png` / `mNN.ref.png` for image compares), overwritten each run (check: ls checks/m*.sh | wc -l | grep -qx 13 && ./checks/m01.sh && ./checks/m02.sh)
