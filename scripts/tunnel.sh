#!/usr/bin/env bash
# Makes the app reachable away from home through a Cloudflare Tunnel. The steps are in docs/PHONE.md.
#   bash scripts/tunnel.sh https://chat.example.com    asks for the token of the tunnel
#   bash scripts/tunnel.sh start                       connect, after you have checked the dashboard
#   bash scripts/tunnel.sh off                         stop using it
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
. scripts/lib.sh
export EOMARA_TUNNEL_TOKEN_FILE="$data/tunnel.token"

url="${1:-}"
if [ "$url" = start ]; then
  if [ -z "$(key_get EOMARA_TUNNEL_URL)" ] || [ ! -f "$EOMARA_TUNNEL_TOKEN_FILE" ]; then
    echo "Give the address first: bash scripts/tunnel.sh https://chat.example.com" >&2; exit 1
  fi
  docker compose --profile tunnel up -d --wait cloudflared
  echo "Connected. Open $(key_get EOMARA_TUNNEL_URL)/app/"
  exit 0
fi
if [ "$url" = off ]; then
  key_set EOMARA_TUNNEL_URL ""
  rm -f "$EOMARA_TUNNEL_TOKEN_FILE"
  docker compose --profile tunnel rm -sf cloudflared >/dev/null 2>&1 || true
  echo "The tunnel is off. Delete it in the Cloudflare dashboard too, then its token is worthless."
  exit 0
fi
url="$(printf '%s' "${url%/}" | tr '[:upper:]' '[:lower:]')"
if ! [[ "$url" =~ ^https://[a-z0-9]([a-z0-9.-]*[a-z0-9])?\.[a-z]{2,}$ ]]; then
  sed -n '2,5p' "$0" >&2
  exit 1
fi
case "$url" in *.trycloudflare.com)
  echo "Quick tunnels do not carry the live stream of a reply (Server-Sent Events). Create a named tunnel." >&2
  exit 1 ;;
esac

# Read without showing it, and never as an argument, where other programs could see it.
printf 'Paste the token of the tunnel, or the whole install command: ' >&2
IFS= read -rs answer || true; echo >&2
token="$(printf '%s' "$answer" | grep -oE 'eyJ[A-Za-z0-9_=-]{40,}' | head -n 1 || true)"
if [ -z "$token" ]; then echo "That does not contain a tunnel token. It starts with eyJ." >&2; exit 1; fi

mkdir -p "$data"
printf '%s' "$token" > "$EOMARA_TUNNEL_TOKEN_FILE"
key_set EOMARA_TUNNEL_URL "$url"
drop_setup_token
cat <<TEXT
Saved. Before you start it, check in the Cloudflare dashboard:
  - Published application: ${url#https://} → http://host.docker.internal:${EOMARA_PORT:-5310}, and nothing else on this tunnel.
  - Access: an application for ${url#https://} that lets only your own email address in.
    Without it, everyone on the internet can make an account here and use your models and keys.
Then restart the app, and run: bash scripts/tunnel.sh start
TEXT
