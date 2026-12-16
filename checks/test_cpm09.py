#!/usr/bin/env python3
"""Tests for checks/cpm09.sh — the release-tag gate's collect-all defect
naming, the release-tag area's "Done means" requirement.

Ground truth: the gate's own clause set, exercised on deliberately-wrong
fixture repos through the Z_REPO probe hook in lib.sh (Z_FIXTURES
precedent) — never on the real repo's state, and no git tag is ever
created/moved/pushed here (LESSONS: never push a tag; a session-placed
v0.4.0 squats OpenLoop's merge-time name). The tests pin:
  * a fixture with five planted defects (version 0.4.1 with no matching
    CHANGELOG section and no tag, README missing Backspace + Ctrl-],
    ci.yml missing CPUTEST) names EVERY one of them in ONE run (rc 1) —
    the collect-all rework, so "fix only the defects it names" needs no
    hand extraction in the red state;
  * a one-voice-correct fixture (Cargo.toml 0.4.0 == CHANGELOG
    `## [0.4.0]` == tag v0.4.0, complete README/ci/release) names no
    version/README/CI defect at all — only the fixture's missing Rust
    source ("release build failed"), the fixture never fetching or booting;
  * the pre-merge shape (Cargo 0.4.0 == CHANGELOG `## [0.4.0]`, an older
    tag v0.3.0 exists, no v0.4.0) names exactly the tag pin and nothing
    else — DIRECTION: "the gate's only red clause is the tag pin";
  * running the gate on a tag-less fixture leaves the fixture's refs
    untouched — the gate reads tag state only, never creates it (the
    session never creates/moves/pushes tag state either; LESSONS: a
    session-placed v0.4.0 squats OpenLoop's merge-time name);
  * a one-voice fixture that also builds (stub i8080-cli bin whose
    mkdisk/disk put/boot clauses emit the sign-on and verdict lines,
    Z_FIXTURES TST8080.COM stub — no network) reaches the gate's
    `pass`: rc 0, `cpm09: PASS`, zero FAIL lines — GOAL "Done means"
    "exits 0 with every clause green", the half of the criterion the
    four rc-1 tests above never exercise;
  * a release.yml that publishes without the CHANGELOG section as notes
    is named (GOAL Done means: "publishes a GitHub Release with the
    CHANGELOG section as notes" — the gate's linux/x86_64 grep alone
    never pinned that half);
  * a ci.yml missing GOAL's push/pull_request trigger, build+tests,
    cpmtools install and HI-TECH C download is named for EVERY missing
    half in one run (GOAL Done means bullet 1; the gate's fmt/clippy and
    program-name greps alone never pinned them);
  * a ci.yml that keeps every pinned half but never runs the GOAL
    outcomes headless (no BBC BASIC / Z80 headless run) is named (GOAL
    Done means bullet 1: "runs outcomes 1-5 headless" — the gate's
    mkdisk/boot grep pins the fresh-image boot, not the outcome runs);
  * a README with the disk/keymap/file-transfer content but none of GOAL
    Done means bullet 3's sections — `i8080 basic` (with BBC BASIC's
    licence and credit), the hard disk, HI-TECH C (download URL + first
    program) — is named for EVERY missing half in one run;
  * a release.yml without the `v*` tag trigger is named (GOAL Done means
    bullet 2: "pushing a `v*` tag builds ..." — the linux/x86_64 and
    changelog greps alone never pinned the trigger);
  * a release.yml that builds and extracts the CHANGELOG notes but never
    publishes a GitHub Release is named (GOAL Done means bullet 2:
    "... publishes a GitHub Release with the CHANGELOG section as notes"
    — the trigger/notes/build-target greps alone never pinned the
    publishing act);
  * a ci.yml whose HI-TECH download names no source URL is named (GOAL
    Done means bullet 1: "... downloads the HI-TECH C files from their
    source URL" — the bare hi-tech grep alone never pinned the URL);
  * a release.yml that names only `linux` (no x86_64) is named (GOAL
    Done means bullet 2: "builds the linux x86_64 binary" — the
    disjunctive linux|x86_64 grep alone never pinned the x86_64 half);
  * a one-voice repo re-releasing an old version while a newer tag exists
    is named (GOAL Done means bullet 2: "... the Cargo.toml version,
    which moves to the next minor version" — the one-voice clause alone
    never pinned the bump; the gate reads tag state read-only);
  * a ci.yml that drops the Z80 exerciser runs is named for BOTH missing
    programs (GOAL Done means bullet 1: CI "runs outcomes 1-5 headless" —
    outcome 1 names "ZEXDOC and ZEXALL under --cpu z80"; the gate's four
    CP/M program greps alone never pinned them);
  * a one-voice repo whose version skips a minor (0.3.0 -> 0.5.0 with the
    latest other tag v0.3.0) is named (GOAL Done means bullet 2: "which
    moves to the next minor version" — the past-latest check alone never
    pinned *next*; the gate reads tag state read-only);
  * a ci.yml that keeps fmt but never runs clippy — and its mirror — is
    named (GOAL Done means bullet 1: "build, tests, clippy, fmt" — the
    gate's disjunctive `fmt|clippy` grep alone never pinned each tool);
   * a ci.yml that builds but never runs tests is named (GOAL Done means
     bullet 1: "build, tests" — the gate's disjunctive `verify.sh|cargo
     build|cargo test` grep alone never pinned the tests half);
   * a ci.yml whose only headless run is `basic --headless` is named (GOAL
     Done means bullet 1: "runs outcomes 1-5 headless" — outcomes 4-5 (the
     hard disk, HI-TECH C) run under `boot --cpu z80 --headless`; the gate's
     disjunctive `basic --headless|--cpu z80 --headless` grep alone never
     pinned that half);
   * a release.yml that never builds the binary is named (GOAL Done means
     bullet 2: "pushing a `v*` tag builds the linux x86_64 binary" — the
     publish/trigger/target greps alone never pinned the build act);
   * a release.yml that mentions CHANGELOG but publishes stub notes (no
     CHANGELOG.md read, no notes file) is named for both halves (GOAL Done
     means bullet 2: "publishes a GitHub Release with the CHANGELOG section
     as notes" — the gate's bare `changelog` word grep alone never pinned
     the notes source);
   * a README that mentions HI-TECH C in prose but has no section heading
     is named (GOAL Done means bullet 3: "README gains sections for ... the
     hard disk and HI-TECH C" — the bare hi-tech grep alone never pinned
     the section half the basic and hard-disk greps do);
   * a ci.yml that names cpmtools but never installs it is named (GOAL
     Done means bullet 1: "it installs cpmtools" — the bare `cpmtools`
     word grep alone never pinned the install act);
   * a release.yml naming x86_64 but never `linux` is named (GOAL Done
     means bullet 2: "builds the linux x86_64 binary" — the disjunctive
     `linux|x86_64` grep is subsumed by the x86_64 grep, so `linux` alone
     was never pinned);
   * a release.yml whose trigger fires on ANY tag while `v*` appears only
     in a comment is named (GOAL Done means bullet 2: "pushing a `v*` tag
     builds ..." — the separate `tags:` and `v*` greps never pinned the
     pattern as the tags trigger's own entry);
   * a ci.yml that boots the fresh image interactively (no `boot
     ...--headless` anywhere) is named (GOAL Done means bullet 1: "runs
     outcomes 1-5 headless" — the `mkdisk|boot` grep never pinned that
     the fresh-image boot itself runs headless; re-pinned into the
     CI_NO_OUTCOMES and CI_BASIC_ONLY expected sets in the same
     increment);
    * a ci.yml that keeps the Z80 exerciser runs but drops the `--cpu
      z80` flag is named for BOTH programs (GOAL outcome 1 names "ZEXDOC
      and ZEXALL under `--cpu z80`" — the gate's bare word greps never
      pinned the CPU half);
    * a release.yml that dumps the whole CHANGELOG as notes (no `## [`
      section extraction) is named (GOAL Done means bullet 2: "publishes
      a GitHub Release with the CHANGELOG SECTION as notes" — the
      CHANGELOG.md-read and notes-file greps never pinned the section
      half);
    * a release.yml that never reads Cargo.toml (no tag-vs-manifest
      check) is named (GOAL Done means bullet 2: "the tag matches the
      Cargo.toml version" — the one-voice clause pins the repo state,
      never that the workflow enforces the match at push time);
    * a ci.yml that keeps the Z80 exerciser runs under `--cpu z80` but
      never headless is named for BOTH programs (GOAL Done means bullet
      1: "runs outcomes 1-5 headless", outcome 1 naming "ZEXDOC and
      ZEXALL under `--cpu z80`" — the window clause pinned the CPU half,
      never the headless half);
    * a release.yml that mentions Cargo.toml in a comment but never reads
      a version from it is named (GOAL Done means bullet 2: "the tag
      matches the Cargo.toml version" — the bare word grep never pinned
      the version-read half of the tag-vs-manifest check);
    * a ci.yml naming clippy and fmt only in a comment is named for both
      (GOAL Done means bullet 1: "build, tests, clippy, fmt" — the bare
      word greps never pinned the run half);
    * a release.yml reading the manifest version against a hard-coded tag,
      never referencing the pushed tag, is named (GOAL Done means bullet 2:
      "the tag matches the Cargo.toml version" — the window clause pinned
      the version-read half, never the tag half);
    * a README whose BBC BASIC licence/credit or HI-TECH C download URL/
      first program live outside their sections is named for both halves
      (GOAL Done means bullet 3 — the bare word greps never pinned that
      the words sit inside the sections they belong to);
    * a release.yml reading the pushed tag and the manifest version but
      never COMPARING them is named (GOAL Done means bullet 2: "the tag
      matches the Cargo.toml version" — the window clause pinned the
      version-read half and the GITHUB_REF clause pinned the tag
      reference, never the comparison act);
    * a ci.yml downloading the HI-TECH C files but never running the
      outcome-5 compile (`C HELLO.C`) is named (GOAL Done means bullet 1:
      "runs outcomes 1-5 headless" with outcome 5 naming the HI-TECH C
      compile-and-run — the download greps pinned the download half);
    * a ci.yml whose only headless run is the Z80 boot (no `basic
      --headless`) is named (GOAL Done means bullet 1: "runs outcomes 1-5
      headless" — outcome 2 is the BBC BASIC headless run; the disjunctive
      `basic --headless|--cpu z80 --headless` grep is satisfied by the Z80
      branch alone, never pinning the BASIC half);
    * a ci.yml naming the cpmtools install only in a comment is named (GOAL
      Done means bullet 1: "it installs cpmtools" — the install-context grep
      matched a comment line, the fmt/clippy comment-mention precedent);
    * a ci.yml naming the HI-TECH C files and their source URL only in a
      comment is named for both halves (GOAL Done means bullet 1: "downloads
      the HI-TECH C files from their source URL" — the bare name and URL
      greps both matched comment lines);
    * the comment-mention class closed across the WHOLE ci.yml and
      release.yml blocks in ONE rework: every content grep now runs on the
      comment-stripped body, so a workflow naming the four CPU programs, the
      ZEXDOC/ZEXALL windows, the fresh-image boot, build/tests, the headless
      outcome runs, or any release.yml clause (publish, targets, build,
      notes source, section extraction, tag comparison, `v*` tags entry)
      only in a comment names every defect in one run (six fixtures:
      CI_PROG_COMMENT, CI_ZEX_COMMENT, CI_BOOT_COMMENT,
      CI_BUILD_TEST_COMMENT, CI_HEADLESS_COMMENT, REL_ALL_COMMENT).
    * the last GOAL Done-means bullet 1 gaps closed ("runs outcomes 1-5
      headless"): a ci.yml that never runs outcome 1's assembler
      (CI_NO_ASM), never runs outcome 4's DIR/STAT at A> (CI_NO_DIR_STAT),
      never runs outcome 5's 8080 half — `This CP/M program requires a
      Z80 CPU.` (CI_NO_8080_NEG) — and only boots a pre-made image without
      `mkdisk` (CI_BOOT_ONLY, the `mkdisk|boot` disjunction split one grep
      per half) is named for every missing half in one run.
    * the outcome CONTENT halves closed: a ci.yml that runs `basic
      --headless` but never types the FOR/PRINT/NEXT/RUN/LIST program,
      never greps the sign-on (`Version 5.00`, `R.T.Russell`) and never
      exits with `*BYE` (CI_NO_BASIC_OUTCOME); runs DIR/STAT but never
      checks the PIP listing or the ~4 MB space (CI_NO_DISK_CONTENT);
      compiles and runs the 8080 refusal but never checks the compiler
      banner, the `HI-TECH SOFTWARE` copyright or `hello, world`
      (CI_NO_HITECH_CONTENT); and runs headless without the `--keys` key
      file (outcome 6's named form, re-pinned into CI_NO_OUTCOMES) is
      named for every missing half in one run.
    * the outcome-5 ACT halves closed: a ci.yml that downloads, compiles,
      greps the output and runs the 8080 refusal but never puts HELLO.C on
      the hard disk (CI_NO_DISK_PUT — GOAL outcome 5: "HELLO.C ... is put
      on the hard disk with the compiler files") and one that keeps the
      refusal grep but never runs HELLO.COM by the 8080 (CI_NO_8080_RUN —
      "The same HELLO.COM run by the 8080 (`i8080 cpm HELLO.COM`) prints
      ...") is named for the missing act (the string greps pinned the
      compile act and the printed refusal, never the put and run acts —
      the CI_HITECH_NO_DOWNLOAD mirror; the CI_NO_GOAL/CI_NO_OUTCOMES/
      CI_NO_8080_NEG expected sets re-pinned to the larger defect sets);
    * the Ctrl-] quit of outcome 2 ("... and `Ctrl-]` quits from
      anywhere", Done means bullet 1: "runs outcomes 1-5 headless") — a
      ci.yml that runs every other outcome-2 half but never exercises the
      Ctrl-] quit (CI_NO_CTRLCLOSE) is named; the sign-on/program/*BYE
      greps pinned the other halves only (the real ci.yml's outcome-4
      step types `^]` in its keys);
    * the cpmls↔disk-ls parity comparison of outcome 4 ("`cpmls -f
      z80pack-hd work.img` ... lists the same files as `i8080 disk ls
      work.img`", Done means bullet 1) — a ci.yml that runs both listings
      but never compares them (CI_NO_PARITY) is named; the cpmls/z80pack-
      hd and disk ls greps pinned the acts, never the comparison (the
      real ci.yml diffs the two listings).

Run: python3 checks/test_cpm09.py  (stdlib unittest; no network)
"""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "checks" / "cpm09.sh"
FAIL_LINE = re.compile(r"^cpm09: FAIL: (.*)$", re.M)

