# Shared by the scripts of this folder. The settings are in keys.env of the data folder, which only you can read.
data="${EOMARA_DATA:-$HOME/.local/share/eomara}"
keys="$data/keys.env"
key_get() { [ ! -f "$keys" ] || sed -n "s/^$1=//p" "$keys" | tail -n 1; }
# key_set NAME VALUE writes one line, and an empty value removes it.
key_set() {
  mkdir -p "$data"
  { [ ! -f "$keys" ] || grep -v "^$1=" "$keys" || true; [ -z "$2" ] || printf '%s=%s\n' "$1" "$2"; } > "$keys.new"
  mv "$keys.new" "$keys"
}
# Earlier versions kept a token for new accounts here. Nothing reads it any more.
drop_setup_token() { [ -z "$(key_get EOMARA_SETUP_TOKEN)" ] || key_set EOMARA_SETUP_TOKEN ""; }
