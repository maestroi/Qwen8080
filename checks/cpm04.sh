#!/bin/sh
# M4: `i8080 boot cpm.img` boots the real CP/M 2.2 (ACCEPTANCE.md M4): one-
# line sign-on "64K CP/M 2.2" + the emulator's version, then `A>`; DIR lists
# the tools in CP/M's own format; TYPE of a missing file prints NO FILE;
# Ctrl-C warm-boots back to A>; Ctrl-] quits leaving the terminal exactly as
# it was; the headless run reaches the prompt. Red until M4 closes.
# Evidence: .git/openloop-evidence/cpm04.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm04
log=$(evidence_file cpm04.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"
ver=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml" | head -n 1)
[ -n "$ver" ] || fail "no version in Cargo.toml"

img=$REPO_DIR/fixtures/cpm04.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk (fixture for boot) failed"

# Headless: sign-on + prompt.
out=$(timeout 120 "$bin" boot --headless --until 'A>' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless boot exited $rc"
printf '%s\n' "$out" | grep -q '64K CP/M 2.2' || fail "no '64K CP/M 2.2' sign-on"
printf '%s\n' "$out" | grep -q "$ver" || fail "sign-on does not show the emulator version $ver"
printf '%s\n' "$out" | grep -q 'A>' || fail "no A> prompt"

# Headless with keys: DIR lists the tools, TYPE of a missing file says NO
# FILE, Ctrl-C warm-boots back to a second A>. Keys file per GOAL outcome 7:
# one event per line, delay in ms + text; empty text = Enter; ^C = Ctrl-C.
keys=$REPO_DIR/fixtures/cpm04-keys.txt
printf '100 DIR\n100 \n100 TYPE ZZZ.NNN\n100 \n100 ^C\n100 \n' >"$keys"
out=$(timeout 120 "$bin" boot --headless --keys "$keys" --until 'A>' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless boot (keys) exited $rc"
printf '%s\n' "$out" | grep -Eq 'A:[^>]*PIP' || fail "DIR does not list 'A: ... PIP ...' in CP/M format"
for tool in PIP ED ASM LOAD STAT DDT DUMP SUBMIT XSUB; do
	printf '%s\n' "$out" | grep -q "$tool" || fail "DIR output does not list $tool"
done
printf '%s\n' "$out" | grep -q 'NO FILE' || fail "TYPE of a missing file did not print 'NO FILE'"
[ "$(printf '%s\n' "$out" | grep -c 'A>')" -ge 2 ] || fail "Ctrl-C did not warm-boot back to a second A>"

# Ctrl-] under a pty: clean exit, terminal left exactly as it was (cursor
# visible, echo on) — stty -a before and after must be identical.
wrap=$REPO_DIR/fixtures/cpm04-wrap.sh
cat >"$wrap" <<EOF
#!/bin/sh
stty -a > "$REPO_DIR/fixtures/cpm04.stty.before"
"$bin" boot "$img"
stty -a > "$REPO_DIR/fixtures/cpm04.stty.after"
EOF
chmod +x "$wrap"
cap=$REPO_DIR/fixtures/cpm04-pty.txt
rm -f "$cap" "$REPO_DIR/fixtures/cpm04.stty.before" "$REPO_DIR/fixtures/cpm04.stty.after"
printf 'sleep 3.0\nsend \\x1d\nsleep 2.0\n' \
	| timeout 60 python3 "$REPO_DIR/checks/pty_drive.py" "$cap" 15 -- "$wrap" >>"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "Ctrl-] did not quit cleanly (pty drive rc $rc)"
grep -q '64K CP/M 2.2' "$cap" || fail "pty session showed no sign-on"
grep -q 'A>' "$cap" || fail "pty session showed no A> prompt"
if [ -f "$REPO_DIR/fixtures/cpm04.stty.before" ] && [ -f "$REPO_DIR/fixtures/cpm04.stty.after" ]; then
	cmp -s "$REPO_DIR/fixtures/cpm04.stty.before" "$REPO_DIR/fixtures/cpm04.stty.after" \
		|| fail "terminal not left as it was (stty differs after Ctrl-])"
else
	fail "pty session never reached the stty markers"
fi
pass