README_BASE = """# Fixture
mkdisk cpm.img
boot cpm.img
Ctrl-C quits
Backspace deletes
Ctrl-] exits
disk put
"""

# GOAL Done means bullet 3's section halves, mirrored from the real README:
# an `i8080 basic` section with BBC BASIC's licence and credit, the hard disk,
# and HI-TECH C with its download URL and first program.
README_BULLET3 = """## BBC BASIC (i8080 basic)
licence and credit: R.T. Russell, zlib-style licence
## The 4 MB hard disk
## HI-TECH C
download the compiler from <https://github.com/agn453/HI-TECH-Z80-C>
A first program — HELLO.C prints hello, world
"""

README_OK = README_BASE + README_BULLET3

# README_OK minus bullet 3 — a README with the disk/keymap/file-transfer
# content but none of bullet 3's sections (the gate's mkdisk/boot/keymap/
# file-transfer greps alone never pinned them).
README_NO_BULLET3 = README_BASE

# CI_OK's GOAL outcome-3 run — the saved BASIC program surviving a restart:
# SAVE "SQUARES" and LOAD "SQUARES" on the image with `disk ls` listing
# SQUARES.BBC (GOAL outcome 3), mirroring the real ci.yml's z80-software
# outcome-3 step. Kept free of `basic --headless`/`boot` words so the derived
# fixtures' headless/boot defect sets stay exactly as pinned.
CI_PERSIST_RUN = ("      - run: printf '100 SAVE \"SQUARES\"\\n100 LOAD \"SQUARES\"\\n' "
                  "> fixtures/basic3.keys "
                  "&& i8080 disk ls fixtures/basic3.img | grep -qx SQUARES.BBC\n")

# CI_OK's remaining GOAL outcome halves, mirroring the real ci.yml's run
# lines: outcome 1's assembler (`ASM HELLO`), outcome 4's DIR/STAT at A>
# (the tools listing and the ~4 MB space — the keys line mirrors the real
# ci.yml's `^]` entry: outcome 2 names the Ctrl-] quit and Done means
# bullet 1's headless form proves outcomes 2-5), and outcome 5's 8080 half
# (`This CP/M program requires a Z80 CPU.`). Each kept free of the words the
# other clauses grep (`boot`, `--headless`, `--cpu z80`, `basic --headless`,
# `SAVE`/`LOAD`/`SQUARES`/`disk ls`, `mkdisk`, `C HELLO.C`) so the derived
# fixtures' defect sets stay exactly as pinned.
CI_ASM_RUN = "      - run: i8080 ASM HELLO\n"

CI_DISK_TOOLS_RUN = ("      - run: printf '100 DIR\\n100 STAT\\n100 ^]\\n' "
                     "> fixtures/hd4.keys\n")

# CI_OK's outcome-4 parity comparison — GOAL outcome 4: "`cpmls -f
# z80pack-hd work.img` (cpmtools) lists the same files as `i8080 disk ls
# work.img`"; the real ci.yml diffs the two listings (`diff cpmls4.txt
# ls4.txt`, two lines below its cpmls line). The cpmls/z80pack-hd clauses
# pinned the reader's invocation, never that the listings are compared.
# Kept free of every word the other clauses grep (the attempt-30
# discipline): the file names carry neither `cpmls` nor `disk ls` nor
# `z80pack-hd`, so no derived fixture's set shrinks.
CI_PARITY_RUN = "      - run: diff cpmtools.txt diskls.txt\n"

CI_8080_NEG_RUN = ("      - run: i8080 cpm fixtures/HELLO8080.COM "
                   "> hello8080.log && grep -q 'This CP/M program requires "
                   "a Z80 CPU.' hello8080.log\n")

# CI_OK's remaining GOAL outcome content halves, mirroring the real ci.yml's
# grep lines: outcome 2's sign-on/program/*BYE (the real ci.yml's outcome-2
# step types the FOR/PRINT/NEXT program, greps `Version 5.00` and
# `R.T.Russell`), outcome 4's DIR-lists-the-tools (PIP) and STAT-reports-
# ~4MB (Space: 4) content greps, and outcome 5's compiler banner and
# `hello, world` output greps. Each kept free of the words the OTHER clauses
# grep (`boot`, `--headless`, `--cpu z80`, `SAVE`/`LOAD`/`SQUARES`/`disk ls`,
# `mkdisk`, `C HELLO.C`, `ASM`, `DIR`, `STAT`, `cpmls`) so the derived
# fixtures' defect sets stay exactly as pinned — the one exception is the
# banner line's own `HI-TECH` (the hi-tech download greps match it
# case-insensitively), handled by reworking CI_HITECH_COMMENT to comment the
# banner line out too, re-pinning its set to the LARGER defect set.
CI_BASIC_OUTCOME_RUN = ("      - run: printf '100 10 FOR I=1 TO 3\\n100 \\n"
                        "100 20 PRINT I*I\\n100 \\n100 30 NEXT\\n100 \\n"
                        "100 RUN\\n100 \\n100 LIST\\n100 \\n100 *BYE\\n100 \\n' "
                        "> fixtures/basic2.keys && i8080 basic --keys "
                        "fixtures/basic2.keys | grep -q 'Version 5.00' "
                        "&& i8080 basic --keys fixtures/basic2.keys "
                        "| grep -q 'R.T.Russell'\n")

# CI_OK's outcome-2 output-value grep — the real ci.yml's "RUN prints three
# lines ending in 1, 4 and 9" check (`for v in 1 4 9; do ... grep -q "$v\$"`):
# the gate's program greps pinned the typed lines (FOR/RUN/LIST/*BYE), never
# the output values GOAL outcome 2 names. Kept free of every word the other
# clauses grep (the attempt-30 dead-end discipline) so the derived fixtures'
# defect sets stay exactly as pinned.
CI_BASIC_OUTPUT_RUN = ("      - run: for v in 1 4 9; do printf '%s\\n' \"$cr\" "
                       "| grep -q \"$v\\$\"; done\n")

CI_DISK_CONTENT_RUN = ("      - run: grep -q 'PIP' hd4.log "
                       "&& grep -Eq 'Space: 4[01][0-9][0-9]k' hd4.log\n")

CI_HITECH_CONTENT_RUN = ("      - run: grep -q 'Hi-Tech Z80 C Compiler "
                         "(CP/M-80) V3.09-22' hd5.log && grep -q 'HI-TECH "
                         "SOFTWARE' hd5.log && grep -q 'hello, world' "
                         "hd5.log\n")

# The two make/boot halves GOAL names per outcome (bullet 1 "runs outcomes
# 1-5 headless"): outcome 4's `i8080 mkdisk --hd work.img` (the 4 MB make —
# the bare `mkdisk` grep never pinned the --hd half) and outcome 1's "the 8"
# CP/M disk" boot run headless (the 8" form is `boot --headless`; the z80 HD
# form carries `--cpu z80` between the words, so the `boot.*--headless`
# grep is satisfied by the z80 line alone). Each kept free of every word the
# OTHER clauses grep (the attempt-30 discipline) so no derived fixture's set
# shrinks — the two clause-word exceptions (`mkdisk` in the A line,
# `boot`/`--headless`/`--keys` in the B line) are handled in the same
# increment: CI_BOOT_ONLY drops the A line too (its no-make intent),
# CI_BASIC_ONLY drops the B line (its basic-only-headless intent), and
# CI_BOOT_COMMENT/CI_HEADLESS_COMMENT comment the B line out (their
# comment-only intents).
CI_HD_MKDISK_RUN = "      - run: i8080 mkdisk --hd fixtures/hd4.img\n"
CI_8INCH_BOOT_RUN = ("      - run: i8080 boot --headless --keys keys8.img "
                     "fixtures/cpm8.img\n")

# The two outcome-5 ACTS GOAL names that the gate's string greps never
# pinned: "HELLO.C ... is put on the hard disk with the compiler files"
# (the real ci.yml's `disk put fixtures/hd4.img ... fixtures/HELLO.C` —
# the compile grep pinned the compile act, never the put) and "The same
# HELLO.COM run by the 8080 (`i8080 cpm HELLO.COM`)" (the real ci.yml's
# `i8080 cpm fixtures/HELLO8080.COM` line above the refusal grep — the
# refusal clause pinned the printed string, never the run; the
# CI_HITECH_NO_DOWNLOAD mirror: pin the act, not the word). The put
# mirror is kept free of every word the other clauses grep (the
# attempt-30 discipline); CI_HITECH_NO_RUN drops the keys line but keeps
# this line, whose own `disk put` + `HELLO.C` keeps the put window green.
CI_PUT_RUN = ("      - run: i8080 disk put fixtures/hd4.img fixtures/"
              "C.COM fixtures/HELLO.C\n")

CI_OK = """name: ci
on:
  push:
  pull_request:
jobs:
  t:
    steps:
      - run: ./verify.sh
      - run: cargo fmt --check && cargo clippy
      - run: TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM
      - run: sudo apt-get install -y cpmtools
      - run: cpmls -f z80pack-hd fixtures/hd4.img
@@PARITY@@
      - run: curl -fsSL -o hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz
      - run: printf '100 C HELLO.C' > fixtures/hd5.keys
      - run: i8080 disk put fixtures/hd4.img fixtures/C.COM fixtures/HELLO.C
@@OUTCOME_REST@@
      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM
      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM
      - run: mkdisk fixtures/cpm.img && boot cpm.img
      - run: i8080 mkdisk --hd fixtures/hd4.img
      - run: i8080 boot --headless --keys keys8.img fixtures/cpm8.img
      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img
@@PERSIST@@
""".replace("@@OUTCOME_REST@@", CI_ASM_RUN + CI_DISK_TOOLS_RUN + CI_8080_NEG_RUN
           + CI_BASIC_OUTCOME_RUN + CI_DISK_CONTENT_RUN + CI_HITECH_CONTENT_RUN
           + CI_BASIC_OUTPUT_RUN).replace("@@PERSIST@@", CI_PERSIST_RUN
           ).replace("@@PARITY@@", CI_PARITY_RUN)

# CI_OK minus the outcome 1 assembler run — a ci.yml that runs every other
# outcome but never the assembler (GOAL outcome 1 names "the assembler"; the
# real ci.yml's cpm-boot job runs `ASM HELLO`).
CI_NO_ASM = CI_OK.replace(CI_ASM_RUN, "")

# CI_OK's DIR/STAT run removed — a ci.yml that never runs DIR at A> or STAT
# for the ~4 MB space (GOAL outcome 4 names both).
CI_NO_DIR_STAT = CI_OK.replace(CI_DISK_TOOLS_RUN, "")

# CI_OK's 8080 negative run removed — a ci.yml that compiles HELLO.C but
# never runs it by the 8080 (GOAL outcome 5: "The same HELLO.COM run by the
# 8080 ... prints This CP/M program requires a Z80 CPU. instead").
CI_NO_8080_NEG = CI_OK.replace(CI_8080_NEG_RUN, "")

