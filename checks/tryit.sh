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
grep -q 'curl -fsSL -o fixtures/TST8080.ASM' "$doc" || fail "no fetch of fixtures/TST8080.ASM"
grep -q 'curl -fsSL -o fixtures/8080EXM.COM' "$doc" || fail "no fetch of fixtures/8080EXM.COM"
grep -q 'curl -fsSL -o fixtures/ZEXDOC.COM' "$doc" || fail "no fetch of fixtures/ZEXDOC.COM"
grep -q 'curl -fsSL -o fixtures/ZEXALL.COM' "$doc" || fail "no fetch of fixtures/ZEXALL.COM"
grep -q 'github.com/agn453/HI-TECH-Z80-C' "$doc" || fail "no fetch source for the HI-TECH C files"

# 2. Every GOAL "Success looks like" outcome covered by a step heading.
n_out=$(awk '/^## Success looks like/{f=1;next} /^## /{f=0} f&&/^[0-9]+\. /{n++} END{print n+0}' "$REPO_DIR/GOAL.md")
[ "$n_out" -ge 1 ] || fail "GOAL.md has no numbered outcomes"
i=1
while [ "$i" -le "$n_out" ]; do
	grep -Eq "^## Step [0-9]+[^#]*outcome $i([^0-9]|$)" "$doc" || fail "outcome $i is not covered by any step heading"
	i=$((i + 1))
done

# 3. Each outcome's characteristic real output quoted (exact strings).
grep -q 'verify: OK' "$doc" || fail "outcome 1: 'verify: OK' not quoted"
grep -q 'CPU IS OPERATIONAL' "$doc" || fail "outcome 1: 'CPU IS OPERATIONAL' not quoted"
grep -q 'SPACE INVADERS' "$doc" || fail "outcome 1: game list 'SPACE INVADERS' not quoted"
grep -q 'Tests complete' "$doc" || fail "outcome 1: 'Tests complete' not quoted"
grep -q 'BBC BASIC (Z80) Version 5.00' "$doc" || fail "outcome 2: BBC BASIC sign-on not quoted"
grep -q 'R.T.Russell' "$doc" || fail "outcome 2: BBC BASIC credit not quoted"
grep -q '\*BYE' "$doc" || fail "outcome 2: '*BYE' exit not named"
grep -q 'SQUARES.BBC' "$doc" || fail "outcome 3: saved 'SQUARES.BBC' not quoted"
grep -q '4177920' "$doc" || fail "outcome 4: 4 MB image size '4177920' not quoted"
grep -q '64K CP/M 2.2' "$doc" || fail "outcome 4: sign-on '64K CP/M 2.2' not quoted"
grep -q 'A: PIP      COM :' "$doc" || fail "outcome 4: DIR format 'A: PIP      COM :' not quoted"
grep -q 'Space: 4004k' "$doc" || fail "outcome 4: STAT 'Space: 4004k' not quoted"
grep -q 'Hi-Tech Z80 C Compiler' "$doc" || fail "outcome 5: compiler sign-on not quoted"
grep -q 'HI-TECH SOFTWARE' "$doc" || fail "outcome 5: 'HI-TECH SOFTWARE' copyright not quoted"
grep -q 'hello, world' "$doc" || fail "outcome 5: 'hello, world' not quoted"
grep -q 'This CP/M program requires a Z80 CPU.' "$doc" || fail "outcome 5: 8080 refusal not quoted"
grep -q -e '--headless --keys' "$doc" || fail "outcome 6: '--headless --keys' not named"
grep -q -e "--until 'A>'" "$doc" || fail "outcome 6: \"--until 'A>'\" not named"
grep -q '100 DIR' "$doc" || fail "outcome 6: keys format '100 DIR' not shown"
grep -q 'i8080: disk get:' "$doc" || fail "outcome 6: one-line disk error not quoted"
grep -q 'i8080: boot:' "$doc" || fail "outcome 6: one-line boot error not quoted"
grep -q 'i8080: cpm:' "$doc" || fail "outcome 6: one-line cpm error not quoted"

# 4. Numbered steps 1..N: each names an exact command/keys and quotes real
# output; the final step is the Ctrl-] quit. (The step's own marker line
# counts as part of its body — that is where the command usually sits.)
awk '
	BEGIN {
		cmdre = "(\\.\\./target/release/i8080|\\./target/release/i8080|\\./verify\\.sh|cargo |printf |--headless|--until|--keys)"
		keyre = "(Backspace|Ctrl-C|Ctrl-\\]|Enter)"
		outre = "(A>|PASS|OK|NO FILE|i8080:|SPACE INVADERS|Tests complete|END OF ASSEMBLY|RECORDS WRITTEN|256256|CP/M 2\\.2|CPU IS OPERATIONAL|WRITTEN UNDER ED|silent|identical|BBC BASIC|Version 5\\.00|R\\.T\\.Russell|SQUARES\\.BBC|4177920|Space: 4004k|Hi-Tech|HI-TECH SOFTWARE|hello, world|requires a Z80)"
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
