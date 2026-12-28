#!/usr/bin/env bash
# Starts the engine with its own home folder, data and port, and deletes them at the end. Usage: start.sh [fake|ollama]
set -euo pipefail
cd "$(dirname "$0")/../../../.."
mode="${1:-fake}"
port="${TRY_PORT:-5510}"
case "$mode" in fake | ollama) ;; *) echo "Usage: start.sh [fake|ollama]"; exit 2 ;; esac
[ "$port" != 5310 ] || { echo "Port 5310 belongs to the real app."; exit 2; }
if curl -s -o /dev/null "http://127.0.0.1:$port/livez"; then echo "Port $port is in use. Set TRY_PORT."; exit 1; fi

[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
[ -d packages/ui/node_modules ] || (cd packages/ui && npm ci --ignore-scripts)
(cd packages/ui && npm run build)
cargo build --release

work="$(cd "$(mktemp -d)" && pwd -P)"
pids=()
trap 'kill "${pids[@]}" 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "${work:?}"' EXIT
trap 'exit 0' INT TERM
mkdir -p "$work/home"

# Keys of the person must not reach this engine, or a try could cost money.
unset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY
export HOME="$work/home" EOMARA_DATA="$work/data" EOMARA_REPOS="$work/repos" EOMARA_PORT="$port" EOMARA_UPDATES_URL=off EOMARA_WEB="$PWD/packages/ui/dist"
if [ "$mode" = fake ]; then
  model=$((port + 1))
  node packages/ui/e2e/fake-ollama.mjs "$model" & pids+=($!)
  export OLLAMA_URL="http://127.0.0.1:$model" EOMARA_MODEL=fake:1b
fi
./target/release/eomarad & pids+=($!)
for _ in $(seq 1 100); do
  if curl -fs -o /dev/null "http://localhost:$port/readyz"; then echo "Ready: http://localhost:$port/app/"; break; fi
  sleep 0.1
done
wait "${pids[@]}"
