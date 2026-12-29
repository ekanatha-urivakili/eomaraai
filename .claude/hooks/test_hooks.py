#!/usr/bin/env python3
"""Runs the hooks the way Claude Code does, with JSON on standard input: python3 .claude/hooks/test_hooks.py"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DATA = ROOT / "crates/eomara-core/data"


def run(hook, **tool_input):
    return subprocess.run([sys.executable, str(HERE / hook)], input=json.dumps({"tool_input": tool_input}), capture_output=True, text=True)


def decision(command):
    out = run("guard_commands.py", command=command).stdout
    return json.loads(out)["hookSpecificOutput"]["permissionDecision"] if out else None


class Files(unittest.TestCase):
    def code(self, path):
        return run("guard_files.py", file_path=str(path)).returncode

    def test_refused(self):
        self.assertEqual(self.code(DATA / "schema_1.sql"), 2)
        self.assertEqual(self.code(ROOT / "docs/architecture/hld.html"), 2)
        self.assertEqual(self.code(ROOT / "requirements/confirmation.json"), 2)
        self.assertEqual(self.code(ROOT / "requirements/Confirmation.JSON"), 2)
        self.assertEqual(self.code("requirements/confirmation.json"), 2)
        self.assertEqual(self.code("/somewhere/EminentAiAgent-New/main.go"), 2)
        self.assertEqual(self.code("C:\\code\\EminentAiAgent-New\\main.go"), 2)

    def test_allowed(self):
        self.assertEqual(self.code(DATA / "schema_9999.sql"), 0)
        self.assertEqual(self.code(ROOT / "docs/architecture/source/01-engine.txt"), 0)
        self.assertEqual(self.code(ROOT / "crates/eomara-core/src/db.rs"), 0)
        self.assertEqual(self.code(ROOT / "requirements/open-questions.md"), 0)


class Commands(unittest.TestCase):
    def test_attribution_is_refused(self):
        self.assertEqual(decision('git commit -m "fix: x\n\nCo-Authored-By: Claude <noreply@anthropic.com>"'), "deny")
        for start in ("gh pr create --body ", "gh api repos/a/b/pulls/1/reviews -f body="):
            self.assertEqual(decision(start + '"Generated with [Claude Code](https://claude.com)"'), "deny")

    def test_another_identity_asks(self):
        for command in ('git commit --author "A <a@example.com>" -m x', "git config user.email a@example.com",
                        "git -c user.name=t commit -m x", "GIT_AUTHOR_NAME=t git commit -m x"):
            self.assertEqual(decision(command), "ask", command)

    def test_everyday_commands_pass(self):
        for command in ('git commit -m "feat: add a Claude model"', "git config user.name", "git config user.name && git status",
                        "git log --author=someone", 'git commit -m "x\n\nCo-Authored-By: Ana <ana@example.com>"',
                        "grep -rn 'Generated with Claude' docs"):
            self.assertIsNone(decision(command), command)

    def test_only_a_person_confirms_requirements(self):
        for command in ("python3 scripts/confirm_requirements.py", "python3 ./scripts/confirm_requirements.py",
                        "cd scripts && python3 confirm_requirements.py", "scripts/confirm_requirements.py",
                        "PYTHONPATH=scripts /usr/bin/python3.12 -c 'import confirm_requirements'",
                        "script -q /dev/null python3 scripts/confirm_requirements.py",
                        "echo $(python3 scripts/confirm_requirements.py)",
                        "echo '{}' > requirements/confirmation.json", "cd requirements && echo '{}' >>confirmation.json",
                        "echo '{}' | tee requirements/confirmation.json", "cp /tmp/a requirements/confirmation.json",
                        "sed -i '' s/a/b/ requirements/confirmation.json",
                        "bash <<'E'\npython3 scripts/confirm_requirements.py\nE",
                        "cat <<'E' | sh\npython3 scripts/confirm_requirements.py\nE",
                        "cat > requirements/confirmation.json <<'E'\n{}\nE",
                        "cat <<'E'\ntext\nE\npython3 scripts/confirm_requirements.py"):
            self.assertEqual(decision(command), "deny", command)

    def test_reading_the_confirmation_passes(self):
        for command in ("cat requirements/confirmation.json", "git add requirements/confirmation.json",
                        "git diff -- scripts/confirm_requirements.py", "grep -n input scripts/confirm_requirements.py",
                        "python3 scripts/check_requirements.py --gate", "python3 -m json.tool requirements/confirmation.json",
                        "sed -n 1,20p requirements/confirmation.json",
                        "cat > docs/a.md <<'E'\nOnly a person runs `scripts/confirm_requirements.py`.\npython3 scripts/confirm_requirements.py\nE",
                        'git commit -m "docs: a person runs python3 scripts/confirm_requirements.py"'):
            self.assertIsNone(decision(command), command)


class Prompt(unittest.TestCase):
    def test_every_prompt_refers_to_projects_first(self):
        settings = json.loads((ROOT / ".claude/settings.json").read_text())
        [group] = settings["hooks"]["UserPromptSubmit"]
        self.assertNotIn("matcher", group)
        self.assertTrue(group["hooks"][0]["args"][0].endswith("/projects_first.py"))
        done = run("projects_first.py")
        self.assertEqual(done.returncode, 0, done.stderr)
        out = json.loads(done.stdout)["hookSpecificOutput"]
        self.assertEqual(out["hookEventName"], "UserPromptSubmit")
        self.assertIn("github.com/ekanatha-urivakili/projects-first-agent-skills", out["additionalContext"])
        self.assertTrue((ROOT / ".agents/skills/projects-first/SKILL.md").is_file())


class Format(unittest.TestCase):
    def test_other_files_stay(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "a.txt"
            file.write_text("fn  main( ){}")
            self.assertEqual(run("format_rust.py", file_path=str(file)).returncode, 0)
            self.assertEqual(file.read_text(), "fn  main( ){}")

    def test_rust_is_formatted(self):
        if not shutil.which("rustfmt", path=os.pathsep.join(["/opt/homebrew/opt/rustup/bin", os.path.expanduser("~/.cargo/bin"), os.environ.get("PATH", "")])):
            self.skipTest("rustfmt is not installed")
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "a.rs"
            file.write_text("fn  main( ){}")
            self.assertEqual(run("format_rust.py", file_path=str(file)).returncode, 0)
            self.assertEqual(file.read_text(), "fn main() {}\n")

    def test_invalid_rust_is_reported(self):
        if not shutil.which("rustfmt", path=os.pathsep.join(["/opt/homebrew/opt/rustup/bin", os.path.expanduser("~/.cargo/bin"), os.environ.get("PATH", "")])):
            self.skipTest("rustfmt is not installed")
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "b.rs"
            file.write_text("fn main( {")
            done = run("format_rust.py", file_path=str(file))
            self.assertEqual(done.returncode, 2)
            self.assertIn("error", done.stderr)


class Launcher(unittest.TestCase):
    """start.sh must leave with an error, and clean up, when a service does not start."""

    def start(self, **env):
        return subprocess.run(["bash", str(HERE.parent / "skills/try-app/scripts/start.sh"), "fake"], capture_output=True, text=True, timeout=60,
                              env={**os.environ, "TRY_NO_BUILD": "1", "TRY_PORT": "5890", "TRY_WAIT": "30", **env})

    def test_model_that_dies(self):
        done = self.start(TRY_FAKE_CMD="false")
        self.assertEqual(done.returncode, 1)
        self.assertIn("the fake model", done.stderr)

    def test_engine_that_dies(self):
        done = self.start(TRY_DAEMON="false")
        self.assertEqual(done.returncode, 1)
        self.assertIn("the engine", done.stderr)


if __name__ == "__main__":
    unittest.main()
