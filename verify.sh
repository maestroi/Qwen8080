#!/bin/sh
# verify.sh - the increment gate. Runs only what the repo itself contains:
# format check, build, lint (clippy) and the repo's own test suite.
# Exits non-zero on any failure.
#
# NOTE: the goal's acceptance checks (CP/M test verdicts, assembler byte
# compares, headless game screenshots) are NOT here on purpose - they belong
# to the plan milestones and would fail every earlier increment.
set -e

cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
    echo "verify: cargo not found in PATH" >&2
    exit 1
fi

if [ ! -f Cargo.toml ]; then
    # Bootstrap state: no Rust project yet, nothing to build or test.
    echo "verify: no Cargo.toml yet - nothing to check, OK"
    exit 0
fi

echo "verify: rustc $(rustc --version), cargo $(cargo --version)"

echo "verify: cargo fmt --check"
cargo fmt --all -- --check

echo "verify: cargo build"
cargo build --workspace --all-targets

echo "verify: cargo clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "verify: cargo test"
cargo test --workspace

echo "verify: OK"
