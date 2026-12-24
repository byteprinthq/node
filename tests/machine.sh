#!/usr/bin/env bash
# The real installer on a machine with systemd (a container), against a test panel (BENCH, or byteprint-live1).   tests/machine.sh up|attack|remove|down
#   attack: the user of the servers puts links where root works during the pairing, and looks for the code   remove: --remove, and what is left
cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; BENCH=${BENCH:-byteprint-live1}; panel=$BENCH-panel-1; name=byteprint-node-machine
docker cp machine.php $panel:/tmp/node-machine.php >/dev/null
if [ "$1" = down ]; then
  docker exec $panel php /tmp/node-machine.php down; docker rm -f $name; exit   # the image stays
fi
# The panel calls itself localhost:<port>, which leads nowhere from here.
run() { docker exec -e CODE="$code" $name sh -c "(echo pairing_code=\$CODE; curl -fsSL http://panel/extensions/node/install.sh | sed 's|http://localhost:[0-9]*|http://panel|') | sh -s -- $*"; }
at() { docker exec $name sh -c "$1"; }
if [ "$1" = attack ]; then
  rights() { at 'stat -c "%U:%G %a %n" /etc /etc/shadow /etc/passwd /root /usr/local/lib/byteprint-node/*'; }
  before=$(rights); wrong=0; seen=$(mktemp)
  # From another node's pairing on, a program that was taken over could have done this.
  for way in 'rm -rf backups && ln -s /etc backups' 'mv tls.key kept.key; ln -s /etc/shadow tls.key' 'rm -rf fetch; ln -s /root fetch; ln -s /etc/new jobs.json'; do
    docker exec -u 988 -w /var/lib/byteprint-node $name sh -c "$way"
    code=$(docker exec $panel php /tmp/node-machine.php up)
    # Everybody may read the list of programs; the code must never be in it.
    docker exec -u 988 -e LOOK="${code:0:20}" $name sh -c 'for n in $(seq 400); do case $(cat /proc/[0-9]*/cmdline 2>/dev/null | tr "\0" " ") in *"$LOOK"*) echo seen; break;; esac; sleep 0.05; done' > "$seen" &
    looks=$!; run --plain-http 2>&1 | tail -2; wait $looks
    [ "$(rights)" = "$before" ] && echo "ok    $way" || { echo "WRONG $way"; rights; wrong=1; }
    [ ! -s "$seen" ] || { echo 'WRONG the code stands in the list of programs'; wrong=1; }
    docker exec -u 988 -w /var/lib/byteprint-node $name sh -c 'for one in backups tls.key fetch jobs.json; do [ -L $one ] && rm $one; done; [ ! -f kept.key ] || mv kept.key tls.key'
  done
  exit $wrong
fi
if [ "$1" = remove ]; then
  at 'mkdir -p /var/lib/byteprint-node/backups/one; echo x > /var/lib/byteprint-node/backups/one/file; ls -d /var/lib/private/byteprint-proxy /var/lib/byteprint-proxy; stat -c "%U:%G %a" /var/lib/pterodactyl/volumes'
  at "curl -fsSL http://panel/extensions/node/install.sh | sh -s -- --remove"
  at 'find / -xdev -name "*byteprint*" -not -path "/proc/*" 2>/dev/null; find /var/lib/byteprint-node; stat -c "%U:%G %a" /var/lib/pterodactyl/volumes; systemctl list-units --all --no-pager | grep -c byteprint'
  exit
fi
docker rm -f $name >/dev/null 2>&1
docker run -d --name $name --hostname machine --network ${BENCH}_default --network-alias machine --privileged --cgroupns private --tmpfs /run --tmpfs /tmp --memory 1g byteprint-node-machine:1 >/dev/null
sleep 3
code=$(docker exec $panel php /tmp/node-machine.php up)
run --with restic,caddy --plain-http
docker exec $name sh -c 'systemctl --no-pager status byteprint-node byteprint-proxy | cut -c1-150; systemd-analyze security --no-pager byteprint-node byteprint-proxy | tail -1; systemd-analyze security --no-pager byteprint-node | tail -1; ls -la /etc/byteprint-node /var/lib/byteprint-node /usr/local/lib/byteprint-node; ls -ld /var/lib/pterodactyl/volumes'
