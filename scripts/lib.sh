# Shared by the scripts of this folder. The settings are in keys.env of the data folder, which only you can read.
data="${EMINENT_DATA:-$HOME/.local/share/eminent}"
keys="$data/keys.env"
key_get() { [ ! -f "$keys" ] || sed -n "s/^$1=//p" "$keys" | tail -n 1; }
# key_set NAME VALUE writes one line, and an empty value removes it.
key_set() {
  mkdir -p "$data"
  { [ ! -f "$keys" ] || grep -v "^$1=" "$keys" || true; [ -z "$2" ] || printf '%s=%s\n' "$1" "$2"; } > "$keys.new"
  mv "$keys.new" "$keys"
}
# Other devices can open the sign-in page, so a new account needs a token that only you know.
need_setup_token() {
  [ -z "$(key_get EMINENT_SETUP_TOKEN)" ] || return 0
  key_set EMINENT_SETUP_TOKEN "$(openssl rand -hex 16)"
  echo "New accounts now need the EMINENT_SETUP_TOKEN from $keys. Accounts that exist sign in as before."
}
