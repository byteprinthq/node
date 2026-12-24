#!/usr/bin/env bash
# One turn: tests, then a program that is built fast and is only for trying (bin/quick, not packed).
cd "$(dirname "$0")/../daemon"; mkdir -p ../tests/quick
RUN="-v $(cd .. && (pwd -W 2>/dev/null || pwd))/tests/quick:/out" ./dev.sh sh -c 'set -e
cargo test > /tmp/out 2>&1 || { grep -v "Compiling\|Checking" /tmp/out | tail -100; exit 1; }
grep "test result" /tmp/out
CARGO_TARGET_DIR=/target/quick CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release --target x86_64-unknown-linux-musl 2>&1 | tail -30
cp /target/quick/x86_64-unknown-linux-musl/release/byteprint-node /out/byteprint-node-x86_64; ls -l /out'
