import io
import json
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

SCRIPTS_DIR = pathlib.Path(__file__).resolve().parent.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import check_requirements as cr
import confirm_requirements as confirm


def write_valid_requirements(folder: pathlib.Path) -> None:
    files = {
        "01-discovery.md": "# Discovery\nProblem and users.\n",
        "02-market.md": "# Market\nAlternatives.\n",
        "03-brd.md": (
            "# BRD\n"
            "- [BR-1] Must: Reduce invoice errors by 50% by 2027-06-01 (source: owner)\n"
        ),
        "04-compliance.md": (
            "# Compliance\n"
            "- [CR-1] Must: Disclose AI assistance to users (source: EU AI Act, trace: BR-1)\n"
        ),
        "04-integrations.md": (
            "# Integrations\n"
            "- [IR-1] Must: No outside API used in release 1 (source: owner, trace: BR-1)\n"
        ),
        "05-logic.md": (
            "# Logic\n"
            "- [LR-1] Must: Cite source document for every extracted amount (source: owner, trace: BR-1)\n"
        ),
        "05-risk.md": (
            "# Risk and security\n"
            "- [RR-1] Must: Require human approval before sending any payment (source: owner, trace: BR-1)\n"
            "- [SR-1] Must: Enforce server-side object authorisation on all invoices (source: OWASP, trace: RR-1)\n"
        ),
        "05-nfr.md": (
            "# NFR\n"
            "- [NF-1] Must: Respond within 2 seconds at p95 during office hours (source: owner, trace: BR-1)\n"
        ),
        "06-prd.md": (
            "# PRD\n"
            "- [US-1] Must: Review extracted invoice before approval (source: owner, trace: BR-1)\n"
            "  AC: Given an uploaded invoice, when extraction completes, then amounts and source lines are shown.\n"
        ),
        "07-readiness-review.md": "# Readiness review\nNo blocking findings.\n\nGATE: PASS\n",
        "open-questions.md": (
            "# Open questions\n"
            "- [Q-1] answered: Who is it for? -> My team (Alex, 2026-12-28)\n"
            "- [Q-2] non-blocking: Dark mode preference?\n"
        ),
    }
    for name, content in files.items():
        (folder / name).write_text(content, encoding="utf-8")


