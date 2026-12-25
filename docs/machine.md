# The program on the machine

`byteprint-node` is one file without dependencies. It runs beside Wings, as the user the servers belong to (usually `pterodactyl`), never as
root. The page **Node** in the admin area shows the command that installs it. This page is for whoever wants to know more.

## What the command does

1. It fetches the program from your own panel and compares its SHA-256.
2. It pairs, before anything else takes time: the program makes a key of its own and sends the panel its fingerprint; the panel makes a pair of signing
   keys and sends the public half. The code in the command works once, for 15 minutes, and a new one ends the one before. It goes to the program through a
   pipe and never stands in the list of programs, which everybody on the machine can read. It is still in the history of your shell, where it is worth nothing afterwards.
3. With *Backups* and *Names with certificates* it also fetches [restic](https://github.com/restic/restic) and
   [Caddy](https://github.com/caddyserver/caddy) from GitHub, in fixed versions with the sums their makers publish.
4. It writes `/etc/systemd/system/byteprint-node.service` (and `byteprint-proxy.service` with Caddy) and starts it.

Read it before you run it: `curl -fsSL https://panel.example.com/extensions/node/install.sh | less`. An update waits for backups and other jobs that run, one hour at most, and changes the files only then. Meanwhile new jobs are told to try again (`updating`). By hand:
`systemctl kill --kill-who=main -s USR1 byteprint-node` lets the program end with its last job, and systemd starts it again.

`--remove` takes everything away again,
also certificates and keys, and gives the folder of the servers its old rights back; backups in a local folder stay, wherever that is, and it says where. When it cannot be sure where they are, it takes nothing away and says why.

**Whoever controls the panel controls this script**, and you run it as root. The sums in it protect the way from GitHub, not from a panel somebody took over. After that day the
panel can do no more on the machine than the program does, and the settings below are not its to change. **The same is true for every update.** A panel without https is refused unless you say `--plain-http`, each time:
on the way, too, somebody could change the script.

`byteprint-node update` is the way without that trust: it uses the installer that came with the program, and takes only what the makers of the program signed with a key that is
inside it, and nothing older than itself. There is no such key yet, so for now this command says so and changes nothing. [releasing.md](releasing.md) is for whoever makes the releases.

If the folder of the servers can only be entered by root (Wings makes it so), the group of the servers gets the right to pass through it.

## What it opens

One port, 8446 (`--listen 0.0.0.0:9000` for another). Only the panel needs to reach it. In a firewall, allow it from the panel only, or say
where the panel comes from: `--only-from 203.0.113.7`, which the box on the page fills in for you (`only_from` below). Whoever connects without a token of the panel has five seconds, and
there are 64 seats for all of them, 16 for one address; who comes last gets one. It speaks TLS 1.3 with its own certificate, whose key the panel knows from the pairing.

## Ports for names and answers

Names and answers while a server is off need two lines in the settings, `server_ports` and `motd_ports` (both below). Connecting writes them. On a machine that is connected already, *Set up ports*
on the page Node shows one command for both; connecting again does the same.

- `server_ports`: allocations of the panel that are missing are added. None is ever taken out
- `motd_ports`: 20 ports in a row, only when none are set. They are free in the panel, nothing listens on them, and they are none of Wings, of the panel, of well-known databases, or of the range Linux takes for
  connections of its own (`net.ipv4.ip_local_port_range`). It looks from 25700 on, then from 20000 and from 10000 on. The command names them. Nothing listens there until a server uses one; for players
  they then have to be open in the firewall (TCP)
- `--no-motd-ports` sets none aside, and neither does `off = ["motd"]`

The program that is installed can do it alone: `byteprint-node ports` as root, then restart it. The rest of the file stays as you wrote it.

## Settings

`/etc/byteprint-node/config.toml` belongs to root. The panel cannot change it. After a change: `systemctl restart byteprint-node`.

| | |
|---|---|
| `listen` | address and port |
| `only_from` | networks that may connect at all, such as `["203.0.113.7"]`. Empty: all, and the signature decides |
| `volumes` | the folder with the servers (`system.data` of Wings) |
| `state` | keys, jobs and caches |
| `backups` | where backups in a local folder go. A disk of its own is a good idea |
| `off` | jobs that are never done here, such as `["scan", "proxy"]` |
| `private_networks` | private networks that may be reached after all, such as `["10.0.0.5"]` for a storage box of yours. All others are refused |
| `own_names` | names of this machine; their addresses are refused like private ones |
| `inside` | where Wings really puts ports meant for 127.0.0.1 (`docker.network.interface`) |
| `motd_ports` | ports set aside for answers while a server is off, such as `"25700-25719"`. Do not create allocations there. The pairing sets 20 free ones aside when there are none, see below. Without it that part is off |
| `server_ports` | the only ports names and doors may lead to, such as `["25565-25600", "30120"]`. The pairing writes the allocations of that day into it; connecting again adds new ones. New allocations of the panel are not in it: the page Node says which ones, and *Set up ports* there shows the command that adds them. Without this line: every port from 1024 on, except well-known ones of databases and Docker |
| `clamd` | the socket of ClamAV, `/run/clamav/clamd.ctl`. The user of the program has to be allowed to open it |

`[limits]`

| | |
|---|---|
| `jobs` | long jobs at the same time (2). Fetches have as many places of their own, and a job that runs for more than ten minutes makes room for one more, up to twice as many. Servers take turns |
| `job_hours` | a job is stopped after so many hours (12) |
| `keep_free_mb` | so much stays free on the disk (1024) |
| `archive_mb` | biggest archive that is fetched (20480) |
| `files` | files in one fetch (500000) |
| `read_mb` | bigger files are not searched or scanned (32) |
| `away_mb` | files that were moved away from one server, together (2048), and 1000 of them at most |
| `away_days` | after so many days the page Node asks what is to become of them (30). Nothing is deleted by itself |

`[proxy]`

| | |
|---|---|
| `socket` | the admin socket of Caddy |
| `certificates` | `public` (Let's Encrypt) or `internal` (its own authority, for closed networks) |
| `kept_names` | names nobody may use, such as the panel's. The names above them (`example.com` above `panel.example.com`) are kept, too, unless `allowed_names` has them |
| `allowed_names` | only these: `"play.example.com"` is this one, `"*.example.com"` everything below it. Empty: all that are not kept |
| `names_per_server` | 25 |
| `kept_ports` | ports no name and no door may lead to, whatever `server_ports` says |
| `email` | where Let's Encrypt writes to when a certificate has a problem; empty: nowhere |
| `http_port`, `https_port` | 80 and 443. Other ones only when something in front hands those two on |

## What it asks the panel

When another program of the machine listens on one of these two ports, Web Domains says which port is held and adds no domain until it is free. `sudo ss -ltnp 'sport = :443'` shows the program: the service itself cannot know which one it is. It is looked at only while no domain is switched on. The web server of this program tries to take each port and says when it cannot: nothing is connected to, and no firewall is in the way.

Only what a door says while its server is off, when an extension asked for that. The question is signed with the program's own key; it holds the server, the port and, when somebody
tries to join, their name and address. `byteprint-node ports`, which only you start, asks which allocations the node has; it is signed the same way.

## Who may do what

The program runs without any capability and limits itself with Landlock: it can open the folder of the servers, its own two folders, and nothing else. git and restic
run in a tighter box: one server, one place, and no connection except through the program, which checks every address. While restic writes into a server it can write nowhere else, because
the server could swap a folder for a link at that moment. Caddy runs as a user of its own and
has no way to the files. Without Landlock (Linux before 6.2) git and backups stay off; before 6.7 the limit on connections is missing in that box.

In paths, links are never followed (`openat2` with `RESOLVE_BENEATH`), so a server cannot lead the program out of its folder.

## Wings in Docker

Then there is no systemd to use. Build the image from `daemon/Dockerfile` and run it beside Wings, with the same folder of servers at the same path:

```sh
curl -fsSo byteprint-node-x86_64 https://panel.example.com/extensions/node/program/x86_64
docker build -t byteprint-node -f Dockerfile .
docker run --rm --network host -v /etc/pterodactyl:/etc/pterodactyl:ro -v /var/lib/pterodactyl/volumes:/var/lib/pterodactyl/volumes \
  -it -v byteprint-node:/var/lib/byteprint-node -v byteprint-node-config:/etc/byteprint-node byteprint-node pair --panel https://panel.example.com
docker run -d --name byteprint-node --restart unless-stopped --network host --user 988:988 --cap-drop ALL --read-only --tmpfs /tmp \
  -v /var/lib/pterodactyl/volumes:/var/lib/pterodactyl/volumes \
  -v byteprint-node:/var/lib/byteprint-node -v byteprint-node-config:/etc/byteprint-node:ro byteprint-node
```

`988:988` is the user the servers belong to (`system.user` in the config of Wings). `pair` asks for the code: it stands after `pairing_code=` in the command on the page *Node*. To update, build the
image again, let running jobs end (`docker kill -s USR1 byteprint-node`, then `docker wait byteprint-node`) and start the container again; the pairing stays.
