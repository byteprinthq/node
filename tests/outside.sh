#!/usr/bin/env bash
# git and an S3 place for real, files that begin with a dot over FTP, and a name whose address changes between two questions.
#   BENCH=byteprint-<own> tests/outside.sh <password of far.sh>     (changes private_networks of the bench, and puts it back)
BENCH=${BENCH:?only on a bench of your own}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; word=$1; wrong=0
volume=$node-config; folder=/var/lib/$BENCH/data/0e570e57-0000-4000-8000-0e570e570e57; alpine=alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
docker cp live.php $panel:/tmp/node-live.php >/dev/null; docker cp names.php $panel:/tmp/node-names.php >/dev/null
live() { docker exec -e DISK=2000 $panel php /tmp/node-live.php own "$@"; }
see() { if [[ $3 == *"$2"* ]]; then echo "ok    $1"; else echo "WRONG $1: wanted $2 in: $3" | cut -c1-600; wrong=1; fi; }
far=$(docker inspect byteprint-node-far --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}')
allow() { docker run --rm -v $volume:/c $alpine sed -i "s|^private_networks = .*|private_networks = [$1]|" /c/config.toml; docker restart $node >/dev/null; sleep 1; }
before=$(docker run --rm -v $volume:/c $alpine sed -n 's/^private_networks = \[\(.*\)\]/\1/p' /c/config.toml); allow "\"$far/32\""
echo "-- git, and a place at S3"
git='{"kind":"git","address":"https://github.com/octocat/Hello-World.git"}'
see 'the branches' master "$(live look "[$git]")"
see 'a clone' '"status":"done"' "$(live fetch "[$git,{\"to\":\"clone\"}]")"; see 'its file' README "$(docker exec $node ls $folder/clone)"
s3() { echo "{\"password\":\"only for a test here\",\"store\":{\"kind\":\"s3\",\"address\":\"http://$1:${3:-9000}/box/${2:-a}\",\"key\":\"testkey\",\"secret\":\"$word\",\"in_path\":true}}"; }
see 'a backup to S3' '"status":"done"' "$(live backup "[$(s3 far)]")"; see 'it is there' '"files"' "$(live backups "[$(s3 far)]")"
echo "-- FTP as vsftpd is delivered: names that begin with a dot"
ftp="{\"kind\":\"ftp\",\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\",\"tls\":\"none\"}"
docker exec byteprint-node-far sh -c 'cd /home/somebody/old && echo x > .hidden && mkdir -p .dir && echo y > .dir/z && chown -R somebody .hidden .dir'
see 'a look names them' .hidden "$(live look "[$ftp,\"old\"]")"
see 'a fetch' '"status":"done"' "$(live fetch "[$ftp,{\"folder\":\"old\",\"to\":\"ftp\"}]")"; see 'brings them' '.hidden' "$(docker exec $node ls -A $folder/ftp)"; see 'and what is in them' z "$(docker exec $node ls -A $folder/ftp/.dir)"
echo "-- a name that leads to a machine outside, then to this one, then outside again"
old=$(docker exec $panel cat /etc/resolv.conf); docker exec -u root $panel sh -c 'rm -f /tmp/names-hits; echo nameserver 127.0.0.1 > /etc/resolv.conf'
docker exec -u root -d $panel php /tmp/node-names.php "$far"; sleep 1
for n in 1 2 3; do
  live look '[{"kind":"git","address":"http://swap.test:22/a.git"}]' >/dev/null; live look '[{"kind":"archive","address":"http://swap.test:22/a.zip"}]' >/dev/null
  live fetch '[{"kind":"archive","address":"http://swap.test:22/a.zip"},{"to":"zip"}]' >/dev/null; live backups "[$(s3 swap.test a 22)]" >/dev/null
done
hits=$(docker exec -u root $panel cat /tmp/names-hits); see 'the name was asked for, and led inside, too' 'said 127.0.0.1' "$hits"
if [[ $hits == *INSIDE* ]]; then echo "WRONG something connected to 127.0.0.1"; wrong=1; else echo "ok    nothing ever connected to 127.0.0.1 ($(grep -c said <<< "$hits" 2>/dev/null) answers)"; fi
docker exec $panel php -r '@fsockopen("127.0.0.1", 22);'; sleep 0.5; see 'and it would have been seen' INSIDE "$(docker exec -u root $panel cat /tmp/names-hits)"
echo "$old" | docker exec -u root -i $panel sh -c 'cat > /etc/resolv.conf; for p in /proc/[0-9]*; do grep -q node-names $p/cmdline 2>/dev/null && [ ${p#/proc/} != $$ ] && kill ${p#/proc/}; done; rm -f /tmp/names-hits'
docker exec $node sh -c "rm -rf $folder/* $folder/.[a-z]*"; allow "$before"; exit $wrong
