# Plan archive (finished increments moved out of PLAN.md)

## 1. Walking skeleton (M1–M2) — input → CPU → printed character

- [x] M1 Cargo workspace stands up: i8080-core, i8080-asm, i8080-cli all build clean; a person sees `verify: OK` instead of the "no Cargo.toml yet" bootstrap line (check: `./verify.sh && echo $?` prints "verify: OK" then 0)
  (check: ./verify.sh && echo $?)
