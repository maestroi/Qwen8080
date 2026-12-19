# Castaway Sp04 Gate

The M4 sp04 gate's two reference comparisons and what the author's reference
pictures actually are. Established 2026-12-19 (premise-false attempt; the rung
was re-filed with the screenshot clause unsatisfiable), then REPAIRED and GREEN
the same day (the re-filed rung's parameter repair landed: `./checks/sp04.sh`
→ `sp04: PASS`, evidence `.git/openloop-evidence/sp04.txt`).

## The loading clause (verified, green at 12288)

The old sp04.sh compared the whole 352x288 shot against the 800x600 reference
centre-sample (`cmp_ref`) at tolerance 2048 — the M4a-superseded method; at
1200 frames our screen is blank (diff 15634, same as a black screen). M4a's
proven method — `checks/screen.py SHOT` crop + `checks/screen.py REF`
downscale of the author's (80,60)-(720,540) region + `checks/png.py diff` — at
1500 frames and tolerance 12288 measures **8666** on the current build (our
build: `./target/release/i8080 spectrum castawy.tap --headless --frames 1500
--screenshot …` → screen.py both sides → `png.py diff` → 8666 ≤ 12288). The
loading screen itself matches the author's loading.png part by part (M4a QA:
"palette/dither only" delta). This is the clause sp04 now gates at.

## The game reaches gameplay under a keys file (verified, our build)

M4c-3's IM 2 fix lets the game survive: menu screen (menu.png bitmap, our
render matches the repo's maps/menu.png within 4376 px) by ~8970 (O held) /
~9500 (no keys), static while the PRDR beeper driver loops (our-build probe:
CPU histogram over frames 9498-9500 entirely in the driver's 0xC868-0xC8B4
sound loop, IN($fe) reads 0). The game's own source (github.com/reidrac/
castaway-zx, prdr.asm readRow: `in a,($fe); cpl; and #31; jp nz,stopPlayer`;
main.c: draw_menu → in_WaitForNoKey → options → main loop in_Inkey, '1' →
run_play) explains the flow: any key press stops the music, a key release
passes in_WaitForNoKey (options print), then '1' starts run_play. Keys file
`9150 1 press / 9200 1 release / 9250 1 press / 9300 1 release` → at f9500 the
screen holds the menu options (text.py reads 1.KEYBOARD/2.KEMPSTON/
3.SINCLAIR/4.REDEFINE + HI) and the CPU is in the main-loop wait (our-build
probe: pc 0x6AE4 halt loop); by ~f9600 the gameplay screen (room 0 + score
HUD). A held key re-blocks in_WaitForNoKey on every idle-wrap menu redraw
(every 255 frames) — the old `500 O press`-held run never passes the menu.

## The screenshot.png clause is unsatisfiable (verified)

The author's screenshot.png (the page's "In game screen") is NOT a raw frame
of a state a keys run that reaches the game can show:

- 744 distinct RGB values (blends (125,125,72), (255,255,52); vignette edges
  (169,15,14)) — a processed promo image; our frames carry 10 colors.
- Content mismatch, not palette: our room-0 gameplay vs it = 41357/49152
  (84%); grid sampling shows our blue background where it shows uniform yellow
  with no player/structure correspondence; the repo's own play.png differs
  from it by 38538 too.
- Walking left/right from spawn (2650 frames) changes our scene by only
  216-379 px — the author's scene is a different room, reachable only by a
  full playthrough (the [ux] item's territory), not by the gate's keys run.
- **Decisive**: a black 256x192 screen diffs 38628 against it — LESS than our
  faithful gameplay's 41357. Any tolerance ≥ 41357 that passes the clause
  passes black too: vacuous. DIRECTION: "sp04 stays the strong gameplay
  gate" — no meaningful tolerance exists.

**Ruled out**: "the author's screenshot is room 0 and our tile rendering is
broken" — the menu bitmap matches (4376), the game's own display-file output
is what we draw (the CPU is faithful: the game runs, reacts, music stops on
key), and our gameplay screen shows the game's own room-0 layout (score HUD,
ground band) in the same positions as the reference's HUD.

## The screenshot clause stays palette-loose — the gate tunes it, the [ux] item proves it (verified)

The repair keeps the clause (DIRECTION: sp04 stays the gate, the session tunes
tolerances — LAST wins) at **40960**, the faithful-frame measurement 39098
(title screen at 9000) plus palette headroom. The unsatisfiability above is
unchanged by the method swap: black still measures 38628 < 39098 under
screen.py-REF too (re-measured this pass), so the clause alone cannot exclude
a black screen; the gate's teeth are the loading clause (black diffs 15634 >
12288 there), the O-hold-vs-no-keys diff (a frozen product diffs 0), and the
SP04_TAP probe (blk5 first data byte XOR 0xFF at file offset 489 →
`sp04: FAIL: loading screen differs … 15634 (> 12288)` rc 1 — seen failing,
this pass; a truncated tape fails at the CLI's own check, rc 1).

## The live game window, retuned (verified, our build)

After M4c-3's IM 2 fix the game survives: holding O from frame 500 puts the
game's own screen up from ~8960; the no-keys run reaches it ~9250. The
O-hold-vs-no-keys diff is non-zero on the window **(8955,9250)** — 4394 px at
9000 (measured this pass: 0 at 8950, 430 at 8960, 4394 at 8970-9200, 0 at
9250+; the old 8956-8963/54-56 px window was the dying build's). sp04 captures
the play run at **9000**. At 9500+ both runs converge (the menu/idle-wrap
redraws erase the key difference), and the deepest a simple keys file reaches
is the menu-options screen (41357 from screenshot.png — the room-0 gameplay
number above is the same screen family); the hero walk is [ux] territory.

Related: [[Castaway Loader Death]] (the M4c-3 IM 2 word-fetch fix this builds
on).
