# A machine with systemd and the folders of a Wings, to run the real installer on. Only for tests, used by machine.sh.
FROM debian:13-slim
RUN apt-get update && apt-get install -y --no-install-recommends systemd systemd-sysv curl ca-certificates bzip2 git && rm -rf /var/lib/apt/lists/* && useradd -r -u 988 pterodactyl \
 && mkdir -p /etc/pterodactyl /var/lib/pterodactyl/volumes/0e570e57-0000-4000-8000-0e570e570e57 && chmod 700 /var/lib/pterodactyl/volumes \
 && echo hello from here > /var/lib/pterodactyl/volumes/0e570e57-0000-4000-8000-0e570e570e57/note.txt && chown -R 988:988 /var/lib/pterodactyl/volumes/0e570e57-0000-4000-8000-0e570e570e57 \
 && printf 'api:\n  port: 8080\nsystem:\n  data: /var/lib/pterodactyl/volumes\n  sftp:\n    bind_port: 2022\n  user:\n    uid: 988\n    gid: 988\n' > /etc/pterodactyl/config.yml
CMD ["/lib/systemd/systemd"]
