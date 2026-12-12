# ACCEPTANCE — Intel 8080 emulator (Rust): CP/M test runner, 8080 assembler, arcade game on a Space Invaders machine

Target (the repo now holds the full workspace; no ROMs or reference images exist, and the test inputs are fetched into gitignored `fixtures/` [known, dir listing]):
- TST8080.COM — Microcosm Associates 8080/8085 CPU diagnostic run under CP/M; pass line `CPU IS OPERATIONAL` (651 instr / 4924 cycles) [known GOAL.md L12]
- 8080PRE.COM — preliminary test of the CPU exerciser; pass `8080 Preliminary tests complete` (1061 instr / 7817 cycles) [known GOAL.md L13]
- CPUTEST.COM — SuperSoft Associates Diagnostics II CPU test; pass `CPU TESTS OK` (A B C… letters before it are passed tests) [known GOAL.md L14]
- 8080EXM.COM — CPU exerciser with correct CRCs built in; prints `PASS! crc is:<hex>` per group, ends `Tests complete`; ~2.9 billion instructions [known GOAL.md L15]
- games/<name>.asm → <name>.bin — a small arcade game written for this project in 8080 assembly; plays on a Space Invaders-compatible machine; no Taito ROM used [known GOAL.md L2, LICENSES.md]
- Inputs not committed: the four .COM plus TST8080.ASM/.PRN and 8080EXM.MAC, fetched from https://altairclone.com/downloads/cpu_tests/ (URLs in REFERENCES.md) [known REFERENCES.md]; reference images: none exist in repo [known]

Milestones (each adds one runnable thing on top of the previous; none needs the whole product):
M1: Cargo workspace i8080-core/i8080-asm/i8080-cli exists; a person sees `verify: OK`. Check: `./verify.sh && echo $?` → `verify: OK`, 0 (verify.sh currently prints "no Cargo.toml yet", so this means the real project builds).
M2: A few-instruction 8080 test program runs in the emulator and prints via BDOS CALL 5. Check: `cargo test -p i8080-core` passes a test that executes embedded machine code and checks the printed character.
M3: `i8080 cpm TST8080.COM` prints `CPU IS OPERATIONAL`, exit 0. Check: fetch fixture, `cargo run -p i8080-cli --release -- cpm <path>/TST8080.COM`.
M4: 8080PRE.COM prints `8080 Preliminary tests complete`. Check: same command with 8080PRE.COM.
M5: CPUTEST.COM prints a run of letters then `CPU TESTS OK`. Check: same command with CPUTEST.COM.
M6: 8080EXM.COM prints many `PASS! crc is:<hex>` lines and ends `Tests complete`, finishing in minutes (release build only [known TOOLS.md]). Check: `--release` run of 8080EXM.COM.
M7: `i8080 asm TST8080.ASM -o out.bin` outputs the same bytes as TST8080.COM (program 0100h–06C5h, 1478 bytes; .COM is 1536 due to zero-padding to 128-byte records [known GOAL.md L16]); per-line bytes match TST8080.PRN. Check: zero-pad out.bin and `cmp` against TST8080.COM; spot-check bytes against the .PRN.
M8: A bad source line gives a one-line error naming file, line, and problem; exit 1, never a panic. Check: assemble a deliberately bad snippet, read stderr, `echo $?` → 1.
M9: games/<name>.asm builds into its .bin via the project's own assembler during the build. Check: build produces the binary; machine code is never committed [known GOAL.md L59].
M10: The game plays in a real terminal: a title/start screen [from memory: Space Invaders-style attract screen shows the game name and high scores; verify against a frame], status line `C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit` [known GOAL.md L8]; C coins, 1 starts; the player ship sits at the bottom, rows of enemies above it [from memory]; enemies move and can be hit, score changes, game ends and returns to the start screen; tap = small step, hold = keeps moving; picture is upright 224x256 via braille = 112x64 cells plus status line [known GOAL.md L48]. Check: a person plays it; then headless screenshots (M12) prove each step.
M11: Esc returns to the list; Esc/q in the list quits leaving the terminal exactly as found (cursor visible, echo on, clean prompt) [known GOAL.md L9]. Check: run bare `i8080`, quit, inspect shell.
M12: Headless proof without a terminal: `i8080 play --headless --frames N --screenshot out.png [--keys keys.txt] games/<name>.bin`; keys.txt = one line per event (frame, key, press/release). Check: run for coin→start→move→fire→score→game-over and confirm each out.png shows the expected screen [from memory layout; compare frames].
M13: Done state: CI on push/PR (build, tests, clippy, fmt; downloads and runs the four test programs), release workflow on v* tags publishing the linux x86_64 binary with CHANGELOG notes, README covering install/tests/assembly/play/keys. Check: read .github/workflows/ and README; tag matches Cargo.toml version.

Ground truth outside the code:
- The four .COM files plus TST8080.ASM/.PRN and 8080EXM.MAC fetched from altairclone.com (URLs listed in REFERENCES.md); expected pass texts and instruction/cycle counts quoted verbatim in GOAL.md L12–15, sourced from the superzazu/8080 README (REFERENCES.md L10).
- TST8080.PRN: expected machine bytes for every source line; 8080EXM.MAC: which instruction groups and their expected CRCs [known REFERENCES.md L5, L9].
- Machine ground truth: Computer Archeology Space Invaders hardware page — memory map (ROM 0000–1FFF, RAM 2000–23FF, video 2400–3FFF), raster bit order, interrupts 0xCF at line 96 / 0xD7 at line 224, 1.9968 MHz, input ports, shift-register offset examples [known GOAL.md L35–47, REFERENCES.md L14].
- CPU ground truth: Intel 8080/8085 manual (REFERENCES.md L12) and per-opcode table (L13); BDOS CALL 5 semantics (L11). None of these live in the repo; only the URLs do [known].
