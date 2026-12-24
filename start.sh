#!/bin/sh
# Builds what changed and starts Eomara AI. Stop it with Ctrl-C.
set -eu
cd "$(dirname "$0")"
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
command -v cargo >/dev/null || { echo "Rust is missing. Install it with: brew install rustup && rustup default stable"; exit 1; }
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
sh scripts/fetch-diagrams.sh || echo "Diagrams will be shown as text."
if [ ! -f packages/ui/dist/index.html ] || [ -n "$(find packages/ui/src packages/ui/public packages/ui/index.html -newer packages/ui/dist/index.html -print -quit)" ]; then
  command -v npm >/dev/null || { echo "Node 22 or newer is missing. It is needed once, to build the web app."; exit 1; }
  (cd packages/ui && { [ -d node_modules ] || npm ci --ignore-scripts; } && npm run build)
fi
cargo build --release
if grep -qs '^EOMARA_LAN_URL=' "${EOMARA_DATA:-$HOME/.local/share/eomara}/keys.env"; then bash scripts/https.sh renew || true; fi
port="${EOMARA_PORT:-5310}"
old="$(lsof -nP -t -iTCP:"$port" -sTCP:LISTEN 2>/dev/null | head -n 1 || true)"
if [ -n "$old" ]; then
  echo "Port $port is already used by process $old ($(ps -o comm= -p "$old"))."
  echo "If that is an earlier Eomara AI, it shows the new web app after a reload, but it is still the old engine."
  echo "Stop it with: kill $old   Then run ./start.sh again."
  exit 1
fi
exec ./target/release/eomara serve
