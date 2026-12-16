# Plan — Z80 software for the i8080 emulator (BBC BASIC, the 4 MB CP/M hard disk, HI-TECH C)

Plan order: walking skeleton (M1), early increments ([check] scripts + [devops] pipeline),
MVP — real Z80 software in the terminal (M2), deepen correctness and completeness
(M3–M6), polish and exact conformance (M7), release prep, then the release play (M8)
last. Item labels are the ACCEPTANCE.md milestone each item delivers — the plan and
ACCEPTANCE.md share one numbering (M1–M7); a rung on the way to a milestone that a later
item completes carries that milestone plus a letter (M2a, then the M2 that completes it);
checks/devops/ux increments carry no M label. The walking skeleton and the MVP are
ACCEPTANCE.md's first milestones, not work before them. Each `- [ ]` item is one milestone
a person can see or run, with the one shell command that proves it in `(check: ...)`; a
session works on its item until that check passes and may take several sessions.
`fix:` items are only ever filed for one failing or weak check after a milestone closed.

## 1. Walking skeleton — the whole product runs end to end, old behaviour intact (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline, before any MVP work


## 3. MVP — real Z80 software in the terminal (ACCEPTANCE M2)


## 4. Deepen correctness and completeness (ACCEPTANCE M3–M6)

- [!] M5a-4 rework the whole HI-TECH compile-and-run chain on the Z80 as ONE area fix — not in slices: the M5a area has already taken several fixes (M5a-1's `i8080-cli/src/disk.rs` HD word-map put, M5a-3's EX (SP),ix in the Z80 core) and NOTES records the chain still falling short (`C HELLO.C` runs to budget exhaustion without finishing, page zero drifts during the compile passes — word@6 read back as E8DC after $EXEC/CPP ran, unexplained — and no HELLO.COM is ever produced), so this milestone reworks both modules whole: `i8080-cli/src/disk.rs`'s HD put must land every dist file (C, CPP, P1, CGEN, OPTIM, ZAS, LINQ, $EXEC, CRTCPM.OBJ, LIBC.LIB, *.H, HELLO.C) guest-readably — correct directory entries, extent chains and arecord maps across the whole 4 MB image — and `i8080-cli/src/boot.rs` (with the Z80 core if the gap is there) must keep page 0's word@6 = EC06 intact for the entire $EXEC/CPP/P1/CGEN/OPTIM/ZAS/LINQ chain, so that a fresh `mkdisk --hd` image with the dist + `HELLO.C` put compiles `C HELLO.C` to completion (real banner `Hi-Tech Z80 C Compiler (CP/M-80) V3.09-22`, no "Not enough memory to run.") and `HELLO` at `A>` prints `hello, world`. (check: cargo build -q -p i8080-cli --release && d=$(mktemp -d) && hd=$d/hd.img && ./target/release/i8080 mkdisk --hd "$hd" && curl -fsSL https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz | tar -xz -C "$d" && cp "$d"/HI-TECH-Z80-C-master/dist/* "$d/" && mv "$d/C309-22.COM" "$d/C.COM" && printf 'main() { printf("hello, world\\n"); }\n' >"$d/HELLO.C" && ./target/release/i8080 disk put "$hd" "$d/C.COM" "$d/CPP.COM" "$d/P1.COM" "$d/CGEN.COM" "$d/OPTIM.COM" "$d/ZAS.COM" "$d/LINQ.COM" "$d/CRTCPM.OBJ" "$d/LIBC.LIB" "$d"/*.H "$d/HELLO.C" "$d/\$EXEC.COM" && k=$d/keys && printf '100 C HELLO.C\n100 \n100 HELLO\n100 \n' >"$k" && out=$(./target/release/i8080 boot --cpu z80 --headless --keys "$k" --until 'A>' "$hd" 2>&1) && printf '%s\n' "$out" | grep -q 'hello, world')
- [x] fix: GOAL.md's "Facts about the target" HI-TECH C file list omits `$EXEC.COM`, which the C309 driver needs — a person following the list verbatim ends at `Can't execute $EXEC` + `HELLO?` with no pointer to the missing file (found by the blind play of M7-1216-0038; the check fails today: `grep -c EXEC.COM GOAL.md` → 0); add `$EXEC.COM` to the enumerated dist files (check: grep -q 'EXEC.COM' GOAL.md)
- [x] [ux] re-check: `grep -q 'EXEC.COM' GOAL.md` passes and a fresh `mkdisk --hd` + `disk put` per the updated GOAL list compiles `C HELLO.C` to `hello, world` at a real terminal's `A>`

## 5. Polish and exact conformance (ACCEPTANCE M7)

- [x] M7 Done state — CI on push and pull request runs build, tests, clippy and fmt, installs cpmtools, downloads the HI-TECH C files from their source URL and runs GOAL outcomes 1–5 headless; a `v*` tag builds the linux x86_64 binary and publishes a GitHub Release with the CHANGELOG section as notes, the tag matching the Cargo.toml version, which moves to the next minor (0.4.0) with its CHANGELOG section; README gains a `i8080 basic` section (with BBC BASIC's licence and credit), a hard-disk section and a HI-TECH C section (where to download the compiler — the URLs, not the files; a first program). (check: ./checks/sw07.sh)

## 6. Release prep, then the release play (last item, after the last ACCEPTANCE milestone)

- [x] [devops] Release prep: README covers every user-facing feature of GOAL.md, CHANGELOG.md has this goal's section for a version newer than the last release, ARCHITECTURE.md and TRY-IT.md match the code (check: v=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n1) && test -n "$v" && grep -q "^## \[$v\]" CHANGELOG.md)
- [x] M8 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — runs `i8080 basic`, types the FOR/PRINT/NEXT program, `RUN`, `LIST`, `BYE`, makes the 4 MB disk with `mkdisk --hd` and boots it — and judges whether it is what such a person expects (no check: the play is the check)
- [ ] Release-tag rung rebuilt as ONE area — the whole release-tag state at once, not slices: NOTES records this area already took several items (the notes-only attempt, the session-placed `git tag v0.4.0` QA deleted as name-squatting on OpenLoop's merge-time tag, and two sessions that kept progress without meeting the check), and its diagnosis is settled — `checks/cpm09.sh`'s only red clause is the tag pin `git rev-parse -q --verify "refs/tags/v$ver"` at `checks/cpm09.sh:27` (`cpm09: FAIL: no tag v0.4.0`); every other clause is already green (Cargo.toml 0.4.0 == CHANGELOG `## [0.4.0]` per the M7 bump, release.yml linux x86_64 + README sections per sw07, fresh-clone verify + headless TST8080 per release prep). The behaviour the area must have is GOAL's "Done means" one voice — Cargo.toml version == CHANGELOG section == tag `v0.4.0`, gate `checks/cpm09.sh` green — with the tag placed by OpenLoop at the release merge and never by a session (LESSONS: never push a tag; a session-placed tag squats the merge-time name and is reverted), so this rung keeps every non-tag clause green, touches no git tag state, and when the merge lands the tag and greens cpm09, fixes whatever the gate then names. (check: ./checks/cpm09.sh)
- [ ] Release tag v0.4.0 matches the version — GOAL "Done means": the tag matches the Cargo.toml version, which moved to the next minor (0.4.0 at M7); cpm09's one-voice pin (Cargo.toml == CHANGELOG == tag) fails today on exactly the missing tag: `./checks/cpm09.sh` → `cpm09: FAIL: no tag v0.4.0` (tags v0.1.0–v0.3.0 exist; v0.3.0 sits on PR #5's merge — tags are placed by OpenLoop at merge, never by a session; the gate's CHANGELOG clause passes and its release.yml/README clauses are green via sw07). When the merge lands, the tag lands with it and this gate greens; if cpm09 then names anything else, fix what it names (check: ./checks/cpm09.sh)
