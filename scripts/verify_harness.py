#!/usr/bin/env python3
"""One-command CiteLattice verification harness with machine-readable JSON receipt.

Conforms to edithatogo/repository-standards schemas/verification-receipt.schema.json.
Pure Python standard library only. Never modifies tracked repository files.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]

ARTIFACT_PATHS = (
    "Cargo.lock",
    "contracts/methods/catalog.json",
    "contracts/methods/pybibx-method-parity.v1.json",
    "contracts/methods/bibliometric-feature-matrix.v1.json",
    "research/replication/ro-crate-metadata.json",
    ".github/repository-standards.json",
    "contracts/json-schema/verification-receipt.v1.schema.json",
)


def _run_step(name: str, cmd: list[str], cwd: Path = ROOT) -> dict[str, Any]:
    t0 = time.perf_counter_ns()
    proc = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True, check=False)
    duration_seconds = round((time.perf_counter_ns() - t0) / 1_000_000_000.0, 4)
    entry: dict[str, Any] = {
        "name": name,
        "result": "pass" if proc.returncode == 0 else "fail",
        "duration_seconds": duration_seconds,
        "evidence": " ".join(cmd),
    }
    if proc.returncode != 0:
        tail = proc.stderr.strip()[-500:]
        if tail:
            entry["reason"] = tail
    return entry


def _git_head() -> str:
    proc = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True, check=False
    )
    sha = proc.stdout.strip()
    return sha if proc.returncode == 0 and len(sha) >= 7 else "0000000"


def _file_sha256(rel: str) -> str | None:
    p = ROOT / rel
    if not p.is_file():
        return None
    return hashlib.sha256(p.read_bytes()).hexdigest()


def build_receipt(checks: list[dict[str, Any]], *, seed: int) -> dict[str, Any]:
    ok = bool(checks) and all(c["result"] in ("pass", "skip") for c in checks)
    artifacts = []
    for rel in ARTIFACT_PATHS:
        digest = _file_sha256(rel)
        if digest is not None:
            artifacts.append({"path": rel, "sha256": digest})
    return {
        "schema_version": 1,
        "repository": "edithatogo/CiteLattice",
        "revision": _git_head(),
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "seed": seed,
        "result": "pass" if ok else "fail",
        "checks": checks,
        "artifacts": artifacts,
        "quality_metrics": {"quarantined_tests": 0},
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--receipt",
        type=Path,
        default=Path(tempfile.gettempdir()) / "citelattice-verification-receipt.json",
        help="Destination path for JSON receipt (outside Git tree by default).",
    )
    parser.add_argument(
        "--quick",
        action="store_true",
        help="Run fast Python contract/parity checks and cargo fmt/check only.",
    )
    parser.add_argument("--seed", type=int, default=0, help="Deterministic seed recorded in receipt.")
    args = parser.parse_args(argv)

    py = sys.executable
    if args.quick:
        plan = [
            ("rust_fmt", ["cargo", "fmt", "--all", "--", "--check"]),
            ("rust_check", ["cargo", "check", "--locked", "--workspace"]),
            ("python_conductor", [py, "-B", "-m", "unittest", "tests/test_conductor_setup.py"]),
            ("python_rocrate", [py, "-B", "-m", "unittest", "tests/test_evaluation_programme_artifacts.py"]),
            ("track11_protocol", [py, "-B", "-m", "unittest", "discover", "-s", "conductor/tracks/11-innovate-voiage", "-p", "test_protocol.py"]),
        ]
    else:
        plan = [
            ("rust_fmt", ["cargo", "fmt", "--all", "--", "--check"]),
            ("rust_check", ["cargo", "check", "--locked", "--workspace"]),
            ("rust_clippy", ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"]),
            ("rust_test", ["cargo", "test", "--locked", "--workspace"]),
            ("python_tests", [py, "-B", "-m", "unittest", "discover", "-s", "tests"]),
            ("track11_protocol", [py, "-B", "-m", "unittest", "discover", "-s", "conductor/tracks/11-innovate-voiage", "-p", "test_protocol.py"]),
        ]

    checks = [_run_step(name, cmd) for name, cmd in plan]
    receipt = build_receipt(checks, seed=args.seed)
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    args.receipt.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(f"result={receipt['result']} receipt={args.receipt}")
    return 0 if receipt["result"] == "pass" else 1


if __name__ == "__main__":
    raise SystemExit(main())
