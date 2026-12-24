#!/usr/bin/env bash
# The names of a whole node: all of them, or `too_many`, never a part. Writes proxy.json of the bench by hand, and puts it back.   BENCH=byteprint-<own> tests/names.sh
BENCH=${BENCH:?only on a bench of your own}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; volume=$node-state; wrong=0
alpine=alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
docker cp live.php $panel:/tmp/node-live.php >/dev/null
state() { docker run --rm -i -v $volume:/s $alpine sh -c "$1"; }
names() { # <how many> <bytes of its two headers>
  python -c '
import json, sys
print(json.dumps({"n%d.test.example" % n: {"server": "0e570e57-0000-4000-8000-0e570e570e57", "address": "127.0.0.1", "port": 64159, "headers": {"X-One": "a" * (int(sys.argv[2]) // 2), "X-Two": "a" * (int(sys.argv[2]) // 2)}} for n in range(int(sys.argv[1]))}))' "$1" "$2" | state 'cat > /s/proxy.json; chown 988:988 /s/proxy.json; chmod 600 /s/proxy.json'
  docker restart $node >/dev/null; sleep 2; docker exec $panel php -d memory_limit=512M /tmp/node-live.php node allNames
}
see() { if [[ $2 == *"$3"* ]]; then echo "ok    $1"; else echo "WRONG $1: ${2:0:300}"; wrong=1; fi; }
state 'cp -p /s/proxy.json /s/names-before 2>/dev/null; true'
some=$(names 1500 1000); see 'below the limit all come' "$(grep -o '"name":' <<< "$some" | wc -l) names" '1500 names'
many=$(names 1500 3500); see 'above it: too_many, no names' "${many:0:200}" '"trouble":"too_many"'; see 'and how many are missing' "$many" 'are missing'
state 'rm /s/proxy.json; [ ! -f /s/names-before ] || mv /s/names-before /s/proxy.json'; docker restart $node >/dev/null; exit $wrong
