#!/bin/sh
# sw06 — ACCEPTANCE M6 / GOAL outcome 6 + the error rule: headless runs for
# checks and one-line errors. The outcome-6 battery: `i8080 basic
# --headless --keys keys.txt` (no image: the lost-saves warning, a
# `10 PRINT 6*7` program → 42, BYE) and `i8080 boot --cpu z80 --headless
# --keys keys.txt work.img` (the hard disk: DIR → the tools) print the
# console output with no terminal and exit 0. The error battery: missing or
# invalid file anywhere gives exactly one error line and exit code 1, never
# a panic — basic on a missing or wrong-size image, disk ls/put/get on one,
# boot --cpu z80 on one, cpm on a missing or non-.COM file. Verdicts are
# GOAL.md's own quotes, never this program's output. Line assertions follow
# GOAL's wording ("ending in 42"), not an exact-line grep: BBC BASIC
# right-aligns and pads its output and its console is CRLF-terminated (the
# standing over-strict-grep ruling). Evidence:
# .git/openloop-evidence/sw06.txt. Probe hooks: optional $1 product binary,
# Z_FIXTURES (lib.sh).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw06
log=$(evidence_file sw06.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

d=$(mktemp -d /tmp/opencode/sw06-XXXX)

# 1. Outcome 6, headless BASIC (no image): warning, 10 PRINT 6*7 → 42, BYE.
# The keys type the program, RUN, then `*BYE` + Enter — the unmodified COM's
# exit command (GOAL outcome 2: a bare BYE answers "Mistake"); the same
# repair the lead made to M6a's inline keys.
k=$d/basic.keys
printf '100 10 PRINT 6*7\n100 \n100 RUN\n100 \n100 *BYE\n100 \n' >"$k"
out=$(timeout 300 "$bin" basic --headless --keys "$k" 2>&1)
rc=$?
printf 'basic --headless (10 PRINT 6*7, RUN, *BYE) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless basic exited $rc, want 0"
# BBC BASIC's console is CRLF-terminated and right-aligns its numbers; judge
# the lines, not the bytes (GOAL outcome 2's "ending in" wording).
cr=$(printf '%s\n' "$out" | tr -d '\r')
printf '%s\n' "$cr" | grep -q '42$' \
	|| fail "no line ending in '42' (10 PRINT 6*7, GOAL outcome 6)"
printf '%s\n' "$cr" | grep -q 'BBC BASIC (Z80) Version 5.00' \
	|| fail "no sign-on in the headless basic run"
# GOAL outcome 3: without an image the ONE line before the sign-on says
# saved programs are lost on exit.
warn=$(printf '%s\n' "$cr" | grep -n 'lost on exit' | head -n1 | cut -d: -f1)
signon=$(printf '%s\n' "$cr" | grep -n 'BBC BASIC (Z80) Version 5.00' | head -n1 | cut -d: -f1)
if [ -z "$warn" ] || [ -z "$signon" ] || [ "$warn" -ge "$signon" ]; then
	fail "no lost-saves warning before the sign-on (GOAL outcome 3)"
fi

# 2. Outcome 6, headless CP/M on the hard disk: DIR lists the tools.
hd=$d/hd.img
"$bin" mkdisk --hd "$hd" >>"$log" 2>&1 || fail "mkdisk --hd $hd failed"
k2=$d/boot.keys
printf '100 DIR\n100 \n100 ^]\n' >"$k2"
out=$(timeout 600 "$bin" boot --cpu z80 --headless --keys "$k2" "$hd" 2>&1)
rc=$?
printf 'boot --cpu z80 --headless hd.img -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless hd boot exited $rc, want 0"
printf '%s\n' "$out" | grep -q 'PIP' || fail "DIR on the hd does not list the tools"

# 3. One-line errors: exactly one line, exit 1, never a panic.
bad=$d/bad.img
dd if=/dev/zero of="$bad" bs=1000 count=1 status=none
kb=$d/bad.keys
printf '100 BYE\n100 \n' >"$kb"
for cmd in "basic --headless --keys $kb $d/missing.img" \
	"basic --headless --keys $kb $bad" \
	"disk ls $bad" \
	"disk put $bad $d/basic.keys" \
	"disk get $bad NOFILE -o $d/got.bin" \
	"boot --cpu z80 --headless --keys $kb $bad" \
	"cpm $d/missing.com" \
	"cpm README.md"; do
	err=$(timeout 60 $bin $cmd 2>&1)
	rc=$?
	printf '%s -> rc %s:\n%s\n' "$cmd" "$rc" "$err" >>"$log"
	[ "$rc" -eq 1 ] || fail "'$cmd' exited $rc, want 1 (one-line error rule)"
	[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] \
		|| fail "'$cmd' printed $(printf '%s\n' "$err" | wc -l) lines, want exactly 1"
	printf '%s\n' "$err" | grep -qi panic && fail "'$cmd' panicked"
done
pass