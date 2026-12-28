#!/usr/bin/env python3
"""Check the requirement files.

No option: IDs, priorities, traces and acceptance criteria of whatever exists.
--gate:    also every file present, no blocking question, no UNVERIFIED Must,
           review PASS, and a person's confirmation that matches the files now.
"""
import hashlib
import json
import pathlib
import re
import sys

FOLDER = pathlib.Path(__file__).resolve().parent.parent / "requirements"
NEEDED = [
    "01-discovery",
    "02-market",
    "03-brd",
    "04-compliance",
    "04-integrations",
    "05-logic",
    "05-risk",
    "05-nfr",
    "06-prd",
    "07-readiness-review",
]
CONFIRMED = [f"{n}.md" for n in NEEDED] + ["open-questions.md"]
LINE = re.compile(r"^- \[((?:BR|CR|IR|LR|RR|SR|NF|US)-\d+)\] (.*)$")
SOURCE_RE = re.compile(r"\bsource:\s*[^,)\s]")


def digest(path):
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def structure(folder=FOLDER):
    items, errors = {}, []
    if not folder.exists():
        return items, [f"missing requirements directory: {folder}"]
    for path in sorted(folder.glob("0[1-6]*.md")):
        current = None
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            match = LINE.match(line)
            if match:
                current, text = match.groups()
                if current in items:
                    errors.append(f"{path.name}:{number} duplicate {current}")
                items[current] = {
                    "text": text,
                    "where": f"{path.name}:{number}",
                    "ac": [],
                }
            elif current and line.strip().startswith("AC:"):
                criterion = line.strip()[len("AC:"):].strip()
                if criterion:
                    items[current]["ac"].append((f"{path.name}:{number}", criterion))
                else:
                    errors.append(f"{path.name}:{number} {current} has an empty AC: line")
            elif line.startswith("- ["):
                errors.append(f"{path.name}:{number} not a valid requirement line")
                current = None
            elif current and line.startswith((" ", "\t")):
                items[current]["text"] += " " + line.strip()
            else:
                current = None
    for key, item in items.items():
        where, text = item["where"], item["text"]
        if not re.match(r"(Must|Should|Could|Wont): ", text):
            errors.append(f"{where} {key} has no priority")
        if not SOURCE_RE.search(text):
            errors.append(f"{where} {key} has no source")
        traces = (
            re.findall(r"[A-Z]{2}-\d+", text.split("trace:", 1)[1])
            if "trace:" in text
            else []
        )
        if not key.startswith("BR") and not traces:
            errors.append(f"{where} {key} has no trace")
        for t in traces:
            if t == key:
                errors.append(f"{where} {key} cannot trace to itself")
            elif t not in items:
                errors.append(f"{where} {key} traces to missing {t}")
            elif key.startswith("SR-") and not t.startswith(("BR-", "CR-", "RR-")):
                errors.append(f"{where} {key} must trace to BR, CR, or RR; found {t}")
        if key.startswith("US") and not item["ac"]:
            errors.append(f"{where} {key} has no acceptance criteria")
    return items, errors


def before_confirmation(items, folder=FOLDER):
    errors = [f"missing {n}.md" for n in NEEDED if not (folder / f"{n}.md").exists()]
    errors += [
        f"no {p} requirements"
        for p in ("BR", "CR", "IR", "LR", "RR", "NF", "US")
        if not any(k.startswith(p) for k in items)
    ]
    for key, item in items.items():
        if not item["text"].startswith("Must: "):
            continue
        if "UNVERIFIED" in item["text"]:
            errors.append(f"{item['where']} {key} is a Must with UNVERIFIED fact")
        for where, criterion in item["ac"]:
            if "UNVERIFIED" in criterion:
                errors.append(f"{where} {key} has an AC: line with an UNVERIFIED fact")
    questions = folder / "open-questions.md"
    if questions.exists():
        errors += [
            f"open question {m}"
            for m in re.findall(
                r"^- \[(Q-\d+)\] blocking:",
                questions.read_text(encoding="utf-8"),
                re.M,
            )
        ]
    else:
        errors.append("missing open-questions.md")
    review = folder / "07-readiness-review.md"
    if review.exists():
        verdicts = re.findall(
            r"^GATE: (\w+)\s*$", review.read_text(encoding="utf-8"), re.M
        )
        if verdicts != ["PASS"]:
            errors.append(
                "07-readiness-review.md needs exactly one verdict line: GATE: PASS"
            )
    return errors


def confirmation(folder=FOLDER):
    path = folder / "confirmation.json"
    if not path.exists():
        return ["not confirmed by a person (scripts/confirm_requirements.py)"]
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict):
            return ["confirmation.json is not readable"]
        confirmed_by = data.get("confirmed_by")
        confirmed_date = data.get("date")
        saved = data.get("files")
        if not isinstance(confirmed_by, str) or not confirmed_by.strip():
            return ["confirmation.json is missing confirmed_by"]
        if not isinstance(confirmed_date, str) or not re.fullmatch(
            r"\d{4}-\d{2}-\d{2}", confirmed_date
        ):
            return ["confirmation.json has an invalid date"]
        if not isinstance(saved, dict):
            return ["confirmation.json files map is not readable"]
    except (ValueError, TypeError, OSError):
        return ["confirmation.json is not readable"]
    return [
        f"{name} changed since it was confirmed"
        for name in CONFIRMED
        if (folder / name).exists() and saved.get(name) != digest(folder / name)
    ]


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    found, problems = structure()
    if "--gate" in args:
        problems += before_confirmation(found) + confirmation()
    print("\n".join(problems) if problems else f"OK: {len(found)} requirements")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
