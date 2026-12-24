#!/bin/sh
# Installs or updates the program of the extension Node beside Wings. Made by the panel at @PANEL@ for you to read first:
#   curl -fsSL @PANEL@/extensions/node/install.sh | less
# To connect this machine to the panel, copy the whole command from the page Node. The code in it comes as the first line
# of this script, pairing_code=…, so that it never stands in the list of programs. Or: --connect, which asks for the code.
# --with restic,caddy  also get what backups (restic) and names with certificates (Caddy) need
# --wings <file>       config of Wings, /etc/pterodactyl/config.yml by default
# --listen <ip:port>   0.0.0.0:8446 by default
# --only-from <addresses>  only these may connect at all: the ones the panel comes from, with commas in between
# --ports              open new allocations of the panel for names and doors, and set ports aside for answers while a server is off
# --no-motd-ports      set no ports aside for that
# --plain-http         use a panel without https all the same, to connect and for each update
# --remove             take everything away again; backups stay
# Everything stands in main(), which the last line starts: a download that stops half way does nothing.
set -eu
# Some machines give new files to root alone. The program runs as another user and has to read its settings.
umask 022

panel='@PANEL@'
code=${pairing_code:-} connect= with= wings=/etc/pterodactyl/config.yml listen= only_from= plain= ports= no_aside= remove= program=
# The public key of the releases, the same as in release-key.pub. Empty: releases are not signed yet, and nothing is asked.
release_key=''
here=/usr/local/lib/byteprint-node
config=/etc/byteprint-node/config.toml
units=/etc/systemd/system

say() { printf '%s\n' "$*"; }
stop() { say "$*" >&2; exit 1; }
# The values come from the config the pairing wrote. It belongs to root.
value() { sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "$config" 2>/dev/null | head -n 1; }

# clear <folder>: everything in it but $backups, the servers, and the folders on the way to them. All paths are the real ones.
clear() {
  for one in "$1"/* "$1"/.[!.]* "$1"/..?*; do
    [ -e "$one" ] || [ -L "$one" ] || continue
    [ -L "$one" ] || case "$backups/" in "$one/"*) [ "$backups" = "$one" ] || (clear "$one"); continue ;; esac
    [ -L "$one" ] || case "$volumes/" in "$one/"*) [ "$volumes" = "$one" ] || (clear "$one"); continue ;; esac
    rm -rf -- "$one"
  done
}

# real <what it is> <path>: where that is without links and dots. Nothing at all when it is not there.
real() {
  case "$2" in /*) ;; *) stop "$config says that $1 are at $2. That is no whole path, so nothing was removed. Mend it there, then run this again." ;; esac
  case "$2" in *[!A-Za-z0-9._/@+-]*) stop "$config says that $1 are at $2. This script cannot be sure about such a name, so nothing was removed." ;; esac
  [ ! -e "$2" ] && [ ! -L "$2" ] || readlink -f -- "$2" || stop "It cannot be seen where $2 leads, so nothing was removed. Mend that link, then run this again."
}

remove() {
  # All of this is found out before anything goes.
  state= backups= volumes=
  if [ -f "$config" ]; then
    volumes=$(real 'the servers' "$(value volumes)") || exit 1
    state=$(real 'the keys and notes of the program' "$(value state)") || exit 1
    backups=$(real 'the backups' "$(value backups)") || exit 1
    if [ -n "$state" ]; then
      case "$state" in /*/*) ;; *) stop "$config says that the program keeps its notes right in $state. That does not look right, so nothing was removed." ;; esac
      case "$state/" in "$backups/"*) [ -z "$backups" ] || stop "The backups in $backups and the notes of the program in $state are not apart, so nothing was removed. Move the backups away and say where in $config (backups), then run this again." ;; esac
      case "$state/" in "$volumes/"*) [ -z "$volumes" ] || stop "The notes of the program in $state lie among the servers in $volumes, so nothing was removed." ;; esac
    fi
  elif [ -e /var/lib/byteprint-node ]; then
    say "$config is not there, so nobody knows where the backups are. /var/lib/byteprint-node stays as it is; look into it yourself."
  fi
  systemctl disable --now byteprint-node.service byteprint-proxy.service 2>/dev/null || true
  rm -f "$units/byteprint-node.service" "$units/byteprint-proxy.service"
  systemctl daemon-reload
  # The folder of the servers as it was before the pairing, unless somebody changed it since.
  before=/etc/byteprint-node/volumes-before
  if [ -f "$before" ] && [ -d "$volumes" ]; then
    read -r mode group < "$before"
    chmod "$mode" "$volumes" && chgrp "$group" "$volumes" && say "$volumes: rights as they were before."
  fi
  # Keys, notes and caches of the program; certificates and their keys (systemd keeps those in private/).
  [ ! -d "$state" ] || clear "$state"
  rm -rf "$here" /etc/byteprint-node /var/lib/byteprint-proxy /var/lib/private/byteprint-proxy
  # Only when nothing is in them.
  [ -z "$backups" ] || rmdir "$backups" 2>/dev/null || true
  [ -z "$state" ] || rmdir "$state" 2>/dev/null || true
  say 'Removed: the program, its services and settings, restic and Caddy beside it, all keys and certificates.'
  [ ! -d "$backups" ] || say "Still there: the backups in $backups. Delete that folder yourself if nobody needs them."
  say 'The panel forgets this machine with "Disconnect" on the page Node.'
}

