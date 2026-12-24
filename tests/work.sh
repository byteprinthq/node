#!/usr/bin/env bash
# One turn: THIRD-PARTY.md, tests, then the program for this kind of machine. NOTEST=1 leaves the tests out.
cd "$(dirname "$0")/../daemon"
../tests/licences.sh || exit 1
[ -n "$NOTEST" ] || ./dev.sh cargo test $ONLYTEST 2>&1 | grep -v "Compiling\|Checking" | tail -150 | tee ../tests/out.txt
grep -q "^error\|test result: FAILED" ../tests/out.txt && [ -z "$NOTEST" ] && exit 1
ONLY=${KIND:-x86_64} ./build.sh 2>&1 | grep -v Compiling | tail -60
