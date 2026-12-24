#!/bin/sh
# Builds EminentAI.app with the engine and the web app inside.
set -eu
cd "$(dirname "$0")"
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
[ -d node_modules ] || npm ci --ignore-scripts
(cd ../.. && sh scripts/fetch-diagrams.sh || true; cd packages/ui && { [ -d node_modules ] || npm ci --ignore-scripts; } && npm run build)
(cd ../.. && cargo build --release)
npx tauri build --bundles app
echo "Ready: $PWD/src-tauri/target/release/bundle/macos/EminentAI.app"