# get <address> <file> [<sum>]: a file that is not exactly the expected one is not used. (Caddy gives SHA-512, the others SHA-256.)
get() {
  ways='=https'; case "$1" in http://*) ways='=https,http' ;; esac
  curl -fsSL --proto "$ways" -o "$work/$2" "$1" || stop "$1 could not be fetched. Nothing was changed. See above why, check that this machine reaches that address, then run the same command again."
  [ $# = 3 ] || return 0
  tool=sha256sum; [ ${#3} = 128 ] && tool=sha512sum
  printf '%s  %s\n' "$3" "$work/$2" | $tool -c - >/dev/null 2>&1 || stop "$1 is not the expected file. Nothing was changed. Try once more; if it stays like this, something between here and there changes files: do not go on."
}

# With a key: the sum of the program comes from the list its makers signed, and from nowhere else.
signed() {
  [ -n "$release_key" ] || return 0
  command -v openssl >/dev/null || stop 'openssl is missing, so the signature of the program cannot be checked. Install the package openssl, then run the same command again.'
  get "$panel/extensions/node/program/SHA256SUMS" SHA256SUMS
  get "$panel/extensions/node/program/SHA256SUMS.sig" SHA256SUMS.sig
  { echo '-----BEGIN PUBLIC KEY-----'; printf '%s\n' "$release_key" | fold -w 64; echo '-----END PUBLIC KEY-----'; } > "$work/key"
  openssl dgst -sha256 -verify "$work/key" -signature "$work/SHA256SUMS.sig" "$work/SHA256SUMS" >/dev/null 2>&1 ||
    stop 'What the panel offers is not signed by the people who make this program. Nothing was changed. Look after your panel before you try again.'
  head -n 1 "$work/SHA256SUMS" | grep -q '^# byteprint-node [0-9]' || stop 'This is not a release of this program. Nothing was changed.'
  old=$("$here/byteprint-node" version 2>/dev/null | cut -d' ' -f2) new=$(head -n 1 "$work/SHA256SUMS" | cut -d' ' -f3)
  [ -z "$old" ] || [ "$(printf '%s\n' "$old" "$new" | sort -V | head -n 1)" = "$old" ] || stop "The panel offers $new, which is older than the program here, $old. Nothing was changed."
  sum=$(sed -n "s/^\([0-9a-f]\{64\}\)  byteprint-node-$kind\$/\1/p" "$work/SHA256SUMS")
  [ -n "$sum" ] || stop "The release has no program for $kind. Nothing was changed."
}

# They lie ready beside the old ones and take their place all at once, right before the restart: until then the program
# that runs needs its own files.
ready() { install -d -m 755 "$here"; install -m 755 "$work/$1" "$here/.$1"; }

main() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --with|--wings|--listen|--only-from|--program) [ $# -ge 2 ] || stop "$1 needs a value behind it. The first lines of this script name them all." ;;
    esac
    case "$1" in
      --connect) connect=1; shift ;;
      --only-from) only_from=$2; shift 2 ;;
      --plain-http) plain=1; shift ;;
      --ports) ports=1; shift ;;
      --no-motd-ports) no_aside=1; shift ;;
      --with) with=$2; shift 2 ;;
      --wings) wings=$2; shift 2 ;;
      --listen) listen=$2; shift 2 ;;
      --remove) remove=1; shift ;;
      --program) program=$2; shift 2 ;; # byteprint-node update, which has checked it
      *) stop "There is no $1. Copy the whole command from the page Node again." ;;
    esac
  done

  [ "$(id -u)" = 0 ] || stop 'This has to run as root: put sudo in front of sh, or sign in as root, and run the command again.'
  [ -d /run/systemd/system ] || stop 'This machine has no systemd, so nothing was installed. If Wings runs in Docker, see docs/machine.md of the extension.'

  if [ -n "$remove" ]; then
    remove
    exit 0
  fi

  if [ -n "$connect" ] && [ -z "$code" ]; then
    printf 'The code from the page Node: '; read -r code < /dev/tty
  fi
  [ -n "$code" ] || [ -f "$config" ] || stop 'This machine is not connected yet. Copy the command from the page Node of the panel.'
  [ -r "$wings" ] || stop "$wings is not there. Is Wings installed on this machine? Another place: --wings <file>."

  case "$(uname -m)" in
    x86_64|amd64) kind=x86_64 sum=@SUM_x86_64@ restic_kind=amd64 restic_sum=680838f19d67151adba227e1570cdd8af12c19cf1735783ed1ba928bc41f363d caddy_sum=a7a433a1b133efc3c8d10eb0b99d52a24b5ef5c322dc77f5282182b1c0402139ab83f3a99f0c52409df77d20123fb0b523edad8a66d8f5e49136197bf61ef0e7 ;;
    aarch64|arm64) kind=aarch64 sum=@SUM_aarch64@ restic_kind=arm64 restic_sum=87f53fddde38764095e9c058a3b31834052c37e5826d2acf34e18923c006bd45 caddy_sum=3db36ba90c7a6e8dda40ee3dd71fa08844c76b5fb08f61b31e5e78d2ed38e71c51dc7baed875e50d1ca1279196e84302967237386ae87c91ae9f2aaceada682e ;;
    *) stop "There is no program for $(uname -m), only for x86_64 and arm64. Nothing was installed; this node goes on without it." ;;
  esac
  [ "$sum" != none ] || stop "The panel has no program for $kind. Install the extension Node on the panel again, then run this command again."

  # Before the code is used up: a small system may lack these.
  case ",$with," in *,restic,*) command -v bunzip2 >/dev/null || stop 'bunzip2 is missing, and backups need it. Install the package bzip2 (apt install bzip2, dnf install bzip2), then run the same command again. Nothing was changed.' ;; esac

  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  case "$panel" in
    https://*) ;;
    *) [ -n "$plain" ] || stop 'This panel has no https: anybody on the way could change the program that is installed here, and read what is agreed on now. If you want that all the same, add --plain-http.' ;;
  esac
  if [ -n "$program" ]; then
    cp "$program" "$work/byteprint-node"
  else
    signed
    get "$panel/extensions/node/program/$kind" byteprint-node "$sum"
  fi
  ready byteprint-node
  # At once, before anything else takes time: afterwards the code is worth nothing.
  if [ -n "$code" ]; then
    set -- --panel "$panel" --wings "$wings"
    [ -z "$listen" ] || set -- "$@" --listen "$listen"
    [ -z "$only_from" ] || set -- "$@" --only-from "$only_from"
    [ -z "$plain" ] || set -- "$@" --plain-http
    [ -z "$no_aside" ] || set -- "$@" --no-motd-ports
    printf '%s\n' "$code" | "$here/.byteprint-node" pair "$@" ||
      stop 'Not connected; the line above says why. If the code was used already or has run out, copy a new command from the page Node. The program that ran here before goes on.'
  elif [ -n "$ports" ]; then
    set -- --wings "$wings"
    [ -z "$plain" ] || set -- "$@" --plain-http
    [ -z "$no_aside" ] || set -- "$@" --no-motd-ports
    "$here/.byteprint-node" ports "$@" || stop 'The ports were not changed; the line above says why. Nothing else was changed either.'
  fi
  case ",$with," in *,restic,*)
    get "https://github.com/restic/restic/releases/download/v0.18.1/restic_0.18.1_linux_$restic_kind.bz2" restic.bz2 "$restic_sum"
    bunzip2 "$work/restic.bz2"; ready restic ;;
  esac
  case ",$with," in *,caddy,*)
    get "https://github.com/caddyserver/caddy/releases/download/v2.11.7/caddy_2.11.7_linux_$restic_kind.tar.gz" caddy.tar.gz "$caddy_sum"
    tar -xzf "$work/caddy.tar.gz" -C "$work" caddy; ready caddy ;;
  esac

  volumes=$(value volumes) state=$(value state) backups=$(value backups)
  # Whose the servers are says Wings, never a file that this user could change.
  about=$("$here/.byteprint-node" user --wings "$wings")
  user=${about% *} group=${about#* }
  case "$volumes$state$backups" in *[!A-Za-z0-9._/@+-]*) stop "A folder in $config has a name systemd cannot hold (only letters, digits and . _ / @ + - are possible). Change it there, then run the update command from the page Node." ;; esac

  # Running jobs come to their end first. New ones are told to try again, so this does not take longer than the longest of them.
  if systemctl is-active --quiet byteprint-node.service; then
    case $("$here/byteprint-node" version) in
      'byteprint-node 1.0.'*) ;; # does not know the signal yet
      *)
        waited=0
        systemctl kill --kill-who=main --signal=USR1 byteprint-node.service || true
        while systemctl is-active --quiet byteprint-node.service && [ $waited -lt 3600 ]; do
          [ $waited != 5 ] || say 'Waiting for running backups and other jobs, one hour at most. Ctrl+C: no update, and the program goes on afterwards.'
          sleep 1; waited=$((waited + 1))
        done ;;
    esac
    systemctl stop byteprint-node.service
  fi
  # A program that runs cannot be written over, but it can be replaced.
  for name in byteprint-node restic caddy; do
    [ ! -f "$here/.$name" ] || mv -f "$here/.$name" "$here/$name"
  done

  # Clouds hand out keys of the whole machine at these addresses. Some also run their DNS there; then the program still refuses them itself.
  metadata='IPAddressDeny=169.254.169.254/32 fd00:ec2::254/128 100.100.100.200/32'
  if grep -Eq '^nameserver[[:space:]]+(169\.254\.169\.254|fd00:ec2::254|100\.100\.100\.200)' /etc/resolv.conf /run/systemd/resolve/resolv.conf 2>/dev/null; then
    metadata='# IPAddressDeny is left out: the DNS of this machine has the address of the metadata.'
  fi

  cat > "$units/byteprint-node.service" <<UNIT
