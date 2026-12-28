#!/usr/bin/env bash
# Deletes every old .vsix, builds one for the latest tag, installs it into VS Code. Usage: rebuild.sh [--no-install]
set -euo pipefail
cd "$(dirname "$0")/../../../../apps/vscode"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi
git fetch -q --tags origin || true
tag="$(git tag --list '[0-9]*' --sort=-v:refname | head -1)"
have="$(node -p "require('./package.json').version")"
[ "$tag" = "$have" ] || { echo "Latest tag is $tag but apps/vscode/package.json says $have. Build from the tagged commit, or raise the version with the skill release." >&2; exit 1; }
rm -f ./*.vsix
[ -d node_modules ] || npm ci --ignore-scripts
npm run package
[ "${1:-}" = "--no-install" ] && exit 0
code="$(command -v code || true)"
[ -n "$code" ] || code="/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"
"$code" --install-extension "$PWD/eomara-$have.vsix" --force
echo "Installed eomara $have. Reload the VS Code window."
