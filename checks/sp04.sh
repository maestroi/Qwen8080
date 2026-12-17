#!/bin/sh
# sp04 — ZX Spectrum plan M4: Castaway plays. The gate fetches Juan J.
# Martinez's Castaway (REFERENCES.md URLs; castawy.tap from castaway.zip and
# the author's own loading.png / screenshot.png — separate files at their
# URLs, fixtures/ gitignored, never committed), runs the real product command
# headless, and compares the picture against the AUTHOR's reference pictures —
# real ground truth, never this program's output. The references are the
# 256x192 screen scaled 3.125x to 800x600, so the comparison crops our
# 352x288 screenshot to the screen region and centre-samples the reference
# back to 256x192 (checks/png.py as the independent reader), diffing with the
# M4a clash tolerance 2048 (starting points per the standing ruling, the
# session tunes). A keys run holding O must also differ from the no-keys run
# (the hero moved, M4b).
# Probe hook (lib.sh precedent): SP04_TAP points the run at a deliberately
# corrupted tape to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp04.txt (+ sp04-load.png, sp04-play.png).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp04
export REPO_DIR
log=$(evidence_file sp04.txt)
: >"$log"
SHOT=$EVIDENCE/sp04-load.png
SHOT2=$EVIDENCE/sp04-play.png

bin=$(ensure_release) || fail "release build failed (see $log)"
d=$(fetch_zip castaway https://www.usebox.net/jjm/castaway/castaway.zip) \
	|| fail "cannot fetch castaway.zip (REFERENCES.md)"
tap=$(find "$d" -name 'castawy.tap' | head -1)
{ [ -n "$tap" ]; } || fail "no castawy.tap in the fixture"
lp=$(fetch_fixture loading.png https://www.usebox.net/jjm/castaway/loading.png) \
	|| fail "cannot fetch loading.png (REFERENCES.md)"
sp=$(fetch_fixture screenshot.png https://www.usebox.net/jjm/castaway/screenshot.png) \
	|| fail "cannot fetch screenshot.png (REFERENCES.md)"
tap=${SP04_TAP:-$tap}   # probe hook: a deliberately corrupted tape
printf 'tap=%s\nloading=%s\nscreenshot=%s\n' "$tap" "$lp" "$sp" >>"$log"

# Compare one bordered screenshot against one author reference: crop the
# 256x192 screen region out of ours (48px border), centre-sample the
# reference (800x600 = the screen scaled 3.125x) back to 256x192, print the
# number of differing pixels (checks/png.py decodes both — never project code).
cmp_ref() {
	python3 - "$1" "$2" <<'EOF'
import os, sys
sys.path.insert(0, os.path.join(os.environ["REPO_DIR"], "checks"))
import png as pngmod
ours = pngmod.decode(sys.argv[1])
ref = pngmod.decode(sys.argv[2])
rw, rh, rn, rd = ref
bad = 0
for y in range(192):
    ry = min(int((y + 0.5) * rh / 192), rh - 1)
    for x in range(256):
        rx = min(int((x + 0.5) * rw / 256), rw - 1)
        want = rd[(ry * rw + rx) * rn:(ry * rw + rx) * rn + 3]
        w2, h2, n2, d2 = ours
        ox, oy = 48 + x, 48 + y
        if not (0 <= ox < w2 and 0 <= oy < h2):
            bad += 1
            continue
        got = d2[(oy * w2 + ox) * n2:(oy * w2 + ox) * n2 + 3]
        if got != want:
            bad += 1
print(bad)
EOF
}

# 1. The loading screen vs the author's loading.png.
out=$("$bin" spectrum "$tap" --headless --frames 1200 --screenshot "$SHOT" 2>&1)
rc=$?
printf 'load run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "spectrum $tap exited $rc: $out"
n=$(cmp_ref "$SHOT" "$lp" 2>>"$log") || fail "cmp_ref failed"
printf 'loading diff vs loading.png: %s\n' "$n" >>"$log"
[ "$n" -le 2048 ] || fail "loading screen differs from the author's loading.png in $n pixels (> 2048)"

# 2. A keys run reaching the game: O held moves the hero (differs from the
#    no-keys run) and the gameplay frame matches the author's screenshot.png.
k=$FIXTURES/sp04/keys.txt
mkdir -p "$FIXTURES/sp04"
printf '500 O press\n510 O release\n' >"$k"
out=$("$bin" spectrum "$tap" --headless --frames 1500 --keys "$k" --screenshot "$SHOT2" 2>&1)
rc=$?
printf 'play run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "keys run exited $rc: $out"
out=$("$bin" spectrum "$tap" --headless --frames 1500 --screenshot "$EVIDENCE/sp04-nok.png" 2>&1)
rc=$?
printf 'nokeys run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "no-keys run exited $rc: $out"
n=$(python3 "$REPO_DIR/checks/png.py" diff "$SHOT2" "$EVIDENCE/sp04-nok.png" 2>>"$log") \
	|| fail "png.py diff failed"
printf 'O-run vs no-keys diff: %s\n' "$n" >>"$log"
[ "$n" -gt 0 ] || fail "holding O changed nothing (the hero did not move)"
n=$(cmp_ref "$SHOT2" "$sp" 2>>"$log") || fail "cmp_ref failed"
printf 'gameplay diff vs screenshot.png: %s\n' "$n" >>"$log"
[ "$n" -le 2048 ] || fail "gameplay differs from the author's screenshot.png in $n pixels (> 2048)"

pass
