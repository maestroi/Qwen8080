#!/bin/sh
# M9: games/<name>.asm builds into its .bin via the project's own assembler
# during the build; machine code is never committed (GOAL.md, ACCEPTANCE.md
# M9). Evidence: .git/openloop-evidence/m09.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m09
log=$(evidence_file m09.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "cargo build --release exited $rc (see $log)"
# game source is committed; its machine code is not
ls "$REPO_DIR"/games/*.asm >/dev/null 2>&1 || fail "no games/*.asm source"
if git -C "$REPO_DIR" ls-files | grep -qE '\.bin$'; then
	fail "machine code is committed: $(git -C "$REPO_DIR" ls-files | grep -E '\.bin$' | tr '\n' ' ')"
fi
# the build produced at least one non-empty .bin (build.rs -> i8080-asm)
n=$(find "$REPO_DIR/target/release/build" -name '*.bin' -size +0 2>/dev/null | wc -l)
[ "$n" -ge 1 ] || fail "no non-empty .bin produced by the build under target/release/build"
echo "build produced $n game .bin file(s); none committed" >>"$log"
pass
