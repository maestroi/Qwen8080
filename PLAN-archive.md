# Plan archive (finished increments moved out of PLAN.md)

## 1. Walking skeleton (M1–M2) — input → CPU → printed character

- [x] M1 Cargo workspace stands up: i8080-core, i8080-asm, i8080-cli all build clean; a person sees `verify: OK` instead of the "no Cargo.toml yet" bootstrap line (check: `./verify.sh && echo $?` prints "verify: OK" then 0)
  (check: ./verify.sh && echo $?)

## 1. Walking skeleton (M1–M2) — input → CPU → printed character

- [x] M2 A few-instruction 8080 program runs in the emulator and prints via BDOS CALL 5 — i8080-core's `Cpu` + `CpmBus` load embedded machine code at 0100h and execute it, output captured from BDOS fn 2/9; the test is a new integration test file `i8080-core/tests/m2_bdos.rs` that executes embedded 8080 machine code and asserts the exact printed characters, seen red first for a real reason (the unimplemented `Cpu::step` or a wrong character), not a compile error (check: cargo test -p i8080-core --test m2_bdos)