[Unit]
Description=Byteprint Node, beside Wings
Documentation=$panel
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=$here/byteprint-node run
User=$user
Group=$group
UMask=0022
# Always: told to finish (see the installer), it ends without a failure, and has to come back if nobody replaces it.
Restart=always
RestartSec=5
TimeoutStopSec=15

# It may see the files of the servers, its own state, and nothing else that matters.
NoNewPrivileges=yes
CapabilityBoundingSet=
AmbientCapabilities=
ProtectSystem=strict
ReadWritePaths=$volumes $state $backups
InaccessiblePaths=-/etc/pterodactyl -/etc/shadow -/etc/ssh -/root -/run/docker.sock -/run/containerd -/var/lib/docker
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectProc=invisible
ProcSubset=pid
ProtectClock=yes
ProtectControlGroups=yes
ProtectHostname=yes
ProtectKernelLogs=yes
ProtectKernelModules=yes
ProtectKernelTunables=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictNamespaces=yes
RestrictRealtime=yes
# No RestrictSUIDSGID: it switches off openat2, which keeps every path inside its server. The program never sets those bits.
LockPersonality=yes
MemoryDenyWriteExecute=yes
RemoveIPC=yes
SystemCallArchitectures=native
SystemCallFilter=@system-service @sandbox
SystemCallFilter=~@privileged
# restic gives restored files back to their owner. Without the capability that works for its own user only.
SystemCallFilter=@chown
SystemCallErrorNumber=EPERM
$metadata

