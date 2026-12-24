#!/usr/bin/env bash
# Ports for names and doors, with the real installer on a machine with systemd (machine.sh): set aside at the pairing, refused, added later.   BENCH=byteprint-<own> tests/ports.sh
cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; BENCH=${BENCH:-byteprint-live1}; panel=$BENCH-panel-1; name=byteprint-node-machine; wrong=0
config=/etc/byteprint-node/config.toml; program=/usr/local/lib/byteprint-node/byteprint-node
docker cp machine.php $panel:/tmp/node-machine.php >/dev/null; docker cp ports.php $panel:/tmp/node-ports.php >/dev/null
at() { docker exec $name sh -c "$1" 2>&1; }; php() { docker exec $panel php /tmp/node-ports.php "$@" 2>&1; }
script="curl -fsSL http://panel/extensions/node/install.sh | sed 's|http://localhost:[0-9]*|http://panel|'"
connect() { docker exec -e CODE="$(docker exec $panel php /tmp/node-machine.php up)" $name sh -c "(echo pairing_code=\$CODE; $script) | sh -s -- --plain-http $*" 2>&1; }
again() { at "($script) | sh -s -- --plain-http $*"; }
# see <name> <answer> <text that has to be in it>...   A text that begins with ! must not be in it.
see() {
  local name=$1 end=$2 text; shift 2
  for text; do
    if [[ $text == !* ]]; then [[ $end != *"${text:1}"* ]] && continue; else [[ $end == *"$text"* ]] && continue; fi
    echo "WRONG $name: wanted $text in: $end" | cut -c1-1200; wrong=1; return
  done
  echo "ok    $name"
}
docker exec $panel php /tmp/node-machine.php down; docker rm -f $name >/dev/null 2>&1
docker run -d --name $name --hostname machine --network ${BENCH}_default --network-alias machine --privileged --cgroupns private --tmpfs /run --tmpfs /tmp --memory 1g byteprint-node-machine:1 >/dev/null
sleep 3; docker exec $panel php /tmp/node-machine.php up >/dev/null; php add 25565 25566 25701 >/dev/null

echo '== refused'
end=$(connect --no-motd-ports); see 'connected without' "$end" 'No ports were set aside' 'Done.'
see 'the file has none' "$(at "cat $config")" '!motd_ports' '"25565-25566"' '"25701"'
see 'the panel knows' "$(php state)" '"motd_ports":null' '"motd":false' '"closed":[]'; see 'and says why' "$(php why)" '"no_ports"'; see 'doors say it, too' "$(php doors)" '"trouble":"no_ports"'
see 'the command of the page' "$(php command '{"connect":false,"ports":true,"plain":true,"with":[]}')" ' --ports --plain-http"' '!pairing_code' '!--no-motd'
see 'and without ports' "$(php command '{"connect":true,"aside":false,"with":[]}')" ' --no-motd-ports'

echo '== one command later'
at "sed -i 's/^volumes = /# a word of mine\nvolumes = /; s/^private_networks = .*/private_networks = [\"10.0.0.5\"] # storage/' $config; echo '# the end' >> $config; systemctl restart byteprint-node"
end=$(again --ports); see 'set aside, past the allocation 25701' "$end" 'motd_ports): 25720-25739, TCP' 'firewall' 'all ports of servers already' 'Done.'
see 'the rest of the file is as it was' "$(at "cat $config")" '# a word of mine' '# storage' '# the end' 'motd_ports = "25720-25739"'
see 'rights of the file' "$(at "stat -c '%U:%g %a' $config")" 'root:988 640'
see 'the panel knows' "$(php state)" '"motd_ports":[25720,25739]' '"motd_used":0' '"motd":true'; see 'a free one' "$(php doors)" '"one":25720'
see 'nothing listens there' "$(at 'cat /proc/net/tcp /proc/net/tcp6')" '!:6478'

echo '== new allocations'
php add 25567 30120 30121 >/dev/null; see 'the page sees them' "$(php state)" '"closed":["25567","30120-30121"]'
end=$(again --ports); see 'opened' "$end" 'these, too (server_ports): 25565-25567, 30120-30121.' 'as before (motd_ports): 25720-25739' 'Done.'
see 'in the file' "$(at "cat $config")" '["25565-25567", "25701", "30120-30121"]' 'motd_ports = "25720-25739"' '# a word of mine'; see 'nothing is closed' "$(php state)" '"closed":[]'
before=$(at "stat -c '%i %Y' $config"); see 'again: nothing to do' "$(at "$program ports --plain-http")" 'stays as it is'; see 'and nothing was written' "$(at "stat -c '%i %Y' $config")" "$before"

echo '== what an owner decided stays'
at "sed -i 's/^motd_ports = .*/motd_ports = \"4000-4001\"/' $config"; see 'own ports' "$(connect)" '!Set aside for' 'Done.'; see 'after connecting again, too' "$(at "cat $config")" 'motd_ports = "4000-4001"'
at "sed -i '/^motd_ports/d; s/^off = .*/off = [\"motd\"]/' $config"; see 'switched off' "$(at "$program ports --plain-http")" 'No ports were set aside'; see 'so none in the file' "$(at "cat $config")" '!motd_ports'
at "sed -i '/^motd_ports/d; s/^off = .*/off = []/' $config; echo '1024 65535' > /proc/sys/net/ipv4/ip_local_port_range"; see 'Linux takes all ports itself' "$(at "$program ports --plain-http")" 'no 20 free ports'
at "echo '25000 60999' > /proc/sys/net/ipv4/ip_local_port_range"; see 'connecting sets them aside, below those of Linux' "$(connect)" 'motd_ports): 20000-20019, TCP' 'Done.'

echo '== what must not work'
see 'http needs a yes' "$(at "$program ports")" 'no https'; see 'only root' "$(docker exec -u 988 $name $program ports --plain-http 2>&1)" '!Written'
see 'nonsense' "$(at "$program ports --x")" 'There is no --x'
at "cp $config /tmp/c; sed -i 's/^node = .*/node = \"0e570e57-0000-4000-8000-0e570e570e57\"/' $config"; see 'another node' "$(at "$program ports --plain-http")" 'does not know this program'; at "cp /tmp/c $config"
docker exec $panel php /tmp/node-machine.php cut; see 'a node that was disconnected' "$(again --ports)" 'does not know this program' 'Nothing else was changed' '!Done.'
see 'the program runs on' "$(at 'systemctl is-active byteprint-node')" active
docker exec $panel php /tmp/node-machine.php down; docker rm -f $name >/dev/null; exit $wrong
