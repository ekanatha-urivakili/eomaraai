#!/bin/sh
# Builds, tests, and publishes the macOS installer (EomaraAI-macOS-arm64.dmg) and VS Code extension
# (EomaraAI-VSCode.vsix) locally, then pushes the version tag and uploads them to the GitHub Release.
#
# Usage:
#   sh scripts/release-mac.sh                # build, verify, tag/push, and publish release
#   sh scripts/release-mac.sh --draft        # keep the GitHub Release as a draft (e.g. until Windows finishes)
#   sh scripts/release-mac.sh --no-upload    # build and verify locally only (no git tag or GitHub upload)
#   sh scripts/release-mac.sh --skip-checks  # skip cargo clippy and cargo test --workspace
set -eu

draft=false
upload=true
checks=true
for arg in "$@"; do
  case "$arg" in
    --draft) draft=true ;;
    --no-upload) upload=false ;;
    --skip-checks) checks=false ;;
    -h|--help)
      sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "Unknown option: $arg" >&2; exit 2 ;;
  esac
done

[ "$(uname -s)" = Darwin ] || { echo "Error: scripts/release-mac.sh must run on macOS." >&2; exit 1; }
[ "$(uname -m)" = arm64 ] || { echo "Error: expected Apple silicon (arm64), got $(uname -m)." >&2; exit 1; }

cd "$(dirname "$0")/.."
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
if ! command -v node >/dev/null && command -v fnm >/dev/null; then eval "$(fnm env --shell bash)"; fi

version="$(node -p "require('./apps/desktop/src-tauri/tauri.conf.json').version")"
grep -q "^version = \"$version\"" Cargo.toml || { echo "Error: Cargo.toml version does not match $version." >&2; exit 1; }
[ "$(node -p "require('./apps/vscode/package.json').version")" = "$version" ] || { echo "Error: apps/vscode/package.json version does not match $version." >&2; exit 1; }

if [ "$upload" = true ]; then
  command -v gh >/dev/null || { echo "Error: gh CLI is required to upload the release." >&2; exit 1; }
  [ -z "$(git status --porcelain)" ] || { echo "Error: working tree is not clean. Commit or stash changes first." >&2; exit 1; }
  git fetch origin main --tags
  head_sha="$(git rev-parse HEAD)"
  if ! git merge-base --is-ancestor "$head_sha" origin/main; then
    echo "Error: HEAD ($head_sha) is not on origin/main. Merge and push to main first." >&2
    exit 1
  fi
fi

if [ "$checks" = true ]; then
  echo "==> Checking and testing engine"
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked --no-fail-fast
fi

echo "==> Building desktop app, .dmg, and VS Code extension ($version)"
sh apps/desktop/build.sh

echo "==> Testing desktop app (release)"
(cd apps/desktop/src-tauri && cargo test --release --locked)

echo "==> Smoke-testing .dmg"
sh apps/desktop/try-mac.sh

dmg="apps/desktop/src-tauri/target/release/bundle/dmg/EomaraAI_${version}_aarch64.dmg"
vsix="apps/vscode/eomara.vsix"
[ -f "$dmg" ] || { echo "Error: missing $dmg" >&2; exit 1; }
[ -f "$vsix" ] || { echo "Error: missing $vsix" >&2; exit 1; }

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
cp "$dmg" "$stage/EomaraAI-macOS-arm64.dmg"
cp "$vsix" "$stage/EomaraAI-VSCode.vsix"
(cd "$stage" && shasum -a 256 EomaraAI-macOS-arm64.dmg EomaraAI-VSCode.vsix) > "$stage/mac-sums.txt"

echo "==> Checksums:"
cat "$stage/mac-sums.txt"

if [ "$upload" = false ]; then
  echo "Local build complete (--no-upload). Artifacts:"
  echo "  $dmg"
  echo "  $vsix"
  exit 0
fi

# Create and push the version tag if it does not already exist on origin.
if git rev-parse -q --verify "refs/tags/$version" >/dev/null 2>&1; then
  tag_sha="$(git rev-list -n 1 "$version")"
  [ "$tag_sha" = "$head_sha" ] || { echo "Error: tag $version points to $tag_sha, not HEAD ($head_sha)." >&2; exit 1; }
else
  git tag -m "Eomara AI $version" "$version" "$head_sha"
fi
git push origin "refs/tags/$version"

cat > "$stage/notes.md" <<'END'
| Computer | File |
|---|---|
| Mac with Apple silicon (M1 or newer), macOS 13 or newer | `EomaraAI-macOS-arm64.dmg` |
| Windows 10 or 11, 64-bit Intel or AMD | `EomaraAI-Windows-x64-setup.exe` |
| VS Code, Cursor or VSCodium, without the app | `EomaraAI-VSCode.vsix`: `code --install-extension EomaraAI-VSCode.vsix` |

The desktop app updates itself, the VS Code extension in each editor that has it, and the command `eomara`.

**macOS and Windows warn before the first start,** because the installers are not signed by a known publisher. The [README](https://github.com/ekanatha-urivakili/eomaraai#-download) shows how to install them, and how to compare a file with `SHA256SUMS.txt`.

Chats need [Ollama](https://ollama.com), which is not inside.
END

again=""
if ! gh release view "$version" >/dev/null 2>&1; then
  gh release create "$version" --verify-tag --draft --title "Eomara AI $version" --notes-file "$stage/notes.md"
fi
is_draft="$(gh release view "$version" --json isDraft --jq .isDraft)"
if [ "$is_draft" = true ]; then again=--clobber; fi

gh release upload "$version" $again "$stage/EomaraAI-macOS-arm64.dmg" "$stage/EomaraAI-VSCode.vsix"

# Merge SHA256SUMS.txt so any Windows checksum already on the release is preserved.
gh release download "$version" -p SHA256SUMS.txt -O "$stage/prev-sums.txt" 2>/dev/null || true
{
  [ ! -f "$stage/prev-sums.txt" ] || grep -v -F -e "  EomaraAI-macOS-arm64.dmg" -e "  EomaraAI-VSCode.vsix" "$stage/prev-sums.txt" || true
  cat "$stage/mac-sums.txt"
} | sort -k2,2 > "$stage/SHA256SUMS.txt"

gh release upload "$version" --clobber "$stage/SHA256SUMS.txt"

if [ "$draft" = false ] && [ "$is_draft" = true ]; then
  gh release edit "$version" --draft=false --latest
fi

echo "==> Release $version updated on GitHub."
echo "To build and attach the Windows installer on demand:"
echo "  gh workflow run installers.yml --ref $version"
