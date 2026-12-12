#!/bin/sh
# verify.sh — build, lint and test the i8080 project (see GOAL.md / TOOLS.md).
# Strictly POSIX sh: /bin/sh on this machine is dash. Exits non-zero on any failure.
set -e

cd "$(dirname "$0")"

say()  { printf '==> %s\n' "$*"; }
fail() { printf 'verify: FAIL: %s\n' "$*" >&2; exit 1; }
warn() { printf 'verify: WARN: %s\n' "$*" >&2; }

# --- toolchain -----------------------------------------------------------
command -v cargo >/dev/null 2>&1 || fail "cargo not found on PATH"
command -v rustc >/dev/null 2>&1 || fail "rustc not found on PATH"
say "using $(rustc --version) / $(cargo --version)"

# --- scaffold check ------------------------------------------------------
# An unscaffolded repo is a failure, not a pass: the gate must stay red
# until the cargo workspace from GOAL.md exists.
[ -f Cargo.toml ] || fail "no Cargo.toml: Rust workspace not scaffolded yet (see GOAL.md)"

# --- format, lint, build, test -------------------------------------------
say "cargo fmt --all -- --check"
cargo fmt --all -- --check || fail "formatting check failed (run: cargo fmt)"

say "cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings || fail "clippy reported problems"

say "cargo build --workspace"
cargo build --workspace || fail "debug build failed"

say "cargo test --workspace"
cargo test --workspace || fail "tests failed"

# --- CPU test fixtures (fetched, never committed — see LICENSES.md) -----
FIXTURES=fixtures
BASE_URL=https://altairclone.com/downloads/cpu_tests
FIXTURE_FILES="TST8080.COM TST8080.ASM 8080PRE.COM CPUTEST.COM 8080EXM.COM"

have_all_fixtures() {
    for f in $FIXTURE_FILES; do
        [ -s "$FIXTURES/$f" ] || return 1
    done
    return 0
}

if ! have_all_fixtures; then
    say "fetching CP/M test fixtures into $FIXTURES/"
    mkdir -p "$FIXTURES"
    fetched=1
    for f in $FIXTURE_FILES; do
        if [ ! -s "$FIXTURES/$f" ]; then
            curl -fsSL --max-time 60 -o "$FIXTURES/$f" "$BASE_URL/$f" || {
                fetched=0
                warn "could not fetch $f"
            }
        fi
    done
    [ "$fetched" = 1 ] || warn "fixture download incomplete; CPU-test stage will be skipped"
fi

if have_all_fixtures; then
    # 8080EXM runs ~2.9 billion instructions; debug builds would take hours.
    say "cargo build --release --workspace (for the slow CPU tests)"
    cargo build --release --workspace || fail "release build failed"

    I8080=target/release/i8080
    [ -x "$I8080" ] || fail "expected CLI binary $I8080 not found"

    say "CPU test: TST8080"
    out=$("$I8080" cpm "$FIXTURES/TST8080.COM" 2>&1) || fail "TST8080 exited non-zero"
    case "$out" in
        *"CPU IS OPERATIONAL"*) ;;
        *) fail "TST8080 output missing 'CPU IS OPERATIONAL'" ;;
    esac

    say "CPU test: 8080PRE"
    out=$("$I8080" cpm "$FIXTURES/8080PRE.COM" 2>&1) || fail "8080PRE exited non-zero"
    case "$out" in
        *"8080 Preliminary tests complete"*) ;;
        *) fail "8080PRE output missing '8080 Preliminary tests complete'" ;;
    esac

    say "CPU test: CPUTEST"
    out=$("$I8080" cpm "$FIXTURES/CPUTEST.COM" 2>&1) || fail "CPUTEST exited non-zero"
    case "$out" in
        *"CPU TESTS OK"*) ;;
        *) fail "CPUTEST output missing 'CPU TESTS OK'" ;;
    esac

    say "CPU test: 8080EXM (slow: ~2.9B instructions)"
    out=$("$I8080" cpm "$FIXTURES/8080EXM.COM" 2>&1) || fail "8080EXM exited non-zero"
    case "$out" in
        *ERROR*) fail "8080EXM reported an ERROR group" ;;
        *"Tests complete"*) ;;
        *) fail "8080EXM output missing 'Tests complete'" ;;
    esac

    # --- assembler check: TST8080.ASM must reproduce TST8080.COM --------
    say "assembler check: TST8080.ASM -> TST8080.COM"
    mkdir -p target/verify
    "$I8080" asm "$FIXTURES/TST8080.ASM" -o target/verify/tst8080.bin \
        || fail "assembling TST8080.ASM failed"
    size=$(wc -c < target/verify/tst8080.bin | tr -d ' ')
    # The .COM is the program zero-padded to a whole 128-byte record: 1536 bytes.
    [ "$size" -le 1536 ] || fail "assembled output is $size bytes, expected at most 1536"
    cp target/verify/tst8080.bin target/verify/tst8080.padded
    dd if=/dev/zero bs=1 count=$((1536 - size)) >> target/verify/tst8080.padded 2>/dev/null
    cmp target/verify/tst8080.padded "$FIXTURES/TST8080.COM" \
        || fail "assembled bytes differ from TST8080.COM (see TST8080.PRN for expected bytes)"
else
    warn "SKIP: CPU-test fixtures unavailable; CPU/assembler checks not run"
fi

say "OK: all checks passed"