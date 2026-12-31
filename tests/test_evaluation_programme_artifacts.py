"""Validate E04-E12 and R01-R04 evaluation-programme artifacts and RO-Crate digests."""
from __future__ import annotations

import hashlib
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class EvaluationProgrammeArtifactsTests(unittest.TestCase):
    def test_ro_crate_archive_digests_match_disk(self) -> None:
        ro_path = ROOT / "research/replication/ro-crate-metadata.json"
        self.assertTrue(ro_path.is_file())
        crate = json.loads(ro_path.read_text(encoding="utf-8"))
        file_entries = [e for e in crate["@graph"] if e.get("@type") == "File"]
        self.assertGreaterEqual(len(file_entries), 40)
        for entry in file_entries:
            rel = entry["@id"]
            disk = ROOT / rel
            with self.subTest(artifact=rel):
                self.assertTrue(disk.is_file(), f"missing archived artifact: {rel}")
                digest = hashlib.sha256(disk.read_bytes()).hexdigest()
                self.assertEqual(digest, entry["sha256"])

    def test_claim_boundaries_and_e05_evidence_are_honest(self) -> None:
        cap = json.loads((ROOT / "release/capability-evidence.json").read_text(encoding="utf-8"))
        self.assertFalse(cap["claimed_beyond_frontier"])
        self.assertGreaterEqual(len(cap["externally_gated_items"]), 3)

        e05 = json.loads(
            (ROOT / "verification/comparators/evidence/e05-live-3way-run.json").read_text(
                encoding="utf-8"
            )
        )
        self.assertEqual(e05["external_executions"]["pybibx"]["status"], "executed")
        self.assertEqual(e05["external_executions"]["bibliometrix"]["status"], "executed")
        self.assertEqual(e05["citelattice_native"]["mismatches"], 0)
        self.assertNotIn("mismatch", e05["external_summary"])

    def test_r04_live_innovate_voiage_study_has_explicit_aud_disclaimer(self) -> None:
        study = json.loads(
            (ROOT / "integration/innovate-voiage-study.json").read_text(encoding="utf-8")
        )
        self.assertEqual(len(study["innovate_fits"]), 3)
        self.assertEqual(study["voiage_voi"]["currency"], "AUD")
        self.assertIn("NEVER", study["voiage_voi"]["utility_disclaimer"])
        self.assertFalse(study["protocol"]["claimed_beyond_frontier"])


if __name__ == "__main__":
    unittest.main()
