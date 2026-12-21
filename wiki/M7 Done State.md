# M7 Done State

The Spectrum done state is gated by `checks/sp07.sh` (evidence
`.git/openloop-evidence/sp07.txt`).

- **verified** — `grep -i spectrum README.md TRY-IT.md` matches after the
  M7 docs commit 9965c10; before it, neither file mentioned the Spectrum
  and sp07 failed at clause 3 (our build / gate run, 2026-12-20).
- **verified** — `./checks/sp07.sh` → `sp07: PASS` rc 0, including all
  pre-existing gates sw01–sw07, cpm01–cpm08, m01–m13, z01–z08
  (gate log in `.git/openloop-evidence/sp07.txt`).
- **verified** (our build / gate run, 2026-12-20) — timed check
  `SECONDS=0; ./checks/sp07.sh; rc=$?; [ $rc -eq 0 ] && [ $SECONDS -lt 600 ]`:
  at HEAD (de-duplicated, 614b72f) rc 0 in 640s (FAIL, sw01 550s);
  after launching cpm09 behind sw01's top verify (056dd3f, its
  fresh-clone target is independent) rc 0 in 594s (PASS, sw01 504s),
  cpm01–cpm08 harvested from sw01's nested run. Margin is 6s, so
  host variance can flip it. At HEAD 0dd5934 a re-measured run hit
  exactly 600s (FAIL, sw01 510s); launching cpm01 behind sw01's top
  verify too (51ab7f6, assertions unchanged, cpm01 keeps its own
  ./verify.sh) gives rc 0 in 519s (sw01 411s; standalone sw01 277s,
  worktree repro 281s). One intermediate sp07 run failed at sw01
  (124s) under pool contention with m01/z07 — not reproduced on
  re-run, and the worktree-alone repro passed.
- **verified** — release proof is local only: release.yml parses, extracts
  the `## [version]` CHANGELOG section as notes, and
  `cargo build -q --release -p i8080-cli` prints `i8080 0.4.0`, the
  Cargo.toml version. No tag is created or pushed (merge-side).
- **verified** (our build, 2026-12-20) — the Spectrum goal's release bump
  moved Cargo.toml/Cargo.lock and the pins (`version.rs`,
  `z08_done_state.rs`, `cpm09_done.rs`, plus `checks/z08.sh`/`sw07.sh`)
  to 0.5.0 with a `## [0.5.0]` CHANGELOG section; the re-pinned tests
  failed first on the 0.4.0 manifest, then passed, and
  `./target/release/i8080 --version` prints `i8080 0.5.0`. No tag is
  created or pushed (merge-side).
- **verified** — `git status` is clean after sp07: fetched files live in
  gitignored `fixtures/`; F2 saves next to the loaded file, or as
  `snapshot.z80` in the cwd, which `/*.z80` in `.gitignore` keeps out of git
  (`git check-ignore -v snapshot.z80` → `.gitignore:28:/*.z80`).

- **verified** (our build / gate run, 2026-12-20) — `checks/m13.sh`'s tag pin
  (`git tag -l "v$ver"`) is retired in favour of the same local proof:
  `CHANGELOG.md` `## [$ver]`, release.yml parses via `yaml.safe_load`, and
  `cargo build -q --release -p i8080-cli` prints `$ver` via `--version`.
  The old clause kept the 0.5.0 bump open (`m13: FAIL: no git tag v0.5.0`)
  after `aefbdd4` landed it; no tag state was touched. Seen failing on a
  worktree with `## [0.5.0]` renamed to `## [9.9.9]`
  (`m13: FAIL: CHANGELOG.md has no section for 0.5.0` rc 1).

- **verified** (our build / gate run, 2026-12-21, commit f319657) — z05
  failed only inside sp07's parallel launch (rc=1, 141s; all other gates
  rc=0) because its tmux run's fixed 4s boot wait / 120s per-program
  polls fall behind under the sw01/m01/z07 worktree gates on 4 CPUs;
  z05 alone passes in 117s. Fix is scheduling only in `checks/sp07.sh`:
  z05 is removed from `launch_order` and launched after polling for
  sw01/m01/z07 `.rc` files (no gate, sub-gate or assertion dropped).
  `./checks/sp07.sh` → `sp07: PASS` rc=0 in 537s, `gate z05: rc=0
  elapsed=114s`.

- **verified** (our build / gate run, 2026-12-21, commit c49430c) — after
  e9a876d/814420e (Q/WZ/LDIR) the timed sp07 check failed at 641s with
  every gate rc=0 (sw01 392s, z07 384s, m01 313s): no product regression
  — `checks/m10.sh` PASS 21s and QA's z05 PASS 160s — the aggregate was
  the problem, because z05 (~163s) waited for all three heavy gates.
  Scheduling only in `checks/sp07.sh`: z05 now launches when the FIRST
  of sw01/m01/z07 `.rc` files appears (at most two heavies alongside),
  z07 launches before the pre-build wait, and the worktree pre-builds
  drop the redundant release phase. Timed check rc 0 in 551s, all gates
  rc=0 (z05 167s under two heavies); `./verify.sh` → OK.

Related: [[M5b F2 Snapshot Save]], [[Spectrum Graphics]].
