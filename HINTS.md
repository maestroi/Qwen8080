# HINTS

## M7

(release-tag rung — senior-investigator findings for the current increment.
Investigated 2026-12-16 by running everything live; no source/test file was
changed.)

### 1. Root cause (with file:line)

The gate `checks/cpm09.sh` is red on exactly one clause — the merge-side tag
pin — because the `v0.4.0` tag does not exist yet:

- `checks/cpm09.sh:62` reads `ver` from `Cargo.toml:6` (`version = "0.4.0"`,
  matching `CHANGELOG.md:11` `## [0.4.0] - 2026-12-16` — one-voice state is
  correct on the file side).
- `checks/cpm09.sh:67-68` is the red clause:
  `git -C "$REPO_DIR" rev-parse -q --verify "refs/tags/v$ver" >/dev/null 2>&1 || note "no tag v$ver"`.
  `git tag -l` → `v0.1.0 v0.2.0 v0.3.0`; no `v0.4.0`.
- The missing prerequisite is the tag itself, which only OpenLoop's release
  merge places (LESSONS.md:30,38: never create/move/push a tag; a session-placed
  `git tag v0.4.0` squats the merge-time name and is reverted — QA deleted one
  previously). No code increment can supply it; NOTES attempts 16–18 closed
  every known Done-means clause gap (90e267c, 3639a3e), and the 17-test
  regression suite is green (re-run this session: `Ran 17 tests in 1.693s OK`).

Live confirmation (clean single run, this session): `./checks/cpm09.sh` →
rc 1, stdout exactly one line `cpm09: FAIL: no tag v0.4.0` and nothing else;
evidence
`.git/openloop-evidence/cpm09.txt` ends `verify: OK` (fresh-clone verify
green) and the headless TST8080 boot printed `CPU IS OPERATIONAL`; `git tag -l`
unchanged afterwards.

### 2. Exact change needed

**No edit to `checks/cpm09.sh` or `checks/test_cpm09.py` before the merge** —
the increment forbids notes-only/plan-only refiles, re-splitting and
weakening, and all known clause gaps are closed. The only required change is
tag state, which the session must NOT create; OpenLoop places it at the release
merge:

```sh
# OpenLoop's release-merge work (NOT a session action; shown as the exact change):
git tag v0.4.0 <release-merge-commit>   # commit whose Cargo.toml is 0.4.0
git push origin v0.4.0
```

After that merge, run `./checks/cpm09.sh`; predicted result: rc 0, `cpm09:
PASS`, zero FAIL lines — the pre-merge-shape regression test
(`checks/test_cpm09.py:394` `test_pre_merge_shape_names_exactly_the_tag_pin`)
pins that the tag pin is the ONLY defect in this shape, and
`test_every_clause_green_fixture_exits_zero` (`checks/test_cpm09.py:438`)
pins that an identical one-voice+tag fixture reaches rc 0. If the post-merge
gate names any defect, fix ONLY that defect: failing regression test in
`checks/test_cpm09.py` first, then the clause in `checks/cpm09.sh`, same
increment, strictly stronger — never re-split or re-weaken the gate.

### 3. Exact verification commands and expected output

Pre-merge (the session's whole action until the merge):

```sh
./checks/cpm09.sh          # expect: rc 1, stdout EXACTLY one line:
                           #   cpm09: FAIL: no tag v0.4.0
python3 checks/test_cpm09.py   # expect: Ran 17 tests ... OK
git tag -l                 # expect: v0.1.0 v0.2.0 v0.3.0 (untouched)
./verify.sh                # expect: ends "verify: OK"
```

Post-merge: `./checks/cpm09.sh` → rc 0, `cpm09: PASS`; then the rung's check
passes and nothing else is filed.

### 4. Pitfalls and dead ends (NOTES.md + LESSONS.md + this session)

- **Never run `./checks/cpm09.sh` concurrently with `python3 checks/test_cpm09.py`
  (or two gate runs at once).** `checks/cpm09.sh:132` hardcodes
  `fresh=/tmp/opencode/cpm09-fresh`; every run (real or fixture-driven via
  Z_REPO) `rm -rf`s and re-clones that same path. Observed live this session:
  a parallel suite run deleted the real gate's in-flight clone and the gate
  named a spurious second defect `cpm09: FAIL: fresh clone verify.sh failed`
  (rustc "couldn't create a temp dir" under the vanished tree). A clean
  sequential re-run named only the tag pin. Run them one at a time.
- Never `git tag v0.4.0` / push a tag — reverted as name-squatting; the gate
  reads tag state only (`test_gate_creates_no_tag_state`,
  `checks/test_cpm09.py:416`).
- Never re-weaken the check to `python3 checks/test_cpm09.py && ./verify.sh` —
  that proves the suite, not the tag; the three such refiles (02:34/03:04/
  05:21) were archived `- [x]` with the GOAL criterion unmet and are
  superseded by this item.
- Notes-only/plan-only attempts were reverted repeatedly (023210/024809/
  030208/031549/033017 plus the two 2026-12-16 attempts in NOTES.md lines
  10–11, 13: "kept only notes or plan edits, no code or test change"). Do not
  file progress that keeps no code/test change; pre-merge the only sanctioned
  code work is a Done-means clause gap closed TDD — and none is known left.
- Do not re-split the rung into slices; do not file prerequisite rungs (the
  tag is the only missing piece and needs no rung).
- No `MILESTONE-MET` while cpm09 is red by design (LESSONS.md:29).
- `target/release/i8080` / `~/.cargo/bin/i8080` can be stale — the gate's
  `ensure_release` (lib.sh) rebuilds from source; never trust a stale binary
  when diagnosing.
- Weakened-check trap: align any future clause to GOAL wording, not the
  product; prove a check can fail by breaking the product deliberately
  (LESSONS.md:33).
## T4 (from the web UI)
User ruling 2026-12-16: in `i8080 basic`, `*BYE` leaves the emulator and returns to the host shell (GOAL.md outcome 2 and the `i8080 basic` bullet), not to CP/M `A>`. Keep BBCBASIC.COM unmodified; the earlier wontfix rested on a GOAL.md line a session had rewritten.