# CI_OK's fresh-image line reduced to `boot cpm.img` alone — a ci.yml that
# never MAKES an image (GOAL outcome 4: `i8080 mkdisk --hd work.img`; the
# gate's disjunctive `mkdisk|boot` grep was satisfied by the boot alone,
# the cargo build|--release split precedent). The A line drops with it (its
# `mkdisk` word would keep the bare mkdisk clause green — the no-make intent
# and its defect set stay intact; the 8" headless boot line stays, the
# fixture's point is the absent MAKE).
CI_BOOT_ONLY = CI_OK.replace(
    "      - run: mkdisk fixtures/cpm.img && boot cpm.img\n",
    "      - run: boot cpm.img\n").replace(
    CI_HD_MKDISK_RUN, "")

# CI_OK minus the 4 MB make half (`mkdisk --hd fixtures/hd4.img`) — a ci.yml
# that makes only the 8" image: GOAL outcome 4 names `i8080 mkdisk --hd
# work.img`; the bare `mkdisk` grep never pinned the --hd half (the cargo
# build|--release split precedent).
CI_NO_HD_MKDISK = CI_OK.replace(CI_HD_MKDISK_RUN, "")

# CI_OK minus the 8" headless boot (`boot --headless ... fixtures/cpm8.img`)
# — a ci.yml whose only headless boot is the z80 HD form
# (`boot --cpu z80 --headless`): GOAL outcome 1 names "the 8" CP/M disk" and
# bullet 1 runs the outcomes headless; the `boot.*--headless` grep is
# satisfied by the z80 form alone.
CI_NO_8INCH_BOOT = CI_OK.replace(CI_8INCH_BOOT_RUN, "")

# CI_OK's Ctrl-] keys entry removed — a ci.yml that runs DIR/STAT and every
# other outcome-2 half but never exercises the Ctrl-] quit (GOAL outcome 2:
# "... and `Ctrl-]` quits from anywhere", Done means bullet 1: "runs outcomes
# 1-5 headless" with outcome 6's headless form proving outcomes 2-5; the
# sign-on/program/*BYE greps pinned the other halves only — the real ci.yml's
# outcome-4 step types `^]` in its keys, the CI_NO_CTRLCLOSE mirror: pin the
# act, not the word).
CI_NO_CTRLCLOSE = CI_OK.replace("100 ^]\\n", "")

# CI_OK's parity comparison removed — a ci.yml that runs `cpmls -f
# z80pack-hd` and `disk ls` but never compares the two listings (GOAL
# outcome 4: "`cpmls -f z80pack-hd work.img` ... lists the same files as
# `i8080 disk ls work.img`"; the cpmls/z80pack-hd and disk ls greps pinned
# the acts, never the comparison — the real ci.yml diffs them, the
# CI_HITECH_NO_DOWNLOAD mirror: pin the act, not the word).
CI_NO_PARITY = CI_OK.replace(CI_PARITY_RUN, "")

# CI_OK's put act removed — a ci.yml that downloads the HI-TECH files,
# types `C HELLO.C`, greps the banner and `hello, world` and runs the 8080
# refusal but never puts HELLO.C on the hard disk (GOAL outcome 5: "HELLO.C
# ... is put on the hard disk with the compiler files"; the compile/output/
# refusal greps pinned those acts, never the put — the CI_HITECH_NO_DOWNLOAD
# mirror: pin the act, not the word).
CI_NO_DISK_PUT = CI_OK.replace(CI_PUT_RUN, "")

# CI_OK's 8080 refusal run reduced to the refusal grep alone — a ci.yml that
# keeps the printed-string check but never runs HELLO.COM by the 8080 (GOAL
# outcome 5: "The same HELLO.COM run by the 8080 (`i8080 cpm HELLO.COM`)
# prints ..."; the refusal clause pinned the string, never the run act).
CI_8080_RUN_LINE = ("      - run: grep -q 'This CP/M program requires "
                    "a Z80 CPU.' hello8080.log\n")
CI_NO_8080_RUN = CI_OK.replace(CI_8080_NEG_RUN, CI_8080_RUN_LINE)

# CI_OK's outcome-2 run removed — a ci.yml that runs `basic --headless` but
# never types the FOR/PRINT/NEXT program, never greps the sign-on
# (`Version 5.00`, `R.T.Russell`) and never exits with `*BYE` (GOAL outcome
# 2; the gate's `basic --headless` grep pinned the run act only).
CI_NO_BASIC_OUTCOME = CI_OK.replace(CI_BASIC_OUTCOME_RUN, "")

# CI_OK's outcome-2 program lines removed — a ci.yml that types FOR/RUN/LIST
# and exits *BYE but never types `20 PRINT I*I` or `30 NEXT` (GOAL outcome 2
# names both typed lines; the gate's FOR/RUN/LIST/*BYE greps pinned the other
# halves only — the FOR clause's own message claimed FOR/PRINT/NEXT while
# pinning FOR alone).
CI_NO_PROG_LINES = CI_OK.replace(
    "100 20 PRINT I*I\\n100 \\n100 30 NEXT\\n100 \\n", "100 REM hello\\n")

# CI_OK's outcome-2 output-value grep removed — a ci.yml that types the
# program but never checks "RUN prints three lines ending in 1, 4 and 9"
# (GOAL outcome 2; the gate's program greps pinned the typed lines, never
# the output values).
CI_NO_BASIC_OUTPUT = CI_OK.replace(CI_BASIC_OUTPUT_RUN, "")

# CI_OK's outcome-4 content greps removed — a ci.yml that runs DIR and STAT
# but never checks the listing for the Digital Research tools (PIP) or the
# ~4 MB space (Space: 4) (GOAL outcome 4; the gate's DIR/STAT run greps
# pinned the acts only).
CI_NO_DISK_CONTENT = CI_OK.replace(CI_DISK_CONTENT_RUN, "")

# CI_OK's outcome-5 content greps removed — a ci.yml that compiles HELLO.C
# and runs the 8080 refusal but never checks the compiler banner or the
# `hello, world` output (GOAL outcome 5; the compile/refusal greps pinned
# those acts only).
CI_NO_HITECH_CONTENT = CI_OK.replace(CI_HITECH_CONTENT_RUN, "")

# CI_OK's GOAL outcome-3 run removed — a ci.yml that runs every other outcome
# headless but never SAVEs/LOADs the saved program on a disk image and never
# lists it with `disk ls` (GOAL Done means bullet 1: "runs outcomes 1-5
# headless" with outcome 3 naming SAVE/LOAD/SQUARES.BBC; the gate's outcome
# greps pinned outcomes 1, 2, 4 and 5, never outcome 3).
CI_NO_PERSIST = CI_OK.replace(CI_PERSIST_RUN, "")

# CI_OK minus GOAL Done means bullet 1's trigger, build+tests, cpmtools and
# HI-TECH download steps (and the Z80 exerciser runs CI_OK carries, and the
# outcome-3 SAVE/LOAD persistence) — one fixture planting every missing half
# at once.
CI_NO_GOAL = """name: ci
jobs:
  t:
    steps:
      - run: cargo fmt --check && cargo clippy
      - run: TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM
      - run: mkdisk fixtures/cpm.img && boot cpm.img
      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img
"""

# CI_OK minus the headless-outcome run (and the outcome-3 SAVE/LOAD
# persistence) — a ci.yml that keeps the trigger,
# build+tests, fmt/clippy, cpmtools, the HI-TECH download and the Z80
# exerciser runs but never runs the GOAL outcomes headless (GOAL Done means
# bullet 1: "runs outcomes 1-5 headless"; the gate's mkdisk/boot grep pins
# the fresh-image boot, not the Z80 outcome runs).
CI_NO_OUTCOMES = """name: ci
on:
  push:
  pull_request:
jobs:
  t:
    steps:
      - run: ./verify.sh
      - run: cargo fmt --check && cargo clippy
      - run: TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM
      - run: sudo apt-get install -y cpmtools
      - run: curl -fsSL -o hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz
      - run: printf '100 C HELLO.C' > fixtures/hd5.keys
      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM
      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM
      - run: mkdisk fixtures/cpm.img && boot cpm.img
"""

# The tag-match step REL_OK carries (GOAL Done means bullet 2: "the tag
# matches the Cargo.toml version") — fixtures that must still enforce it keep
# it; REL_NO_TAG_MATCH removes it. The step COMPARES the two sides (the
# shape the real release.yml carries); REL_NO_COMPARE keeps the reads and
# drops only the comparison.
TAG_MATCH_STEP = ("      - name: Check tag matches Cargo.toml version\n"
                  "        run: |\n"
                  "          tag_ver=\"${GITHUB_REF_NAME#v}\"\n"
                  "          manifest_ver=\"$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p' Cargo.toml | head -1)\"\n"
                  "          if [ \"$tag_ver\" != \"$manifest_ver\" ]; then\n"
                  "            echo \"ERROR: tag does not match Cargo.toml version\" >&2\n"
                  "            exit 1\n"
                  "          fi\n")

REL_OK = """name: release
on:
  push:
    tags:
      - "v*"
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
    steps:
@@TAG_MATCH@@
      - name: Build release binary
        run: cargo build --release --locked -p i8080-cli
      - name: Publish GitHub Release with the CHANGELOG section as notes
        run: |
          awk 'index($0, "## [") == 1 { f = 1; next } f && /^## / { exit } f' CHANGELOG.md > release-notes.md
          gh release create "$GITHUB_REF_NAME" --notes-file release-notes.md
""".replace("@@TAG_MATCH@@", TAG_MATCH_STEP)

# The build step REL_OK carries (GOAL Done means bullet 2: "pushing a `v*`
# tag builds the linux x86_64 binary") — fixtures that must still build while
# defecting elsewhere keep it; REL_NO_BUILD removes it.
BUILD_STEP = ("      - name: Build release binary\n"
              "        run: cargo build --release --locked -p i8080-cli\n")

# REL_OK's build step without `--release` — a debug-only build passes the
# gate's disjunctive `cargo build|--release` grep (GOAL Done means bullet 2:
# "builds the linux x86_64 binary" — the release publishes the RELEASE binary;
# the disjunction never pinned the release half, the fmt/clippy split
# precedent).
REL_DEBUG_BUILD = REL_OK.replace(
    "cargo build --release --locked -p i8080-cli",
    "cargo build --locked -p i8080-cli")

# Publishes a release whose notes are NOT the CHANGELOG section — the half of
# GOAL's Done means ("publishes a GitHub Release with the CHANGELOG section
# as notes") the gate's linux/x86_64 grep alone never pinned.
REL_NO_NOTES = """name: release
on:
  push:
    tags:
      - "v*"
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
    steps:
      - name: Build release binary
        run: cargo build --release --locked -p i8080-cli
      - name: Publish GitHub Release
        run: gh release create "$GITHUB_REF_NAME" --notes "stub"
"""

# REL_OK minus the `v*` tag trigger — a release that never fires on a tag
# push (GOAL Done means bullet 2: "pushing a `v*` tag builds ...").
REL_NO_TRIGGER = """name: release
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
    steps:
      - name: Build release binary
        run: cargo build --release --locked -p i8080-cli
      - name: Publish GitHub Release with the CHANGELOG section as notes
        run: |
          awk 'index($0, "## [") == 1 { f = 1; next } f && /^## / { exit } f' CHANGELOG.md > release-notes.md
          gh release create "$GITHUB_REF_NAME" --notes-file release-notes.md
"""

# REL_OK whose tag trigger fires on ANY tag, not a `v*` tag — GOAL Done
# means bullet 2 says "pushing a `v*` tag builds ..."; the gate's bare
# `tags:` grep alone never pinned the `v*` half (a workflow with
# `tags: - "*"` fired every clause while the v* pattern was absent).
REL_TAGS_NO_V = REL_OK.replace('- "v*"', '- "*"')

# REL_TAGS_NO_V with a `v*` mention ONLY in a comment — the gate's separate
# `tags:` and `v*` greps both passed on that shape (the word v* was in the
# file) while the trigger fires on ANY tag (GOAL Done means bullet 2:
# "pushing a `v*` tag builds ..." — the `v*` pattern was never pinned as
# the tags trigger's own entry).
REL_TAGS_NO_V_MENTIONED = REL_TAGS_NO_V + "# only v* tags are released\n"

# REL_OK with every `linux` mention dropped (x86_64 stays) — GOAL Done
# means bullet 2: "builds the linux x86_64 binary"; the gate's disjunctive
# `linux|x86_64` grep is subsumed by the x86_64 grep below it, so the
# `linux` word was never independently pinned (an x86_64-only workflow
# passed both greps).
REL_NO_LINUX = REL_OK.replace("linux-x86_64:", "x86_64:")

# CI_OK's cpmtools install step replaced by a bare mention — GOAL Done
# means bullet 1: "it installs cpmtools"; the gate's bare `cpmtools` word
# grep alone never pinned the install act (a ci.yml naming cpmtools in a
# comment passed it).
CI_CPMTOOLS_NO_INSTALL = CI_OK.replace(
    "      - run: sudo apt-get install -y cpmtools\n",
    "      # cpmtools is the independent image reader\n")

