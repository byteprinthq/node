#!/usr/bin/env bash
# Private keys against a real SSH machine: good ones open it, those that want much memory or work are refused before anything is done.
#   BENCH=byteprint-<own> tests/keys.sh     (after far.sh up; needs private_networks with the network of the bench)
BENCH=${BENCH:?only on a bench of your own}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; wrong=0
folder=/var/lib/$BENCH/data/0e570e57-0000-4000-8000-0e570e570e57
docker cp live.php $panel:/tmp/node-live.php >/dev/null; docker cp putty.php $panel:/tmp/node-putty.php >/dev/null
live() { docker exec -e DISK=2000 $panel php /tmp/node-live.php own "$@" 2>&1; }
see() { if [[ $3 == *"$2"* ]]; then echo "ok    $1"; else echo "WRONG $1: wanted $2 in: $3" | cut -c1-600; wrong=1; fi; }
memory() { docker exec $node cat /sys/fs/cgroup/memory.$1 | awk '{ printf "%d MB", $1 / 1048576 }'; }
state() { docker inspect $node --format '{{.State.StartedAt}} {{.State.Running}} {{.State.OOMKilled}}'; }
source() { echo "{\"kind\":\"sftp\",${1#\{}"; }
place() { echo "[{\"password\":\"only for a test here\",\"store\":{\"kind\":\"sftp\",\"folder\":\"saved/keys\",\"login\":$1}}]"; }
machine=$(live look '[{"kind":"sftp","host":"far","user":"somebody","password":"x"}]' | grep -o 'SHA256:[A-Za-z0-9+/]*' | head -1); see 'the machine names its key' SHA256: "$machine"

echo "-- two keys of PuTTY at once, 1 GB each"
docker restart $node >/dev/null; sleep 2; before=$(state); echo "      before: $(memory current)"
bad=$(docker exec $panel php /tmp/node-putty.php "$machine")
live look "[$(source "$bad")]" > quick/one & live look "[$(source "$bad")]" > quick/two & wait
for n in one two; do see "look $n is refused" '"trouble":"putty_key"' "$(cat quick/$n)"; done; rm -f quick/one quick/two
see 'a fetch, too' putty_key "$(live fetch "[$(source "$bad"),{\"folder\":\"old\",\"to\":\"in\"}]")"
live backup "$(place "$bad")" > quick/one & live backups "$(place "$bad")" > quick/two & wait
for n in one two; do see "a backup there ($n), too" putty_key "$(cat quick/$n)"; done; rm -f quick/one quick/two
hidden=$(docker exec $panel php /tmp/node-putty.php "$machine" 1); see 'with signs before it that nobody sees' putty_key "$(live look "[$(source "$hidden")]")"
if [ "$(state)" = "$before" ]; then echo "ok    the program is there. after: $(memory current), at most $(memory peak)"; else echo "WRONG it was ended: $(state)"; wrong=1; fi
docker start $node >/dev/null; sleep 1

echo "-- keys that are good"
docker exec byteprint-node-far sh -c 'cd /tmp && rm -f good* && ssh-keygen -q -t ed25519 -N "" -f good1 && ssh-keygen -q -t ed25519 -N secret -f good2 && ssh-keygen -q -t rsa -b 3072 -m PEM -N "" -f good3 && ssh-keygen -q -t ecdsa -m PEM -N "" -f good4 && ssh-keygen -q -t ecdsa -m PKCS8 -N "" -f good5 && ssh-keygen -q -t rsa -b 2048 -m PEM -N secret -f good6
  cat good?.pub >> /home/somebody/.ssh/authorized_keys'
login() { docker exec byteprint-node-far cat /tmp/good$1 | python -c 'import json, sys; print(json.dumps({"host": "far", "user": "somebody", "host_key": sys.argv[1], "passphrase": sys.argv[2] or None, "key": sys.stdin.read()}))' "$machine" "$2"; }
for n in 1 3 4 5; do see "key $n" '"name":"old"' "$(live look "[$(source "$(login $n)")]")"; done
see 'key 2, with a passphrase' '"name":"old"' "$(live look "[$(source "$(login 2 secret)")]")"; see 'and with a wrong one' '"trouble":"key"' "$(live look "[$(source "$(login 2 other)")]")"
see 'key 6, in the old encrypted format, is refused' '"trouble":"key"' "$(live look "[$(source "$(login 6 secret)")]")"
docker exec -i $node sh -c "mkdir -p $folder && echo hello > $folder/a.txt"
see 'a backup with key 2' '"status":"done"' "$(live backup "$(place "$(login 2 secret)")")"; see 'and it is there' '"files"' "$(live backups "$(place "$(login 2 secret)")")"
docker exec $node sh -c "rm -rf $folder/* $folder/.[a-z]*"; docker exec byteprint-node-far sh -c 'rm -rf /tmp/good* /home/somebody/saved/keys'; exit $wrong
