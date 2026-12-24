#!/usr/bin/env bash
# What a panel hears about a place for backups that is slow, wrong or not there.
#   BENCH=byteprint-<own> tests/places.sh <password of far.sh>     (needs private_networks with the network of the bench)
BENCH=${BENCH:?only on a bench of your own}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; word=$1; wrong=0
for file in live trap slow; do docker cp $file.php $panel:/tmp/node-$file.php >/dev/null; done
here=$(docker inspect $panel --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}'); run=$RANDOM
# <name> <wanted> <most seconds> <call> <address> [secret] [key]
try() {
  local from=$SECONDS end; end=$(docker exec $panel php /tmp/node-live.php node "$4" "[{\"password\":\"only for a test here\",\"store\":{\"kind\":\"s3\",\"address\":\"http://$5\",\"key\":\"${7:-testkey}\",\"secret\":\"${6:-$word}\",\"in_path\":true}}]" 2>&1)
  if [[ $end == *"$2"* ]] && [ $((SECONDS - from)) -le "$3" ]; then echo "ok    $1 ($((SECONDS - from)) s) $(grep -o '"detail":.*' <<< "$end" | cut -c1-160)"; else echo "WRONG $1 after $((SECONDS - from)) s: wanted $2 in: $end" | cut -c1-900; wrong=1; fi
}
slow() { docker exec -d $panel php /tmp/node-slow.php "$1" far 9000 "$2"; }
trap 'docker exec $panel sh -c "pkill -f node-slow.php; pkill -f node-trap.php" 2>/dev/null' EXIT
slow 7031 1; slow 7036 6; docker exec -d $panel php /tmp/node-trap.php silence 7022; sleep 1
try 'a right one is made' true 40 testPlace far:9000/box/a$run
try 'and is there' false 40 testPlace far:9000/box/a$run
try 'a wrong secret' '"trouble":"store_keys"' 15 testPlace far:9000/box/a$run wrong
try 'panels before 1.2.1 get the word they know' '"why":"store_keys"' 15 testPlace far:9000/box/a$run wrong
try 'an unknown key' '"trouble":"store_keys"' 15 testPlace far:9000/box/a$run "" nobody
try 'every word late by 1 s' true 56 testPlace $here:7031/box/b$run
try 'late by 6 s: too slow, and said in time' '"trouble":"too_slow"' 58 testPlace $here:7036/box/c$run
try 'the same as a job' '"status":"done"' 600 tryPlace $here:7036/box/d$run
try 'the job with a wrong secret' '"why":"store_keys"' 60 tryPlace $here:7036/box/d$run wrong
try 'one that says nothing' '"trouble":"too_slow"' 58 testPlace $here:7022/box/e
end=$(docker exec $panel php /tmp/node-live.php own backupFiles "[{\"password\":\"only for a test here\",\"store\":{\"kind\":\"s3\",\"address\":\"http://$here:7022/box/e\",\"key\":\"testkey\",\"secret\":\"$word\",\"in_path\":true}},\"$(printf 'a%.0s' $(seq 64))\",\"\",null,12]" 2>&1)
if [[ $end == *'"trouble":"too_slow"'* ]] && [ "$(grep -o '[0-9]* ms' <<< "$end" | tail -1 | cut -d' ' -f1)" -lt 15000 ]; then echo 'ok    and in the time the caller gives, for all steps together'; else echo "WRONG in the time of the caller: $end" | cut -c1-900; wrong=1; fi
try 'a closed port' '"trouble":"no_connection"' 25 testPlace far:9009/box/e
try 'a name that does not exist' '"trouble":"address_unknown"' 40 testPlace nobody.invalid:9000/box/e
try 'the servers of a closed port' '"trouble":"no_connection"' 25 backupServers far:9009/box/e
named=0; for turn in $(seq 25); do
  end=$(docker exec $panel php /tmp/node-live.php node tryPlace "[{\"password\":\"only for a test here\",\"store\":{\"kind\":\"sftp\",\"folder\":\"saved/new\",\"login\":{\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\"}}}]" 2>&1)
  [[ $end == *'"code":"host_unknown"'*SHA256:* ]] && named=$((named + 1)) || last=$end
done
if [ $named = 25 ]; then echo 'ok    a new SFTP machine names its key, 25 times in a row'; else echo "WRONG a new SFTP machine named its key $named times of 25: $last" | cut -c1-900; wrong=1; fi
docker exec byteprint-node-far sh -c "rm -rf /srv/s3/box/?$run"; exit $wrong
