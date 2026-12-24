#!/bin/sh
# Builds the `eomara` CLI binary, links it to ~/.local/bin/eomara, and runs `eomara setup`.
set -eu
cd "$(dirname "$0")/.."
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH"
command -v cargo >/dev/null || { echo "Rust is missing. Install it with: brew install rustup && rustup default stable"; exit 1; }

echo "Building eomara CLI..."
cargo build --release --bin eomara

echo "Setting up eomara on PATH..."
./target/release/eomara setup "$@"
