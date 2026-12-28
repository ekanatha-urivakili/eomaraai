import io
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

SCRIPTS_DIR = pathlib.Path(__file__).resolve().parent.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import sync_skills


class SyncSkillsTests(unittest.TestCase):
    def test_boolean_fields_reject_strings(self):
        for key in ("disable-model-invocation", "user-invocable"):
            for value in ('"false"', "enabled"):
                with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                    sync_skills.frontmatter_fields(f"{key}: {value}")

    def test_repo_canonical_skills_have_valid_frontmatter(self):
        self.assertEqual(sync_skills.validate_skills(sync_skills.SOURCE), [])

    def test_validate_skills_catches_bad_frontmatter(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = pathlib.Path(tmp)
            (src / "missing-file").mkdir()
            (src / "bad-name").mkdir()
            (src / "bad-name" / "SKILL.md").write_text(
                "---\nname: wrong-name\ndescription: Some desc\n---\n# Body\n",
                encoding="utf-8",
            )
            (src / "no-desc").mkdir()
            (src / "no-desc" / "SKILL.md").write_text(
                "---\nname: no-desc\ndescription:\n---\n# Body\n",
                encoding="utf-8",
            )
            errors = sync_skills.validate_skills(src)
            joined = "\n".join(errors)
            self.assertIn("missing-file: missing SKILL.md", joined)
            self.assertIn("does not match directory 'bad-name'", joined)
            self.assertIn("no-desc/SKILL.md:3: missing description", joined)

    def test_validate_skills_checks_top_level_string_values(self):
        examples = [
            ('name: "demo-skill"\ndescription: "Topic: instructions."', None),
            ("name: 'demo-skill'\ndescription: 'It''s a demo.'", None),
            (
                "name: demo-skill\ndescription: Demo.\ndisable-model-invocation: true",
                None,
            ),
            ('name: demo-skill\ndescription: ""', "missing description"),
            ("name: demo-skill\ndescription: '  '", "missing description"),
            ("name: demo-skill\ndescription: null", "expected a single-line string"),
            (
                "name: demo-skill\ndescription: Topic: instructions.",
                "expected a single-line string",
            ),
            (
                "name: demo-skill\nmetadata:\n  description: Nested.",
                "metadata expected a single-line string",
            ),
            (
                "name: demo-skill\ndescription: One.\ndescription: Two.",
                "duplicate field",
            ),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            skill = folder / "demo-skill" / "SKILL.md"
            skill.parent.mkdir()
            for frontmatter, expected_error in examples:
                with self.subTest(frontmatter=frontmatter):
                    skill.write_text(f"---\n{frontmatter}\n---\n# Demo\n", encoding="utf-8")
                    errors = sync_skills.validate_skills(folder)
                    if expected_error is None:
                        self.assertEqual(errors, [])
                    else:
                        self.assertIn(expected_error, "\n".join(errors))

    def test_sync_and_check_ignore_ds_store_and_detect_drift(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            src = root / "src"
            dst = root / "dst"
            skill_dir = src / "demo-skill"
            skill_dir.mkdir(parents=True)
            (skill_dir / "SKILL.md").write_text(
                "---\nname: demo-skill\ndescription: Demo skill.\n---\n# Demo\n",
                encoding="utf-8",
            )
            (skill_dir / ".DS_Store").write_bytes(b"junk")

            self.assertEqual(sync_skills.main([], source=src, target=dst), 0)
            self.assertFalse((dst / "demo-skill" / ".DS_Store").exists())
            self.assertEqual(sync_skills.main(["--check"], source=src, target=dst), 0)

            # Mutate target and verify --check detects drift
            (dst / "demo-skill" / "SKILL.md").write_text("drifted\n", encoding="utf-8")
            self.assertEqual(sync_skills.main(["--check"], source=src, target=dst), 1)

    def test_unknown_option_does_not_replace_the_copies(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            skill = root / "src" / "demo-skill" / "SKILL.md"
            skill.parent.mkdir(parents=True)
            skill.write_text("---\nname: demo-skill\ndescription: Demo.\n---\n", encoding="utf-8")
            with mock.patch.object(sys, "stderr", io.StringIO()):
                with self.assertRaises(SystemExit) as stopped:
                    sync_skills.main(["--chek"], source=root / "src", target=root / "dst")
            self.assertEqual(stopped.exception.code, 2)
            self.assertFalse((root / "dst").exists())


if __name__ == "__main__":
    unittest.main()
