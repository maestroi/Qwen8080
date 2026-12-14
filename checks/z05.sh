#!/bin/sh
# z05 — ACCEPTANCE M5 (GOAL outcome 4): the real A> prompt on the Z80.
# GOAL.md's verdict: after `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM`
# and `i8080 boot --cpu z80 cpm.img`, typing ZEXDOC (and ZEXALL) at A> in a
# real terminal shows the M3/M4 screen (banner, 67 `  OK`, `Tests complete`,
# no ERROR) and returns to A>; CP/M itself (8080 code) boots unchanged.
# Typed one key at a time with pauses (T3's lesson), tmux pty harness.
# Red until M11 (boot --cpu + the Z80 core) closes.
# Optional $1: product binary override (probe hook). Fixtures: Z_FIXTURES.
# Evidence: .git/openloop-evidence/z05.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z05
log=$(evidence_file z05.txt)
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

img=$REPO_DIR/fixtures/z05.img
rm -f "$img"
"$bin" mkdisk --force "$img" >>"$log" 2>&1 || fail "mkdisk failed"
"$bin" disk put "$img" "$zex" "$zexall" >>"$log" 2>&1 || fail "disk put failed"

command -v tmux >/dev/null 2>&1 || fail "tmux not available"
tmux kill-session -t z05 2>/dev/null
tmux new-session -d -s z05 -x 100 -y 40 'exec bash' || fail "tmux session failed"
tmux send-keys -t z05 "$bin boot --cpu z80 $img" Enter
sleep 4
pane=$(tmux capture-pane -p -t z05)
if ! printf '%s\n' "$pane" | grep -q 'A>'; then
	tmux kill-session -t z05 2>/dev/null
	printf 'boot pane:\n%s\n' "$pane" >>"$log"
	fail "boot never reached A> (boot --cpu z80 not accepted?)"
fi

prompts=1
for prog in ZEXDOC ZEXALL; do
	printf '%s' "$prog" | fold -w1 | while IFS= read -r k || [ -n "$k" ]; do
		tmux send-keys -t z05 "$k"
		sleep 0.3
	done
	tmux send-keys -t z05 Enter
	i=0
	while [ "$i" -lt 120 ]; do
		pane=$(tmux capture-pane -p -S -300 -t z05)
		case "$pane" in
			*'Tests complete'*) break ;;
		esac
		sleep 1
		i=$((i + 1))
	done
	printf '--- %s pane (tail) ---\n%s\n' "$prog" \
		"$(printf '%s\n' "$pane" | tail -n 40)" >>"$log"
	printf '%s\n' "$pane" | grep -q 'Z80 instruction exerciser' \
		|| { tmux kill-session -t z05 2>/dev/null; fail "$prog: no banner"; }
	oks=$(printf '%s\n' "$pane" | grep -c '  OK')
	[ "$oks" -eq 67 ] \
		|| { tmux kill-session -t z05 2>/dev/null; fail "$prog: $oks '  OK' lines, want 67"; }
	printf '%s\n' "$pane" | grep -q 'Tests complete' \
		|| { tmux kill-session -t z05 2>/dev/null; fail "$prog: no 'Tests complete'"; }
	if printf '%s\n' "$pane" | grep -q 'ERROR \*\*\*\*'; then
		tmux kill-session -t z05 2>/dev/null
		fail "$prog: a group shows 'ERROR **** crc expected:'"
	fi
	bare=$(printf '%s\n' "$pane" | grep -c '^A> *$')
	[ "$bare" -ge $((prompts + 1)) ] \
		|| { tmux kill-session -t z05 2>/dev/null; fail "$prog: no return to A> (bare prompts: $bare)"; }
	prompts=$((prompts + 1))
done
tmux kill-session -t z05 2>/dev/null
pass
