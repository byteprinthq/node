#!/usr/bin/env bash
# Comparing and `newer` in fetch, and what backups can do beyond saving, on the program of live.sh. Says itself whether all is well.
#   BENCH=byteprint-<own> tests/more.sh <password of far.sh>     (far.sh up; needs private_networks with the network of the bench)
BENCH=${BENCH:-byteprint-live1}; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1; panel=$BENCH-panel-1; node=byteprint-node-${BENCH#byteprint-}; word=$1; wrong=0
old=0e570e57-0000-4000-8000-0e570e570e57; folder=/var/lib/$BENCH/data/$old
docker cp live.php $panel:/tmp/node-live.php >/dev/null
live() { docker exec -e DISK="${DISK:-900}" -e HIDDEN="$HIDDEN" $panel php /tmp/node-live.php "$@" 2>&1; }
at() { docker exec -w $folder $node sh -c "$1" 2>&1; }
# see <name> <answer> <text that has to be in it>...   A text that begins with ! must not be in it.
see() {
  local name=$1 end=$2 text; shift 2
  for text; do
    if [[ $text == !* ]]; then [[ $end != *"${text:1}"* ]] && continue; else [[ $end == *"$text"* ]] && continue; fi
    echo "WRONG $name: wanted $text in: $end" | cut -c1-900; wrong=1; return
  done
  echo "ok    $name"
}
done='"status":"done"'; newest() { grep -o '"id":"[0-9a-f]\{64\}"' | head -1 | cut -d'"' -f4; }
other=$(docker exec $panel php artisan tinker --execute 'echo Pterodactyl\Models\Server::query()->value("uuid");' | tr -d '\r' | tail -1)
at 'rm -rf more beside out way h'; docker exec $node rm -rf /var/lib/byteprint-node/backups/more
key=$(live own look "[{\"kind\":\"sftp\",\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\"}]" | grep -o 'SHA256:[A-Za-z0-9+/]*' | head -1); see 'the machine names its key' "$key" SHA256:
far="{\"kind\":\"sftp\",\"host\":\"far\",\"user\":\"somebody\",\"password\":\"$word\",\"host_key\":\"$key\"}"

echo "== fetch"; at 'mkdir -p more'; from="[$far,{\"folder\":\"old\",\"to\":\"more/a\""
see 'compared with nothing' "$(live own fetch "$from,\"compare\":true}]")" "$done" '"same":0' '"more/a/server.properties","missing"'
see 'which writes nothing' "$(at 'ls more; echo end')" '!a'
see 'fetched' "$(live own fetch "$from}]")" "$done" '"failed":0'
see 'compared with the same' "$(live own fetch "$from,\"compare\":true}]")" "$done" '"missing":0' '"different":0'
at 'cd more/a; echo mine > also; rm server.properties; echo longer than before > plugins/Chat.jar; touch -d @1000 plugins/Chat.jar'
see 'compared after three changes' "$(live own fetch "$from,\"compare\":true}]")" "$done" '"missing":1' '"different":2' '"newer_here":1' '"newer_there":1' '"more/a/server.properties","missing"' plugins/Chat.jar
see 'fetched what is newer' "$(live own fetch "$from,\"replace\":\"newer\"}]")" "$done"
see 'mine is newer and stays' "$(at 'cat more/a/also')" mine; see 'the old one is replaced' "$(at 'cat more/a/plugins/Chat.jar')" jar '!longer'; see 'the lost one is back' "$(at 'cat more/a/server.properties')" 'From far away'
see 'too big for the server' "$(DISK=1 live own fetch "[$far,{\"folder\":\"old\",\"to\":\"more/b\"}]")" '"status":"failed"' '"code":"no_room"'

echo "== backups"; place='{"password":"only for a test here","store":{"kind":"local","name":"more"}}'
see 'a new place' "$(live node testPlace "[$place]")" true; see 'the second time it is there' "$(live node testPlace "[$place]")" false
see 'another password' "$(live node testPlace '[{"password":"another password","store":{"kind":"local","name":"more"}}]')" '"trouble":"wrong_key"'
at 'mkdir -p "more/p q" && echo one > "more/p q/one.txt" && echo secret > more/hidden.key'
end=$(live own backup "[$place]"); see 'a backup' "$end" "$done" '"complete":true'; one=$(live own backups "[$place]" | newest)
at 'echo two > "more/p q/two.txt"; echo changed > "more/p q/one.txt"; rm more/a/also'
end=$(live own backup "[$place]"); see 'a second one' "$end" "$done" '"complete":true'; two=$(live own backups "[$place]" | newest)
[ -n "$one" ] && [ -n "$two" ] && [ "$one" != "$two" ] && echo "ok    two different ones" || { echo "WRONG not two different backups: $one $two"; wrong=1; }
see 'compared' "$(live own compareBackups "[$place,\"$one\",\"$two\"]")" '["more/p q/two.txt","added"]' '["more/a/also","removed"]' '["more/p q/one.txt","changed"]' '"more":false'
see 'the servers at this place' "$(live node backupServers "[$place]")" "\"server\":\"$old\"" '"backups":2'
back="[$place,\"$one\",[\"more/p q\"],false"
see 'put beside' "$(live own restore "$back,{\"to\":\"beside\"}]")" "$done"; see 'as it was' "$(at 'cat "beside/more/p q/one.txt"; find beside')" one '!two.txt'
see 'never over what is there' "$(live own restore "$back,{\"overwrite\":\"never\"}]")" "$done"; see 'nor over what is newer' "$(live own restore "$back,{\"overwrite\":\"newer\"}]")" "$done"; see 'it stayed' "$(at 'cat "more/p q/one.txt"')" changed

pack() { live own pack "[$place,\"$two\",\"$1\",\"$2\"]"; }
see 'a folder as a zip file' "$(pack 'more/p q' out/folder.zip)" "$done" '"kind":"zip"'; see 'what is in it' "$(at 'unzip -l out/folder.zip')" 'more/p q/one.txt' 'more/p q/two.txt' '2 files'
see 'one file' "$(pack 'more/p q/one.txt' out/one.txt)" "$done" '"kind":"file"'; see 'its text' "$(at 'cat out/one.txt')" changed
see 'everything' "$(pack '' out/all.zip)" "$done" '"kind":"zip"'; see 'is a whole zip file' "$(at 'unzip -tq out/all.zip && echo whole')" whole
see 'not over a file' "$(pack more out/one.txt)" '"code":"exists"'; see 'not what is not there' "$(pack not/there out/x)" '"code":"not_found"'; see 'not upwards' "$(pack more ../x)" '"code":"path"'
HIDDEN='*.key'
see 'hidden files are not packed' "$(pack more out/h.zip)" '"code":"hidden"'; see 'nor put beside' "$(live own restore "[$place,\"$two\",[\"more\"],false,{\"to\":\"h\"}]")" '"code":"hidden"'
see 'and nothing of it is left' "$(at 'ls -A . out')" '!h.zip' '!hidden.key'; see 'others beside them are' "$(pack 'more/p q' out/h.zip)" "$done"; HIDDEN=
see 'another server sees none of them' "$(live "$other" backups "[$place]")" '[]'; see 'unless it names this one' "$(live "$other" backups "[$place,\"$old\"]")" "$one" "$two"
see 'nor what is in them' "$(live "$other" backupFiles "[$place,\"$one\",\"more\"]")" '"trouble":"not_found"'
see 'a server that is gone has none' "$(live gone backups "[$place]")" '[]'; see 'and is not searched' "$(live gone search '{"text":"x"}')" '"trouble":"not_found"'; see 'nor saved' "$(live gone backup "[$place]")" '"trouble":"not_found"'
see 'only the last is kept' "$(live own forget "[$place,{\"keep\":{\"last\":1}}]")" "$done" '"left":1' "$one"; see 'all of it is whole' "$(live own check "[$place,100]")" "$done" '"read":100'
at 'rm -rf more beside out h'; docker exec $node rm -rf /var/lib/byteprint-node/backups/more; exit $wrong