class CheckRequirementsTests(unittest.TestCase):
    def test_valid_set_passes_structure_and_pre_confirmation(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            items, errors = cr.structure(folder)
            self.assertEqual(errors, [])
            self.assertIn("SR-1", items)
            self.assertEqual(cr.before_confirmation(items, folder), [])

    def test_rejects_duplicate_id_missing_source_self_trace_and_empty_ac(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            (folder / "03-brd.md").write_text(
                "- [BR-1] Must: Valid business goal (source: owner)\n"
                "- [BR-1] Must: Duplicate ID (source: owner)\n"
                "- [BR-2] Must: Empty source (source: )\n",
                encoding="utf-8",
            )
            (folder / "05-risk.md").write_text(
                "- [RR-1] Must: Self-referencing risk (source: owner, trace: RR-1)\n",
                encoding="utf-8",
            )
            (folder / "06-prd.md").write_text(
                "- [US-1] Must: Story with empty AC (source: owner, trace: BR-1)\n"
                "  AC:\n",
                encoding="utf-8",
            )
            _, errors = cr.structure(folder)
            joined = "\n".join(errors)
            self.assertIn("duplicate BR-1", joined)
            self.assertIn("BR-2 has no source", joined)
            self.assertIn("RR-1 cannot trace to itself", joined)
            self.assertIn("US-1 has an empty AC: line", joined)
            self.assertIn("US-1 has no acceptance criteria", joined)

    def test_rejects_unverified_must_and_blocking_questions_and_bad_verdict(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            (folder / "04-compliance.md").write_text(
                "- [CR-1] Must: Follow local rule UNVERIFIED (source: draft, trace: BR-1)\n",
                encoding="utf-8",
            )
            (folder / "open-questions.md").write_text(
                "- [Q-1] blocking: Which countries?\n", encoding="utf-8"
            )
            (folder / "07-readiness-review.md").write_text(
                "GATE: FAIL\n", encoding="utf-8"
            )
            items, struct_errors = cr.structure(folder)
            self.assertEqual(struct_errors, [])
            errors = cr.before_confirmation(items, folder)
            joined = "\n".join(errors)
            self.assertIn("CR-1 is a Must with UNVERIFIED fact", joined)
            self.assertIn("open question Q-1", joined)
            self.assertIn("GATE: PASS", joined)

    def test_must_checks_acceptance_criteria_for_unverified_facts(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            prd = folder / "06-prd.md"
            prd.write_text(
                prd.read_text(encoding="utf-8")
                + "  AC: Verify the threshold marked UNVERIFIED.\n"
                + "- [US-2] Should: Review records (source: owner, trace: BR-1)\n"
                + "  AC: Verify the optional threshold marked UNVERIFIED.\n",
                encoding="utf-8",
            )

            items, errors = cr.structure(folder)
            self.assertEqual(errors, [])
            self.assertEqual(
                cr.before_confirmation(items, folder),
                ["06-prd.md:4 US-1 has an AC: line with an UNVERIFIED fact"],
            )

    def test_security_requirements_trace_to_business_compliance_or_risk(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            risk = folder / "05-risk.md"
            original = risk.read_text(encoding="utf-8")
            for target in ("BR-1", "CR-1", "RR-1", "US-1"):
                with self.subTest(target=target):
                    risk.write_text(
                        original.replace("trace: RR-1", f"trace: {target}"),
                        encoding="utf-8",
                    )
                    _, errors = cr.structure(folder)
                    expected = (
                        ["05-risk.md:3 SR-1 must trace to BR, CR, or RR; found US-1"]
                        if target == "US-1"
                        else []
                    )
                    self.assertEqual(errors, expected)

    def test_confirmation_validates_schema_and_file_digests(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)

            # Missing confirmation.json
            self.assertEqual(len(cr.confirmation(folder)), 1)

            # Malformed files map (list instead of dict) must not crash
            (folder / "confirmation.json").write_text(
                json.dumps(
                    {
                        "confirmed_by": "Alex",
                        "date": "2026-12-28",
                        "files": ["not-a-dict"],
                    }
                ),
                encoding="utf-8",
            )
            self.assertIn("files map is not readable", cr.confirmation(folder)[0])

            # Missing confirmed_by
            (folder / "confirmation.json").write_text(
                json.dumps({"confirmed_by": "   ", "date": "2026-12-28", "files": {}}),
                encoding="utf-8",
            )
            self.assertIn("missing confirmed_by", cr.confirmation(folder)[0])

            # Valid confirmation passes
            (folder / "confirmation.json").write_text(
                json.dumps(
                    {
                        "confirmed_by": "Alex",
                        "date": "2026-12-28",
                        "files": cr.document_digests(cr.read_documents(folder)),
                    }
                ),
                encoding="utf-8",
            )
            self.assertEqual(cr.confirmation(folder), [])

            # Editing a confirmed file invalidates confirmation
            (folder / "03-brd.md").write_text(
                "- [BR-1] Must: Changed scope (source: owner)\n", encoding="utf-8"
            )
            self.assertEqual(
                cr.confirmation(folder), ["03-brd.md changed since it was confirmed"]
            )

    def test_wrapped_criteria_and_names_with_numbers_are_not_traces(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            prd = folder / "06-prd.md"
            prd.write_text(
                prd.read_text(encoding="utf-8")
                + "- [US-2] Must: Import a file (trace: BR-1, source: ISO-27001)\n"
                + "  AC: Given a file, when it is read,\n"
                + "    then it is decoded as UTF-8 within a limit that is UNVERIFIED.\n",
                encoding="utf-8",
            )
            items, errors = cr.structure(folder)
            self.assertEqual(errors, [])
            self.assertIn("UTF-8", items["US-2"]["ac"][0][1])
            self.assertEqual(
                cr.before_confirmation(items, folder),
                ["06-prd.md:5 US-2 has an AC: line with an UNVERIFIED fact"],
            )

    def test_unknown_trace_is_still_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            (folder / "05-risk.md").write_text(
                "- [RR-1] Must: Limit spend (source: owner, trace: BR-9, XX-1)\n",
                encoding="utf-8",
            )
            _, errors = cr.structure(folder)
            self.assertEqual(
                errors,
                [
                    "05-risk.md:1 RR-1 traces to missing BR-9",
                    "05-risk.md:1 RR-1 traces to missing XX-1",
                ],
            )

    def test_misshapen_requirement_lines_are_not_dropped(self):
        for line in ("* [BR-2] Must: x (source: owner)", "  - [BR-2] Must: x (source: owner)"):
            with self.subTest(line=line), tempfile.TemporaryDirectory() as tmp:
                folder = pathlib.Path(tmp)
                write_valid_requirements(folder)
                brd = folder / "03-brd.md"
                brd.write_text(brd.read_text(encoding="utf-8") + line + "\n", encoding="utf-8")
                _, errors = cr.structure(folder)
                self.assertEqual(errors, ["03-brd.md:3 not a valid requirement line"])

    def test_misshapen_questions_cannot_pass_the_gate(self):
        for line in (
            "- [Q-1] Blocking: Which countries?",
            "- [Q-1] blocking Which countries?",
            "* [Q-1] blocking: Which countries?",
            "- Q-1 blocking: Which countries?",
        ):
            with self.subTest(line=line), tempfile.TemporaryDirectory() as tmp:
                folder = pathlib.Path(tmp)
                write_valid_requirements(folder)
                (folder / "open-questions.md").write_text(line + "\n", encoding="utf-8")
                _, errors = cr.structure(folder)
                self.assertEqual(errors, ["open-questions.md:1 not a valid question line"])

    def test_gate_needs_a_security_requirement(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            risk = folder / "05-risk.md"
            lines = risk.read_text(encoding="utf-8").splitlines()
            risk.write_text(
                "\n".join(x for x in lines if "[SR-" not in x) + "\n", encoding="utf-8"
            )
            items, errors = cr.structure(folder)
            self.assertEqual(errors, [])
            self.assertEqual(cr.before_confirmation(items, folder), ["no SR requirements"])

    def test_unknown_option_does_not_pass_as_a_check(self):
        for option in ("--gates", "--gat", "gate"):
            with self.subTest(option=option), mock.patch.object(sys, "stderr", io.StringIO()):
                with self.assertRaises(SystemExit) as stopped:
                    cr.main([option])
                self.assertEqual(stopped.exception.code, 2)

    def test_confirmation_refuses_a_date_that_does_not_exist(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            (folder / "confirmation.json").write_text(
                json.dumps({"confirmed_by": "Alex", "date": "2026-99-99", "files": {}}),
                encoding="utf-8",
            )
            self.assertEqual(cr.confirmation(folder), ["confirmation.json has an invalid date"])

    def test_confirmation_covers_additions_edits_and_removals_of_requirement_documents(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            extra = folder / "03-extra.md"
            extra.write_text("- [BR-2] Should: Additional scope (source: owner)\n",
                             encoding="utf-8")
            with_extra = cr.document_digests(cr.read_documents(folder))
            without_extra = with_extra.copy()
            del without_extra[extra.name]
            self.assertIn("BR-2", cr.structure(folder)[0])

            path = folder / "confirmation.json"
            real_exists = pathlib.Path.exists

            def exists(file):
                return file == path or real_exists(file)

            def check(files):
                record = json.dumps({
                    "confirmed_by": "Fixture Reviewer", "date": "2026-12-28", "files": files,
                })
                with mock.patch.object(pathlib.Path, "exists", exists), \
                        mock.patch.object(pathlib.Path, "read_text", return_value=record):
                    return cr.confirmation(folder)

            error = ["03-extra.md changed since it was confirmed"]
            self.assertEqual(check(without_extra), error)
            self.assertEqual(check(with_extra), [])
            extra.write_text("- [BR-2] Must: Changed scope (source: owner)\n",
                             encoding="utf-8")
            self.assertEqual(check(with_extra), error)
            extra.unlink()
            self.assertEqual(check(with_extra), error)

    def test_confirmation_stops_when_a_document_changes_at_the_prompt(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            original = cr.read_documents(folder)
            changed = {**original, "03-brd.md": original["03-brd.md"] + b"Changed scope.\n"}
            with mock.patch.object(confirm.sys.stdin, "isatty", return_value=True), \
                    mock.patch("builtins.input", return_value="Fixture Reviewer"), \
                    mock.patch.object(confirm, "read_documents", side_effect=[original, changed]), \
                    mock.patch.object(pathlib.Path, "write_text") as write, \
                    mock.patch.object(confirm.sys, "stderr", io.StringIO()) as stderr:
                self.assertEqual(confirm.main(folder), 1)
                self.assertIn("Requirements changed during confirmation", stderr.getvalue())
                write.assert_not_called()

    def test_fenced_examples_do_not_satisfy_the_gate(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            for name in ("03-brd.md", "07-readiness-review.md"):
                doc = folder / name
                doc.write_text("~~~markdown\n" + doc.read_text(encoding="utf-8")
                               + "~~~\n", encoding="utf-8")
            items, errors = cr.structure(folder)
            self.assertNotIn("BR-1", items)
            self.assertTrue(errors)
            self.assertIn("07-readiness-review.md needs exactly one verdict line: GATE: PASS",
                          cr.before_confirmation(items, folder))

    def test_fenced_question_example_is_not_an_open_question(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            path = folder / "open-questions.md"
            path.write_text(path.read_text(encoding="utf-8") +
                            "\n```markdown\n- [Q-3] blocking: Example?\n```\n",
                            encoding="utf-8")
            items, errors = cr.structure(folder)
            self.assertEqual(errors + cr.before_confirmation(items, folder), [])

    def test_confirm_script_refuses_non_tty(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write_valid_requirements(folder)
            fake_stdin = io.StringIO("Alex\n")
            with mock.patch.object(sys, "stdin", fake_stdin):
                rc = confirm.main(folder)
            self.assertEqual(rc, 1)
            self.assertFalse((folder / "confirmation.json").exists())


if __name__ == "__main__":
    unittest.main()
