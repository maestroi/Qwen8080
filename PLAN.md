# PLAN.md — i8080: Intel 8080 emulator in Rust (terminal: CP/M runner, assembler, Space Invaders–compatible game)

Order of attack: walking skeleton first (thinnest path through every module in
ARCHITECTURE.md, input → what the user sees), then an MVP a person can really
use, then correctness and completeness deepened milestone by milestone, then
polish and exact conformance last.

Rules for this list:

- Each `- [ ]` item is ONE milestone a user can see or run (one per
  ACCEPTANCE.md milestone, in milestone order). A session works on one item
  until its `(check: ...)` passes; that may take several sessions. Never slice
  a milestone into internal steps.
- A check is a real command with real output, run for real. Progress is
  measured, not claimed: the proof scripts in the "checks" increment are built
  early and fail until their milestone closes.
- Small `- [ ] fix: ...` items are added ONLY when, after a milestone has
  closed, one check fails or is weak — one fix item per failing/weak check.
  They are never planned up front.
- Where a milestone's only check is a person (the game plays in the terminal),
  its item uses a headless proxy check, and the `[ux]` item after it has a
  tester play the real product in the real frontend like a person, blind to the
  author's notes; that play is the real check.

## Phase 0 — Walking skeleton

- [ ] [skeleton-1] Workspace + core CPU — the cargo workspace (`i8080-core`,
  `i8080-asm`, `i8080-cli` with a thin `i8080` bin) scaffolded so verify.sh
  passes, and `i8080-core/src/lib.rs` implements the `Bus` trait and a
  `Machine` stepping the minimal 8080 subset enough for our own program (MVI,
  LXI, CALL, RET, HLT — HLT rewinds PC to itself) on the simple ROM/RAM bus
  (ROM 0–1FFF reads 0, RAM 2000–3FFF, mirrored at 4000+), Space Invaders
  hardware stubbed, with the BDOS hook on `CALL 0005h` (fn 0 exit → halted,
  fn 2 print char in E, fn 9 print `$`-string at DE), per the design settled
  in NOTES.md; unit tests run the skeleton program's instruction sequence and
  assert the printed bytes and the exit. (check: `cargo test -p i8080-core &&
  ./verify.sh | grep -q "verify.sh: OK"`)
- [ ] [skeleton-2] Assembler + the skeleton program — `i8080-asm/src/lib.rs`
  implements the two-pass assembler (pass 1 advances PC without evaluating
  forward-label operands, pass 2 emits into a 64KiB vec) over the minimal
  Intel syntax (ORG, EQU, DB, DW, DS, labels, `;` comments, numbers like
  `0FFH`, strings in DB, 0x76 = HLT) to a byte image; the committed
  `games/skeleton.asm` (the 28-byte program from NOTES.md) is written and the
  cli `asm` mode assembles it to a .bin; golden-byte tests cover both.
  (check: `cargo test -p i8080-asm && cargo run -q -p i8080-cli -- asm
  games/skeleton.asm -o /tmp/skel.bin && cmp /tmp/skel.bin
  tests/expect/skeleton.bin`)
- [ ] [skeleton-3] CP/M runner — the cli grows the `cpm` mode: load a .COM at
  0100h and run it on the core with the BDOS hook wired to stdout (fn 0 exit →
  exit 0, fn 2 print char in E, fn 9 print `$`-string at DE), with an
  integration test in `i8080-cli/tests/` running the assembled skeleton
  program end to end. (check: `cargo run -q -p i8080-cli -- asm
  games/skeleton.asm -o /tmp/skel.bin && cargo run -q -p i8080-cli -- cpm
  /tmp/skel.bin | grep -q SKELETON-OK && cargo test -p i8080-cli`)
- [ ] [skeleton-4] Headless play + PNG — the cli grows the `play` mode and the
  no-args `i8080` screen: `Machine::run_frame` at FRAME_CYCLES=33000 drives a
  224×256 framebuffer through a braille renderer (x_u = y_r, y_u = 255 − x_r)
  and a minimal project-owned pure-Rust PNG encoder (stored deflate, gray),
  and `i8080 play --headless --frames N --screenshot out.png <bin>` writes a
  valid PNG. This closes the walking skeleton — the committed
  `games/skeleton.asm` assembles, runs, prints its text and exits 0.
  (check: `cargo run -q -p i8080-cli -- asm games/skeleton.asm -o
  /tmp/skel.bin && cargo run -q -p i8080-cli -- cpm /tmp/skel.bin | grep -q
  SKELETON-OK && cargo run -q -p i8080-cli -- play --headless --frames 1
  --screenshot /tmp/skel-frame.png /tmp/skel.bin && file
  /tmp/skel-frame.png | grep -q "PNG image data"`)

## Phase 1 — Early: a check for every milestone, plus devops

