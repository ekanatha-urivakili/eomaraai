#!/usr/bin/env python3
"""A person runs this to confirm the requirements as they are now. AI tools must not."""
import datetime
import json
import sys

from check_requirements import CONFIRMED, FOLDER, before_confirmation, digest, structure


def main(folder=FOLDER):
    items, errors = structure(folder)
    errors += before_confirmation(items, folder)
    if errors:
        print("Not ready to confirm:\n" + "\n".join(errors))
        return 1
    if not sys.stdin.isatty():
        print("Run this yourself in a terminal: it asks you to type your name.", file=sys.stderr)
        return 1
    print(f"{len(items)} requirements in {len(CONFIRMED)} files.")
    name = input(
        "I have read them and they are what I want built. Type your name to confirm: "
    ).strip()
    if not name:
        print("Not confirmed.", file=sys.stderr)
        return 1
    (folder / "confirmation.json").write_text(
        json.dumps(
            {
                "confirmed_by": name,
                "date": datetime.date.today().isoformat(),
                "files": {n: digest(folder / n) for n in CONFIRMED},
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print("Confirmed. Any later change to these files needs a new confirmation.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
