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
if [ -z "${TRY_NO_BUILD:-}" ]; then
[ -d packages/ui/node_modules ] || (cd packages/ui && npm ci --ignore-scripts)
(cd packages/ui && npm run build)
cargo build --release
fi

work="$(cd "$(mktemp -d)" && pwd -P)"
pids=()
trap 'kill "${pids[@]}" 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "${work:?}"' EXIT
trap 'exit 0' INT TERM
mkdir -p "$work/home/AppData/Local" "$work/home/AppData/Roaming"

# Keys of the person must not reach this engine, or a try could cost money.
unset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY
export HOME="$work/home" USERPROFILE="$work/home" LOCALAPPDATA="$work/home/AppData/Local" APPDATA="$work/home/AppData/Roaming" EOMARA_DATA="$work/data" EOMARA_REPOS="$work/repos" EOMARA_PORT="$port" EOMARA_UPDATES_URL=off EOMARA_WEB="$PWD/packages/ui/dist"
waitfor() { # url, pid: 0 when the service answers, 1 when it died or took too long
  for _ in $(seq 1 "${TRY_WAIT:-300}"); do
    kill -0 "$2" 2>/dev/null || return 1
    curl -fs -o /dev/null "$1" && return 0
    sleep 0.1
  done
  return 1
}
fail() { echo "Failed to start: $1" >&2; exit 1; }
if [ "$mode" = fake ]; then
  model=$((port + 1))
  ${TRY_FAKE_CMD:-node packages/ui/e2e/fake-ollama.mjs "$model"} & model_pid=$!; pids+=($model_pid)
  export OLLAMA_URL="http://127.0.0.1:$model" EOMARA_MODEL=fake:1b
  waitfor "http://127.0.0.1:$model/api/tags" "$model_pid" || fail "the fake model"
fi
${TRY_DAEMON:-./target/release/eomarad} & daemon_pid=$!; pids+=($daemon_pid)
waitfor "http://localhost:$port/readyz" "$daemon_pid" || fail "the engine"
echo "Ready: http://localhost:$port/app/"
# Ends, with the cleanup, when any child ends.
while true; do
  for pid in "${pids[@]}"; do kill -0 "$pid" 2>/dev/null || { echo "A process ended: $pid" >&2; exit 1; }; done
  sleep 1
done
