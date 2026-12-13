#!/bin/sh
# M8: a bad source line gives a one-line error naming the file, the line and
# the problem; exit 1, never a panic (ACCEPTANCE.md M8). The script writes the
# deliberately bad snippet itself. Evidence: .git/openloop-evidence/m08.txt.
#
# Corrected check (was checks/m08-fixed.sh): the old script expected the error
# to name line 2, but the bad token '12G' sits on line 3 and the product
# correctly reports the real line, so it could never pass. This checks the M8
# contract directly: one-line error, names file, names a line, names the
# problem, exit 1, no panic.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m08
bad=$FIXTURES/m08-bad.asm
cat >"$bad" <<'EOF'
; deliberately bad source for the M8 error-path check
	ORG	0100H
START:	MVI	B, 12G
	HLT
EOF
out=$FIXTURES/m08-out.bin
rm -f "$out"
log=$(evidence_file m08.txt)
run_cli asm "$bad" -o "$out" >"$log" 2>&1
rc=$?
grep -qi 'panic' "$log" && fail "panicked on a bad source line (see $log)"
[ "$rc" -eq 1 ] || fail "exit $rc on bad source, want 1 (see $log)"
nlines=$(awk 'NF' "$log" | wc -l)
[ "$nlines" -eq 1 ] || fail "expected a one-line error, got $nlines lines (see $log)"
line=$(awk 'NF' "$log" | head -1)
case $line in
*"m08-bad.asm"*) ;;
*) fail "error line does not name the file: $line" ;;
esac
printf '%s' "$line" | grep -qE 'line[ #:]*[0-9]+' \
	|| fail "error line does not name a line: $line"
printf '%s' "$line" | grep -q '12G' \
	|| fail "error line does not name the problem: $line"
pass
