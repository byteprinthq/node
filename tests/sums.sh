#!/usr/bin/env bash
# The sums of restic and Caddy in the installer are the ones their makers publish. Asks github.com.
set -e; cd "$(dirname "$0")/.."; script=resources/install.sh
made() { curl -fsSL "https://github.com/$1" | grep -E "linux_(amd64|arm64)\.(bz2|tar\.gz)$"; }
restic=$(grep -o 'restic/releases/download/v[0-9.]*' $script | sed 's/.*v//'); caddy=$(grep -o 'caddy/releases/download/v[0-9.]*' $script | sed 's/.*v//')
{ made "restic/restic/releases/download/v$restic/SHA256SUMS"; made "caddyserver/caddy/releases/download/v$caddy/caddy_${caddy}_checksums.txt"; } | {
  count=0
  while read -r sum file; do
    case $file in *amd64*) line=x86_64 ;; *) line=aarch64 ;; esac
    grep -q "^  $line|.*_sum=$sum" $script || { echo "$file has another sum in the installer."; exit 1; }
    echo "$file fits"; count=$((count + 1))
  done
  [ $count = 4 ]
}