# CI_OK's cpmtools USE line dropped — a ci.yml that installs cpmtools but
# never invokes it (GOAL Done means bullet 1: "it installs cpmtools ... and
# runs outcomes 1-5 headless" with outcome 4's independent reader
# `cpmls -f z80pack-hd work.img` listing the same files as `disk ls`; the
# gate's install-context grep pinned the install act, never that cpmtools
# is used at all — the mirror of CI_CPMTOOLS_NO_INSTALL).
CI_CPMTOOLS_NO_USE = CI_OK.replace(
    "      - run: cpmls -f z80pack-hd fixtures/hd4.img\n", "")

# REL_OK minus the publishing act — a release.yml that fires on the `v*`
# tag, builds the linux x86_64 binary and extracts the CHANGELOG notes but
# never publishes a GitHub Release (GOAL Done means bullet 2: "publishes a
# GitHub Release with the CHANGELOG section as notes"; the gate's
# linux/x86_64, changelog and tags: greps pin the build target, the notes
# source and the trigger, never that a release is published at all).
REL_NO_PUBLISH = """name: release
on:
  push:
    tags:
      - "v*"
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
    steps:
      - name: Build the linux x86_64 binary and extract the CHANGELOG notes
        run: |
          cargo build --release --locked -p i8080-cli
          awk 'index($0, "## [") == 1 { f = 1; next } f && /^## / { exit } f' CHANGELOG.md > release-notes.md
"""

# CI_OK whose HI-TECH download names no source URL — the word hi-tech is
# there (the gate's old `hi-tech` grep stays green) but no URL follows it
# (GOAL Done means bullet 1: "downloads the HI-TECH C files from their
# source URL").
CI_HITECH_NO_URL = CI_OK.replace(
    "curl -fsSL -o hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz",
    "curl -fsSL -o hi-tech.tar.gz https://example.invalid/files.tar.gz")

# CI_OK's HI-TECH download reduced to an echo of its source URL — the name
# and URL greps stay green (both words sit on the run line) but no download
# act (curl/wget) ever fetches the files (GOAL Done means bullet 1:
# "downloads the HI-TECH C files from their source URL"; the gate's name+URL
# greps pinned the words, never the act — the CI_CPMTOOLS_NO_USE mirror:
# pin the act, not the word). The echo line carries no curl/wget within the
# window's ±8 lines (neighbouring CI_OK run lines carry none either).
CI_HITECH_NO_DOWNLOAD = CI_OK.replace(
    "curl -fsSL -o hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz",
    "echo https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz")

# CI_OK's HI-TECH compile run removed — the download and its source URL stay
# green (the gate's download greps pin the download half) while outcome 5
# never runs (GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
# outcome 5 naming the HI-TECH C compile-and-run, `C HELLO.C`).
CI_HITECH_NO_RUN = CI_OK.replace(
    "      - run: printf '100 C HELLO.C' > fixtures/hd5.keys\n", "")

# CI_OK's headless line reduced to `boot --cpu z80 --headless` alone — a
# ci.yml whose only headless run is the Z80 boot, so the BBC BASIC outcome
# (outcome 2, `i8080 basic --headless`) never runs headless (GOAL Done means
# bullet 1: "runs outcomes 1-5 headless"; the gate's disjunctive
# `basic --headless|--cpu z80 --headless` grep is satisfied by the Z80
# branch alone, never pinning the BASIC half — the mirror of CI_BASIC_ONLY).
CI_Z80_ONLY = CI_OK.replace(
    "      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img\n",
    "      - run: i8080 boot --cpu z80 --headless --keys keys.txt hd.img\n")

# CI_OK's cpmtools install step replaced by a COMMENT naming the install —
# GOAL Done means bullet 1: "it installs cpmtools"; the gate's
# install-context grep `(apt|install)[^#]*cpmtools|cpmtools[^#]*install`
# matches a comment line too, so the run half was never pinned (the
# fmt/clippy comment-mention precedent shape).
CI_CPMTOOLS_COMMENT = CI_OK.replace(
    "      - run: sudo apt-get install -y cpmtools\n",
    "      # TODO: sudo apt-get install -y cpmtools\n")

# CI_OK's HI-TECH download step replaced by a COMMENT naming the files and
# their source URL — GOAL Done means bullet 1: "downloads the HI-TECH C
# files from their source URL"; the gate's bare name grep and URL grep both
# match comment lines, so a comment-only mention passed both (same
# comment-mention class, named for both halves in one run). The banner
# line's `HI-TECH` would keep the name grep green on the stripped body, so
# the fixture comments the banner line out too — its expected set grows to
# the LARGER defect set (download + URL + banner + copyright + hello-world)
# in the same increment, never looser.
CI_HITECH_COMMENT = CI_OK.replace(
    "      - run: curl -fsSL -o hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz\n",
    "      # download the HI-TECH C files from https://github.com/agn453/HI-TECH-Z80-C\n").replace(
    CI_HITECH_CONTENT_RUN,
    "      # check the compiler sign-on and the hello, world output\n")

# The comment-mention class closed across the WHOLE ci.yml block in ONE
# rework (the fmt/clippy/cpmtools/HI-TECH/C-HELLO clause-by-clause precedents
# finished): every remaining content grep runs on the comment-stripped body,
# so a ci.yml naming a clause word only in a comment names that defect.
# One fixture per clause family, each the comment-only mirror of a CI_OK run
# line — before the rework all five slipped through on their comment lines.
CI_PROG_COMMENT = CI_OK.replace(
    "      - run: TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM\n",
    "      # TODO: run TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM\n")

CI_ZEX_COMMENT = CI_OK.replace(
    "      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM\n"
    "      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM\n",
    "      # TODO: run ZEXDOC.COM and ZEXALL.COM under --cpu z80 --headless\n")

CI_BOOT_COMMENT = CI_OK.replace(
    "      - run: mkdisk fixtures/cpm.img && boot cpm.img\n",
    "      # TODO: mkdisk fixtures/cpm.img && boot cpm.img\n").replace(
    "      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img\n",
    "      # TODO: i8080 basic --headless && i8080 boot --cpu z80 --headless\n").replace(
    CI_HD_MKDISK_RUN, "      # TODO: i8080 mkdisk --hd fixtures/hd4.img\n").replace(
    CI_8INCH_BOOT_RUN, "      # TODO: i8080 boot --headless fixtures/cpm8.img\n")

CI_BUILD_TEST_COMMENT = CI_OK.replace(
    "      - run: ./verify.sh\n",
    "      # TODO: ./verify.sh && cargo test\n")

CI_HEADLESS_COMMENT = CI_OK.replace(
    "      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img\n",
    "      # TODO: i8080 basic --headless && i8080 boot --cpu z80 --headless\n").replace(
    CI_8INCH_BOOT_RUN, "      # TODO: i8080 boot --headless fixtures/cpm8.img\n")

# REL_OK with EVERY release.yml clause content comment-only — the release
# block's greps (publish, linux, x86_64, build, changelog, CHANGELOG.md,
# notes-file, section extraction, Cargo.toml window, GITHUB_REF, comparison,
# tags entry) all ran on the raw file, so a comment naming them passed. The
# job is renamed `build` so the `linux-x86_64` job name carries neither word
# outside comments; the `tags:` line stays real (only its `v*` entry is a
# comment — the REL_TAGS_NO_V_MENTIONED shape).
REL_ALL_COMMENT = """name: release
on:
  push:
    tags:
      # - "v*"
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      # - name: Check tag matches Cargo.toml version
      #   run: |
      #     tag_ver="${GITHUB_REF_NAME#v}"
      #     manifest_ver="$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\\([^"]*\\)".*/\\1/p' Cargo.toml | head -1)"
      #     if [ "$tag_ver" != "$manifest_ver" ]; then exit 1; fi
      # - name: Build release binary
      #   run: cargo build --release --locked -p i8080-cli
      # - name: Publish GitHub Release with the CHANGELOG section as notes
      #   run: |
      #     awk 'index($0, "## [") == 1 { f = 1; next } f && /^## / { exit } f' CHANGELOG.md > release-notes.md
      #     gh release create "$GITHUB_REF_NAME" --notes-file release-notes.md
"""

# REL_OK minus every x86_64 mention — the job is named `linux` only, so the
# gate's disjunctive `linux|x86_64` grep stays green while GOAL's "builds
# the linux x86_64 binary" half (the x86_64 target) is unpinned.
REL_NO_X86 = REL_OK.replace("linux-x86_64:", "linux:")

# CI_OK minus the Z80 exerciser runs — GOAL outcome 1 names "ZEXDOC and
# ZEXALL under `--cpu z80`" and Done means bullet 1 has CI run outcomes
# 1-5 headless; the gate's four CP/M program greps (TST8080/8080EXM/
# CPUTEST/8080PRE) alone never pinned them (mirrors the real ci.yml's
# z80-exercisers job).
CI_ZEX_RUNS = ("      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 "
               "fixtures/ZEXDOC.COM\n"
               "      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 "
               "fixtures/ZEXALL.COM\n")
CI_NO_ZEX = CI_OK.replace(CI_ZEX_RUNS, "")

# CI_OK minus the clippy step — a ci.yml that keeps fmt and every other
# pinned half but never runs clippy (GOAL Done means bullet 1: "build,
# tests, clippy, fmt" — the gate's disjunctive `fmt|clippy` grep alone
# never pinned each tool; a fmt-only ci.yml passed it).
CI_NO_CLIPPY = CI_OK.replace("cargo fmt --check && cargo clippy",
                             "cargo fmt --check")

# CI_OK minus the fmt step — the mirror: clippy present, fmt absent.
CI_NO_FMT = CI_OK.replace("cargo fmt --check && cargo clippy", "cargo clippy")

# CI_OK's verify step replaced by a bare build — a ci.yml that builds but
# never runs tests (GOAL Done means bullet 1: "build, tests" — the gate's
# disjunctive `verify.sh|cargo build|cargo test` grep alone never pinned
# the tests half; a build-only ci.yml passed it).
CI_BUILD_ONLY = CI_OK.replace("      - run: ./verify.sh\n",
                              "      - run: cargo build --release --locked -p i8080-cli\n")

# CI_OK's headless line reduced to `basic --headless` alone — a ci.yml whose
# only headless run is the BASIC one, so outcomes 4-5 (the hard disk, HI-TECH
# C — run under `boot --cpu z80 --headless`) never run headless (GOAL Done
# means bullet 1: "runs outcomes 1-5 headless"; the gate's disjunctive
# `basic --headless|--cpu z80 --headless` grep alone never pinned that half).
CI_BASIC_ONLY = CI_OK.replace(
    "      - run: i8080 basic --headless --keys keys.txt && i8080 boot --cpu z80 --headless --keys keys.txt hd.img\n",
    "      - run: i8080 basic --headless --keys keys.txt\n").replace(
    CI_8INCH_BOOT_RUN, "")

# CI_OK's Z80 exerciser runs kept but moved to the end WITHOUT --cpu z80 —
# GOAL outcome 1 names "ZEXDOC and ZEXALL under `--cpu z80`"; the gate's bare
# word greps never pinned the CPU half (a ci.yml running the exercisers on any
# CPU passed them, though the gate's own FAIL message says "--cpu z80"). The
# runs sit after the last `--cpu z80` line, so no window after a mention finds
# the flag.
CI_ZEX_NO_CPU = (CI_OK.replace(CI_ZEX_RUNS, "") +
                 "      - run: timeout 900 ./target/release/i8080 cpm "
                 "fixtures/ZEXDOC.COM\n"
                 "      - run: timeout 900 ./target/release/i8080 cpm "
                 "fixtures/ZEXALL.COM\n")

# CI_OK's Z80 exerciser runs kept under `--cpu z80` but moved to the end
# with no headless run in their window — GOAL Done means bullet 1: "runs
# outcomes 1-5 headless", outcome 1 naming "ZEXDOC and ZEXALL under
# `--cpu z80`"; the gate's window clause pinned the CPU half, never the
# headless half (a ci.yml running the exercisers interactively passed).
CI_ZEX_NO_HEADLESS = (CI_OK.replace(CI_ZEX_RUNS, "") +
                      "      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 "
                      "fixtures/ZEXDOC.COM\n"
                      "      - run: timeout 900 ./target/release/i8080 cpm --cpu z80 "
                      "fixtures/ZEXALL.COM\n")

# REL_OK whose notes step dumps the WHOLE CHANGELOG instead of extracting the
# version's section — GOAL Done means bullet 2: "publishes a GitHub Release
# with the CHANGELOG SECTION as notes"; the CHANGELOG.md-read and notes-file
# greps never pinned the section half (a whole-file dump passed them).
REL_ALL_CHANGELOG = REL_OK.replace(
    "awk 'index($0, \"## [\") == 1 { f = 1; next } f && /^## / { exit } f' "
    "CHANGELOG.md > release-notes.md",
    "cat CHANGELOG.md > release-notes.md")

