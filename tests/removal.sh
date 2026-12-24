#!/usr/bin/env bash
# Installs and removes the extension on a panel of its own and shows what is different afterwards.   tests/removal.sh up|try|down
set -e; cd "$(dirname "$0")/.."; export MSYS_NO_PATHCONV=1 BENCH=byteprint-nodeaway PORT=58771 NODE=58772
compose() { docker compose -f ../../live/compose.yml -p byteprint-nodeaway "$@"; }
panel() { docker exec -i byteprint-nodeaway-panel-1 "$@"; }
state() { # every row and every file, without what changes by itself
  docker exec byteprint-nodeaway-database-1 mariadb-dump -upterodactyl -pbench --skip-comments --skip-extended-insert --skip-dump-date panel | sed 's/ AUTO_INCREMENT=[0-9]*//' | grep -v 'INSERT INTO `\(sessions\|jobs\|cache\)`' > "$1.sql"
  panel sh -c 'find /app/extensions /app/public/assets/extensions /app/storage/app /app/var -type f 2>/dev/null | sort' > "$1.files"
  docker exec byteprint-nodeaway-cache-1 redis-cli --scan | sort > "$1.keys"
}
case $1 in
  up) compose up -d --wait panel; panel php artisan migrate --seed --force | tail -1
      docker cp ../../live/seed.php byteprint-nodeaway-panel-1:/tmp/seed.php; docker exec -e BENCH -e NODE byteprint-nodeaway-panel-1 php /tmp/seed.php node ;;
  try) out=../../tmp-node/away; mkdir -p $out; byp=$(ls -t ../../try/byp1[0-9].exe | head -1); f=$(ls -t .dev/*.byp | head -1)
      export BYP_HOME=$(cd ../.. && { pwd -W 2>/dev/null || pwd; })/home-nodeaway BYP_PANEL=docker:byteprint-nodeaway-panel-1
      state $out/a
      $byp install "$f" --yes | tail -3
      docker cp ../../tmp-node/code.php byteprint-nodeaway-panel-1:/tmp/code.php; panel php /tmp/code.php >/dev/null
      docker cp tests/routes.php byteprint-nodeaway-panel-1:/tmp/routes.php; panel php /tmp/routes.php | tail -3 || true
      # A link and a switch as after a real pairing.
      printf '%s' '<?php require "/app/vendor/autoload.php"; $app = require "/app/bootstrap/app.php"; $app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap(); $l = new Node\Link(Pterodactyl\Models\Node::query()->firstOrFail()); $l->make(str_repeat("A", 43)."=", 8446, "1.0.0", "x86_64"); $l->switchOff(["scan"]); echo $l->isMade() ? "linked\n" : "not linked\n";' | panel sh -c 'cat > /tmp/link.php; php /tmp/link.php'
      state $out/b; $byp remove node --yes | tail -5; state $out/c
      for k in sql files keys; do echo "== $k: installed"; diff $out/a.$k $out/b.$k | cut -c1-220 | head -20 || true; echo "== $k: left after removal"; diff $out/a.$k $out/c.$k | cut -c1-220 | head -20 || true; done ;;
  down) compose down -v --remove-orphans ;;
esac
