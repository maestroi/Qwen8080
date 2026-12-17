#!/bin/sh
# M11 (headless proxy): `i8080 games` opens the list (naming the game), Esc
# returns to the list, q quits, and the terminal is left exactly as found:
# in the same pty, `stty -a` before and after the session match, with echo
# and icanon restored. (The list moved from the bare `i8080` path to the
# `games` command when the bare path became CP/M-at-once.) Evidence:
# .git/openloop-evidence/m11.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m11
log=$(evidence_file m11.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1 || fail "cargo build --release failed (see $log)"
python3 "$REPO_DIR/checks/pty_drive.py" "$log" 45 -- bash --norc -i <<'ACTIONS'
sleep 0.5
send stty -a\n
sleep 0.7
send ./target/release/i8080 games\n
sleep 1.5
send \r
sleep 2.0
send \x1b
sleep 0.7
send q
sleep 0.7
send stty -a\n
sleep 0.7
send exit\n
sleep 0.3
ACTIONS
rc=$?
[ "$rc" -eq 0 ] || fail "pty session ended rc=$rc (1=child exit!=0, 2=timeout, 3=crash on signal); see $log"
python3 - "$log" <<'EOF'
import re
import sys

text = open(sys.argv[1], errors="replace").read()

# `i8080 games` must open the list, which names the game (GOAL.md): if the
# product just printed usage and exited, "invaders" is absent.
if "invaders" not in text:
    print("capture lacks the game list (no 'invaders' entry) — product did not open the list")
    sys.exit(1)

# collect the two `stty -a` outputs (before the session, after quitting)
outs = [b for b in text.split("stty -a") if "speed" in b and "baud" in b]
if len(outs) != 2:
    print(f"expected 2 stty outputs (before/after), found {len(outs)}")
    sys.exit(1)


def stty_out(block):
    lines = block.replace("\r", "\n").splitlines()
    out, started = [], False
    for line in lines:
        if not started and "speed" in line and "baud" in line:
            started = True
        if started:
            if "bash-" in line or "\x1b" in line:
                break
            out.append(line.strip())
    return out


before, after = stty_out(outs[0]), stty_out(outs[1])
if not before:
    print("could not parse the stty outputs")
    sys.exit(1)
if before != after:
    print("terminal settings differ before vs after the session")
    sys.exit(1)
tail = "\n".join(after)
bad = []
if re.search(r"-icanon\b", tail) or not re.search(r"(?<![-\w])icanon\b", tail):
    bad.append("icanon not on")
if re.search(r"-echo\b", tail) or not re.search(r"(?<![-\w])echo\b", tail):
    bad.append("echo not on")
if bad:
    print("; ".join(bad))
    sys.exit(1)
sys.exit(0)
EOF
rc2=$?
[ "$rc2" -eq 0 ] || fail "terminal not left as found after quitting (see $log)"
pass
