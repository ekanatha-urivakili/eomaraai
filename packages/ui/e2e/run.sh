#!/usr/bin/env bash
# Tests the web app in Chrome against the real engine with a fake model. It has its own home folder, data and ports,
# and does not touch the data of the app. Arguments go to Playwright, for example: -g "two people"
set -euo pipefail
cd "$(dirname "$0")/../../.."
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
[ -n "${SKIP_BUILD:-}" ] || { cargo build --release; (cd packages/ui && npm run build); }
port="${E2E_PORT:-5410}"; model=$((port + 1)) hub=$((port + 3)) # and the picture engine is on port + 2, the new installations on port + 4 and + 5
work="$(cd "$(mktemp -d)" && pwd -P)"
pids=()
trap 'kill "${pids[@]}" 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "${work:?}"' EXIT
export E2E_HOME="$work/home" E2E_MCP="$PWD/packages/ui/e2e/fake-mcp.mjs" E2E_MODEL="http://127.0.0.1:$model" BASE_URL="http://localhost:$port"
for project in phone desktop; do # folders for each browser
  mkdir -p "$E2E_HOME/demo-$project/src" "$E2E_HOME/timed-$project" "$E2E_HOME/review-$project" "$E2E_HOME/work-$project"
  echo 'The demo code is 4711.' > "$E2E_HOME/demo-$project/notes.txt"
  (cd "$E2E_HOME/review-$project"; echo start > notes.txt; git init -q; git add .; git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -qm first; echo 'teh end' >> notes.txt)
  (cd "$E2E_HOME/work-$project"; echo start > notes.txt; git init -q -b main; git config user.name t; git config user.email t@example.com; git config commit.gpgsign false; git add .; git commit -qm first)
  mkdir -p "$E2E_HOME/team-$project" "$E2E_HOME/nogit-$project" "$E2E_HOME/change-$project"; echo 'a project' > "$E2E_HOME/nogit-$project/notes.txt"; echo 'TOKEN=not-to-be-seen' > "$E2E_HOME/nogit-$project/.env"
  (cd "$E2E_HOME/change-$project"; echo start > notes.txt; git init -q; git add .; git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -qm first; echo 'teh end' >> notes.txt)
  (mkdir -p "$E2E_HOME/handoff-WarehouseFulfilmentAndReturnLogistics-$project"; cd "$E2E_HOME/handoff-WarehouseFulfilmentAndReturnLogistics-$project"; echo start > notes.txt; git init -q; git add .; git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -qm first; echo 'teh end' >> notes.txt)
  for kind in team asks talk; do (mkdir -p "$E2E_HOME/$kind-$project"; cd "$E2E_HOME/$kind-$project"; echo start > notes.txt; git init -q -b main; git config user.name t; git config user.email t@example.com; git config commit.gpgsign false; git add .; git commit -qm first); done
done
# Repositories that a stand-in for GitHub serves, with a licence that asks for something.
printf '[user]\n\tname = t\n\temail = t@example.com\n[commit]\n\tgpgsign = false\n[init]\n\tdefaultBranch = main\n' > "$E2E_HOME/.gitconfig"
for project in phone desktop; do
  (mkdir -p "$work/shop-$project"; cd "$work/shop-$project"; echo start > notes.txt; printf 'GNU GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n' > LICENSE; export HOME="$E2E_HOME"
    git init -q -b main; git add .; git commit -qm 'docs: first notes'; git clone -q --bare . "$work/hub/else/shop-$project.git")
done
# Another app with tool servers, which are only offered. The secret in it must not show up anywhere.
mkdir -p "$E2E_HOME/.cursor"
echo '{"mcpServers":{"Papers":{"command":"npx","args":["-y","papers@1.0.0","--api-key","not-to-be-seen"],"env":{"PAPERS_TOKEN":"not-to-be-seen"}}}}' > "$E2E_HOME/.cursor/mcp.json"
# A picture engine that only looks like one.
engine="$work/engine"; mkdir -p "$engine/bin"
printf '#!/bin/sh\nwhile [ "$1" != "--listen-port" ]; do shift; done\nexec "%s" "%s" "$2"\n' "$(command -v node)" "$PWD/packages/ui/e2e/fake-ollama.mjs" > "$engine/bin/sd-server"; chmod +x "$engine/bin/sd-server"
for f in $(grep -oE '"[a-z_0-9]+/[^" ]+\.(gguf|safetensors)"' crates/eomara-core/src/media.rs | tr -d '"'); do mkdir -p "$engine/models/$(dirname "$f")"; echo x > "$engine/models/$f"; done
node packages/ui/e2e/fake-ollama.mjs "$model" & pids+=($!)
node packages/ui/e2e/fake-github.mjs "$hub" "$work/hub" & pids+=($!)
HOME="$E2E_HOME" EOMARA_DATA="$work/data" EOMARA_PORT="$port" OLLAMA_URL="$E2E_MODEL" EOMARA_MODEL=fake:1b EOMARA_HOSTS=mac.localhost EOMARA_BUFFER_URL="$E2E_MODEL/buffer" EOMARA_GITHUB_URL="http://127.0.0.1:$hub" EOMARA_GH="$work/no-gh" EOMARA_REPOS="$work/repos" EOMARA_UPDATES_URL=off EOMARA_ENGINE="$engine" EOMARA_WEB="$PWD/packages/ui/dist" ./target/release/eomarad > "$work/log" 2>&1 & pids+=($!)
# An installation that nobody has used yet, for each browser: it opens without a sign-in.
at=$((port + 4))
for project in phone desktop; do
  mkdir -p "$work/new-home-$project"
  HOME="$work/new-home-$project" EOMARA_DATA="$work/new-$project" EOMARA_PORT="$at" OLLAMA_URL="$E2E_MODEL" EOMARA_MODEL=fake:1b EOMARA_HOSTS=mac.localhost EOMARA_UPDATES_URL=off EOMARA_WEB="$PWD/packages/ui/dist" ./target/release/eomarad > "$work/new-log-$project" 2>&1 & pids+=($!)
  export "NEW_URL_$project=http://localhost:$at"
  for _ in $(seq 1 50); do curl -fs "http://localhost:$at/readyz" >/dev/null && break; sleep 0.1; done
  at=$((at + 1))
done
for _ in $(seq 1 50); do curl -fs "$BASE_URL/readyz" >/dev/null && break; sleep 0.1; done
for project in phone desktop; do curl -fs -o /dev/null -H 'content-type: application/json' "$BASE_URL/api/auth/register" -d "{\"email\":\"admin-$project@example.com\",\"password\":\"password1\"}"; done
sqlite3 "$work/data/eomara.db" "UPDATE users SET is_admin=1 WHERE email LIKE 'admin-%'"
code=0; (cd packages/ui && npx playwright test "$@") || code=$?
grep -hE 'ERROR|panicked' "$work"/log "$work"/new-log-* | head -20 || true
exit $code
