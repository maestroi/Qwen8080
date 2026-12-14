#!/bin/sh
# z07 — ACCEPTANCE M7 (GOAL outcome 6): headless proof of the A> prompt.
# GOAL.md's verdict: `i8080 boot --cpu z80 --headless --keys keys.txt
# cpm.img` prints the console output with no terminal — the same ZEXDOC and
# ZEXALL screens as z05, each ending back at A> (--until 'A>' matches only
# output after the last key event, so reaching it proves the return).
# Red until M13 closes.
# Optional $1: product binary override (probe hook). Fixtures: Z_FIXTURES.
# Evidence: .git/openloop-evidence/z07.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z07
log=$(evidence_file z07.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

zex=$(fetch_fixture ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com) \
	|| fail "fetch ZEXDOC.COM"
zexall=$(fetch_fixture ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com) \
	|| fail "fetch ZEXALL.COM"

img=$REPO_DIR/fixtures/z07.img
rm -f "$img"
"$bin" mkdisk --force "$img" >>"$log" 2>&1 || fail "mkdisk failed"
"$bin" disk put "$img" "$zex" "$zexall" >>"$log" 2>&1 || fail "disk put failed"

keys=$REPO_DIR/fixtures/z07-keys.txt
for prog in ZEXDOC ZEXALL; do
	printf '100 %s\n100 \n' "$prog" >"$keys"
	out=$(timeout 900 "$bin" boot --cpu z80 --headless --keys "$keys" \
		--until 'A>' "$img" 2>>"$log")
	rc=$?
	printf 'boot --cpu z80 --headless %s -> rc %s:\n' "$prog" "$rc" >>"$log"
	printf '%s\n' "$out" | tail -n 20 >>"$log"
	[ "$rc" -eq 124 ] && fail "$prog: headless run did not finish within 900s"
	[ "$rc" -eq 0 ] || fail "$prog: headless run exited $rc"
	printf '%s\n' "$out" | grep -q 'Z80 instruction exerciser' \
		|| fail "$prog: no banner"
	oks=$(printf '%s\n' "$out" | grep -c '  OK')
	[ "$oks" -eq 67 ] || fail "$prog: $oks '  OK' lines, want 67"
	printf '%s\n' "$out" | grep -q 'Tests complete' \
		|| fail "$prog: no 'Tests complete'"
	if printf '%s\n' "$out" | grep -q 'ERROR \*\*\*\*'; then
		fail "$prog: a group shows 'ERROR **** crc expected:'"
	fi
done
pass