# REL_OK minus the tag-match step — GOAL Done means bullet 2: "... the tag
# matches the Cargo.toml version"; the gate's one-voice clause pins the repo
# state at gate time, never that the workflow enforces the match at push time
# (a release.yml publishing any tag without checking passed).
REL_NO_TAG_MATCH = REL_OK.replace(TAG_MATCH_STEP, "")

# REL_OK whose only Cargo.toml link is a comment — GOAL Done means bullet
# 2: "the tag matches the Cargo.toml version"; the gate's bare `Cargo.toml`
# word grep never pinned the version-read half (a workflow mentioning
# Cargo.toml in a comment but never reading a version from it passed).
REL_CARGO_MENTION_ONLY = REL_OK.replace(
    TAG_MATCH_STEP, "      # bump Cargo.toml on each release\n")

# REL_OK minus the build step — a release.yml that publishes with the
# CHANGELOG notes but never builds the binary (GOAL Done means bullet 2:
# "pushing a `v*` tag builds the linux x86_64 binary ..." — the
# publish/trigger/target greps alone never pinned the build act).
REL_NO_BUILD = REL_OK.replace(BUILD_STEP, "")

# REL_OK whose only CHANGELOG link is a step name: it publishes stub notes
# with no CHANGELOG.md read and no notes file (GOAL Done means bullet 2:
# "publishes a GitHub Release with the CHANGELOG section as notes" — the
# gate's bare `changelog` word grep alone never pinned the notes source).
REL_CHANGELOG_MENTION = """name: release
on:
  push:
    tags:
      - "v*"
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
    steps:
      - name: Build release binary
        run: cargo build --release --locked -p i8080-cli
      - name: Publish GitHub Release with CHANGELOG notes
        run: gh release create "$GITHUB_REF_NAME" --notes "stub"
"""

# README_OK with the HI-TECH C section heading removed — the prose, download
# URL and first program stay, so the bare hi-tech/URL/HELLO greps stay green
# while GOAL Done means bullet 3's "README gains sections for ... the hard
# disk and HI-TECH C" section half is unpinned (the basic and hard-disk
# greps pin headings; the hi-tech grep never did).
README_BODY_HITECH = README_OK.replace("## HI-TECH C\n", "")

# CI_OK's fmt/clippy run line replaced by a comment — a ci.yml naming both
# tools only in a comment (GOAL Done means bullet 1: "build, tests, clippy,
# fmt"; the gate's bare word greps never pinned the run half — the cpmtools
# comment-mention precedent shape).
CI_LINT_MENTION_ONLY = CI_OK.replace(
    "      - run: cargo fmt --check && cargo clippy\n",
    "      # TODO: cargo fmt --check && cargo clippy\n")

# REL_OK whose tag-match step reads the manifest version against a HARD-CODED
# tag and whose publish step publishes a hard-coded tag — the workflow never
# references the pushed tag (GITHUB_REF / github.ref) anywhere, so it cannot
# compare the two (GOAL Done means bullet 2: "the tag matches the Cargo.toml
# version" — the window clause pinned the version-read half, never that the
# tag half is referenced at all).
REL_NO_TAG_REF = (REL_OK
                  .replace('tag_ver="${GITHUB_REF_NAME#v}"', 'tag_ver="0.4.0"')
                  .replace('gh release create "$GITHUB_REF_NAME"',
                           'gh release create "v0.4.0"'))

# REL_OK's tag-match step without the COMPARISON — the workflow reads the
# pushed tag and the manifest version but never compares them (both
# reference greps stay green), so a mismatched tag still publishes (GOAL
# Done means bullet 2: "the tag matches the Cargo.toml version" — the
# window clause pinned the version-read half and the GITHUB_REF clause
# pinned the tag reference, never that the two are compared).
REL_NO_COMPARE = REL_OK.replace(
    '          if [ "$tag_ver" != "$manifest_ver" ]; then\n'
    '            echo "ERROR: tag does not match Cargo.toml version" >&2\n'
    '            exit 1\n'
    '          fi\n', "")

# README_OK's basic-section licence/credit line moved to an Appendix section
# — the words exist in the README (the bare greps stay green) but not inside
# the `i8080 basic` section (GOAL Done means bullet 3: "sections for `i8080
# basic` (with BBC BASIC's licence and credit)" — the licence and credit
# belong to that section).
README_LICENCE_ELSEWHERE = README_OK.replace(
    "licence and credit: R.T. Russell, zlib-style licence\n", "") + (
    "\n## Appendix\nlicence and credit: see LICENSES.md\n")

# README_OK's HI-TECH download URL + first program moved to an Appendix
# section — the words exist in the README (the bare greps stay green) but not
# inside the HI-TECH C section (GOAL Done means bullet 3: "sections for ...
# HI-TECH C (where to download the compiler, not the files; a first
# program)" — the URL and first program belong to that section).
README_HITECH_ELSEWHERE = README_OK.replace(
    "download the compiler from <https://github.com/agn453/HI-TECH-Z80-C>\n"
    "A first program — HELLO.C prints hello, world\n", "") + (
    "\n## Appendix\nHI-TECH C download: <https://github.com/agn453/"
    "HI-TECH-Z80-C>, first program HELLO.C\n")

# A fixture that also builds: mirrors the real repo's virtual-workspace
# shape (root Cargo.toml carries the version the gate's sed reads) with a
# stub i8080-cli bin standing in for the emulator — mkdisk writes an image,
# disk put appends the source file, boot prints the sign-on and verdict
# lines the gate greps for, so every clause is satisfiable and the gate can
# reach its `pass` (exit 0) on a fully green fixture.
STUB_CLI = """[package]
name = "i8080-cli"
version.workspace = true
edition.workspace = true
"""

STUB_MAIN = r"""fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mkdisk") => {
            if let Some(img) = args.get(1) {
                std::fs::write(img, b"stub disk\n").expect("write image");
            }
        }
        Some("disk") if args.get(1).map(String::as_str) == Some("put") => {
            if let (Some(img), Some(src)) = (args.get(2), args.get(3)) {
                use std::io::Write;
                let data = std::fs::read(src).unwrap_or_default();
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(img) {
                    let _ = f.write_all(&data);
                }
            }
        }
        Some("boot") => {
            println!("64K CP/M 2.2");
            println!("CPU IS OPERATIONAL");
        }
        _ => {}
    }
}
"""


def make_repo(root: Path, version: str, changelog: str, readme: str,
              ci: str, rel: str, tag) -> None:
    (root / ".github" / "workflows").mkdir(parents=True)
    (root / "Cargo.toml").write_text(
        '[package]\nname = "cpm09-fixture"\nversion = "%s"\n' % version)
    (root / "CHANGELOG.md").write_text(changelog)
    (root / "README.md").write_text(readme)
    (root / ".github" / "workflows" / "ci.yml").write_text(ci)
    (root / ".github" / "workflows" / "release.yml").write_text(rel)
    verify = root / "verify.sh"
    verify.write_text("#!/bin/sh\nexit 0\n")
    verify.chmod(0o755)
    git = ["git", "-C", str(root)]
    for args in (["init", "-q"], ["config", "user.email", "fixture@local"],
                 ["config", "user.name", "fixture"], ["add", "-A"],
                 ["commit", "-qm", "fixture"]):
        subprocess.run(git + args, check=True, capture_output=True)
    if tag:
        subprocess.run(git + ["tag", tag], check=True, capture_output=True)


def make_green_repo(root: Path) -> None:
    """A one-voice fixture that also builds: workspace root at 0.4.0 with a
    stub i8080-cli bin (every gate clause satisfiable) and tag v0.4.0."""
    (root / ".github" / "workflows").mkdir(parents=True)
    (root / "i8080-cli" / "src" / "bin").mkdir(parents=True)
    (root / "Cargo.toml").write_text(
        '[workspace]\nresolver = "2"\nmembers = ["i8080-cli"]\n\n'
        '[workspace.package]\nversion = "0.4.0"\nedition = "2021"\n')
    (root / "i8080-cli" / "Cargo.toml").write_text(STUB_CLI)
    (root / "i8080-cli" / "src" / "bin" / "i8080.rs").write_text(STUB_MAIN)
    (root / "CHANGELOG.md").write_text(
        "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n")
    (root / "README.md").write_text(README_OK)
    (root / ".github" / "workflows" / "ci.yml").write_text(CI_OK)
    (root / ".github" / "workflows" / "release.yml").write_text(REL_OK)
    verify = root / "verify.sh"
    verify.write_text("#!/bin/sh\nexit 0\n")
    verify.chmod(0o755)
    git = ["git", "-C", str(root)]
    for args in (["init", "-q"], ["config", "user.email", "fixture@local"],
                 ["config", "user.name", "fixture"], ["add", "-A"],
                 ["commit", "-qm", "fixture"]):
        subprocess.run(git + args, check=True, capture_output=True)
    subprocess.run(git + ["tag", "v0.4.0"], check=True, capture_output=True)


def run_gate(root: Path, fixtures: Path = None) -> subprocess.CompletedProcess:
    env = dict(os.environ, Z_REPO=str(root))
    if fixtures is not None:
        env["Z_FIXTURES"] = str(fixtures)
    return subprocess.run(["sh", str(GATE)], env=env,
                          capture_output=True, text=True, timeout=600)


