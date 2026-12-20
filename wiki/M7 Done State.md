# M7 Done State

The Spectrum done state is gated by `checks/sp07.sh` (evidence
`.git/openloop-evidence/sp07.txt`).

- **verified** — `grep -i spectrum README.md TRY-IT.md` matches after the
  M7 docs commit 9965c10; before it, neither file mentioned the Spectrum
  and sp07 failed at clause 3 (our build / gate run, 2026-12-20).
- **verified** — `./checks/sp07.sh` → `sp07: PASS` rc 0, including all
  pre-existing gates sw01–sw07, cpm01–cpm08, m01–m13, z01–z08
  (gate log in `.git/openloop-evidence/sp07.txt`).
- **verified** — release proof is local only: release.yml parses, extracts
  the `## [version]` CHANGELOG section as notes, and
  `cargo build -q --release -p i8080-cli` prints `i8080 0.4.0`, the
  Cargo.toml version. No tag is created or pushed (merge-side).
- **verified** — `git status` is clean after sp07: fetched files live in
  gitignored `fixtures/`; F2 saves next to the loaded file, or as
  `snapshot.z80` in the cwd, which `/*.z80` in `.gitignore` keeps out of git
  (`git check-ignore -v snapshot.z80` → `.gitignore:28:/*.z80`).

Related: [[M5b F2 Snapshot Save]], [[Spectrum Graphics]].
