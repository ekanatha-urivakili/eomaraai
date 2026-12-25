#!/usr/bin/env bash
# Gives the app an https address on your own network, so that an iPhone can install it.
#   bash scripts/https.sh          create the certificates and trust them on this Mac
#   bash scripts/https.sh files    only create the certificates; trust nothing and switch nothing on
#   bash scripts/https.sh renew    only replace a certificate that runs out soon (./start.sh does this)
#   bash scripts/https.sh phone    show the file for the iPhone again
#   bash scripts/https.sh off      stop using it; the certificates stay
#
# The authority made here can sign for this Mac's name only. Even with its key, nobody can use it to pose
# as another site to a phone that trusts it.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
. scripts/lib.sh

DIR="$data/tls"
# named_curve matters: the openssl of macOS otherwise writes the curve out in numbers, which Apple refuses.
NEW_KEY=(-newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -pkeyopt ec_param_enc:named_curve -nodes)
say() { [ "${MODE}" = renew ] || echo "$@"; }

phone_steps() {
  local ca # a certificate from before the app was renamed has the earlier name, and the iPhone shows that one
  ca="$(openssl x509 -in "$DIR/ca.crt" -noout -subject -nameopt multiline | sed -n 's/^ *commonName *= *//p')"
  cat <<TEXT

On the iPhone, on the same Wi-Fi:
  1. Send yourself the file $DIR/ca.crt with AirDrop and accept it. It holds no secret.
  2. Settings → General → VPN & Device Management → $ca → Install.
  3. Settings → General → About → Certificate Trust Settings → turn on $ca.
  4. Open $(key_get EOMARA_LAN_URL)/app/ in Safari, tap Share, then Add to Home Screen.
TEXT
  if [ "$(uname -s)" = Darwin ] && [ -t 1 ]; then open -R "$DIR/ca.crt" || true; fi
}

failed() { echo "openssl could not make the certificate:" >&2; cat "$DIR/openssl.log" >&2; exit 1; }
# A name in a certificate has at most 64 characters. The full one is in the part that browsers read.
# $1: name on the network. Writes the authority once, and a new server certificate every time.
make_authority() {
  cat > "$DIR/ca.cnf" <<CONF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Eomara AI Rust CA (${1:0:40})
[ext]
basicConstraints = critical, CA:TRUE, pathlen:0
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
nameConstraints = critical, @names
[names]
permitted;DNS.0 = $1
excluded;IP.0 = 0.0.0.0/0.0.0.0
excluded;IP.1 = 0:0:0:0:0:0:0:0/0:0:0:0:0:0:0:0
CONF
  openssl req -x509 -new "${NEW_KEY[@]}" -sha256 -days 3650 \
    -keyout "$DIR/ca.key" -out "$DIR/ca.crt" -config "$DIR/ca.cnf" 2>"$DIR/openssl.log" || failed
  rm "$DIR/ca.cnf"
  printf '%s' "$1" > "$DIR/name"
}
make_server() { # Apple refuses certificates of more than 825 days, and ones without the server purpose
  cat > "$DIR/server.cnf" <<CONF
[req]
distinguished_name = dn
prompt = no
[dn]
CN = ${1:0:64}
[ext]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = serverAuth
subjectAltName = DNS:$1
authorityKeyIdentifier = keyid
CONF
  openssl req -new "${NEW_KEY[@]}" -sha256 -keyout "$DIR/server.key.new" -out "$DIR/server.csr" -config "$DIR/server.cnf" 2>"$DIR/openssl.log" || failed
  openssl x509 -req -in "$DIR/server.csr" -CA "$DIR/ca.crt" -CAkey "$DIR/ca.key" -set_serial "0x$(openssl rand -hex 16)" -sha256 -days 397 \
    -extfile "$DIR/server.cnf" -extensions ext -out "$DIR/server.crt.new" 2>"$DIR/openssl.log" || failed
  openssl verify -CAfile "$DIR/ca.crt" "$DIR/server.crt.new" >"$DIR/openssl.log" 2>&1 || failed
  # Apple is stricter than openssl, and an iPhone would only say that the connection is not private.
  if [ "$(uname -s)" = Darwin ] && ! /usr/bin/security verify-cert -c "$DIR/server.crt.new" -r "$DIR/ca.crt" -p ssl -n "$1" >/dev/null 2>&1; then
    echo "macOS does not accept the new certificate, so nothing was changed." >&2
    exit 1
  fi
  mv "$DIR/server.key.new" "$DIR/server.key"
  mv "$DIR/server.crt.new" "$DIR/server.crt"
  rm "$DIR/server.csr" "$DIR/server.cnf" "$DIR/openssl.log"
}

MODE="${1:-setup}"
case "$MODE" in
  phone) [ -f "$DIR/ca.crt" ] || { echo "Run bash scripts/https.sh first." >&2; exit 1; }; phone_steps; exit 0 ;;
  off) key_set EOMARA_LAN_URL ""; echo "It is off after a restart of the app. Remove the profile on the iPhone too if you do not need it any more."; exit 0 ;;
  renew) [ -f "$DIR/name" ] || { echo "EOMARA_LAN_URL is set, but there are no certificates. Run bash scripts/https.sh" >&2; exit 1; } ;;
  setup|files) ;;
  *) sed -n '2,8p' "$0" >&2; exit 1 ;;
esac

mkdir -p "$DIR"
current="$(printf '%s.local' "$(scutil --get LocalHostName 2>/dev/null || hostname -s)" | tr '[:upper:]' '[:lower:]')"
if [ -f "$DIR/name" ]; then
  name="$(cat "$DIR/name")"
  [ "$name" = "$current" ] || echo "This Mac is now called $current, but the certificate is for $name. See \"The Mac has another name\" in docs/PHONE.md." >&2
else
  name="$current"
  make_authority "$name"
  say "Created a certificate authority for $name only."
fi
if [ ! -f "$DIR/server.crt" ] || ! openssl x509 -in "$DIR/server.crt" -noout -checkend $((30 * 86400)) >/dev/null; then
  make_server "$name"
  echo "Created a server certificate for $name, valid for 397 days."
fi
[ "$MODE" = setup ] || exit 0

port="${EOMARA_LAN_PORT:-5343}"
key_set EOMARA_LAN_URL "https://$name:$port"
drop_setup_token

if [ "$(uname -s)" = Darwin ] && ! security verify-cert -c "$DIR/server.crt" -p ssl -n "$name" >/dev/null 2>&1; then
  echo "macOS now asks for your password, to trust the authority for your user on this Mac."
  security add-trusted-cert -r trustRoot -p ssl -k "$HOME/Library/Keychains/login.keychain-db" "$DIR/ca.crt" \
    || echo "Not trusted on this Mac. The app still works at localhost; run this script again to retry."
fi
echo
echo "The app will be at $(key_get EOMARA_LAN_URL)/app/ after: ./start.sh"
phone_steps
