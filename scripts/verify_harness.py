#!/usr/bin/env python3
"""One-command CiteLattice verification harness with machine-readable JSON receipt.

Conforms to edithatogo/repository-standards continuous-conformance-standard.md.
Pure Python standard library only. Never modifies tracked repository files.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import platform
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]


def _run_step(name: str, cmd: list[str], cwd: Path = ROOT) -> dict[str, Any]:
    t0 = time.perf_counter_ns()
    proc = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True, check=False)
    elapsed_ms = round((time.perf_counter_ns() - t0) / 1_000_000.0, 2)
    return {
        "name": name,
        "command": cmd,
        "exit_code": proc.returncode,
        "elapsed_ms": elapsed_ms,
        "status": "pass" if proc.returncode == 0 else "fail",
        "stderr_tail": proc.stderr.strip()[-500:] if proc.returncode != 0 else "",
    }


def _git_head() -> str:
    proc = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True, check=False
    )
    return proc.stdout.strip() if proc.returncode == 0 else "unknown"


def _rustc_version() -> str:
    proc = subprocess.run(
        ["rustc", "--version"], cwd=str(ROOT), capture_output=True, text=True, check=False
    )
    return proc.stdout.strip() if proc.returncode == 0 else "unavailable"


def _file_sha256(rel: str) -> str | None:
    p = ROOT / rel
    if not p.is_file():
        return None
    return hashlib.sha256(p.read_bytes()).hexdigest()


def build_receipt(steps: list[dict[str, Any]], *, quick: bool, seed: int) -> dict[str, Any]:
    ok = all(s["exit_code"] == 0 for s in steps)
    return {
        "schema_version": "org.citelattice.verification-receipt.v1",
        "repository": "edithatogo/CiteLattice",
        "head_commit": _git_head(),
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "quick_mode": quick,
        "deterministic_seed": seed,
        "toolchain": {
            "python": sys.version.split()[0],
            "rustc": _rustc_version(),
            "platform": f"{platform.system()} {platform.machine()}",
        },
        "overall_status": "pass" if ok else "fail",
        "steps": steps,
        "artifact_digests": {
            "Cargo.lock": _file_sha256("Cargo.lock"),
            "contracts/methods/catalog.json": _file_sha256("contracts/methods/catalog.json"),
            "contracts/methods/pybibx-method-parity.v1.json": _file_sha256(
                "contracts/methods/pybibx-method-parity.v1.json"
            ),
            "research/replication/ro-crate-metadata.json": _file_sha256(
                "research/replication/ro-crate-metadata.json"
            ),
        },
        "exceptions": [],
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

    steps = [_run_step(name, cmd) for name, cmd in plan]
    receipt = build_receipt(steps, quick=args.quick, seed=args.seed)
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    args.receipt.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(f"overall_status={receipt['overall_status']} receipt={args.receipt}")
    return 0 if receipt["overall_status"] == "pass" else 1


if __name__ == "__main__":
    raise SystemExit(main())