- [ ] [checks] Build the check for each ACCEPTANCE.md milestone so progress is
  measured, not claimed: `fetch-tests.sh` downloads TST8080.COM/.ASM/.PRN,
  8080PRE.COM, CPUTEST.COM, 8080EXM.COM/.MAC from the REFERENCES.md URLs into a
  gitignored `refs/` (never committed, per LICENSES.md); `tests/expect/` holds
  the expected verdicts and counts (superzazu README); `tests/keys/*.txt`
  headless key fixtures (one line per event: frame number, key, press/release —
  coin, start, tap-move, hold-move, fire); a pixel-diff helper (two PNGs →
  number of differing pixels); and `tests/proofs/M1.sh` … `tests/proofs/M9.sh`,
  each encoding its milestone's acceptance as a runnable command — they fail
  until their milestone closes. (check: `./fetch-tests.sh && test -s refs/TST8080.COM && test -s refs/8080EXM.MAC && ls tests/keys/*.txt tests/proofs/M1.sh tests/proofs/M9.sh >/dev/null && echo checks-ready`)
- [ ] [devops] CI and release pipeline, near the start so every increment after
  it is gated: `.github/workflows/ci.yml` on push/PR runs fmt, clippy
  (`-D warnings`), tests, build from a fresh clone, mirroring verify.sh (the
  download-and-run-all-four-test-programs step lands with M9);
  `.github/workflows/release.yml` on a `v*` tag builds the linux x86_64 binary
  and publishes a GitHub Release with the matching CHANGELOG section as notes;
  Cargo.toml carries the single version (the tag must match it); CHANGELOG.md
  exists. (check: `git clone -q "$PWD" /tmp/fresh-clone && cargo build --release --workspace --manifest-path /tmp/fresh-clone/Cargo.toml && /tmp/fresh-clone/verify.sh | grep -q "verify.sh: OK" && test -f .github/workflows/ci.yml && test -f .github/workflows/release.yml`)

## Phase 2 — MVP: the user can really use it

MVP = the first point a person can really use the product: it builds clean and
runs a real CP/M program end to end in the terminal. (Playability in the
intended frontend — the game — needs the assembler and the machine first, so it
arrives with M6–M8 below; from here the CPU-test tool is usable.)

- [ ] M1 Build gate — `cargo build --workspace` exits 0 and `./verify.sh`
  (fmt → clippy -D warnings → tests → build) prints `verify.sh: OK` with real
  tests present; the bootstrap "no Cargo.toml yet" notice is gone.
  (check: `./tests/proofs/M1.sh`)
