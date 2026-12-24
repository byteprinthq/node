#!/usr/bin/env bash
# far.sh up <password> | down: the host of far.Dockerfile in the network of the test panel BENCH, with a few files.
set -e; cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1
name=byteprint-node-far
docker rm -f $name >/dev/null 2>&1 || true
[ "$1" = down ] && exit   # the image stays: others may use it
docker image inspect byteprint-node-far:1 >/dev/null 2>&1 || docker build -q -t byteprint-node-far:1 -f far.Dockerfile . >/dev/null
docker run -d --name $name --network ${BENCH:-byteprint-live1}_default --network-alias far -e WORD="$2" byteprint-node-far:1 sh -c '
  echo "somebody:$WORD" | chpasswd 2>/dev/null
  cd /home/somebody/old && mkdir -p world/region plugins && echo "motd=From far away" > server.properties && echo jar > plugins/Chat.jar && ln -s /etc way && ln -s server.properties also
  dd if=/dev/urandom of=world/region/r.0.0.mca bs=1M count=60 2>/dev/null; for i in $(seq 300); do echo $i > world/$i.dat; done
  mkdir -p /home/somebody/.ssh /home/somebody/saved; ssh-keygen -q -t ed25519 -N "" -f /etc/guest.key; cat /etc/guest.key.pub > /home/somebody/.ssh/authorized_keys
  chown -R somebody:somebody /home/somebody; chmod 700 /home/somebody/.ssh
  rclone serve s3 /srv/s3 --addr :9000 --auth-key "testkey,$WORD" & vsftpd /etc/vsftpd/vsftpd.conf & exec /usr/sbin/sshd -De' >/dev/null
sleep 3; docker logs $name 2>&1 | tail -5
