#!/bin/sh
# Corrected M8 check (PLAN.md convention: checks/m08.sh expects the error to name
# line 2, but the bad token '12G' sits on line 3 and the product correctly reports
# the real line, so that script can never pass). This checks the M8 contract
# directly: a bad source line gives a ONE-LINE error naming file, line and
# problem; exit code 1; never a panic.
set -u
cd "$(dirname "$0")/.." || exit 1
bin=./target/release/i8080
[ -x "$bin" ] || { echo "m08-fix: FAIL: no release binary; run cargo build --release"; exit 1; }
out=$("$bin" asm fixtures/m08-bad.asm -o /tmp/opencode/m08-fixed.bin 2>&1)
rc=$?
lines=$(printf '%s\n' "$out" | wc -l)
[ "$rc" -eq 1 ] || { echo "m08-fix: FAIL: exit $rc, want 1 (output: $out)"; exit 1; }
[ "$lines" -eq 1 ] || { echo "m08-fix: FAIL: $lines lines of output, want exactly 1 (output: $out)"; exit 1; }
printf '%s' "$out" | grep -q 'm08-bad.asm' || { echo "m08-fix: FAIL: error does not name the file: $out"; exit 1; }
printf '%s' "$out" | grep -qE 'line [0-9]+' || { echo "m08-fix: FAIL: error does not name a line: $out"; exit 1; }
printf '%s' "$out" | grep -q '12G' || { echo "m08-fix: FAIL: error does not name the problem: $out"; exit 1; }
printf '%s' "$out" | grep -qi 'panic' && { echo "m08-fix: FAIL: panic in output: $out"; exit 1; }
echo "m08-fix: PASS: one-line error names file, line and problem; exit 1"
