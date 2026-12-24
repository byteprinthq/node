#!/usr/bin/env bash
# The finished program for both kinds of machine, into ../bin, where the panel hands it out from.
set -e; cd "$(dirname "$0")"; mkdir -p ../bin
RUN="-v $(cd .. && (pwd -W 2>/dev/null || pwd))/bin:/out" ./dev.sh sh -c 'set -e
for t in '"${ONLY:-x86_64 aarch64}"'; do
  cargo build --locked --release --target $t-unknown-linux-musl
  # Beside it first: something may run from the old file.
  cp /target/$t-unknown-linux-musl/release/byteprint-node /out/new-$t && mv /out/new-$t /out/byteprint-node-$t
done
# The list a release is signed with (docs/releasing.md). A list from before, or its signature, would be wrong now.
cd /out && rm -f SHA256SUMS.sig && { echo "# $(/out/byteprint-node-x86_64 version)"; sha256sum byteprint-node-*; } > SHA256SUMS
ls -l /out'
