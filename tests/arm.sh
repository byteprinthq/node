#!/usr/bin/env bash
# One turn: the dev image as its Dockerfile says, then the program for arm64.
cd "$(dirname "$0")/../daemon"; export MSYS_NO_PATHCONV=1
docker build -q -t byteprint-node-dev:1 -f dev.Dockerfile . || exit 1
../tests/licences.sh || exit 1
ONLY=aarch64 ./build.sh 2>&1 | grep -v Compiling | tail -40