- [ ] M2 TST8080 — `i8080 cpm refs/TST8080.COM` prints `CPU IS OPERATIONAL`,
  with the counts it reports being 651 instructions / 4924 cycles (asserted
  against the superzazu README's expected output; if the program does not print
  them, the runner's instruction/cycle counters report them), and exits 0; a
  missing or invalid .COM file prints a one-line error and exits 1, never a
  panic. (check: `./tests/proofs/M2.sh`)

## Phase 3 — Deepen: correctness and completeness, milestone by milestone

- [ ] M3 8080PRE — `i8080 cpm refs/8080PRE.COM` prints
  `8080 Preliminary tests complete` (1061 instructions, 7817 cycles), exit 0.
  (check: `./tests/proofs/M3.sh`)
- [ ] M4 CPUTEST — `i8080 cpm refs/CPUTEST.COM` prints the letters ABCDEF…
  first (passed tests, not errors), then `CPU TESTS OK`, exit 0.
  (check: `./tests/proofs/M4.sh`)
- [ ] M5 8080EXM — `i8080 cpm refs/8080EXM.COM` prints `PASS! crc is:<hex>` on
  every line, ends with `Tests complete`, and finishes in minutes (it executes
  ~2.9 billion instructions), not hours. (check: `./tests/proofs/M5.sh` — runs
  it under a wall-clock bound and asserts both the output and the time)
- [ ] [ux] UX gate — CPU-test product in a real terminal: a tester who has not
  seen the author's notes uses the built binary like a person — runs all four
  CPU tests via `i8080 cpm`, tries missing and invalid files, and judges the
  experience a person expects from this kind of product rather than only the
  milestones (verdicts read clearly, the counts are there, nothing garbled, no
  panic, clean exit), filing `UX-REPORT-1.md` with every command tried and a
  verdict. (check: `test -s UX-REPORT-1.md && grep -q "i8080 cpm" UX-REPORT-1.md && grep -Eqi "verdict" UX-REPORT-1.md`)
- [ ] M6 Assembler — `i8080 asm refs/TST8080.ASM -o /tmp/tst8080.bin` then
  zero-padding the output to 1536 bytes yields bytes identical to
  refs/TST8080.COM (`cmp` silent, exit 0; code occupies 0100h–06C5h = 1478
  bytes, CP/M pads the rest to whole 128-byte records); per TST8080.PRN the
  expected bytes for every source line can be compared; a bad source line
  errors naming the file, the line number and what is wrong, exit 1.
  (check: `./tests/proofs/M6.sh`)
- [ ] M7 Game on a terminal — the project's own Space Invaders–compatible game
  (`games/space-invaders.asm`, assembled by the project's own assembler as part
  of the build; its .bin never committed) plays in the terminal: `i8080` with
  no args shows a full-screen list of the game and every games/*.bin, each with
  a title and one how-to-play line; starting one fills the screen, centred,
  with the 224×256 picture in braille (112 cols × 64 rows, every pixel shown)
  plus the status line `C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit`;
  C coins, 1 starts, a tap of ←/→ or A/D moves a small step and a hold keeps
  moving, Space fires, enemies move and can be hit, the score changes, game
  over returns to the start screen, P pauses, Esc returns to the list, Esc/q in
  the list quits leaving the terminal exactly as it was. Its human-only checks
  get a headless proxy here; the blind human play is the real check in the [ux]
  gate after M8. (check: `./tests/proofs/M7.sh` — headless proxy:
  `i8080 play --headless --frames 600 --keys tests/keys/gameplay.txt --screenshot /tmp/m7.png games/space-invaders.bin`, pixel-diff
  proving coin+start makes the game screen appear, move keys move the ship, a
  shot destroys an enemy and the score changes, and game over returns to the
  start screen)
- [ ] M8 Headless proof — `i8080 play --headless --frames N --screenshot out.png [--keys keys.txt] games/<name>.bin`
  writes a PNG (`file out.png` says "PNG image data"); different keys.txt files
  give pictures with differing pixels (coin/start makes the game screen appear),
  and rerunning the same keys gives an identical file.
  (check: `./tests/proofs/M8.sh`)
- [ ] [ux] UX gate — assemble and play like a person: a tester who has not seen
  the author's notes assembles their own 8080 source with `i8080 asm`, then
  plays `i8080` in a real terminal like an arcade user — C coin, 1 start, ←/→
  and A/D with tap vs hold, Space fire, P pause, Esc back/quit — and judges the
  experience a person expects from Space Invaders in a terminal (real machine
  speed, not a slideshow or a blur; small-step tap vs continuous hold; readable
  braille sprites; the terminal left exactly as found after Esc/q), filing
  `UX-REPORT-2.md` with a verdict. This play is the real check for M7's human
  aspects. (check: `test -s UX-REPORT-2.md && grep -Eqi "verdict" UX-REPORT-2.md`)
- [ ] M9 Delivery — CI on push/PR runs build, tests, clippy, fmt and downloads +
  runs all four test programs; pushing a `v*` tag builds the linux x86_64 binary
  and publishes a GitHub Release with the CHANGELOG section as notes, tag
  matching the Cargo.toml version; README covers install (Releases download or
  `cargo install --path i8080-cli`), running the CPU tests, assembling, playing,
  and the key map. (check: `./tests/proofs/M9.sh` — verifies the workflow
  semantics, README sections and version/tag match locally and that a `v*` tag
  exists on the remote; the final gate is a green Actions run and a published
  Release for a real tag)
- [ ] [ux] UX gate — first-time user journey: a tester who has never seen the
  repo clones fresh (or downloads a Release binary), follows README.md only —
  installs, runs the four CPU tests, assembles a hello-world .asm, plays the
  game, quits cleanly — and judges whether a person could use the product
  without help, filing `UX-REPORT-3.md` with a verdict.
  (check: `test -s UX-REPORT-3.md && grep -Eqi "verdict" UX-REPORT-3.md`)

## Phase 4 — Polish and exact conformance (last)

- [ ] [polish] Error-path hardening — every bad input gives a one-line error and
  exit 1, never a panic: missing/invalid .COM, unwritable output, bad assembler
  line, unknown CLI flag, malformed keys.txt event, empty games/ dir; each path
  exercised by a test. (check: `./tests/proofs/harden.sh` — runs each bad
  invocation against the built binary and prints `harden: OK`)
- [ ] [polish] Exact conformance sweep — one script re-proves every GOAL.md
  "Success looks like" item as a command: TST8080 651/4924 + `CPU IS
  OPERATIONAL`; 8080PRE 1061/7817 + its verdict; CPUTEST letters + `CPU TESTS
  OK`; 8080EXM PASS lines + `Tests complete` within minutes; assembler
  zero-padded `cmp` vs TST8080.COM + per-line PRN bytes; headless determinism
  (same keys → identical PNG) and pixel-diff across keys files; the exact
  status-line string; terminal restored after quit.
  (check: `./tests/proofs/conformance.sh` prints `conformance: OK`)
