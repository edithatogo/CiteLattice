"""Validate Track 14 search receipts, Track 15 feature matrix JSON, symbols, and doc drift."""
from __future__ import annotations

import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
MATRIX_JSON = ROOT / "contracts/methods/bibliometric-feature-matrix.v1.json"
MATRIX_SCHEMA = ROOT / "contracts/json-schema/bibliometric-feature-matrix.v1.schema.json"
SEARCH_DIR = ROOT / "docs/evaluation/bibliometric-software-search"


def _resolve_rust_symbol(symbol: str) -> bool:
    parts = symbol.split("::")
    if len(parts) < 2:
        return False
    target = ROOT / "crates" / parts[0] / "src" / (
        "lib.rs" if len(parts) == 2 else f"{parts[1]}.rs"
    )
    if not target.is_file():
        return False
    return bool(re.search(rf"\bpub\s+(?:async\s+)?fn\s+{re.escape(parts[-1])}\b", target.read_text(encoding="utf-8")))


class BibliometricFeatureMatrixTests(unittest.TestCase):
    def test_matrix_schema_and_rust_symbols(self) -> None:
        schema = json.loads(MATRIX_SCHEMA.read_text(encoding="utf-8"))
        Draft202012Validator.check_schema(schema)
        data = json.loads(MATRIX_JSON.read_text(encoding="utf-8"))
        Draft202012Validator(schema).validate(data)
        tools = set(data["tools"])
        for cap in data["capabilities"]:
            self.assertEqual(set(cap["support"].keys()), tools)
            sym = cap["citelattice_symbol"]
            if sym is not None:
                with self.subTest(capability=cap["id"], symbol=sym):
                    self.assertTrue(_resolve_rust_symbol(sym), f"unresolved symbol: {sym}")

    def test_search_receipts_and_no_markdown_drift(self) -> None:
        for rel in ("strategy.yaml", "manifest.json", "deduplication-summary.json"):
            self.assertTrue((SEARCH_DIR / rel).is_file(), rel)
        self.assertEqual(len(list((SEARCH_DIR / "compiled").glob("*.json"))), 6)
        proc = subprocess.run(
            [sys.executable, str(ROOT / "scripts/render_feature_matrix.py"), "--check"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)


if __name__ == "__main__":
    unittest.main()