class Cpm09GateTest(unittest.TestCase):
    def test_names_every_planted_defect_in_one_run(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.1",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK.replace("Backspace deletes\n", "")
                         .replace("Ctrl-] exits\n", ""),
                CI_OK.replace(" CPUTEST.COM", ""),
                REL_OK, None)
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "CHANGELOG has no section for 0.4.1",
                "no tag v0.4.1",
                "README key map has no Backspace",
                "README key map has no Ctrl-]",
                "ci.yml does not run CPUTEST",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)
            self.assertNotIn("no tag v0.4.0", named)

    def test_one_voice_correct_fixture_names_no_clause_defect(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {"release build failed"}, out.stdout)

    def test_pre_merge_shape_names_exactly_the_tag_pin(self):
        # The real repo's shape until OpenLoop's release merge places
        # v0.4.0: Cargo 0.4.0 == CHANGELOG `## [0.4.0]`, an older tag
        # (v0.3.0) exists, no v0.4.0. The gate's only clause defect must
        # be the tag pin (plus the fixture's own missing Rust source) —
        # DIRECTION: the gate's only red clause is the tag pin, and it
        # stays red by design; no other clause may fire in this state.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.3.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "no tag v0.4.0",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_gate_creates_no_tag_state(self):
        # LESSONS: never push a tag; a session-placed v0.4.0 squats the
        # merge-time name and is reverted. The gate must read tag state
        # only: running it on a tag-less fixture leaves that repo's refs
        # untouched (no tag appears, no tag is moved).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, None)
            git = ["git", "-C", str(root)]
            before = subprocess.run(git + ["tag", "-l"], capture_output=True,
                                    text=True, check=True).stdout
            self.assertEqual(before, "")
            run_gate(root)
            after = subprocess.run(git + ["tag", "-l"], capture_output=True,
                                   text=True, check=True).stdout
            self.assertEqual(after, "")


    def test_every_clause_green_fixture_exits_zero(self):
        # GOAL "Done means": the gate exits 0 with EVERY clause green — the
        # half of the criterion the four rc-1 tests above never exercise.
        # A one-voice fixture that also builds (stub i8080-cli bin emitting
        # the sign-on and verdict lines), tag v0.4.0 in the temp repo, and a
        # Z_FIXTURES TST8080.COM stub (no network) must reach the gate's
        # `pass`: rc 0, `cpm09: PASS`, zero FAIL lines. Until OpenLoop's
        # release merge places the real v0.4.0 this is the exact state the
        # gate will be in; the fixture's tag never touches real tag state.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_green_repo(root)
            fx = Path(td) / "fixtures"
            fx.mkdir()
            (fx / "TST8080.COM").write_text("stub TST8080\n")
            out = run_gate(root, fx)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(named, set(), out.stdout)
            self.assertEqual(out.returncode, 0, out.stdout)
            self.assertIn("cpm09: PASS", out.stdout)


    def test_release_without_changelog_notes_is_named(self):
        # GOAL "Done means": a v* tag "publishes a GitHub Release with the
        # CHANGELOG section as notes" — the gate must name a release.yml
        # whose notes are not the CHANGELOG section (its linux/x86_64 grep
        # alone never pinned that half, though the gate's own header claims
        # it). Fixture is one-voice (Cargo 0.4.0 == CHANGELOG `## [0.4.0]`,
        # tag v0.4.0 in the temp repo), so the version/tag clauses stay
        # green and the only clause defect named is the missing CHANGELOG
        # notes (plus the fixture's own missing Rust source).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_NOTES, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not use the CHANGELOG section as notes",
                "release.yml does not read CHANGELOG.md for the notes",
                "release.yml does not publish the notes from a file",
                "release.yml does not extract the CHANGELOG section for the version",
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)


    def test_ci_done_means_clauses_are_named(self):
        # GOAL Done means bullet 1: "CI on push and pull request: build,
        # tests, clippy, fmt; it installs cpmtools, downloads the HI-TECH C
        # files from their source URL" — a ci.yml with none of the trigger,
        # build+tests, cpmtools or HI-TECH halves (only fmt/clippy, the four
        # program names, mkdisk/boot) must be named for EVERY missing half
        # in one run (collect-all), not just the first.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_GOAL, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run on push",
                "ci.yml does not run on pull request",
                "ci.yml does not build and run tests",
                "ci.yml does not run tests",
                "ci.yml does not install cpmtools",
                "ci.yml does not use cpmtools (cpmls) for the outcome-4 "
                "disk parity",
                "ci.yml does not list the 4 MB image with cpmls "
                "(z80pack-hd)",
                "ci.yml does not download the HI-TECH C files",
                "ci.yml does not download the HI-TECH C files from their source URL",
                "ci.yml does not download the HI-TECH C files "
                "(no download act at the source URL)",
                "ci.yml does not run ZEXDOC under --cpu z80",
                "ci.yml does not run ZEXALL under --cpu z80",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "ci.yml does not run the HI-TECH C outcome headless",
                "ci.yml does not run the GOAL outcome-3 SAVE persistence",
                "ci.yml does not run the GOAL outcome-3 LOAD persistence",
                "ci.yml does not prove the saved program survives (SQUARES.BBC)",
                "ci.yml does not list the saved program with disk ls "
                "(outcome-3 parity)",
                "ci.yml does not run the assembler (GOAL outcome 1)",
                "ci.yml does not run DIR at A> (GOAL outcome 4)",
                "ci.yml does not run STAT for the ~4 MB space "
                "(GOAL outcome 4)",
                "ci.yml does not run the 8080 half of GOAL outcome 5 "
                "(This CP/M program requires a Z80 CPU.)",
                "ci.yml does not prove the BBC BASIC sign-on "
                "(Version 5.00) (GOAL outcome 2)",
                "ci.yml does not prove the BBC BASIC copyright "
                "(R.T.Russell) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program "
                "(FOR/PRINT/NEXT) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (RUN) "
                "(GOAL outcome 2)",
                "ci.yml does not show the outcome-2 program with LIST "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 *BYE exit "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (PRINT I*I) "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (30 NEXT) "
                "(GOAL outcome 2)",
                "ci.yml does not prove RUN prints three lines ending in "
                "1, 4 and 9 (GOAL outcome 2)",
                "ci.yml does not prove DIR lists the Digital Research tools "
                "(PIP) (GOAL outcome 4)",
                "ci.yml does not prove STAT reports about 4 MB of space "
                "(GOAL outcome 4)",
                "ci.yml does not prove the HI-TECH C compiler sign-on "
                "(GOAL outcome 5)",
                "ci.yml does not prove the HI-TECH SOFTWARE copyright "
                "(GOAL outcome 5)",
                "ci.yml does not prove HELLO prints hello, world "
                "(GOAL outcome 5)",
                "ci.yml does not put HELLO.C on the hard disk "
                "(GOAL outcome 5)",
                "ci.yml does not run HELLO.COM by the 8080 (i8080 cpm) "
                "(GOAL outcome 5)",
                "ci.yml does not make the 4 MB hard disk "
                "(mkdisk --hd) (GOAL outcome 4)",
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "ci.yml does not run the Ctrl-] quit (GOAL outcome 2)",
                "ci.yml does not prove cpmls lists the same files as "
                "disk ls (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_headless_outcomes_is_named(self):
        # GOAL Done means bullet 1: CI "... runs outcomes 1-5 headless" —
        # a ci.yml that keeps the trigger, build+tests, fmt/clippy, cpmtools
        # and the HI-TECH download but never runs the Z80 outcomes headless
        # (no `basic --headless`, no `boot --cpu z80 --headless`) must be
        # named; the gate's mkdisk/boot grep pins the fresh-image boot, not
        # the outcome runs, so that half had no clause.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_OUTCOMES, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the GOAL outcomes headless",
                "ci.yml does not run the hard disk and HI-TECH C outcomes "
                "headless under --cpu z80",
                "ci.yml does not run the BBC BASIC outcome headless",
                "ci.yml does not run the fresh-image boot headless",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "ci.yml does not use cpmtools (cpmls) for the outcome-4 "
                "disk parity",
                "ci.yml does not list the 4 MB image with cpmls "
                "(z80pack-hd)",
                "ci.yml does not run the GOAL outcome-3 SAVE persistence",
                "ci.yml does not run the GOAL outcome-3 LOAD persistence",
                "ci.yml does not prove the saved program survives (SQUARES.BBC)",
                "ci.yml does not list the saved program with disk ls "
                "(outcome-3 parity)",
                "ci.yml does not run the assembler (GOAL outcome 1)",
                "ci.yml does not run DIR at A> (GOAL outcome 4)",
                "ci.yml does not run STAT for the ~4 MB space "
                "(GOAL outcome 4)",
                "ci.yml does not run the 8080 half of GOAL outcome 5 "
                "(This CP/M program requires a Z80 CPU.)",
                "ci.yml does not prove the BBC BASIC sign-on "
                "(Version 5.00) (GOAL outcome 2)",
                "ci.yml does not prove the BBC BASIC copyright "
                "(R.T.Russell) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program "
                "(FOR/PRINT/NEXT) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (RUN) "
                "(GOAL outcome 2)",
                "ci.yml does not show the outcome-2 program with LIST "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 *BYE exit "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (PRINT I*I) "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (30 NEXT) "
                "(GOAL outcome 2)",
                "ci.yml does not prove RUN prints three lines ending in "
                "1, 4 and 9 (GOAL outcome 2)",
                "ci.yml does not prove DIR lists the Digital Research tools "
                "(PIP) (GOAL outcome 4)",
                "ci.yml does not prove STAT reports about 4 MB of space "
                "(GOAL outcome 4)",
                "ci.yml does not prove the HI-TECH C compiler sign-on "
                "(GOAL outcome 5)",
                "ci.yml does not prove the HI-TECH SOFTWARE copyright "
                "(GOAL outcome 5)",
                "ci.yml does not prove HELLO prints hello, world "
                "(GOAL outcome 5)",
                "ci.yml does not run the headless outcomes with the key "
                "file (--keys) (GOAL outcome 6)",
                "ci.yml does not put HELLO.C on the hard disk "
                "(GOAL outcome 5)",
                "ci.yml does not run HELLO.COM by the 8080 (i8080 cpm) "
                "(GOAL outcome 5)",
                "ci.yml does not make the 4 MB hard disk "
                "(mkdisk --hd) (GOAL outcome 4)",
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "ci.yml does not run the Ctrl-] quit (GOAL outcome 2)",
                "ci.yml does not prove cpmls lists the same files as "
                "disk ls (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_tag_trigger_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
        # x86_64 binary ..." — a release.yml with the CHANGELOG-notes step
        # but no `v*` tag trigger must be named; the gate's linux/x86_64
        # and changelog greps alone never pinned the trigger.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_TRIGGER, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not trigger on a v* tag",
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_trigger_without_v_tag_pattern_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
        # x86_64 binary ..." — a release.yml whose trigger fires on ANY tag
        # (`tags: - "*"`, no `v*` pattern) must be named; the gate's bare
        # `tags:` grep alone never pinned the `v*` half (its own FAIL message
        # already says "v*"). One-voice fixture so the version/tag clauses
        # stay green and the only clause defect named is the trigger pattern.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_TAGS_NO_V, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not trigger on a v* tag",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_publish_step_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
        # x86_64 binary and publishes a GitHub Release with the CHANGELOG
        # section as notes" — a release.yml that fires on the tag, builds
        # the binary and extracts the CHANGELOG notes but never publishes a
        # release must be named; the linux/x86_64, changelog and tags:
        # greps pin the build target, the notes source and the trigger,
        # never the publishing act itself.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_PUBLISH, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not publish a GitHub Release",
                "release.yml does not publish the notes from a file",
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_readme_without_done_means_bullet3_sections_is_named(self):
        # GOAL Done means bullet 3: "README gains sections for `i8080 basic`
        # (with BBC BASIC's licence and credit) and for the hard disk and
        # HI-TECH C (where to download the compiler, not the files; a first
        # program)" — a README with the disk/keymap/file-transfer content but
        # none of those sections must be named for EVERY missing half in one
        # run (collect-all); the gate's mkdisk/boot/keymap/file-transfer
        # greps alone never pinned the basic/licence/credit, hard-disk,
        # HI-TECH-section, download-URL and first-program halves.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_NO_BULLET3, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "README has no i8080 basic section",
                "README has no BBC BASIC licence",
                "README has no BBC BASIC credit",
                "README has no hard disk section",
                "README has no HI-TECH C section",
                "README has no HI-TECH C section heading",
                "README has no HI-TECH C download URL",
                "README has no HI-TECH C first program",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)


    def test_ci_hi_tech_download_without_source_url_is_named(self):
        # GOAL Done means bullet 1: CI "... downloads the HI-TECH C files
        # from their source URL" — a ci.yml that mentions hi-tech but never
        # a source URL must be named; the gate's bare `hi-tech` grep alone
        # never pinned the URL half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_HITECH_NO_URL, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not download the HI-TECH C files from their source URL",
                "ci.yml does not download the HI-TECH C files "
                "(no download act at the source URL)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_hi_tech_url_without_download_act_is_named(self):
        # GOAL Done means bullet 1: CI "... downloads the HI-TECH C files
        # from their source URL" — a ci.yml that echoes the source URL but
        # never downloads (no curl/wget at it) must be named; the gate's
        # name and URL greps pinned the words, never the download act (the
        # CI_CPMTOOLS_NO_USE mirror: pin the act, not the word).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_HITECH_NO_DOWNLOAD, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_HITECH_NO_DOWNLOAD, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not download the HI-TECH C files "
                "(no download act at the source URL)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_x86_64_target_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
        # x86_64 binary ..." — a release.yml that mentions only `linux`
        # (no x86_64 target) must be named; the gate's disjunctive
        # `linux|x86_64` grep alone never pinned the x86_64 half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_X86, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not build the x86_64 binary",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_version_that_does_not_move_past_latest_tag_is_named(self):
        # GOAL Done means bullet 2: "the tag matches the Cargo.toml
        # version, which moves to the next minor version" — a one-voice
        # repo re-releasing an OLD version while a NEWER tag already exists
        # (Cargo 0.3.0 == CHANGELOG `## [0.3.0]` == tag v0.3.0, with tag
        # v0.4.0 also present) has not moved; neither the one-voice clause
        # nor the past-latest check alone pins the bump. The defect must be
        # named alongside the fixture's own missing Rust source.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.3.0",
                "# Changelog\n\n## [0.3.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.3.0")
            subprocess.run(["git", "-C", str(root), "tag", "v0.4.0"],
                           check=True, capture_output=True)
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "version 0.3.0 does not move past the latest tag v0.4.0",
                "version 0.3.0 does not move to the next minor version from v0.4.0",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_z80_exercisers_is_named(self):
        # GOAL Done means bullet 1: CI "... runs outcomes 1-5 headless" —
        # outcome 1 names "ZEXDOC and ZEXALL under --cpu z80"; a ci.yml that
        # keeps every other pinned half but drops the Z80 exerciser runs must
        # be named for BOTH programs; the gate's four CP/M program greps
        # (TST8080/8080EXM/CPUTEST/8080PRE) alone never pinned them.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_ZEX, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run ZEXDOC under --cpu z80",
                "ci.yml does not run ZEXALL under --cpu z80",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_clippy_is_named(self):
        # GOAL Done means bullet 1: "build, tests, clippy, fmt" — a ci.yml
        # that keeps fmt and every other pinned half but never runs clippy
        # must be named; the gate's disjunctive `fmt|clippy` grep alone
        # never pinned each tool.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_CLIPPY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run clippy",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_fmt_is_named(self):
        # The mirror of test_ci_without_clippy_is_named: clippy present,
        # fmt absent — GOAL names both tools, so both halves are pinned.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_FMT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run fmt",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_version_that_skips_a_minor_is_named(self):
        # GOAL Done means bullet 2: "the tag matches the Cargo.toml version,
        # which moves to the next minor version" — the past-latest check
        # alone never pinned *next*: a one-voice repo at 0.5.0 (Cargo ==
        # CHANGELOG `## [0.5.0]` == tag v0.5.0) whose latest other tag is
        # v0.3.0 skipped a minor. Read-only git tag state.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.5.0",
                "# Changelog\n\n## [0.5.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.5.0")
            subprocess.run(["git", "-C", str(root), "tag", "v0.3.0"],
                           check=True, capture_output=True)
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "version 0.5.0 does not move to the next minor version from v0.3.0",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_build_only_without_tests_is_named(self):
        # GOAL Done means bullet 1: "build, tests" — a ci.yml whose build+tests
        # clause is satisfied by a bare `cargo build` (no tests, no verify.sh)
        # must be named; the gate's disjunctive `verify.sh|cargo build|cargo
        # test` grep alone never pinned the tests half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_BUILD_ONLY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run tests",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_basic_headless_only_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcomes
        # 4-5 (the hard disk, HI-TECH C) run under `boot --cpu z80
        # --headless`; a ci.yml whose only headless run is `basic --headless`
        # must be named; the gate's disjunctive `basic --headless|--cpu z80
        # --headless` grep alone never pinned that half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_BASIC_ONLY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the hard disk and HI-TECH C outcomes "
                "headless under --cpu z80",
                "ci.yml does not run the fresh-image boot headless",
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_build_step_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
        # x86_64 binary and publishes a GitHub Release ..." — a release.yml
        # that publishes with the CHANGELOG notes but never builds the binary
        # must be named; the publish/trigger/target greps alone never pinned
        # the build act.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_BUILD, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not build the binary",
                "release.yml does not build the release binary",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_changelog_mention_without_notes_file_is_named(self):
        # GOAL Done means bullet 2: "publishes a GitHub Release with the
        # CHANGELOG section as notes" — a release.yml that mentions CHANGELOG
        # (step name) but publishes stub notes, with no CHANGELOG.md read and
        # no notes file, must be named for BOTH halves; the gate's bare
        # `changelog` word grep alone never pinned the notes source.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_CHANGELOG_MENTION, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not read CHANGELOG.md for the notes",
                "release.yml does not publish the notes from a file",
                "release.yml does not extract the CHANGELOG section for the version",
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_readme_hi_tech_mention_without_section_heading_is_named(self):
        # GOAL Done means bullet 3: "README gains sections for ... the hard
        # disk and HI-TECH C" — a README that keeps the HI-TECH prose,
        # download URL and first program but drops the section heading must
        # be named; the bare hi-tech grep alone never pinned the section half
        # the basic and hard-disk greps do. Re-pinned with the section-scoped
        # URL/first-program clause (strictly stronger): the URL and program
        # sit outside any section now, so both are named too.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_BODY_HITECH, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "README has no HI-TECH C section heading",
                "README has no HI-TECH C download URL",
                "README has no HI-TECH C first program",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_cpmtools_mention_without_install_is_named(self):
        # GOAL Done means bullet 1: "it installs cpmtools" — a ci.yml that
        # names cpmtools but never installs it must be named; the gate's
        # bare `cpmtools` word grep alone never pinned the install act.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_CPMTOOLS_NO_INSTALL, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not install cpmtools",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_linux_target_is_named(self):
        # GOAL Done means bullet 2: "builds the linux x86_64 binary" — a
        # release.yml naming x86_64 but never `linux` must be named; the
        # gate's disjunctive `linux|x86_64` grep is subsumed by the
        # x86_64 grep below it, so the `linux` word alone was never
        # pinned (the fmt/clippy split precedent, mirror half).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_LINUX, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not build the linux x86_64 binary",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_v_pattern_outside_the_tags_list_is_named(self):
        # GOAL Done means bullet 2: "pushing a `v*` tag builds ..." — a
        # release.yml whose trigger fires on ANY tag while `v*` appears
        # only in a comment must be named; the gate's separate `tags:` and
        # `v*` greps both passed on that shape (the word was in the file).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_TAGS_NO_V_MENTIONED, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not trigger on a v* tag",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_zex_runs_without_cpu_z80_is_named(self):
        # GOAL Done means bullet 1: CI "... runs outcomes 1-5 headless" —
        # outcome 1 names "ZEXDOC and ZEXALL under --cpu z80"; a ci.yml that
        # keeps the exerciser runs but drops the --cpu z80 flag must be named
        # for BOTH programs; the gate's bare word greps alone never pinned
        # the CPU half (its own FAIL message already says "--cpu z80").
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_ZEX_NO_CPU, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_ZEX_NO_CPU, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run ZEXDOC under --cpu z80",
                "ci.yml does not run ZEXALL under --cpu z80",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_whole_changelog_as_notes_is_named(self):
        # GOAL Done means bullet 2: "publishes a GitHub Release with the
        # CHANGELOG SECTION as notes" — a release.yml that dumps the whole
        # CHANGELOG as notes (no `## [` section extraction) must be named;
        # the CHANGELOG.md-read and notes-file greps alone never pinned the
        # section half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_ALL_CHANGELOG, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_ALL_CHANGELOG, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not extract the CHANGELOG section for the version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_without_tag_match_check_is_named(self):
        # GOAL Done means bullet 2: "... the tag matches the Cargo.toml
        # version" — a release.yml that never reads Cargo.toml (no tag-vs-
        # manifest check) must be named; the gate's one-voice clause pins the
        # repo state at gate time, never that the workflow enforces the match
        # at push time (the real release.yml carries the check).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_NO_TAG_MATCH, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_TAG_MATCH, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_zex_runs_without_headless_is_named(self):
        # GOAL Done means bullet 1: CI "... runs outcomes 1-5 headless" —
        # outcome 1 names "ZEXDOC and ZEXALL under --cpu z80"; a ci.yml that
        # keeps the exerciser runs under --cpu z80 but never headless must be
        # named for BOTH programs; the gate's window clause pinned the CPU
        # half, never the headless half (an interactive exerciser run passed).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_ZEX_NO_HEADLESS, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_ZEX_NO_HEADLESS, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_cargo_mention_without_version_is_named(self):
        # GOAL Done means bullet 2: "... the tag matches the Cargo.toml
        # version" — a release.yml that mentions Cargo.toml in a comment but
        # never reads a version from it must be named; the gate's bare word
        # grep never pinned the version-read half of the tag-vs-manifest
        # check (the comment-only mention passed it).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_CARGO_MENTION_ONLY, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_CARGO_MENTION_ONLY, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_lint_mention_without_run_is_named(self):
        # GOAL Done means bullet 1: "build, tests, clippy, fmt" — a ci.yml
        # naming clippy and fmt only in a comment must be named; the gate's
        # bare word greps never pinned the run half (the cpmtools
        # comment-mention precedent shape).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_LINT_MENTION_ONLY, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_LINT_MENTION_ONLY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run clippy",
                "ci.yml does not run fmt",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_tag_match_without_tag_reference_is_named(self):
        # GOAL Done means bullet 2: "... the tag matches the Cargo.toml
        # version" — a release.yml that reads the manifest version against a
        # hard-coded tag and never references the pushed tag (GITHUB_REF /
        # github.ref) cannot compare the two and must be named; the window
        # clause pinned the version-read half, never the tag half.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_NO_TAG_REF, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_TAG_REF, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_readme_basic_section_without_licence_is_named(self):
        # GOAL Done means bullet 3: "README gains sections for `i8080 basic`
        # (with BBC BASIC's licence and credit)" — a README whose licence and
        # credit words live OUTSIDE the basic section must be named for both;
        # the bare word greps never pinned that the words sit in the section.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(README_LICENCE_ELSEWHERE, README_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_LICENCE_ELSEWHERE, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "README has no BBC BASIC licence",
                "README has no BBC BASIC credit",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_readme_hi_tech_section_without_url_and_program_is_named(self):
        # GOAL Done means bullet 3: "README gains sections for ... HI-TECH C
        # (where to download the compiler, not the files; a first program)" —
        # a README whose download URL and first program live OUTSIDE the
        # HI-TECH C section must be named for both; the bare word greps never
        # pinned that they sit in the section.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(README_HITECH_ELSEWHERE, README_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_HITECH_ELSEWHERE, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "README has no HI-TECH C download URL",
                "README has no HI-TECH C first program",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_tag_match_reads_without_compare_is_named(self):
        # GOAL Done means bullet 2: "... the tag matches the Cargo.toml
        # version" — a release.yml that reads the pushed tag and the
        # manifest version but never COMPARES them cannot enforce the
        # match and must be named; the window clause pinned the
        # version-read half and the GITHUB_REF clause pinned the tag
        # reference, never the comparison act.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_NO_COMPARE, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_NO_COMPARE, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not check the tag matches the Cargo.toml version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_hi_tech_download_without_run_is_named(self):
        # GOAL Done means bullet 1: "... and runs outcomes 1-5 headless"
        # with outcome 5 naming the HI-TECH C compile-and-run (`C HELLO.C`)
        # — a ci.yml that downloads the HI-TECH C files (with their source
        # URL) but never runs the compile must be named; the gate's
        # download greps pinned the download half, never the outcome-5 run.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_HITECH_NO_RUN, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_HITECH_NO_RUN, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the HI-TECH C outcome headless",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_z80_headless_only_without_basic_run_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcome 2
        # is the BBC BASIC headless run; a ci.yml whose only headless run is
        # the Z80 boot must be named. The gate's disjunctive
        # `basic --headless|--cpu z80 --headless` grep is satisfied by the
        # Z80 branch alone, so the BASIC half was never independently pinned
        # (the mirror of the CI_BASIC_ONLY gap, one grep per half).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_Z80_ONLY, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_Z80_ONLY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the BBC BASIC outcome headless",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_cpmtools_install_comment_only_is_named(self):
        # GOAL Done means bullet 1: "it installs cpmtools" — a ci.yml naming
        # the install act only in a comment must be named; the gate's
        # install-context grep matched a comment line too (the fmt/clippy
        # comment-mention precedent: strip comments, then grep).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_CPMTOOLS_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_CPMTOOLS_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not install cpmtools",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_hi_tech_download_comment_only_is_named(self):
        # GOAL Done means bullet 1: "... downloads the HI-TECH C files from
        # their source URL" — a ci.yml naming the files and the URL only in
        # a comment must be named for BOTH halves; the gate's bare name grep
        # and URL grep both matched comment lines (same comment-mention
        # class, stripped in the same increment).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_HITECH_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_HITECH_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not download the HI-TECH C files",
                "ci.yml does not download the HI-TECH C files from their source URL",
                "ci.yml does not download the HI-TECH C files "
                "(no download act at the source URL)",
                "ci.yml does not prove the HI-TECH C compiler sign-on "
                "(GOAL outcome 5)",
                "ci.yml does not prove the HI-TECH SOFTWARE copyright "
                "(GOAL outcome 5)",
                "ci.yml does not prove HELLO prints hello, world "
                "(GOAL outcome 5)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_programs_comment_only_is_named(self):
        # GOAL Done means bullet 1: "downloads the four CPU test programs"
        # (outcome 1's TST8080 run + the gate's 8080EXM/CPUTEST/8080PRE
        # greps) — a ci.yml naming the programs only in a comment must be
        # named for every one; the bare name greps matched comment lines
        # (the comment-mention class, closed across the block).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_PROG_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_PROG_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not download/run TST8080",
                "ci.yml does not run 8080EXM",
                "ci.yml does not run CPUTEST",
                "ci.yml does not run 8080PRE",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_zex_comment_only_is_named(self):
        # GOAL outcome 1: "ZEXDOC and ZEXALL under --cpu z80", Done means
        # bullet 1: "runs outcomes 1-5 headless" — a ci.yml naming the
        # exercisers only in a comment (with --cpu z80 --headless on the
        # comment line) must be named for both programs and both halves;
        # the window clause anchored on the comment line before.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_ZEX_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_ZEX_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run ZEXDOC under --cpu z80",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_fresh_image_boot_comment_only_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" — a ci.yml
        # naming the fresh-image mkdisk/boot AND the Z80 outcome boots only
        # in comments must be named for every half (the `mkdisk|boot`
        # disjunction, the `boot.*--headless` clause, the outcomes and
        # BASIC halves and the ZEX headless windows all matched the comment
        # lines before); the CI_NO_OUTCOMES defect set plus the boot note.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_BOOT_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_BOOT_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not make a fresh image (mkdisk)",
                "ci.yml does not make the 4 MB hard disk "
                "(mkdisk --hd) (GOAL outcome 4)",
                "ci.yml does not run the fresh-image boot headless",
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "ci.yml does not run the GOAL outcomes headless",
                "ci.yml does not run the hard disk and HI-TECH C outcomes "
                "headless under --cpu z80",
                "ci.yml does not run the BBC BASIC outcome headless",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_build_tests_comment_only_is_named(self):
        # GOAL Done means bullet 1: "build, tests" — a ci.yml naming the
        # build/tests act only in a comment must be named for both halves;
        # the `verify.sh|cargo (build|test)` and `cargo test|verify.sh`
        # greps matched the comment line before.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_BUILD_TEST_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_BUILD_TEST_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not build and run tests",
                "ci.yml does not run tests",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_outcomes_headless_comment_only_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" — a ci.yml
        # naming the headless outcome runs only in a comment must be named
        # for every half (the disjunctive outcomes grep, the --cpu z80
        # half, the BBC BASIC half, the ZEX headless windows and the
        # fresh-image boot headless grep all matched the comment line);
        # the CI_NO_OUTCOMES defect set, comment-only mirror.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_HEADLESS_COMMENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_HEADLESS_COMMENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the GOAL outcomes headless",
                "ci.yml does not run the hard disk and HI-TECH C outcomes "
                "headless under --cpu z80",
                "ci.yml does not run the BBC BASIC outcome headless",
                "ci.yml does not run the fresh-image boot headless",
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "ci.yml does not run ZEXDOC headless under --cpu z80",
                "ci.yml does not run ZEXALL headless under --cpu z80",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_all_comment_only_is_named(self):
        # GOAL Done means bullet 2 in full — a release.yml whose EVERY clause
        # content (v* tags entry, publish act, linux, x86_64, build, changelog
        # word, CHANGELOG.md read, notes file, section extraction, Cargo.toml
        # window, GITHUB_REF, comparison) sits in comments must name every
        # defect; the release block's greps all ran on the raw file before.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_ALL_COMMENT, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_ALL_COMMENT, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not trigger on a v* tag",
                "release.yml does not publish a GitHub Release",
                "release.yml does not build the linux x86_64 binary",
                "release.yml does not build the x86_64 binary",
                "release.yml does not build the binary",
                "release.yml does not build the release binary",
                "release.yml does not use the CHANGELOG section as notes",
                "release.yml does not read CHANGELOG.md for the notes",
                "release.yml does not publish the notes from a file",
                "release.yml does not extract the CHANGELOG section for the "
                "version",
                "release.yml does not check the tag matches the Cargo.toml "
                "version",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_cpmtools_install_without_use_is_named(self):
        # GOAL Done means bullet 1: "it installs cpmtools ... and runs
        # outcomes 1-5 headless" — outcome 4's independent reader is
        # `cpmls -f z80pack-hd work.img` listing the same files as
        # `i8080 disk ls` (GOAL outcome 4). A ci.yml that installs cpmtools
        # but never invokes it must name BOTH the use act and the 4 MB
        # diskdef half in one run; the install-context grep pinned the
        # install act only (the mirror of CI_CPMTOOLS_NO_INSTALL).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_CPMTOOLS_NO_USE, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_CPMTOOLS_NO_USE, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not use cpmtools (cpmls) for the outcome-4 "
                "disk parity",
                "ci.yml does not list the 4 MB image with cpmls "
                "(z80pack-hd)",
                "ci.yml does not prove cpmls lists the same files as "
                "disk ls (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_outcome3_persistence_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcome 3
        # is the saved BASIC program surviving a restart: SAVE "SQUARES" and
        # LOAD "SQUARES" on the image with `disk ls` listing SQUARES.BBC
        # (GOAL outcome 3). A ci.yml that runs every other outcome headless
        # but never outcome 3 must name all four halves in one run; the
        # gate's outcome greps pinned outcomes 1, 2, 4 and 5 only.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_PERSIST, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_PERSIST, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the GOAL outcome-3 SAVE persistence",
                "ci.yml does not run the GOAL outcome-3 LOAD persistence",
                "ci.yml does not prove the saved program survives (SQUARES.BBC)",
                "ci.yml does not list the saved program with disk ls "
                "(outcome-3 parity)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_release_debug_only_build_is_named(self):
        # GOAL Done means bullet 2: "builds the linux x86_64 binary" — the
        # release publishes the release binary, so a debug-only `cargo build`
        # must not pass the build clause; the gate's disjunctive
        # `cargo build|--release` grep was satisfied by the debug build alone
        # (the fmt/clippy split precedent: one grep per half).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(REL_DEBUG_BUILD, REL_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_DEBUG_BUILD, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "release.yml does not build the release binary",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_asm_run_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 1 naming "the assembler" — a ci.yml that runs every other
        # outcome but never assembles anything must name the assembler half
        # in one run; the gate's four CP/M program greps and ZEX windows
        # never pinned it (the real ci.yml's cpm-boot job runs `ASM HELLO`).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_ASM, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_ASM, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the assembler (GOAL outcome 1)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_dir_and_stat_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 4 naming "`DIR` at `A>` lists the Digital Research tools,
        # and `STAT` reports about 4 MB of space" — a ci.yml that never runs
        # DIR or STAT must name BOTH halves in one run; the cpmls-parity and
        # boot greps never pinned them (the real ci.yml's outcome-4 step
        # types DIR and STAT and greps the PIP/Space lines).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_DIR_STAT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_DIR_STAT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run DIR at A> (GOAL outcome 4)",
                "ci.yml does not run STAT for the ~4 MB space "
                "(GOAL outcome 4)",
                "ci.yml does not run the Ctrl-] quit (GOAL outcome 2)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_disk_put_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 5 naming "HELLO.C ... is put on the hard disk with the
        # compiler files" — a ci.yml that downloads, compiles, greps the
        # output and runs the 8080 refusal but never puts HELLO.C on the
        # hard disk must name the put act (the compile/output/refusal
        # greps pinned those acts, never the put — the CI_HITECH_NO_DOWNLOAD
        # mirror: pin the act, not the word).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_DISK_PUT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_DISK_PUT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not put HELLO.C on the hard disk "
                "(GOAL outcome 5)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_8080_run_is_named(self):
        # GOAL Done means bullet 1: outcome 5 closes "The same HELLO.COM
        # run by the 8080 (`i8080 cpm HELLO.COM`) prints This CP/M program
        # requires a Z80 CPU. instead" — a ci.yml that keeps the refusal
        # grep but never runs HELLO.COM by the 8080 must name the run act
        # (the refusal clause pinned the printed string, never the run —
        # pin the act, not the word).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_8080_RUN, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_8080_RUN, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run HELLO.COM by the 8080 (i8080 cpm) "
                "(GOAL outcome 5)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_8080_negative_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 5 closing "The same HELLO.COM run by the 8080 ... prints
        # This CP/M program requires a Z80 CPU. instead" — a ci.yml that
        # compiles HELLO.C but never runs it by the 8080 must name the
        # 8080 half in one run; the C HELLO.C grep pinned the compile act
        # only (the real ci.yml's outcome-5 step runs the refusal check).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_8080_NEG, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_8080_NEG, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the 8080 half of GOAL outcome 5 "
                "(This CP/M program requires a Z80 CPU.)",
                "ci.yml does not run HELLO.COM by the 8080 (i8080 cpm) "
                "(GOAL outcome 5)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_boot_only_without_mkdisk_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 4 naming `i8080 mkdisk --hd work.img` — a ci.yml that
        # only boots a (pre-made) image must name the fresh-image MAKE
        # half; the gate's disjunctive `mkdisk|boot` grep was satisfied by
        # the boot alone (the cargo build|--release split precedent).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_BOOT_ONLY, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_BOOT_ONLY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not make a fresh image (mkdisk)",
                "ci.yml does not make the 4 MB hard disk "
                "(mkdisk --hd) (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_hd_mkdisk_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 4 naming `i8080 mkdisk --hd work.img` — a ci.yml that
        # makes only the 8" image must name the 4 MB make half; the bare
        # `mkdisk` grep never pinned the --hd half (the cargo build
        # |--release split precedent).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_HD_MKDISK, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_HD_MKDISK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not make the 4 MB hard disk "
                "(mkdisk --hd) (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_8inch_headless_boot_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 1 naming "the 8" CP/M disk" — a ci.yml whose only headless
        # boot is the z80 HD form (`boot --cpu z80 --headless`) must name
        # the 8" headless boot half; the `boot.*--headless` grep is
        # satisfied by the z80 form alone (the 8" form is `boot --headless`,
        # the z80 form carries `--cpu z80` between the words).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_8INCH_BOOT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_8INCH_BOOT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the 8-inch disk headless "
                "(boot --headless) (GOAL outcome 1)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_ctrl_close_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 2 closing "... and `Ctrl-]` quits from anywhere" — a
        # ci.yml that runs DIR/STAT and every other outcome-2 half but
        # never exercises the Ctrl-] quit must name that half in one run;
        # the sign-on/program/*BYE greps pinned the other halves only (the
        # real ci.yml's outcome-4 step types `^]` in its keys).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_CTRLCLOSE, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_CTRLCLOSE, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the Ctrl-] quit (GOAL outcome 2)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_parity_comparison_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 4 naming "`cpmls -f z80pack-hd work.img` ... lists the
        # same files as `i8080 disk ls work.img`" — a ci.yml that runs both
        # listings but never compares them must name the comparison act;
        # the cpmls/z80pack-hd and disk ls greps pinned the acts, never the
        # comparison (the real ci.yml diffs the two listings).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_PARITY, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_PARITY, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not prove cpmls lists the same files as "
                "disk ls (GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)


    def test_ci_without_outcome2_signon_and_program_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 2 naming the sign-on (`BBC BASIC (Z80) Version 5.00`,
        # `(C) Copyright R.T.Russell 2025`), the typed FOR/PRINT/NEXT/RUN/
        # LIST program and the `*BYE` exit — a ci.yml that runs
        # `basic --headless` but never the program, the sign-on greps or
        # *BYE must name every missing half in one run; the gate's
        # `basic --headless` grep pinned the run act only.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_BASIC_OUTCOME, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_BASIC_OUTCOME, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not prove the BBC BASIC sign-on "
                "(Version 5.00) (GOAL outcome 2)",
                "ci.yml does not prove the BBC BASIC copyright "
                "(R.T.Russell) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program "
                "(FOR/PRINT/NEXT) (GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (RUN) "
                "(GOAL outcome 2)",
                "ci.yml does not show the outcome-2 program with LIST "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 *BYE exit "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (PRINT I*I) "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (30 NEXT) "
                "(GOAL outcome 2)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_outcome2_print_next_lines_is_named(self):
        # GOAL outcome 2 names the typed lines `20 PRINT I*I` and `30 NEXT`
        # ("Typing `10 FOR I=1 TO 3`, `20 PRINT I*I`, `30 NEXT`, `RUN`
        # prints three lines ...") — a ci.yml that types FOR/RUN/LIST and
        # exits *BYE but never PRINTs or NEXTs must name both halves in one
        # run; the gate's FOR/RUN/LIST/*BYE greps pinned the other halves
        # only (the FOR clause's own message claimed FOR/PRINT/NEXT while
        # pinning FOR alone).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_PROG_LINES, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_PROG_LINES, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not run the outcome-2 program (PRINT I*I) "
                "(GOAL outcome 2)",
                "ci.yml does not run the outcome-2 program (30 NEXT) "
                "(GOAL outcome 2)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_outcome2_output_values_is_named(self):
        # GOAL outcome 2: "RUN prints three lines ending in 1, 4 and 9" — a
        # ci.yml that types the program but never checks the output values
        # must name that half in one run; the gate's program greps pinned
        # the typed lines, never the values (the real ci.yml greps
        # `for v in 1 4 9`).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_BASIC_OUTPUT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_BASIC_OUTPUT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not prove RUN prints three lines ending in "
                "1, 4 and 9 (GOAL outcome 2)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_outcome4_content_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 4 naming "`DIR` at `A>` lists the Digital Research tools,
        # and `STAT` reports about 4 MB of space" — a ci.yml that runs DIR
        # and STAT but never checks the PIP listing or the ~4 MB space must
        # name BOTH content halves in one run; the gate's DIR/STAT run
        # greps pinned the acts only.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_DISK_CONTENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_DISK_CONTENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not prove DIR lists the Digital Research tools "
                "(PIP) (GOAL outcome 4)",
                "ci.yml does not prove STAT reports about 4 MB of space "
                "(GOAL outcome 4)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_ci_without_outcome5_content_is_named(self):
        # GOAL Done means bullet 1: "runs outcomes 1-5 headless" with
        # outcome 5 naming the compiler sign-on (`Hi-Tech C Compiler
        # (CP/M-80) V3.09-…`, `Copyright (C) 1984-87 HI-TECH SOFTWARE`) and
        # "`HELLO` prints `hello, world`" — a ci.yml that compiles and runs
        # the 8080 refusal but never checks the banner or the output must
        # name all three halves in one run; the compile/refusal greps
        # pinned those acts only.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            self.assertNotEqual(CI_NO_HITECH_CONTENT, CI_OK)
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_NO_HITECH_CONTENT, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "ci.yml does not prove the HI-TECH C compiler sign-on "
                "(GOAL outcome 5)",
                "ci.yml does not prove the HI-TECH SOFTWARE copyright "
                "(GOAL outcome 5)",
                "ci.yml does not prove HELLO prints hello, world "
                "(GOAL outcome 5)",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)

