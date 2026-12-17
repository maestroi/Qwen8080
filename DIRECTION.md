# Direction — ZX Spectrum goal (lead run 2026-12-17)

**Focus:** M1b — the ROM's boot print reaches the ULA screen: fix the display-init divergence before ROM 0x1230 (`ld ix,5c3a` never executed; trace PC through 0x11CC–0x1299 around frames 78–80 per the NOTES.md handoff) so the print at ROM 0x1538 (`ld de,1538; call 0c0a` @0x1296) draws through the interleaved layout; proven by M1b's check (`cargo build -q -p i8080-cli --release && ./target/release/i8080 spectrum --headless --frames 100 --screenshot /tmp/opencode/sp-boot.png && python3 checks/text.py /tmp/opencode/sp-boot.png | grep -q '© 1982 Sinclair Research Ltd'`). Then M1 (`./checks/sp01.sh`).
**Parked:** M2a onward — keyboard, BASIC, tapes, snapshots, graphics: the screen draws nothing today, so no downstream increment is visible or testable until M1b lands; do not start them.
**Watch:** attempt 1 died of context exhaustion on an increment spanning bus+CLI+script — keep M1b's scope to the single trace named above, no new subsystems inside it. The loop's references fetcher 404s on several REFERENCES.md URLs (Spectrum_Video_Modes, ZX_Spectrum_ULA, zxmanchap16.html, .tap); GOAL's facts carry the needed content, so don't chase those links.

**Rulings:**
- (standing, PLAN.md) A pushed tag, a merged PR or a published release exists only after a person merges, so no check asks for one; the release is proven locally (workflows parse + a local build prints the manifest version); CHECKS.md's cpm09 tag pin stays merge-side and retired.
- (standing, PLAN.md) Where a milestone's only check is a person, the item uses the headless proxy check and the `[ux]` item after it has a blind tester play the real product — that play is the real check.
- (standing, PLAN.md) Frame counts, tolerances and key-file encodings in checks are starting points; a session that finds one wrong repairs the item's check command by indented continuation (LAST wins), never the item line and never the product.
- M1a's check (the loop's only never-run check) run once verbatim this review → rc 0; the boot half holds (352x288 PNG, text.py reads it); the one garbled glyph line is expected pre-M1b, not a regression.
- The program cannot run end to end yet (no copyright screen) — the top unchecked item M1b already is the wiring increment (it names the exact trace and the proving command); no duplicate wiring item inserted.
- Reference checks (z80doc/z80full/castaway) cannot run today — the tape loader is M3a/M4, unchecked; none run, none filed.
- ./verify.sh stands recorded green on the current tree (QA-PASS 2026-12-17, `verify: OK`; only a notes-only commit since) — not re-run.
- No failing checks → no fix:/re-verify: items filed; the three unchecked `[ux]` items also bar any new fix:-kind item this run (none needed).
- Contradiction settled: the [devops] CI item sat before M3a while demanding a z80doc CI job that cannot pass before the tape loader — rewrote its clause so the job lands with the boot-screen assertion and the z80doc run line lands with M3a (that step skips until then, m6_counts precedent); M7's CI-green still demands the real z80doc run; the item's check command is unchanged.
