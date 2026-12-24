#!/bin/sh
# Gets the diagram viewer of draw.io (Apache 2.0, release v32.8.8 of https://github.com/jgraph/drawio), about 8 MB, once.
# Each file is checked against a fixed checksum. Without it, chats show diagrams as text.
set -eu
cd "$(dirname "$0")/../packages/ui/public/diagrams"
from=https://raw.githubusercontent.com/jgraph/drawio/2b09b3e228467cb4b74c2318ad364d5542ec76fb
get() { # checksum, path
  name="$(basename "$2")"
  [ -f "$name" ] && echo "$1  $name" | shasum -a 256 -c - >/dev/null 2>&1 && return
  curl -fsSL --max-time 120 -o "$name.part" "$from/$2"
  if echo "$1  $name.part" | shasum -a 256 -c - >/dev/null; then mv "$name.part" "$name"; else echo "$name is not the expected file, so it is not used."; exit 1; fi
}
get fa771ed674e879aaea50a9fe3fb5133c1be084c3943e8186313d28734b84ddce src/main/webapp/js/viewer-static.min.js
get c09eab395c20a5b39b40012fd38de4ffd3ea5408226cc16d7452c51246156fc5 src/main/webapp/js/mermaid/drawio-mermaid.min.js
get d90bbcb1105d4fe528dd7633f8f49889d155b8dd95e3d96b051041ec7cc15a96 src/main/webapp/js/elk/drawio-elk.min.js
get 43070e2d4e532684de521b885f385d0841030efa2b1a20bafb76133a5e1379c1 LICENSE
