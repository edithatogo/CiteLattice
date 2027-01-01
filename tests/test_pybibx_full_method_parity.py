"""Validate the 138-method pyBibX parity registry against JSON Schemas and Rust source symbols."""
from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
SCHEMAS = ROOT / "contracts" / "json-schema"
PARITY_PATH = ROOT / "contracts" / "methods" / "pybibx-method-parity.v1.json"
PARITY_SCHEMA_PATH = SCHEMAS / "pybibx-method-parity.v1.schema.json"


def _resolve_rust_symbol(symbol: str) -> bool:
    parts = symbol.split("::")
    if len(parts) < 2:
        return False
    crate = parts[0]
    fn_name = parts[-1]
    if len(parts) == 2:
        target = ROOT / "crates" / crate / "src" / "lib.rs"
    else:
        target = ROOT / "crates" / crate / "src" / f"{parts[1]}.rs"
    if not target.is_file():
        return False
    text = target.read_text(encoding="utf-8")
    return bool(re.search(rf"\bpub\s+(?:async\s+)?fn\s+{re.escape(fn_name)}\b", text))


class PyBibXFullMethodParityTests(unittest.TestCase):
    def test_registry_matches_schema_and_counts(self) -> None:
        schema = json.loads(PARITY_SCHEMA_PATH.read_text(encoding="utf-8"))
        Draft202012Validator.check_schema(schema)
        data = json.loads(PARITY_PATH.read_text(encoding="utf-8"))
        Draft202012Validator(schema).validate(data)

        methods = data["methods"]
        names = [m["pybibx_method"] for m in methods]
        self.assertEqual(len(names), 138)
        self.assertEqual(len(set(names)), 138)

        computed = {k: 0 for k in data["summary"]}
        for m in methods:
            computed[m["disposition"]] += 1
        self.assertEqual(computed, data["summary"])
        self.assertEqual(sum(computed.values()), 138)

    def test_every_symbol_and_schema_exists_on_disk(self) -> None:
        data = json.loads(PARITY_PATH.read_text(encoding="utf-8"))
        checked_schemas: set[str] = set()
        for entry in data["methods"]:
            sym = entry["citelattice_symbol"]
            if sym is not None:
                with self.subTest(method=entry["pybibx_method"], symbol=sym):
                    self.assertTrue(_resolve_rust_symbol(sym), f"unresolved Rust symbol: {sym}")
            else:
                self.assertIn(
                    entry["disposition"],
                    {"delegated_searchright", "excluded_cl009_remote_llm"},
                )
            schema_name = entry["contract_schema"]
            if schema_name is not None and schema_name not in checked_schemas:
                path = SCHEMAS / schema_name
                self.assertTrue(path.is_file(), f"missing schema: {path}")
                Draft202012Validator.check_schema(json.loads(path.read_text(encoding="utf-8")))
                checked_schemas.add(schema_name)

    def test_cl009_remote_llm_exclusions_and_no_network_crates(self) -> None:
        data = json.loads(PARITY_PATH.read_text(encoding="utf-8"))
        excluded = [
            m["pybibx_method"]
            for m in data["methods"]
            if m["disposition"] == "excluded_cl009_remote_llm"
        ]
        self.assertEqual(len(excluded), 32)
        for name in excluded:
            self.assertTrue(
                name.startswith(("ask_chatgpt_", "ask_gemini_"))
                or name in {
                    "query_chatgpt",
                    "summarize_abst_peg",
                    "summarize_abst_chatgpt",
                    "summarize_abst_gemini",
                },
                f"unexpected excluded method: {name}",
            )
        forbidden = ("reqwest", "ureq", "hyper", "openai", "candle-core", "ort")
        for cargo_toml in (ROOT / "crates").glob("*/Cargo.toml"):
            txt = cargo_toml.read_text(encoding="utf-8")
            for dep in forbidden:
                self.assertNotIn(f'{dep} =', txt, f"forbidden network/ML dep {dep} in {cargo_toml}")


if __name__ == "__main__":
    unittest.main()
