#!/usr/bin/env bash
# What the installer deletes with --remove, the signature, and half a download. In a container, with a systemctl that does nothing.
#   tests/installer.sh [other install.sh]
# The key, message and signature are the published example of RFC 6979, A.2.5 (P-256, SHA-256, "sample"). Nobody uses that key.
export MSYS_NO_PATHCONV=1; script=$(realpath "${1:-$(dirname "$0")/../resources/install.sh}")
docker run --rm -i --pull never --user 0 --network none -v "$(cygpath -m "$script" 2>/dev/null || echo "$script"):/install.sh:ro" --entrypoint sh "${IMAGE:-ghcr.io/pterodactyl/panel:v2.0.0}" <<'IN'
bad=0; mkdir -p /run/systemd/system /fake; printf '#!/bin/sh\n' > /fake/systemctl; chmod 755 /fake/systemctl; PATH=/fake:$PATH
ok() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "WRONG $2"; tail -3 /out; bad=1; fi; }
# fresh <state> <backups as written in the settings> <backups as made>
fresh() {
  rm -rf /var/lib/byteprint-node /srv /data /etc/byteprint-node; mkdir -p /etc/byteprint-node "$1" "$3/repo" /srv/volumes/one "$1/jobs"
  echo key > "$1/tls.key"; echo x > "$1/.hidden"; echo saved > "$3/repo/file"; echo world > /srv/volumes/one/file
  printf 'volumes = "/srv/volumes"\nstate = "%s"\nbackups = "%s"\n' "$1" "$2" > /etc/byteprint-node/config.toml
}
remove() { sh /install.sh --remove > /out 2>&1; }
s=/var/lib/byteprint-node
gone() { [ ! -e $s/tls.key ] && [ ! -e $s/jobs ] && [ ! -e $s/.hidden ]; }
kept() { [ "$(cat "$1/repo/file" 2>/dev/null)" = saved ] && [ -f /srv/volumes/one/file ]; }
fresh $s $s/backups $s/backups; remove && gone && kept $s/backups; ok $? 'as it is by itself'
fresh $s $s/backups/ $s/backups; remove && gone && kept $s/backups; ok $? 'a slash at the end'
fresh $s $s/keep/deep/er $s/keep/deep/er; echo y > $s/keep/other; remove && gone && kept $s/keep/deep/er && [ ! -e $s/keep/other ]; ok $? 'deeper in the folder, and only that stays'
fresh $s $s/./x/../backups $s/backups; mkdir -p $s/x; remove && kept $s/backups; ok $? 'dots on the way'
fresh $s $s/link /data/real; ln -s /data/real $s/link; remove && gone && kept /data/real && [ -d /data/real ]; ok $? 'a link in the folder to another disk'
fresh $s /data/b /data/b; remove && [ ! -e $s ] && kept /data/b; ok $? 'on another disk'
fresh /data/state $s/link $s/r; mkdir -p /data/state; ln -s /data/state/in $s/link; mkdir -p /data/state/in/repo; echo saved > /data/state/in/repo/file; remove && kept /data/state/in; ok $? 'a link from outside back into the folder'
fresh $s $s $s; ! remove && kept $s && [ -f $s/tls.key ] && [ -f /etc/byteprint-node/config.toml ]; ok $? 'the same folder for both: nothing goes'
fresh $s/a $s $s; ! remove && kept $s && [ -f $s/a/tls.key ]; ok $? 'the notes among the backups: nothing goes'
fresh $s backups $s/backups; ! remove && kept $s/backups && [ -f $s/tls.key ]; ok $? 'no whole path: nothing goes'
fresh $s "$s/a b" "$s/a b"; ! remove && kept "$s/a b"; ok $? 'a name with a space: nothing goes'
fresh $s $s/backups $s/backups; rm /etc/byteprint-node/config.toml; remove; kept $s/backups; ok $? 'no settings: the folder stays'

# Half a script: whatever line it ends at, nothing happens.
lines=$(wc -l < /install.sh); fresh $s $s/backups $s/backups; n=1; hurt=0
while [ $n -lt $lines ]; do head -n $n /install.sh | sh -s -- --remove >/dev/null 2>&1; [ -f $s/tls.key ] || { hurt=$n; break; }; n=$((n + 7)); done
[ $hurt = 0 ]; ok $? "half a download does nothing (line $hurt)"

# The signature, with the functions of the script alone.
command -v openssl >/dev/null || { echo 'WRONG no openssl here'; exit 1; }
key=MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEYP7UuiVanTHJYet0xjVtaMBJuJI7Yfps5mliLmDyn7Z5A/4QCLi8maQa6elWKLxk8vGyDC1+n1F3o8KU1EYimQ==
sed "s|^release_key=''|release_key='$key'|; \$d" /install.sh > /signed.sh; sed '$d' /install.sh > /plain.sh; mkdir -p /w
printf "$(echo 3046022100efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716022100f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8 | sed 's/../\\x&/g')" > /good.sig
check() { (. "$1"; work=/w kind=x86_64; get() { case $2 in *.sig) cp /good.sig "/w/$2" ;; *) printf "$TEXT" > "/w/$2" ;; esac; }; signed) > /out 2>&1; }
TEXT=sample; ! check /signed.sh && grep -q 'not a release of this program' /out; ok $? 'a good signature passes, and then the list has to say what it is of'
TEXT='sample '; ! check /signed.sh && grep -q 'not signed' /out; ok $? 'another list under it is refused'
check /plain.sh; ok $? 'without a key nothing is asked'
exit $bad
IN
