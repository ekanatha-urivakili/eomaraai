#!/bin/sh
# Mailpit in Docker, for the mail of the app. It keeps the mail on this computer.
#   sh scripts/mail.sh on      start it, and send the mail of the app there
#   sh scripts/mail.sh off     stop it, and send no mail
#   sh scripts/mail.sh status
set -eu
cd "$(dirname "$0")/.."
data="${EMINENT_DATA:-$HOME/.local/share/eminent}"; keys="$data/keys.env"
smtp="${EMINENT_MAIL_PORT:-5325}"; web="${EMINENT_MAIL_WEB_PORT:-5326}"
address="smtp://127.0.0.1:$smtp"

current() { [ -f "$keys" ] && sed -n 's/^EMINENT_SMTP_URL=//p' "$keys" | tail -n 1 || true; }
# Writes the file again without the two lines of this script, and with the lines that are given.
write() {
  umask 077; mkdir -p "$data"; new="$keys.new"
  { [ ! -f "$keys" ] || grep -v -e '^EMINENT_SMTP_URL=' -e '^EMINENT_MAILBOX_URL=' "$keys" || true; [ $# -eq 0 ] || printf '%s\n' "$@"; } > "$new"
  mv "$new" "$keys"
}
ours() { case "$(current)" in ""|smtp://127.0.0.1:*) return 0;; *) return 1;; esac; }
ready() { curl -fs -o /dev/null "http://127.0.0.1:$web/readyz"; }

case "${1:-}" in
  on)
    docker info >/dev/null 2>&1 || { echo "Docker does not run. Open Docker Desktop, then run this again." >&2; exit 1; }
    ours || { echo "Another mail server is set in $keys. Remove its EMINENT_SMTP_URL line first." >&2; exit 1; }
    docker compose up -d --wait mailpit
    write "EMINENT_SMTP_URL=$address" "EMINENT_MAILBOX_URL=http://localhost:$web"
    echo "Mailpit runs. Read the mail at http://localhost:$web"
    echo "Restart the app, so that it uses it." ;;
  off)
    docker compose rm -sf mailpit
    if ours; then write; fi
    echo "Mailpit is stopped, and its mail is gone. Restart the app." ;;
  status)
    if ready; then echo "Mailpit runs: http://localhost:$web"; else echo "Mailpit does not run."; fi
    if [ "$(current)" = "$address" ]; then echo "The app sends its mail there."; else echo "The app does not send its mail there."; fi ;;
  *) sed -n '2,5s/^# *//p' "$0"; exit 2 ;;
esac
