#!/usr/bin/env python3
"""Check the requirement files.

No option: IDs, priorities, traces and acceptance criteria of whatever exists.
--gate:    also every file present, no blocking question, no UNVERIFIED Must,
           review PASS, and a person's confirmation that matches the files now.
"""
import argparse
import datetime
import fnmatch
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
REQUIREMENT_PATTERN = "0[1-6]*.md"
CONFIRMED = [f"{n}.md" for n in NEEDED] + ["open-questions.md"]
LINE = re.compile(r"^- \[((?:BR|CR|IR|LR|RR|SR|NF|US)-\d+)\] (.*)$")
# Looks like a requirement or a question. Without the exact form it would be skipped, and the gate would not see it.
ALMOST_LINE = re.compile(r"\s*[-*+]\s+\[(?:BR|CR|IR|LR|RR|SR|NF|US)-\d+\]")
ALMOST_QUESTION = re.compile(r"\s*[-*+]\s+\[?Q-?\d+")
QUESTION = re.compile(r"- \[Q-\d+\] (?:blocking|non-blocking|answered): \S.*")
# Only the trace field, and whole IDs in it: "UTF-8" and "ISO-27001" are not traces.
TRACE_RE = re.compile(r"trace:([^)]*)")
ID_RE = re.compile(r"(?<![A-Za-z0-9-])[A-Z]{2}-\d+\b")
SOURCE_RE = re.compile(r"\bsource:\s*[^,)\s]")
FENCE = re.compile(r" {0,3}(`{3,}|~{3,})(.*)")
VERDICT = re.compile(r"GATE: (\w+)\s*")
BLOCKING = re.compile(r"- \[(Q-\d+)\] blocking: \S.*")


def read_documents(folder):
    """Read the files inspected by the gate, normalizing Git checkout line endings."""
    names = set(CONFIRMED) | {path.name for path in folder.glob(REQUIREMENT_PATTERN)}
    return {
        name: (folder / name).read_bytes().replace(b"\r\n", b"\n")
        for name in sorted(names)
        if (folder / name).exists()
    }


def document_digests(documents):
    return {name: hashlib.sha256(content).hexdigest() for name, content in documents.items()}


def markdown_lines(content):
    fence = None
    for number, line in enumerate(content.decode("utf-8").splitlines(), 1):
        match = FENCE.fullmatch(line)
        if fence:
            if (match and match[1][0] == fence[0] and len(match[1]) >= len(fence)
                    and not match[2].strip()):
                fence = None
            continue
        if match and (match[1][0] == "~" or "`" not in match[2]):
            fence = match[1]
            yield number, ""
        else:
            yield number, line


def structure(folder=FOLDER, *, documents=None):
    items, errors = {}, []
    if not folder.exists():
        return items, [f"missing requirements directory: {folder}"]
    if documents is None:
        documents = read_documents(folder)
    for name, content in documents.items():
        if not fnmatch.fnmatchcase(name, REQUIREMENT_PATTERN):
            continue
        current, in_criterion = None, False
        for number, line in markdown_lines(content):
            match = LINE.match(line)
            if match:
                current, text = match.groups()
                in_criterion = False
                if current in items:
                    errors.append(f"{name}:{number} duplicate {current}")
                items[current] = {
                    "text": text,
                    "where": f"{name}:{number}",
                    "ac": [],
                }
            elif current and line.strip().startswith("AC:"):
                criterion = line.strip()[len("AC:"):].strip()
                in_criterion = bool(criterion)
                if criterion:
                    items[current]["ac"].append((f"{name}:{number}", criterion))
                else:
                    errors.append(f"{name}:{number} {current} has an empty AC: line")
            elif line.startswith("- [") or ALMOST_LINE.match(line):
                errors.append(f"{name}:{number} not a valid requirement line")
                current = None
            elif current and line.startswith((" ", "\t")):
                if in_criterion:
                    where, criterion = items[current]["ac"][-1]
                    items[current]["ac"][-1] = (where, f"{criterion} {line.strip()}")
                else:
                    items[current]["text"] += " " + line.strip()
            else:
                current = None
    for key, item in items.items():
        where, text = item["where"], item["text"]
        if not re.match(r"(Must|Should|Could|Wont): ", text):
            errors.append(f"{where} {key} has no priority")
        if not SOURCE_RE.search(text):
            errors.append(f"{where} {key} has no source")
        trace = TRACE_RE.search(text)
        traces = ID_RE.findall(trace.group(1)) if trace else []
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
    errors += [
        f"open-questions.md:{number} not a valid question line"
        for number, line in markdown_lines(documents.get("open-questions.md", b""))
        if ALMOST_QUESTION.match(line) and not QUESTION.fullmatch(line)
    ]
    return items, errors


def before_confirmation(items, folder=FOLDER, *, documents=None):
    if documents is None:
        documents = read_documents(folder)
    errors = [f"missing {n}.md" for n in NEEDED if f"{n}.md" not in documents]
    errors += [
        f"no {p} requirements"
        for p in ("BR", "CR", "IR", "LR", "RR", "SR", "NF", "US")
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
    if "open-questions.md" in documents:
        for _, line in markdown_lines(documents["open-questions.md"]):
            match = BLOCKING.fullmatch(line)
            if match:
                errors.append(f"open question {match[1]}")
    else:
        errors.append("missing open-questions.md")
    if "07-readiness-review.md" in documents:
        verdicts = [
            match[1]
            for _, line in markdown_lines(documents["07-readiness-review.md"])
            if (match := VERDICT.fullmatch(line))
        ]
        if verdicts != ["PASS"]:
            errors.append(
                "07-readiness-review.md needs exactly one verdict line: GATE: PASS"
            )
    return errors


def confirmation(folder=FOLDER, *, documents=None):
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
        try:
            datetime.date.fromisoformat(confirmed_date)
        except ValueError:
            return ["confirmation.json has an invalid date"]
        if not isinstance(saved, dict):
            return ["confirmation.json files map is not readable"]
    except (ValueError, TypeError, OSError):
        return ["confirmation.json is not readable"]
    if documents is None:
        documents = read_documents(folder)
    current = document_digests(documents)
    return [
        f"{name} changed since it was confirmed"
        for name in sorted(current.keys() | saved.keys())
        if saved.get(name) != current.get(name) or name not in current
    ]


def main(argv=None):
    # An unknown option ends with an error: "--gates" must not look like a gate that passed.
    parser = argparse.ArgumentParser(description="Check the requirement files.", allow_abbrev=False)
    parser.add_argument("--gate", action="store_true", help="also require the review and a person's confirmation")
    args = parser.parse_args(argv)
    try:
        documents = read_documents(FOLDER)
        found, problems = structure(documents=documents)
        if args.gate:
            problems += before_confirmation(found, documents=documents)
            problems += confirmation(documents=documents)
    except (OSError, UnicodeError) as exc:
        print(f"Cannot read requirement files: {exc}", file=sys.stderr)
        return 1
    print("\n".join(problems) if problems else f"OK: {len(found)} requirements")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
