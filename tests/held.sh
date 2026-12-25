#!/usr/bin/env bash
# What the program says about ports 80 and 443 on a machine with the real service and the real web server: held by another program
# (on every address, on one only, on IPv6 only), free again, held by our own web server, and never a connection to the other one.
# After tests/machine.sh up, with Caddy on that machine:   tests/held.sh   (BENCH, and MACHINE for another name of the machine)
set -e; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=${BENCH:-byteprint-live1}-panel-1; name=${MACHINE:-byteprint-node-machine}; wrong=0
at() { docker exec $name sh -c "$1"; }
taken() {
  # A fresh start, so that nothing remembered answers.
  [ "$1" = kept ] || { at 'systemctl restart byteprint-node'; sleep 3; }
  docker exec -u nginx $panel php -r 'require "/app/vendor/autoload.php"; (require "/app/bootstrap/app.php")->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
    $node = Pterodactyl\Models\Node::query()->where("fqdn", "machine")->firstOrFail(); $proxy = Node\Program::on($node)->lookAgain()->info()["proxy"] ?? null;
    echo $proxy === null ? "no web server" : implode(",", array_column($proxy["taken"] ?? [], "port")), "\n";'
}
see() { local got; got=$(taken $3); if [ "$got" = "$2" ]; then echo "right: $1"; else echo "WRONG: $1: wanted '$2', got '$got'"; wrong=1; fi; }
# hold <address> <port>: another program listens there for 40 s, and says at the end whether anybody connected.
hold() {
  docker exec -d $name sh -c "echo \$\$ > /tmp/held.pid; exec perl -MIO::Socket::IP -MIO::Select -e 'my \$s = IO::Socket::IP->new(LocalAddr => q($1), LocalPort => $2, Listen => 5, V6Only => 1, GetAddrInfoFlags => 0) or die qq(cannot: \$@ \$!); my \$end = 0; \$SIG{TERM} = sub { \$end = 1 }; sleep 1 until \$end; print IO::Select->new(\$s)->can_read(0) ? qq(somebody connected) : qq(nobody connected)' >/tmp/held.log 2>&1"
  sleep 1
}
let_go() { at 'kill $(cat /tmp/held.pid) 2>/dev/null || true'; sleep 2; local said; said=$(at 'cat /tmp/held.log'); [ "$said" = 'nobody connected' ] || { echo "WRONG: the other program: $said"; wrong=1; }; }
see 'both free' ''
for where in '0.0.0.0 80' '0.0.0.0 443' '127.0.0.1 443' '::1 443' "$(at "hostname -i | cut -d' ' -f1") 80"; do
  hold $where; see "held on $where" "${where#* }"; let_go; see "free again after $where" ''
done
# A firewall that drops what comes in changes nothing: nothing is connected to.
if at 'command -v iptables >/dev/null'; then
  at 'iptables -I INPUT -p tcp --dport 443 -j DROP'; hold 0.0.0.0 443; see 'held on 443 behind a firewall that drops' 443; let_go; at 'iptables -D INPUT -p tcp --dport 443 -j DROP'
else echo 'not tried: no iptables on this machine'; fi
# Our own web server holding the ports is nothing to report, also right after the program's start (an update), when the program
# does not know why it holds them. Asked without a restart in between, so that the start does not clear them first.
at 'systemctl restart byteprint-node'; sleep 3
at "curl -sf --unix-socket /run/byteprint-proxy/admin.sock -H 'Content-Type: application/json' -d '{\"admin\":{\"listen\":\"unix//run/byteprint-proxy/admin.sock|0660\"},\"apps\":{\"http\":{\"servers\":{\"left\":{\"listen\":[\":80\",\":443\"],\"automatic_https\":{\"disable\":true}}}}}}' http://localhost/load"
at 'grep -cE ":(0050|01BB) [0:]+ 0A " /proc/net/tcp6 >/dev/null' || { echo 'WRONG: the case is not set up: our web server does not hold them'; wrong=1; }
see 'our own web server on 80 and 443' '' kept
exit $wrong
