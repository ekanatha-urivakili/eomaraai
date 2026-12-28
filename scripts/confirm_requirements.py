#!/usr/bin/env python3
"""A person runs this to confirm the requirements as they are now. AI tools must not."""
import datetime
import json
import sys

from check_requirements import (
    FOLDER, before_confirmation, document_digests, read_documents, structure,
)


def main(folder=FOLDER):
    try:
        documents = read_documents(folder)
        items, errors = structure(folder, documents=documents)
        errors += before_confirmation(items, documents=documents)
    except (OSError, UnicodeError) as exc:
        print(f"Cannot read requirement files: {exc}", file=sys.stderr)
        return 1
    if errors:
        print("Not ready to confirm:\n" + "\n".join(errors))
        return 1
    if not sys.stdin.isatty():
        print("Run this yourself in a terminal: it asks you to type your name.", file=sys.stderr)
        return 1
    print(f"{len(items)} requirements in {len(documents)} files.")
    name = input(
        "I have read them and they are what I want built. Type your name to confirm: "
    ).strip()
    if not name:
        print("Not confirmed.", file=sys.stderr)
        return 1
    try:
        if documents != read_documents(folder):
            print("Requirements changed during confirmation. Review them and try again.", file=sys.stderr)
            return 1
    except OSError as exc:
        print(f"Cannot read requirement files: {exc}", file=sys.stderr)
        return 1
    (folder / "confirmation.json").write_text(
        json.dumps(
            {
                "confirmed_by": name,
                "date": datetime.date.today().isoformat(),
                "files": document_digests(documents),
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
