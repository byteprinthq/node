#!/usr/bin/env bash
# What a name can have besides a port, with the Caddy of live.sh caddy.   tests/proxy.sh <start of the uuid of a server> <port of it where a web server answers>
BENCH=${BENCH:-byteprint-live1}; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; who=$1; port=$2
docker cp "$(dirname "$0")/live.php" $panel:/tmp/node-live.php >/dev/null
live() { docker exec $panel php /tmp/node-live.php "$who" "$@" | head -1; }
page() { docker exec $panel curl -sk -o /tmp/node-page -w '%{http_code} %{redirect_url}\n' --resolve "$1:8443:127.0.0.1" "${@:3}" "https://$1:8443$2"; docker exec $panel head -c 200 /tmp/node-page; echo; }
hash=$(docker exec $panel php -r 'echo password_hash("a word for a test", PASSWORD_BCRYPT, ["cost" => 10]);')
echo "-- offers"; live info | grep -o '"proxy":{[^}]*}'
live setName "[\"map.node-test.example\",$port]"; live setName "[\"www.node-test.example\",$port,{\"to\":\"map.node-test.example\"}]"
echo "-- 200, then 308 with path and query"; sleep 3; page map.node-test.example /; page www.node-test.example '/a/b?c=d'
echo "-- password and headers: 401, 401, 200 with the header"
live setName "[\"map.node-test.example\",$port,{\"password\":{\"user\":\"map\",\"hash\":\"$hash\"},\"headers\":{\"X-Frame-Options\":\"DENY\"}}]"
page map.node-test.example / | head -1; page map.node-test.example / -u map:wrong | head -1; page map.node-test.example / -u 'map:a word for a test' -D /tmp/node-head; docker exec $panel grep -i "x-frame\|^server" /tmp/node-head
live names
echo "-- refused: question three times, not_found, name_used"
live setName "[\"map.node-test.example\",$port,{\"headers\":{\"X-Key\":\"{env.HOME}\"}}]"; live setName "[\"map.node-test.example\",$port,{\"headers\":{\"Connection\":\"close\"}}]"; live setName "[\"map.node-test.example\",$port,{\"password\":{\"user\":\"map\",\"hash\":\"plain\"}}]"
live setName "[\"x.node-test.example\",$port,{\"to\":\"other.example\"}]"; live removeName '["map.node-test.example"]'
echo "-- closed: 503 in Arabic, then in English; the address stays"
pages='{"en":"<p>in English</p>","ar":"<p>بالعربية</p>"}'
live setName "[\"map.node-test.example\",$port,{\"closed\":$pages}]"; page map.node-test.example / -H 'Accept-Language: ar-SY,ar;q=0.9,en;q=0.8'; page map.node-test.example / -H 'Accept-Language: arn'
echo "-- silent while the server answers: 200. While nothing does (EMPTY=<another port of it>): 502 with the page and its header; a wrong password stays 401"
live setName "[\"map.node-test.example\",$port,{\"silent\":$pages}]"; page map.node-test.example / | head -1
live setName "[\"map.node-test.example\",${EMPTY:-$port},{\"silent\":$pages,\"headers\":{\"X-Frame-Options\":\"DENY\"},\"password\":{\"user\":\"map\",\"hash\":\"$hash\"}}]"
page map.node-test.example / -u 'map:a word for a test' -H 'Accept-Language: ar' -D /tmp/node-head; docker exec $panel grep -i "x-frame\|^retry\|^content-type\|^cache" /tmp/node-head; page map.node-test.example / | head -1
live removeName '["www.node-test.example"]'; live removeName '["map.node-test.example"]'; live names
docker exec byteprint-node-${BENCH#byteprint-} ls -l /var/lib/byteprint-node/proxy.json; docker logs byteprint-node-${BENCH#byteprint-} 2>&1 | grep -c '\$2y\$'
