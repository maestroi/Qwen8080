#!/bin/sh
# sw04 — ACCEPTANCE M4 / GOAL outcome 4: the 4 MB hard disk, cross-checked
# against cpmtools. `i8080 mkdisk --hd work.img` writes a new 4,177,920-byte
# z80pack-hd image (128-byte sectors × 128 sectors × 255 tracks, 2K blocks,
# DSM 2039 / DRM 1023, no system tracks — GOAL "Facts about the target");
# `i8080 boot --cpu z80 work.img` (hd as A:, a second image of either kind
# as B:) shows the same one-line sign-on and A> as the 8" boot — the
# emulator loads CP/M itself, the disk has no system tracks; DIR at A> lists
# the Digital Research tools; STAT reports about 4 MB of space; `cpmls -f
# z80pack-hd work.img` lists exactly the same files as `i8080 disk ls`
# (cpmtools as the independent reader, REFERENCES.md); an image of any other
# size — on boot or on any disk command — gives the one-line error, exit 1,
# no panic. Verdicts are GOAL.md's own quotes, never this program's output.
# Red until M4 closes — `mkdisk --hd` does not exist yet; that redness is
# the measurement. cpmtools is fetched when missing (apt in CI; here it must
# already be on PATH). Evidence: .git/openloop-evidence/sw04.txt. Probe
# hooks: optional $1 product binary, Z_FIXTURES (lib.sh).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw04
log=$(evidence_file sw04.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

d=$(mktemp -d /tmp/opencode/sw04-XXXX)
hd=$d/hd.img
cpm=$d/cpm.img

# 1. The image: exact size, tools on it.
"$bin" mkdisk --hd "$hd" >>"$log" 2>&1 || fail "mkdisk --hd $hd failed (the flag does not exist yet)"
size=$(stat -c %s "$hd")
printf 'mkdisk --hd: %s bytes (GOAL: 4177920 = 128x128x255)\n' "$size" >>"$log"
[ "$size" -eq 4177920 ] || fail "hd image is $size bytes, want 4177920"
"$bin" mkdisk --force "$cpm" >>"$log" 2>&1 || fail "mkdisk $cpm failed"
lsout=$("$bin" disk ls "$hd" 2>&1)
printf 'disk ls hd.img:\n%s\n' "$lsout" >>"$log"
printf '%s\n' "$lsout" | grep -qx 'PIP.COM' \
	|| fail "disk ls on the hd image does not list PIP.COM"

# 2. Boot on the Z80: sign-on, A>, DIR lists the tools, STAT ~4 MB, B: works.
k=$d/keys
printf '100 DIR\n100 \n100 STAT\n100 \n100 DIR B:\n100 \n100 ^]\n' >"$k"
out=$(timeout 600 "$bin" boot --cpu z80 --headless --keys "$k" "$hd" "$cpm" 2>&1)
rc=$?
printf 'boot --cpu z80 hd.img cpm.img -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "boot on the hd image exited $rc"
printf '%s\n' "$out" | grep -q '64K CP/M' || fail "no one-line sign-on on the hd boot"
printf '%s\n' "$out" | grep -q 'A>' || fail "no A> prompt on the hd boot"
printf '%s\n' "$out" | grep -q 'PIP' || fail "DIR at A> does not list the Digital Research tools"
printf '%s\n' "$out" | grep -Eq 'Space: 4[01][0-9][0-9]k' \
	|| fail "STAT does not report about 4 MB of space (GOAL outcome 4)"
printf '%s\n' "$out" | grep -Eq 'B:.*PIP' \
	|| fail "DIR B: does not list the second image's files"

# 3. cpmtools parity — the independent reader lists exactly the same files.
if ! command -v cpmls >/dev/null 2>&1; then
	sudo -n apt-get install -y cpmtools >>"$log" 2>&1 || true
fi
command -v cpmls >/dev/null 2>&1 || fail "cpmls missing and not installable here (CI installs it)"
norm_names() {
	# cpmls prints a "N:" user header per user and lowercases names by
	# default; disk ls prints NAME.EXT as stored (uppercase — the gate's
	# own grep above requires it). GOAL's parity is "exactly the same
	# files": drop the headers, fold case, sort both lists.
	awk 'NF==1 { print $1; next } NF>=2 { print $1 "." $2; next }' |
		sed '/^$/d; /^[0-9][0-9]*:$/d' | tr '[:upper:]' '[:lower:]' | sort
}
for kind_img in "z80pack-hd:$hd" "ibm-3740:$cpm"; do
	kind=${kind_img%%:*}
	img=${kind_img#*:}
	cpmls -f "$kind" "$img" >"$d/cpmls-$kind.txt" 2>&1 ||
		fail "cpmls -f $kind $img failed: $(head -n 1 "$d/cpmls-$kind.txt")"
	"$bin" disk ls "$img" >"$d/ls-$kind.txt" 2>&1 ||
		fail "disk ls $img failed"
	norm_names <"$d/cpmls-$kind.txt" >"$d/norm-cpmls.txt"
	norm_names <"$d/ls-$kind.txt" >"$d/norm-ls.txt"
	if ! diff "$d/norm-cpmls.txt" "$d/norm-ls.txt" >"$d/diff-$kind.txt" 2>&1; then
		fail "cpmls -f $kind and disk ls list different files: $(head -n 5 "$d/diff-$kind.txt")"
	fi
done

# 4. Wrong size: one-line error, exit 1, no panic — on boot and on the disk
# commands (GOAL outcome 4 / ACCEPTANCE M4).
bad=$d/bad.img
dd if=/dev/zero of="$bad" bs=1000 count=1 status=none
for cmd in "disk ls $bad" "disk put $bad $d/cpm.img" "boot --cpu z80 --headless --keys $k $bad"; do
	err=$(timeout 60 $bin $cmd 2>&1)
	rc=$?
	printf '%s -> rc %s:\n%s\n' "$cmd" "$rc" "$err" >>"$log"
	[ "$rc" -eq 1 ] || fail "'$cmd' exited $rc on a wrong-size image, want 1"
	[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] \
		|| fail "'$cmd' printed $(printf '%s\n' "$err" | wc -l) lines on a wrong-size image, want exactly 1"
	printf '%s\n' "$err" | grep -qi panic && fail "'$cmd' panicked on a wrong-size image"
done
pass