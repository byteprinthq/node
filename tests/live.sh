#!/usr/bin/env bash
# Runs the program beside the Wings of a test panel (BENCH, or byteprint-live1), the way docs/machine.md describes it for Docker.
#   tests/live.sh pair <code>   pairs and starts it      tests/live.sh up    starts it again (after a build)
#   tests/live.sh caddy         also starts a Caddy for names with certificates
#   tests/live.sh down          takes program, keys and backups away again
set -e; cd "$(dirname "$0")/.."; export MSYS_NO_PATHCONV=1
BENCH=${BENCH:-byteprint-live1}; own=${BENCH#byteprint-}; name=byteprint-node-$own; here=$(pwd -W 2>/dev/null || pwd); base=/var/lib/$BENCH
image=${IMAGE:-byteprint-node-live:1}; caddy=byteprint-node-caddy${own#live}
docker image inspect $image >/dev/null 2>&1 || docker build -q -t $image -f daemon/Dockerfile bin >/dev/null
# Never run from the Windows folder: a build that writes over the file there would change the program while it runs.
program="$base/program/byteprint-node:/usr/local/lib/byteprint-node/byteprint-node:ro"
bring() { docker run --rm -i -v $base/program:/p alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e sh -c 'cat > /p/new && chmod 755 /p/new && mv /p/new /p/byteprint-node' < "$here/${FROM:-bin}/byteprint-node-x86_64"; }
start() {
  docker rm -f $name >/dev/null 2>&1 || true
  docker run -d --name $name --network container:$BENCH-panel-1 --user 988:988 --cap-drop ALL --read-only --tmpfs /tmp --memory ${MEMORY:-1536m} \
    -v "$program" -v $base/data:$base/data -v byteprint-node-$own-state:/var/lib/byteprint-node -v byteprint-node-$own-config:/etc/byteprint-node:ro \
    -v byteprint-node-$own-caddy:/run/byteprint-proxy $image ${IMAGE:+/usr/local/lib/byteprint-node/byteprint-node run} >/dev/null
  sleep 1; docker logs $name
}
# Running jobs of others come to their end first. 1.0.0 does not hear the signal, so then nobody waits for it.
finish() {
  [ -n "$(docker ps -q -f name=^$name\$)" ] && docker kill -s USR1 $name >/dev/null && sleep 1 || return 0
  docker logs --tail 20 $name 2>&1 | grep -q 'ends as soon as' && timeout 1800 docker wait $name >/dev/null || true
}
case ${1:-up} in pair|up) finish; bring ;; esac
case ${1:-up} in
  pair)
    printf '%s\n' "$2" | docker run -i --rm --network container:$BENCH-panel-1 -v "$program" -v $base/etc:/etc/pterodactyl:ro -v $base/data:$base/data \
      -v byteprint-node-$own-state:/var/lib/byteprint-node -v byteprint-node-$own-config:/etc/byteprint-node $image ${IMAGE:+/usr/local/lib/byteprint-node/byteprint-node} pair --panel http://localhost --plain-http
    start ;;
  up) start ;;
  caddy) # Names with certificates: Caddy with its own authority, on 8480 and 8443 inside the machine of the panel.
    docker run --rm -v byteprint-node-$own-config:/c alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e sh -c "sed -i '/^certificates/d; /^http_port/d; /^https_port/d; s|^\[proxy\]|[proxy]\ncertificates = \"internal\"\nhttp_port = 8480\nhttps_port = 8443|' /c/config.toml"
    docker run --rm -v byteprint-node-$own-caddy:/s alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e chown 988:988 /s
    docker rm -f $caddy >/dev/null 2>&1 || true
    docker run -d --name $caddy --network container:$BENCH-panel-1 --user 988:988 --cap-drop ALL --security-opt no-new-privileges --memory 256m \
      -v byteprint-node-$own-caddy:/run/byteprint-proxy --tmpfs /data:uid=988,exec --tmpfs /config:uid=988 caddy:2.11.7-alpine@sha256:e70b164da81ef698b3ad19af799ea6086ce6d9e48ed4079eb9fe26f6fbf14ee5 sh -c \
      'cp /usr/bin/caddy /data/program && echo "{\"admin\":{\"listen\":\"unix//run/byteprint-proxy/admin.sock|0660\"}}" > /config/c.json && exec /data/program run --config /config/c.json' >/dev/null
    start ;;
  down) docker rm -f $name $caddy >/dev/null 2>&1 || true; docker volume rm byteprint-node-$own-caddy byteprint-node-$own-state byteprint-node-$own-config ;;   # the image stays: other panels run it, too
esac
