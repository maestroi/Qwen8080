#!/bin/sh
# TRY-IT.md gate (fix item: `test -s TRY-IT.md` proves little). Asserts the
# guide's contract with exact strings: a build+fetch section; numbered steps
# each naming the exact command/keys and quoting real output; every GOAL.md "Success looks like" outcome covered (count
# read from GOAL.md, each outcome's characteristic output quoted); ends with
# how to quit with Ctrl-]. Target: ${1:-$REPO_DIR/TRY-IT.md} — the argument
# exists so the check can be seen to fail on a deliberately wrong guide
# without touching the repo's. Evidence: .git/openloop-evidence/tryit.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=tryit
log=$(evidence_file tryit.txt)
: >"$log"
doc=${1:-$REPO_DIR/TRY-IT.md}
[ -s "$doc" ] || fail "$doc is missing or empty"
[ -s "$REPO_DIR/GOAL.md" ] || fail "GOAL.md missing"

# 1. Build+fetch section: heading plus the real build and fixture fetches.
grep -q '^## What to install or build' "$doc" || fail "no '## What to install or build' section"
grep -q 'cargo build --release -p i8080-cli' "$doc" || fail "build section does not name 'cargo build --release -p i8080-cli'"
grep -q 'mkdir -p fixtures' "$doc" || fail "fetch section does not create fixtures/"
grep -q 'curl -fsSL -o fixtures/TST8080.COM' "$doc" || fail "no fetch of fixtures/TST8080.COM"
grep -q 'curl -fsSL -o fixtures/cpm2-plm.zip http://www.cpm.z80.de/download/cpm2-plm.zip' "$doc" || fail "no http fetch of cpm2-plm.zip (DIRECTION ruling)"

# 2. Every GOAL "Success looks like" outcome covered by a step heading.
n_out=$(awk '/^## Success looks like/{f=1;next} /^## /{f=0} f&&/^[0-9]+\. /{n++} END{print n+0}' "$REPO_DIR/GOAL.md")
[ "$n_out" -ge 1 ] || fail "GOAL.md has no numbered outcomes"
i=1
while [ "$i" -le "$n_out" ]; do
	grep -Eq "^## Step .*\(outcome $i([^0-9]|$)" "$doc" || fail "outcome $i is not covered by any step heading"
	i=$((i + 1))
done

# 3. Each outcome's characteristic real output quoted (exact strings).
grep -q 'verify: OK' "$doc" || fail "outcome 1: 'verify: OK' not quoted"
grep -q 'CPU IS OPERATIONAL' "$doc" || fail "outcome 1: 'CPU IS OPERATIONAL' not quoted"
grep -q 'SPACE INVADERS' "$doc" || fail "outcome 1: game list 'SPACE INVADERS' not quoted"
grep -q 'TST8080.ASM' "$doc" || fail "outcome 2: TST8080.ASM not named"
grep -q 'DUMP.ASM' "$doc" || fail "outcome 2: DUMP.ASM not named"
grep -q '64K CP/M 2.2' "$doc" || fail "outcome 3: sign-on '64K CP/M 2.2' not quoted"
grep -q 'A: PIP      COM :' "$doc" || fail "outcome 3: DIR format 'A: PIP      COM :' not quoted"
grep -q 'NO FILE' "$doc" || fail "outcome 3: 'NO FILE' not quoted"
grep -q '8080EXM' "$doc" || fail "outcome 4: 8080EXM not named"
grep -q 'Tests complete' "$doc" || fail "outcome 4: 'Tests complete' not quoted"
grep -q 'END OF ASSEMBLY' "$doc" || fail "outcome 5: 'END OF ASSEMBLY' not quoted"
grep -q 'RECORDS WRITTEN 03' "$doc" || fail "outcome 5: 'RECORDS WRITTEN 03' not quoted"
grep -q '0000 21 00 00 39' "$doc" || fail "outcome 5: hex line '0000 21 00 00 39' not quoted"
grep -q 'ED NOTE.TXT' "$doc" || fail "outcome 6: 'ED NOTE.TXT' not named"
grep -q 'WRITTEN UNDER ED, SURVIVES REBOOT' "$doc" || fail "outcome 6: TYPE line not quoted"
grep -q 'disk get' "$doc" || fail "outcome 6: 'disk get' not named"
grep -q -e '--headless --keys' "$doc" || fail "outcome 7: '--headless --keys' not named"
grep -q -e "--until 'A>'" "$doc" || fail "outcome 7: \"--until 'A>'\" not named"
grep -q '100 DIR' "$doc" || fail "outcome 7: keys format '100 DIR' not shown"

# 4. Numbered steps 1..N: each names an exact command/keys and quotes real
# output; the final step is the Ctrl-] quit. (The step's own marker line
# counts as part of its body — that is where the command usually sits.)
awk '
	BEGIN {
		cmdre = "(\\.\\./target/release/i8080|\\./target/release/i8080|\\./verify\\.sh|cargo |printf |--headless|--until|--keys)"
		keyre = "(Backspace|Ctrl-C|Ctrl-\\]|Enter)"
		outre = "(A>|PASS|OK|NO FILE|i8080:|SPACE INVADERS|Tests complete|END OF ASSEMBLY|RECORDS WRITTEN|256256|CP/M 2\\.2|CPU IS OPERATIONAL|WRITTEN UNDER ED|silent|identical)"
	}
	/^[0-9]+\. / {
		n = $0; sub(/\..*/, "", n); n += 0
		if (n != cur + 1) {
			print "step numbering broken: step " n " follows step " cur > "/dev/stderr"
			bad = 1
		}
		cur = n
		body[n] = $0 "\n"
		next
	}
	cur > 0 { body[cur] = body[cur] $0 "\n" }
	END {
		if (cur < 1) { print "no numbered steps" > "/dev/stderr"; exit 1 }
		for (i = 1; i <= cur; i++) {
			b = body[i]
			if (b !~ cmdre && b !~ keyre) { print "step " i " names no exact command/keys" > "/dev/stderr"; bad = 1 }
			if (b !~ outre) { print "step " i " quotes no real output" > "/dev/stderr"; bad = 1 }
		}
		if (body[cur] !~ /Ctrl-\]/) { print "the final step is not the Ctrl-] quit step" > "/dev/stderr"; bad = 1 }
		exit bad
	}
' "$doc" >>"$log" 2>&1 || fail "numbered-step contract broken (see $log)"

# 5. The guide ends with how to quit with Ctrl-].
last=$(grep -v '^[[:space:]]*$' "$doc" | tail -n 1)
case $last in
*Ctrl-*) : ;;
*) fail "guide does not end with the Ctrl-] quit (last line: $last)" ;;
esac
case $last in
*[Qq]uit*) : ;;
*) fail "last line does not say how to quit (last line: $last)" ;;
esac

pass
