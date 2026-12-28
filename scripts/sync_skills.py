#!/usr/bin/env python3
"""Copy .agents/skills to .claude/skills and validate skill frontmatter.

With --check, only report differences and frontmatter errors without modifying files.
"""
import argparse
import pathlib
import re
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE, TARGET = ROOT / ".agents/skills", ROOT / ".claude/skills"
FRONTMATTER_RE = re.compile(r"\A---\n(.*?)\n---\n", re.S)


FIELD_RE = re.compile(r"([a-z][a-z0-9-]*):(?:[ \t]+(.*))?")
PLAIN_STRING_RE = re.compile(r"[A-Za-z](?!.*(?:\s#|:\s|:$)).*")
SINGLE_QUOTED_RE = re.compile(r"'(?:[^']|'')*'")
DOUBLE_QUOTED_RE = re.compile(r'"[^"\\]*"')
YAML_KEYWORDS = {"true", "false", "null", "yes", "no", "on", "off", "y", "n"}
BOOLEAN_KEYS = {"disable-model-invocation", "user-invocable"}


def frontmatter_fields(frontmatter):
    """Read the kit's flat, single-line YAML string and boolean fields."""
    fields = {}
    for number, line in enumerate(frontmatter.split("\n"), 2):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        match = FIELD_RE.fullmatch(line.rstrip())
        if not match:
            raise ValueError(f"{number}: expected a top-level field")
        key, raw = match.groups()
        if key in fields:
            raise ValueError(f"{number}: duplicate field {key!r}")
        if raw is None and key == "description":
            raise ValueError(f"{number}: missing description")
        if raw is None or not raw.isprintable():
            raise ValueError(f"{number}: {key} expected a single-line string")
        if key in BOOLEAN_KEYS:
            if raw not in {"true", "false"}:
                raise ValueError(f"{number}: {key} expected true or false")
            fields[key] = raw == "true"
        elif SINGLE_QUOTED_RE.fullmatch(raw):
            fields[key] = raw[1:-1].replace("''", "'")
        elif DOUBLE_QUOTED_RE.fullmatch(raw):
            fields[key] = raw[1:-1]
        elif PLAIN_STRING_RE.fullmatch(raw) and raw.lower() not in YAML_KEYWORDS:
            fields[key] = raw
        else:
            raise ValueError(f"{number}: {key} expected a single-line string")
    return fields


def files(folder):
    if not folder.exists():
        return {}
    return {
        p.relative_to(folder).as_posix(): p.read_bytes().replace(b"\r\n", b"\n")
        for p in folder.rglob("*")
        if p.is_file() and p.name != ".DS_Store"
    }


def validate_skills(folder=SOURCE):
    errors = []
    if not folder.exists():
        return [f"missing skills folder: {folder}"]
    for skill_dir in sorted(p for p in folder.iterdir() if p.is_dir()):
        skill_md = skill_dir / "SKILL.md"
        if not skill_md.exists():
            errors.append(f"{skill_dir.name}: missing SKILL.md")
            continue
        text = skill_md.read_text(encoding="utf-8").replace("\r\n", "\n")
        match = FRONTMATTER_RE.match(text)
        if not match:
            errors.append(f"{skill_dir.name}/SKILL.md: missing YAML frontmatter")
            continue
        try:
            fields = frontmatter_fields(match.group(1))
        except ValueError as exc:
            errors.append(f"{skill_dir.name}/SKILL.md:{exc}")
            continue
        if fields.get("name") != skill_dir.name:
            errors.append(
                f"{skill_dir.name}/SKILL.md: frontmatter name {fields.get('name')!r} "
                f"does not match directory {skill_dir.name!r}"
            )
        if not fields.get("description", "").strip():
            errors.append(f"{skill_dir.name}/SKILL.md: missing description")
    return errors


def main(argv=None, source=SOURCE, target=TARGET):
    # An unknown option ends with an error, because without one the copies are replaced.
    parser = argparse.ArgumentParser(description="Copy .agents/skills to .claude/skills.", allow_abbrev=False)
    parser.add_argument("--check", action="store_true", help="only report differences")
    args = parser.parse_args(argv)
    frontmatter_errors = validate_skills(source)
    if args.check:
        a, b = files(source), files(target)
        different = sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k))
        problems = frontmatter_errors + [f"differs: {k}" for k in different]
        print("\n".join(problems) if problems else f"OK: {len(a)} files match")
        return 1 if problems else 0

    if frontmatter_errors:
        print("\n".join(frontmatter_errors), file=sys.stderr)
        return 1

    shutil.rmtree(target, ignore_errors=True)
    shutil.copytree(source, target, ignore=shutil.ignore_patterns(".DS_Store"))
    print(f"Copied {len(files(target))} files to .claude/skills")
    return 0


if __name__ == "__main__":
    sys.exit(main())
