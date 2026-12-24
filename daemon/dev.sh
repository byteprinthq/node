#!/usr/bin/env bash
# Everything about the program happens in a container: dev.sh cargo test | dev.sh cargo build --release
# THIRD-PARTY.md and resources/ lie above the project here, too, because the program holds their texts.
# The caches are two named volumes (byteprint-node-cargo, byteprint-node-target).
set -e; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1
here=$(pwd -W 2>/dev/null || pwd)
# Six cores at most, and never more than there are.
have=$(docker info -f '{{.NCPU}}'); [ "$have" -lt 6 ] || have=6
docker image inspect byteprint-node-dev:1 >/dev/null 2>&1 || docker build -q -t byteprint-node-dev:1 -f dev.Dockerfile . >/dev/null
exec docker run --rm -e CARGO_BUILD_JOBS ${RUN:-} --cpus "${CPUS:-$have}" --memory 6g -v "$here:/src" -v "$here/../THIRD-PARTY.md:/THIRD-PARTY.md:ro" -v "$here/../resources:/resources:ro" -v byteprint-node-cargo:/usr/local/cargo/registry -v byteprint-node-target:/target \
  -e CARGO_TARGET_DIR=/target -w /src byteprint-node-dev:1 "$@"
