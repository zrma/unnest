#!/bin/sh
set -eu
python3 .ai-first/check.py
python3 scripts/check-publication-boundary.py --self-test
python3 scripts/check-publication-boundary.py
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
