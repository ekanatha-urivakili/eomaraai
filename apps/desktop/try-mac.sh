#!/bin/sh
# Opens the disk image, starts the app from it with a data folder of its own, and looks whether the engine answers.
set -eu
cd "$(dirname "$0")"
dmg="$(ls src-tauri/target/release/bundle/dmg/*.dmg | head -1)"
at="$(mktemp -d)"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at/image" "$dmg"
app=""
end() { [ -z "$app" ] || kill "$app" 2>/dev/null || true; sleep 2; hdiutil detach -quiet -force "$at/image" || true; rm -rf "$at"; }
trap end EXIT
codesign --verify --deep "$at/image/EminentAI.app"
[ -f "$at/image/EminentAI.app/Contents/Resources/engine/eminent.vsix" ]
EMINENT_DATA="$at/data" EMINENT_PORT=5339 "$at/image/EminentAI.app/Contents/MacOS/eminent-desktop" >"$at/log" 2>&1 &
app=$!
n=0
until curl -fsS -o /dev/null --max-time 2 http://localhost:5339/readyz 2>/dev/null; do
  n=$((n + 1)); [ $n -lt 60 ] || { cat "$at/log" "$at/data/engine.log"; exit 1; }
  sleep 1
done
curl -fsS http://localhost:5339/app/ | grep -q EminentAI
echo "The app starts from the disk image and answers."
