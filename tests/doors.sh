#!/usr/bin/env bash
# A door on the program of live.sh: the list, the old list, a join, and names that are allowed.   BENCH=byteprint-<own> tests/doors.sh <port of motd_ports> <port of the server, closed>
BENCH=${BENCH:-byteprint-live1}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; port=$1; to=$2; wrong=0
docker cp live.php $panel:/tmp/node-live.php >/dev/null; docker cp ping.php $panel:/tmp/node-ping.php >/dev/null
id=$(docker exec $panel php artisan tinker --execute "echo Pterodactyl\\Models\\Allocation::where('port', $to)->first()?->server?->uuid;" | tr -d '\r' | tail -1)
live() { docker exec $panel php /tmp/node-live.php "$id" "$@"; }; ping() { docker exec $panel php /tmp/node-ping.php "$port" "$@"; }
see() { if [[ $3 == *"$2"* ]]; then echo "ok    $1"; else echo "WRONG $1: wanted $2 in: $3" | cut -c1-400; wrong=1; fi; }
see 'what this program can' '"names"' "$(live doors)"
live setDoor "[$port,$to,{\"text\":\"Back at eight\",\"refusal\":\"Try later\"}]" >/dev/null
see 'the list' 'Back at eight' "$(ping)"; see 'measures' pong "$(ping)"; see 'a join' 'Try later' "$(ping join)"
see 'the old list' '^B^@a^@c^@k' "$(docker exec $panel sh -c "printf '\\376\\001' | nc -w 2 127.0.0.1 $port | cat -v" | sed 's/\^@B\^@a/^B^@a/')"
live setDoor "[$port,$to,{\"text\":\"Back at eight\",\"refusal\":\"Try later\",\"names\":[\"Alice\"],\"stranger\":\"Only for friends\"}]" >/dev/null
see 'somebody else' 'Only for friends' "$(ping join)"
live setDoor "[$port,$to,{\"text\":\"Back at eight\",\"refusal\":\"Try later\",\"names\":[\"someBODY\"],\"stranger\":\"Only for friends\"}]" >/dev/null
see 'somebody on the list' 'Try later' "$(ping join)"
live removeDoor "[$port]" >/dev/null; see 'gone' 'no connection' "$(ping)"; exit $wrong
