"""Schema tests for all 9 pybibx-consolidation and ecosystem interop contracts."""
import json
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator, FormatChecker

ROOT = Path(__file__).resolve().parents[1]
HEX = "a" * 64


def load(rel: str) -> dict:
    return json.loads((ROOT / rel).read_text(encoding="utf-8"))


class PybibxAndInteropContractTests(unittest.TestCase):
    def _assert_valid_and_rejects_extra(self, schema_rel: str, valid_doc: dict) -> None:
        schema = load(schema_rel)
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema, format_checker=FormatChecker())
        validator.validate(valid_doc)
        bad = dict(valid_doc)
        bad["__unexpected__"] = True
        self.assertTrue(list(validator.iter_errors(bad)), f"{schema_rel} must reject extra keys")

    def test_all_nine_schemas_and_examples(self) -> None:
        cases = [
            ("contracts/json-schema/corpus-record.v1.schema.json", {"id": "w1", "title": "Paper", "publication_year": 2024}),
            (
                "contracts/json-schema/descriptive-profile.v1.schema.json",
                {
                    "record_count": 1,
                    "dated_records": 1,
                    "annual": [{"year": 2024, "publications": 1}],
                    "authors": [],
                    "sources": [],
                    "bradford": {"zone_source_counts": [1, 0, 0], "zone_article_counts": [1, 0, 0]},
                    "lotka": {"distribution": [[1, 1]], "exponent": None},
                    "missingness": {"total_records": 1, "fields": {}},
                },
            ),
            (
                "contracts/json-schema/extended-citations.v1.schema.json",
                {
                    "works": 1,
                    "observed_works": 1,
                    "total_citations": 10,
                    "h_index": 1,
                    "g_index": 1,
                    "i10_index": 1,
                    "e_index": 3.0,
                    "j_index": 4.0,
                    "mean_citations": 10.0,
                    "normalised_covered_works": 0,
                    "rpys": [{"year": 2020, "count": 1, "deviation_from_median": 0.0}],
                },
            ),
            (
                "contracts/json-schema/network-analytics.v1.schema.json",
                {
                    "schema_version": "org.citelattice.graph-snapshot.v1",
                    "graph_id": "g1",
                    "nodes": [{"id": 0, "label": "A"}],
                    "edges": [{"source": 0, "target": 0, "weight": 1.0}],
                },
            ),
            (
                "contracts/json-schema/conceptual-emergence.v1.schema.json",
                {"term_frequencies": [["health", 3]], "bigrams": [], "topics": [], "thematic_map": [], "evolution": []},
            ),
            (
                "contracts/json-schema/research-bundle-manifest.v1.schema.json",
                {
                    "schema_version": "org.citelattice.research-bundle.v1",
                    "input_sha256": HEX,
                    "manifest_path": "bundle-manifest.json",
                    "assets": [{"path": "annual.parquet", "media_type": "application/vnd.apache.parquet", "sha256": HEX}],
                },
            ),
            (
                "contracts/interop/searchright-handoff.v1.schema.json",
                {"profile_version": "pybibx-neutral-json-v1", "records": [{"id": "sr-1", "year": 2024}]},
            ),
            (
                "contracts/interop/innovate-signals.v1.schema.json",
                {
                    "contract_id": "org.citelattice.innovate-signals.v1",
                    "parquet_path": "innovate_signals.parquet",
                    "parquet_sha256": HEX,
                    "source_sha256": HEX,
                    "cutoff_rfc3339": "2025-01-01T00:00:00Z",
                    "row_count": 3,
                    "manifest_path": "innovate-handoff.v1.json",
                },
            ),
            (
                "contracts/interop/voiage-decision.v1.schema.json",
                {
                    "contract_id": "org.citelattice.voiage-decision.v1",
                    "parquet_path": "voiage_decision_inputs.parquet",
                    "parquet_sha256": HEX,
                    "source_sha256": HEX,
                    "cutoff_rfc3339": "2025-01-01T00:00:00Z",
                    "currency": "AUD",
                    "time_horizon_years": 5.0,
                    "evpi_reference": 5.0,
                    "utility_disclaimer": "Citation counts alone are never utilities.",
                    "row_count": 4,
                    "manifest_path": "voiage-handoff.v1.json",
                },
            ),
        ]
        for schema_rel, doc in cases:
            with self.subTest(schema=schema_rel):
                self._assert_valid_and_rejects_extra(schema_rel, doc)


if __name__ == "__main__":
    unittest.main()
