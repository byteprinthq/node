#!/usr/bin/env bash
# Tries to get out of the box git and restic run in, on the program of live.sh. The folder of the second server has to be there.
#   tests/box.sh <uuid of the own server> <uuid of another>
BENCH=${BENCH:-byteprint-live1}; export MSYS_NO_PATHCONV=1; node=byteprint-node-${BENCH#byteprint-}; program=/usr/local/lib/byteprint-node/byteprint-node; all=/var/lib/$BENCH/data; wrong=0
box() { docker exec $node $program box --run /usr --run /bin --run /lib --read /etc/ssl --read /etc/resolv.conf --read /etc/hosts --read /etc/nsswitch.conf --read /etc/passwd --write /dev/null --connect 1 --write "$all/$1" -- "${@:2}" 2>&1; }
see() { # <name> <text wanted> <command…>
  if box "$own" "${@:3}" | grep -q "$2"; then echo "ok    $1"; else echo "WRONG $1"; wrong=1; fi
}
own=$1; other=$2
docker exec $node sh -c "set -e; echo own words > $all/$own/box-mine; cp /bin/busybox $all/$own/box-tool; ln -s /etc/byteprint-node/config.toml $all/$own/box-link" || exit 1
see 'reads its own server' '^own words' /bin/cat "$all/$own/box-mine"
see 'reads another server' 'Permission denied' /bin/ls "$all/$other"
see 'lists all servers' 'Permission denied' /bin/ls "$all"
see 'reads the key of the program' 'Permission denied' /bin/cat /var/lib/byteprint-node/tls.key
see 'writes to another server' 'Permission denied' /bin/touch "$all/$other/box-evil"
see 'follows a link to the settings' 'Permission denied' /bin/cat "$all/$own/box-link"
see 'looks at other programs' 'Permission denied' /bin/cat /proc/1/cmdline
see 'looks into the program' 'Permission denied' /bin/cat /proc/1/maps
see 'goes through its root' 'Permission denied' /bin/ls /proc/1/root/
see 'runs what the server brought' 'may not' "$all/$own/box-tool" id
see 'connects past the gateway' 'Could not connect' /usr/bin/git ls-remote https://github.com/octocat/Hello-World.git
docker exec $node rm "$all/$own/box-mine" "$all/$own/box-tool" "$all/$own/box-link" || exit 1
exit $wrong
