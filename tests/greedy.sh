#!/usr/bin/env bash
# The owner of one server, or a machine outside, wants all the memory or all the places. The program has to stay there for
# everybody else.   BENCH=byteprint-<own> tests/greedy.sh   (needs private_networks = ["127.0.0.1/32"]; restarts nothing itself)
BENCH=${BENCH:?only on a bench of your own}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; wrong=0
folder=/var/lib/$BENCH/data/0e570e57-0000-4000-8000-0e570e570e57; other=$(docker exec $node ls -t /var/lib/$BENCH/data | grep -v '^0e570e57\|^\.' | grep -- '-' | head -1)
docker cp live.php $panel:/tmp/node-live.php >/dev/null; docker cp trap.php $panel:/tmp/node-trap.php >/dev/null
live() { docker exec -e DISK=2000 $panel php /tmp/node-live.php "$@"; }
kills() { docker inspect $node --format '{{.State.StartedAt}} {{.State.OOMKilled}} {{.RestartCount}}'; docker exec $node sh -c 'cat /sys/fs/cgroup/memory.events' 2>/dev/null | grep oom_kill; }
most() { docker exec $node cat /sys/fs/cgroup/memory.peak 2>/dev/null | awk '{ printf "%d MB at most so far", $1 / 1048576 }'; }
alive() { # <name>
  now=$(kills); if [ "$(docker inspect $node --format '{{.State.Running}}')" = true ] && [ "$now" = "$before" ]; then echo "ok    $1: the program is there ($(most))"; else echo "WRONG $1: it was ended. $now"; docker start $node >/dev/null; sleep 2; before=$(kills); wrong=1; fi
}
see() { if [[ $3 == *"$2"* ]]; then echo "ok    $1"; else echo "WRONG $1: wanted $2 in: $3" | cut -c1-600; wrong=1; fi; }
put() { docker run --rm -i -v /var/lib/$BENCH/data:/d alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e sh -c "mkdir -p /d/${folder##*/} && cat > /d/${folder##*/}/$1 && chown -R 988:988 /d/${folder##*/}"; }
clean() { docker exec $node sh -c "rm -rf $folder/* $folder/.[a-z]*"; }
before=$(kills); trap 'docker exec $panel sh -c "pkill -f node-trap.php" 2>/dev/null' EXIT
ftp() { echo "[{\"kind\":\"ftp\",\"host\":\"127.0.0.1\",\"port\":$1,\"user\":\"a\",\"password\":\"b\",\"tls\":\"none\"}${2:+,$2}]"; }

echo "-- one archive with 20000 finds, all with names of 65000 signs above them"
python -c '
import io, sys, zipfile
test = "".join([r"X5O!P%@AP[4\PZX54(P^)7CC)7}$", "EICAR-STANDARD-ANTIVIRUS", "-TEST-FILE!$H+H*"]).encode()
def pack(names, data):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zip:
        for name in names: zip.writestr(name, data)
    return out.getvalue()
sys.stdout.buffer.write(pack(["b" + "a" * 64990], pack(["c" + "a" * 64990], pack(map(str, range(20000)), test))))' | put one.jar
end=$(live own scan); echo "$end" | cut -c1-200; see 'the scan ends well, and says that there is more' '"early":true' "$end"; alive scan; clean

echo "-- a listing without end"
docker exec -d $panel php /tmp/node-trap.php names 7021; sleep 1
end=$(live own look "$(ftp 7021)"); see 'a look at it' '"trouble":"too_many"' "$end"; alive look
end=$(live own fetch "$(ftp 7021 '{"folder":""}')"); see 'a fetch from it' too_many "$end"; alive fetch

echo "-- eight slow questions of one server to a machine that says nothing"
docker exec -d $panel php /tmp/node-trap.php silence 7022; sleep 1
for n in 1 2 3 4 5 6 7 8; do live own look "$(ftp 7022)" >/dev/null 2>&1 & done; sleep 1.5
end=$(live $other sizes '[]'); see "the sizes of another server" '"files"' "$end"; echo "$end" | tail -1
end=$(live own search '{"text":"x"}'); if grep -q busy <<< "$end"; then see 'and its own search' files "$end"; else echo "ok    and its own search"; fi; echo "$end" | tail -1
wait; alive 'slow questions'
echo "-- callers who go away leave nothing behind"
for n in 1 2 3 4; do docker exec $panel timeout 1 php /tmp/node-live.php own look "$(ftp 7022)" >/dev/null 2>&1 & done; wait; sleep 1
started=$(date +%s%N); live own look "$(ftp 7021)" >/dev/null; took=$((($(date +%s%N) - started) / 1000000)); [ $took -lt 9000 ] && echo "ok    the next look has a place at once ($took ms)" || { echo "WRONG the next look waited $took ms"; wrong=1; }
clean; exit $wrong
