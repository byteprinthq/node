#!/usr/bin/env bash
# One turn: clippy, which has to be silent, and the tests.
cd "$(dirname "$0")/../daemon"; ./dev.sh sh -c "cargo clippy --locked --all-targets -- -D warnings && cargo test --locked" 2>&1 | grep -v "Compiling\|Checking" | tail -150
MSYS_NO_PATHCONV=1 ./dev.sh sh -c 'cargo run -q --locked -- licences | cmp - /THIRD-PARTY.md && echo "licences are inside"'
