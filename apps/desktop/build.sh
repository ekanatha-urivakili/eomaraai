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
if [ "$(uname -s)" = Darwin ]; then
  # The disk image: the app beside a link to Applications. Tauri's own way opens the image in between, and that failed when macOS was busy with it.
  stage="$(mktemp -d)"
  ditto "$out/macos/Eomara AI.app" "$stage/Eomara AI.app"
  ln -s /Applications "$stage/Applications"
  mkdir -p "$out/dmg"; rm -f "$out"/dmg/*.dmg
  image="$out/dmg/EomaraAI_$(node -p "require('./src-tauri/tauri.conf.json').version")_$(uname -m | sed s/arm64/aarch64/).dmg"
  for try in 1 2 3; do
    if hdiutil create -quiet -ov -volname "Eomara AI" -srcfolder "$stage" -format UDZO "$image"; then break; fi
    [ "$try" -lt 3 ] || exit 1
    sleep 5
  done
  rm -r "$stage"
fi
echo "Ready:"
ls "$out"/dmg/*.dmg "$out"/nsis/*.exe 2>/dev/null || true
