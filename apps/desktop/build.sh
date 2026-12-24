#!/bin/sh
# Builds the desktop app with the engine, the web app and the VS Code extension inside, and its installer:
# a .dmg on a Mac, and a setup .exe on Windows (run it there in Git Bash).
set -eu
cd "$(dirname "$0")"
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
[ -d node_modules ] || npm ci --ignore-scripts
(cd ../.. && sh scripts/fetch-diagrams.sh || true; cd packages/ui && { [ -d node_modules ] || npm ci --ignore-scripts; } && npm run build)
(cd ../vscode && { [ -d node_modules ] || npm ci --ignore-scripts; } && npm run package)
(cd ../.. && cargo build --release)
npx tauri build --ci
out="$PWD/src-tauri/target/release/bundle"
echo "Ready:"
ls "$out"/dmg/*.dmg "$out"/nsis/*.exe 2>/dev/null || true
