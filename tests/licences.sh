#!/usr/bin/env bash
# Writes THIRD-PARTY.md from the crates that are really in the programs. Run it after every change of Cargo.lock; work.sh does it before it builds.
set -e; cd "$(dirname "$0")/.."; export MSYS_NO_PATHCONV=1; here=$(pwd -W 2>/dev/null || pwd)
grep -q '^FROM rust:1\.89-' daemon/dev.Dockerfile || { echo "Another Rust: renew daemon/licences/std and rust.txt, then this line and the text in scripts/licences.mjs."; exit 1; }
rm -rf tests/quick/licences; mkdir -p tests/quick/licences
RUN="-v $here/tests/quick/licences:/out" daemon/dev.sh sh -c 'set -e
cargo fetch --locked -q
for kind in x86_64 aarch64; do cargo metadata --locked --offline --format-version 1 --filter-platform $kind-unknown-linux-musl > /out/$kind.json; done
cd /usr/local/cargo/registry/src/*/
for crate in *; do
  for file in $(find "$crate" -maxdepth 1 -type f | grep -iE "/(un)?licen[cs]e|/copying|/copyright|/notice"); do mkdir -p "/out/crates/$crate"; cp "$file" "/out/crates/$crate/"; done
done'
node scripts/licences.mjs tests/quick/licences
