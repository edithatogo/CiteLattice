"""Verify the CiteLattice one-command harness receipt schema and script compilation."""
from __future__ import annotations

import importlib.util
import py_compile
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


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

    def test_build_receipt_structure(self) -> None:
        verify_harness = _load_script("verify_harness", ROOT / "scripts/verify_harness.py")
        receipt = verify_harness.build_receipt(
            [{"name": "smoke", "command": ["true"], "exit_code": 0, "elapsed_ms": 1.0, "status": "pass", "stderr_tail": ""}],
            quick=True,
            seed=0,
        )
        self.assertEqual(receipt["schema_version"], "org.citelattice.verification-receipt.v1")
        self.assertEqual(receipt["overall_status"], "pass")
        self.assertEqual(receipt["repository"], "edithatogo/CiteLattice")
        self.assertIn("Cargo.lock", receipt["artifact_digests"])
        self.assertEqual(receipt["exceptions"], [])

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
