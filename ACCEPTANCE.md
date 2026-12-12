# ACCEPTANCE.md — qwen8080: is the goal REALLY met? (surveyed 2026-12-12)
Repo state at write time [known]: docs only — GOAL.md, REFERENCES.md, LICENSES.md, TOOLS.md, verify.sh, .gitignore.
No Cargo.toml/src, no roms/ or games/ dir, no reference images; CP/M test programs are not committed (verify.sh fetches them).

## What the goal names
- i8080: Rust workspace (i8080-core CPU+machine, i8080-asm assembler, i8080-cli CP/M runner / TUI / headless) [known, GOAL.md].
- TST8080.COM — Microcosm 8080/8085 CPU diagnostic. Verified [known]: 1536 bytes; first bytes C3 B2 01 ("JP 01B2h") then "MICROCOSM ASS...".
- TST8080.ASM — its source, the assembler input. Verified [known]: 14657 bytes; header "MICROCOSM ASSOCIATES 8080/8085 CPU DIAGNOSTIC VERSION 1.0 (C) 1980".
- 8080PRE.COM — preliminary test of the CPU exerciser. Verified [known]: 1024 bytes; starts 3E 01 FE 02 CA 00 00 (code runs from 0100h).
- CPUTEST.COM — SuperSoft Diagnostics II CPU test. Verified [known]: 19200 bytes; starts 3E 02 3C EA 00 30.
- 8080EXM.COM — CPU exerciser with correct result CRCs. Verified [known]: 4608 bytes; starts C3 13 01 ("JP 0113h").
- The game — a new Space-Invaders-style game written for this project in 8080 asm (games/<name>.asm), NOT the copyrighted Taito ROM [known, GOAL.md]. No binary or reference image exists yet [known]; its exact look is [unsure].

## Milestones (what a person sees; what anyone can run)
M1: Workspace exists and builds: `cargo build --release` succeeds; `./verify.sh` before scaffolding fails with "no Cargo.toml" [known, verify.sh], after it runs fmt/clippy/tests.
M2: `i8080 cpm fixtures/TST8080.COM` prints the text "CPU IS OPERATIONAL" on a plain terminal (these tests print text only, no graphics), exit code 0 [known, GOAL.md]; check: output contains that string and `echo $?` is 0.
M3: `i8080 cpm fixtures/8080PRE.COM` prints "8080 Preliminary tests complete", exit 0 [known, GOAL.md].
M4: `i8080 cpm fixtures/CPUTEST.COM` prints pass letters (A B C ... — passed tests, not errors), then "CPU TESTS OK", exit 0 [known, GOAL.md].
M5: `i8080 cpm fixtures/8080EXM.COM` prints "PASS! crc is:<hex>" lines, never ERROR, ends with "Tests complete", in minutes not hours (~2.9B instructions, release build) [known, GOAL.md].
M6: `i8080 cpm missing.com` prints a one-line error, exit 1, never a panic [known, GOAL.md].
M7: `i8080 asm fixtures/TST8080.ASM -o t.bin`, zero-pad t.bin to 1536 bytes: byte-identical to TST8080.COM (program 0100h–06C5h = 1478 bytes) [known, GOAL.md; verify.sh lines 102–110 run this]; a bad source gives file + line + reason, exit 1.
M8: `i8080` with no args opens a full-screen menu listing the game and every games/*.bin with a title and one how-to-play line; arrows+Enter or `i8080 play games/<name>.bin` starts one [known, GOAL.md]; styling beyond that [unsure].
M9: Game start screen: braille picture 112x64 cells, centred, no leftover shell text; status line reads exactly "C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit" [known, GOAL.md]; background colour/sprite art unspecified [unsure] (original Space Invaders: black background, white/green sprites [from memory]).
M10: Gameplay proof: `i8080 play --headless --frames N --screenshot out.png --keys keys.txt games/<name>.bin` (keys.txt: frame, key, press/release [known]); scripted C then 1 leaves the start screen; ship moves (tap = small step, hold = keeps moving), fires, enemies march and can be hit, score changes, and the game returns to its start screen [known, GOAL.md]; check: screenshot is a non-empty PNG, frames before/after keys differ.
M11: Esc returns to the menu; Esc/q in the menu quits leaving the terminal exactly as found (cursor visible, echo on, prompt on a clean line) [known, GOAL.md]; check: pty transcript, or `stty -a` after exit.
M12: Speed is the machine's real rate: 60 fps, ~33,000 cycles per frame at 1.9968 MHz — not slideshow, not blur [known, GOAL.md]; check: headless run of N frames takes ≈ N/60 s wall time.
M13: `./verify.sh` ends with "OK: all checks passed" [known, verify.sh] — gates fmt/clippy/build/test plus all four CPU tests and the assembler byte-compare.
M14: GitHub-side [known, GOAL.md; not locally verifiable]: CI on push/PR (build/test/clippy/fmt, downloads the four fixtures); a v* tag builds the linux x86_64 binary into a GitHub Release with the CHANGELOG section as notes, tag = Cargo.toml version; README covers install, CPU tests, assembling, playing, key map.

## Ground truth outside the code
- The five fixture files: not in the repo [known]; I fetched them from https://altairclone.com/downloads/cpu_tests/ into /tmp/opencode/qwen8080-fixtures/ (sizes/headers above); verify.sh re-fetches them into fixtures/ on demand.
- Pass strings and instruction/cycle counts (TST8080: 651 instr/4924 cycles; 8080PRE: 1061/7817) are written in GOAL.md [known]; their original source is the superzazu/8080 README (REFERENCES.md) [from memory, not fetched here].
- TST8080.PRN (expected bytes per source line) is listed in REFERENCES.md but not fetched [known absent]; the .ASM itself is verified [known].
- No reference image for the game exists [known]; its ground truth is the hardware spec in GOAL.md (memory map, 224x256 rotated video, 0xCF/0xD7 interrupts, port bits, shift register) [known] and the computerarcheology.com page behind it [from memory, not fetched].
- 8080 ISA, flags and cycle counts: Intel's manual PDF, listed in REFERENCES.md [known listed; not fetched].