# The games come first. If restic needs too much memory, that job ends and not the program.
OOMPolicy=continue
MemoryMax=1536M
TasksMax=256
CPUWeight=20
IOWeight=20
LimitNOFILE=8192
LimitCORE=0

[Install]
WantedBy=multi-user.target
UNIT

  if [ -x "$here/caddy" ]; then
    install -d -m 755 /etc/byteprint-node
    printf '{"admin":{"listen":"unix//run/byteprint-proxy/admin.sock|0660"}}\n' > /etc/byteprint-node/caddy.json
    cat > "$units/byteprint-proxy.service" <<UNIT
[Unit]
Description=Caddy for Byteprint Node
After=network-online.target
Wants=network-online.target

[Service]
# Certificates and nothing else are its own. It has no way to the files of the servers.
ExecStart=$here/caddy run --config /etc/byteprint-node/caddy.json --resume
DynamicUser=yes
User=byteprint-proxy
Group=$group
UMask=0007
StateDirectory=byteprint-proxy
RuntimeDirectory=byteprint-proxy
RuntimeDirectoryMode=0750
Environment=XDG_DATA_HOME=/var/lib/byteprint-proxy XDG_CONFIG_HOME=/var/lib/byteprint-proxy HOME=/var/lib/byteprint-proxy
Restart=on-failure
RestartSec=5
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=yes
ProtectSystem=strict
InaccessiblePaths=$volumes $state $backups -/etc/pterodactyl -/root -/run/docker.sock
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectProc=invisible
ProtectControlGroups=yes
ProtectKernelLogs=yes
ProtectKernelModules=yes
ProtectKernelTunables=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictNamespaces=yes
RestrictSUIDSGID=yes
LockPersonality=yes
SystemCallArchitectures=native
SystemCallFilter=@system-service
SystemCallErrorNumber=EPERM
$metadata
MemoryMax=512M
TasksMax=256
CPUWeight=50
IOWeight=50
LimitNOFILE=65536
LimitCORE=0

[Install]
WantedBy=multi-user.target
UNIT
  fi

  systemctl daemon-reload
  for unit in byteprint-proxy byteprint-node; do
    [ -f "$units/$unit.service" ] || continue
    systemctl enable "$unit.service" >/dev/null 2>&1
    systemctl restart "$unit.service"
  done
  sleep 1
  systemctl is-active --quiet byteprint-node.service || { journalctl -u byteprint-node.service -n 20 --no-pager >&2; stop 'The program does not run. The lines above say why. Mend that, then: systemctl restart byteprint-node'; }
  say "Done. $("$here/byteprint-node" version) runs. The panel has to reach it at the port in $config; nobody else needs to."
}

main "$@"
