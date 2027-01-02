"""Verify CiteLattice harness receipt schema and repository-standards conformance."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import py_compile
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator, FormatChecker

ROOT = Path(__file__).resolve().parents[1]
STANDARDS_REF_RE = re.compile(r"edithatogo/repository-standards/[^@\s'\"]+@([0-9a-f]{40})")
STANDARDS_INPUT_RE = re.compile(r"standards_(?:ref|revision):\s*['\"]?([0-9a-f]{40})['\"]?")


def _load_script(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class VerifyHarnessTests(unittest.TestCase):
    def test_harness_scripts_compile(self) -> None:
        for rel in ("scripts/verify_harness.py", "scripts/profile_citelattice.py"):
            with self.subTest(script=rel):
                py_compile.compile(str(ROOT / rel), doraise=True)

    def test_build_receipt_matches_upstream_schema(self) -> None:
        schema_path = ROOT / "contracts/json-schema/verification-receipt.v1.schema.json"
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        validator = Draft202012Validator(schema, format_checker=FormatChecker())
        verify_harness = _load_script("verify_harness", ROOT / "scripts/verify_harness.py")
        receipt = verify_harness.build_receipt(
            [
                {
                    "name": "smoke",
                    "result": "pass",
                    "duration_seconds": 0.01,
                    "evidence": "true",
                }
            ],
            seed=0,
        )
        validator.validate(receipt)
        self.assertEqual(receipt["schema_version"], 1)
        self.assertEqual(receipt["result"], "pass")
        self.assertEqual(receipt["repository"], "edithatogo/CiteLattice")
        artifact_paths = {item["path"] for item in receipt["artifacts"]}
        self.assertIn("Cargo.lock", artifact_paths)
        self.assertIn(".github/repository-standards.json", artifact_paths)

    def test_repository_standards_declaration_and_workflow_pins(self) -> None:
        decl_path = ROOT / ".github/repository-standards.json"
        decl = json.loads(decl_path.read_text(encoding="utf-8"))
        rev = decl["upstream"]["revision"]
        self.assertRegex(rev, r"^[0-9a-f]{40}$")
        schema_path = ROOT / decl["harness"]["receipt_schema"]
        self.assertEqual(
            hashlib.sha256(schema_path.read_bytes()).hexdigest(),
            decl["harness"]["schema_sha256"],
        )
        for rel in (
            ".github/CODEOWNERS",
            "security-insights.yml",
            ".github/workflows/scorecard.yml",
            ".github/workflows/zizmor.yml",
        ):
            target = ROOT / rel
            self.assertTrue(target.is_file() and target.read_text(encoding="utf-8").strip(), rel)

        found_refs = 0
        for wf in sorted((ROOT / ".github/workflows").glob("*.yml")):
            text = wf.read_text(encoding="utf-8")
            self.assertNotIn("step-security/harden-runner", text, wf.name)
            for match in STANDARDS_REF_RE.findall(text):
                found_refs += 1
                self.assertEqual(match, rev, f"{wf.name} uses drifted pin {match}")
            for match in STANDARDS_INPUT_RE.findall(text):
                self.assertEqual(match, rev, f"{wf.name} uses drifted standards input {match}")
        self.assertGreaterEqual(found_refs, 6)

    def test_profile_rejects_zero_runs(self) -> None:
        profiler = _load_script("profile_citelattice", ROOT / "scripts/profile_citelattice.py")
        with self.assertRaises(ValueError):
            profiler._benchmark_release_pipeline(Path("missing-binary"), 10, 0)

    def test_profile_script_help(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            proc = subprocess.run(
                [sys.executable, str(ROOT / "scripts/profile_citelattice.py"), "--help"],
                capture_output=True,
                text=True,
                check=False,
                cwd=tmp,
            )
            self.assertEqual(proc.returncode, 0)
            self.assertIn("--scalene", proc.stdout)
            self.assertNotIn("openai", proc.stdout.lower())


if __name__ == "__main__":
    unittest.main()
