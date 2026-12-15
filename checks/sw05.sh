#!/bin/sh
# sw05 — ACCEPTANCE M5 / GOAL outcome 5: HI-TECH C builds and runs a program
# on the emulated machine, and the 8080 says no. The compiler files are
# fetched from the REFERENCES.md dist (agn453/HI-TECH-Z80-C master.tar.gz,
# never committed): C309-22.COM installed as C.COM, the passes CPP/P1/CGEN/
# OPTIM/ZAS/LINQ, $EXEC.COM (execl loads it), CRTCPM.OBJ, LIBC.LIB and the
# *.H headers go onto the 4 MB image with `disk put` beside HELLO.C
# (`main() { printf("hello, world\n"); }`); `boot --cpu z80` then
# `C HELLO.C` at A> shows the compiler's real sign-on (`Hi-Tech Z80 C
# Compiler (CP/M-80) V3.09-22`, `Copyright (C) 1984-87 HI-TECH SOFTWARE`)
# and returns to A>; `HELLO` prints `hello, world`; and the same
# HELLO.COM run by the 8080 (`disk get` then `cpm`, no --cpu z80) prints
# `This CP/M program requires a Z80 CPU.` instead. Verdicts are GOAL.md's
# own quotes, never this program's output. Red until M5 closes — the hd
# boot does not exist yet; that redness is the measurement. Evidence:
# .git/openloop-evidence/sw05.txt. Probe hooks: optional $1 product binary,
# Z_FIXTURES (lib.sh).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw05
log=$(evidence_file sw05.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

# Fixtures: the HI-TECH C dist (data, never run on the host) and HELLO.C.
dist=$(fetch_tar hitech https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz) \
	|| fail "fetch the HI-TECH C dist from agn453/HI-TECH-Z80-C"
src=$dist/HI-TECH-Z80-C-master
[ -d "$src/dist" ] || fail "$src has no dist/ folder"
d=$(mktemp -d /tmp/opencode/sw05-XXXX)
cp "$src"/dist/* "$d/" || fail "copy the dist files"
[ -f "$d/C309-22.COM" ] || fail "dist has no C309-22.COM"
mv "$d/C309-22.COM" "$d/C.COM"
printf 'main() { printf("hello, world\\n"); }\n' >"$d/HELLO.C"

# The hard disk with the compiler and the program on it.
hd=$d/hd.img
"$bin" mkdisk --hd "$hd" >>"$log" 2>&1 || fail "mkdisk --hd $hd failed"
"$bin" disk put "$hd" "$d/C.COM" "$d/CPP.COM" "$d/P1.COM" "$d/CGEN.COM" \
	"$d/OPTIM.COM" "$d/ZAS.COM" "$d/LINQ.COM" "$d/\$EXEC.COM" \
	"$d/CRTCPM.OBJ" "$d/LIBC.LIB" "$d"/*.H "$d/HELLO.C" >>"$log" 2>&1 \
	|| fail "disk put the compiler files"

# 1. Compile: C HELLO.C shows the sign-on and returns to A>; HELLO runs.
k=$d/keys
printf '100 C HELLO.C\n100 \n100 HELLO\n100 \n' >"$k"
out=$(timeout 1200 "$bin" boot --cpu z80 --headless --keys "$k" --until 'A>' "$hd" 2>&1)
rc=$?
printf 'boot C HELLO.C + HELLO --until A> -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "the compile+run boot exited $rc"
printf '%s\n' "$out" | grep -q 'Hi-Tech Z80 C Compiler (CP/M-80) V3.09-22' \
	|| fail "no compiler sign-on 'Hi-Tech Z80 C Compiler (CP/M-80) V3.09-22' (GOAL outcome 5 — GOAL's filed string is stale; the lead observed this gate red on exactly that)"
printf '%s\n' "$out" | grep -q 'HI-TECH SOFTWARE' \
	|| fail "no 'HI-TECH SOFTWARE' copyright line (GOAL outcome 5)"
printf '%s\n' "$out" | grep -q 'hello, world' \
	|| fail "HELLO did not print 'hello, world' (GOAL outcome 5)"

# 2. The 8080 negative: the same program refuses to run on an 8080.
"$bin" disk get "$hd" HELLO.COM -o "$d/HELLO8080.COM" >>"$log" 2>&1 \
	|| fail "disk get HELLO.COM"
out=$(timeout 300 "$bin" cpm "$d/HELLO8080.COM" 2>&1)
rc=$?
printf 'cpm HELLO.COM (default 8080) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
printf '%s\n' "$out" | grep -q 'This CP/M program requires a Z80 CPU.' \
	|| fail "the 8080 did not print 'This CP/M program requires a Z80 CPU.' (GOAL outcome 5)"
pass