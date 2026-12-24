#!/usr/bin/env bash
# What a backup says about what it does not hold, names that are nearly the same, and a restore that must not lose anything.   tests/holes.sh
BENCH=${BENCH:-byteprint-live1}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; wrong=0
folder=/var/lib/$BENCH/data/0e570e57-0000-4000-8000-0e570e570e57; place='{"password":"only for a test here","store":{"kind":"local","name":"holes"}}'
docker cp live.php $panel:/tmp/node-live.php >/dev/null
live() { docker exec -e DISK=2000 $panel php /tmp/node-live.php own "$@"; }
at() { docker exec -w $folder $node sh -c "$1"; }
root() { docker run --rm -v $folder:/f -w /f alpine:3 sh -c "$1"; }
see() { # <name> <text wanted> <text>
  if grep -qF -- "$2" <<< "$3"; then echo "ok    $1"; else echo "WRONG $1: wanted $2 in: $3" | cut -c1-900; wrong=1; fi
}
id() { grep -o '"id":"[0-9a-f]\{64\}"' <<< "$1" | head -1 | cut -d'"' -f4; }
root 'rm -rf ./* ./.[a-z]*; chown 988:988 .'
see 'ready' true "$(live isReady)"; root 'chown 0:0 .'; see 'not ready before the first start' false "$(live isReady)"; root 'chown 988:988 .'
at 'echo tab > "$(printf "a\tb")"; echo line > "$(printf "a\nb")"; echo other > axb; mkdir out keep; echo x > out/file; echo x > "$(printf "keep/x\ny")"; echo x > keep/xzy; echo half > .a.byteprint-part; echo mine > settings'
root 'echo secret > locked; chmod 600 locked'
now=$(live backup "[$place,[\"/out\",\"/keep/x?y\",\"!/keep/xzy\"]]"); first=$(id "$now")
see 'not whole' '"complete":false' "$now"; see 'names what it could not read' '"unread":["locked"],"unread_count":1' "$now"
see 'names what it left out' '["out","ignored"]' "$now"; see 'a half file, too' '[".a.byteprint-part","part"]' "$now"; see 'a name with a line break' '["keep/x\ny","ignored"]' "$now"
see 'how many' '"left_out_count":3' "$now"; see 'size of a small backup is there' '"size":' "$(grep -v '"size":0,' <<< "$now")"
see 'the neighbour is saved, the other is not' 'keep xzy 1' "keep $(live backupFiles "[$place,\"$first\",\"keep\"]" | grep -o '"name":"[^"]*"' | cut -d'"' -f4 | tr '\n' ' ')$(live backupFiles "[$place,\"$first\",\"keep\"]" | grep -o '"name"' | wc -l)"
root 'rm locked'; see 'whole' '"complete":true' "$(live backup "[$place]")"
at 'for f in a*; do echo changed > "$f"; done'
live restore "[$place,\"$first\",[\"a\\nb\"]]" >/dev/null; see 'only the one with the line break' 'line changed changed' "$(at 'echo $(cat "$(printf "a\nb")" "$(printf "a\tb")" axb)')"
live restore "[$place,\"$first\",[\"a\\tb\"]]" >/dev/null; see 'only the one with the tab' 'line tab changed' "$(at 'echo $(cat "$(printf "a\nb")" "$(printf "a\tb")" axb)')"
echo "-- guard"
at 'echo changed > settings; echo new > new'; now=$(id "$(live backup "[$place]")"); at 'echo later > later; echo "changed again" > settings'
guard="\"guard\":{\"place\":$place,\"id\":\"$now\"}"
end=$(live restore "[$place,\"$first\",[],true,{$guard}]"); see 'stops' not_held "$end"; see 'says which' '"later","settings"' "$end"; see 'and how many, with the half file' '"count":3' "$end"
see 'nothing was changed' 'changed again new later' "$(at 'echo $(cat settings new later)')"
see 'never the names of hidden ones' '"hidden":1' "$(docker exec -e DISK=2000 -e HIDDEN='later' $panel php /tmp/node-live.php own restore "[$place,\"$first\",[],true,{$guard}]" | grep -v '"later"')"
sum=$(grep -o '"sum":"[0-9a-f]*"' <<< "$end" | cut -d'"' -f4); at 'echo more > more'
see 'another list stops again' not_held "$(live restore "[$place,\"$first\",[],true,{\"guard\":{\"place\":$place,\"id\":\"$now\",\"let_go\":\"$sum\"}}]")"; at 'rm more'
see 'a person said so' '"status":"done"' "$(live restore "[$place,\"$first\",[],true,{\"verify\":true,\"guard\":{\"place\":$place,\"id\":\"$now\",\"let_go\":\"$sum\"}}]")"
see 'as it was' 'mine axb keep settings' "$(at 'echo $(cat settings) $(ls -d axb keep settings new later 2>/dev/null)')"
now=$(id "$(live backup "[$place]")"); see 'all is held' '"status":"done"' "$(live restore "[$place,\"$first\",[],true,{\"guard\":{\"place\":$place,\"id\":\"$now\"}}]")"
echo "-- tags"; tagged=$(live tag "[$place,[\"$now\"],[\"locked\"]]"); see 'a new id for the old one' "\"ids\":{\"$now\":\"" "$tagged"; see 'the tag is there' '"tags":["locked"]' "$(live backups "[$place]")"
echo "-- update: a running job ends, a new one has to try again"
at 'head -c 900000000 /dev/urandom > big'; since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
(live backup "[$place]" >/dev/null) & for n in $(seq 60); do docker logs --since "$since" $node 2>&1 | grep -q '^backup server=' && break; sleep 0.2; done
# Asking goes on in the panel until the program is gone: starting each question from here can take longer than the backup.
docker exec $panel sh -c 'for n in $(seq 40); do php /tmp/node-live.php own scan; done' > "${TMPDIR:-/tmp}/holes-asked" 2>&1 & sleep 1; docker kill -s USR1 $node >/dev/null
wait; see 'new ones wait' updating "$(cat "${TMPDIR:-/tmp}/holes-asked")"; rm -f "${TMPDIR:-/tmp}/holes-asked"
see 'then the program ends' 'exited 0' "$(docker inspect $node --format '{{.State.Status}} {{.State.ExitCode}}')"; docker start $node >/dev/null; sleep 2
see 'the running one ended well' ' Done' "$(docker logs --since "$since" $node 2>&1 | sed -n '/ends as soon/,/listens/p' | grep ' backup ')"
root 'rm -rf ./* ./.[a-z]*'; docker exec $node rm -rf /var/lib/byteprint-node/backups/holes; exit $wrong
