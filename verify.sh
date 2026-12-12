#!/bin/sh
# verify.sh — run this repo's own checks: format, lint, tests, build.
# Exits non-zero on any failure. Mirrors the CI set required by GOAL.md
# (build, tests, clippy, fmt).
set -e

cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
    echo "verify.sh: FAIL — cargo not found in PATH" >&2
    exit 1
fi

if [ ! -f Cargo.toml ]; then
    # Bootstrap stage: the repo is brief-only (GOAL.md spec, no code yet).
    echo "verify.sh: no Cargo.toml yet — project not scaffolded, nothing to verify (pass)"
    exit 0
fi

echo "== cargo fmt --all -- --check =="
cargo fmt --all -- --check

echo "== cargo clippy --workspace --all-targets -- -D warnings =="
cargo clippy --workspace --all-targets -- -D warnings

echo "== cargo test --workspace =="
cargo test --workspace

echo "== cargo build --workspace =="
cargo build --workspace

echo "verify.sh: OK — fmt, clippy, tests and build all passed"
