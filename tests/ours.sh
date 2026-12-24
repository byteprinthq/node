#!/usr/bin/env bash
# A folder that still belongs to root, as Wings leaves it before the first start: nothing begins, and the sentence says why.   tests/ours.sh <password of far.sh>
BENCH=${BENCH:-byteprint-live1}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; word=$1
folder=/var/lib/$BENCH/data/0e570e57-0000-4000-8000-0e570e570e57
docker cp live.php $panel:/tmp/node-live.php >/dev/null
live() { docker exec -e DISK=900 $panel php /tmp/node-live.php "$@" | tail -4; }
root() { docker run --rm -v /var/lib/$BENCH/data:/var/lib/$BENCH/data -w $folder alpine:3 sh -c "$1"; }
key=$(docker exec $panel php /tmp/node-live.php own look "[{\"kind\":\"sftp\",\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\"}]" | grep -o 'SHA256:[A-Za-z0-9+/]*' | head -1)
far="{\"kind\":\"sftp\",\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\",\"host_key\":\"$key\"}"
place="{\"password\":\"only for a test here\",\"store\":{\"kind\":\"local\",\"name\":\"more\"}}"
live own backup "[$place]"; id=$(docker exec $panel php /tmp/node-live.php own backups "[$place]" | grep -o '"id":"[0-9a-f]\{64\}"' | head -1 | cut -d'"' -f4)
root 'mkdir -p roots/mine; chown 988:988 roots/mine; chmod 755 roots'
echo "-- wants not_ours"; live own fetch "[$far,{\"folder\":\"old\",\"to\":\"roots/new/deep\"}]"; live own restore "[$place,\"$id\",[],false,{\"to\":\"roots/new\"}]"; live own pack "[$place,\"$id\",\"\",\"roots/x.zip\"]"
echo "-- wants done"; live own fetch "[$far,{\"folder\":\"old\",\"to\":\"roots/mine\"}]"
echo "-- wants one problem not_ours"; root 'rm -r roots/mine/plugins; mkdir roots/mine/plugins'; live own fetch "[$far,{\"folder\":\"old\",\"to\":\"roots/mine\"}]"
root 'rm -r roots'; docker exec $node ls -A $folder
