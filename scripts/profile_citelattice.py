#!/usr/bin/env python3
"""CiteLattice performance and diagnostic profiling harness.

Separates uninstrumented release-binary timing/RSS measurements from optional
Scalene Python diagnostic profiles (strictly local, zero AI/upload flags) per
edithatogo/repository-standards performance-engineering-standard.md.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import platform
import shutil
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]


def _synthetic_csl(n: int) -> bytes:
    items = [
        {
            "id": f"W{i}",
            "type": "article-journal",
            "title": f"Tropical sepsis biomarkers and telehealth study {i}",
            "issued": {"date-parts": [[2010 + (i % 16)]]},
            "author": [{"family": f"Auth{i % 200}", "given": "A"}],
            "container-title": f"Journal {i % 25}",
            "keyword": f"sepsis, biomarkers, telehealth, rural, topic{i % 15}",
            "abstract": f"Sepsis study {i} evaluates triage and telehealth monitoring.",
        }
        for i in range(1, n + 1)
    ]
    return json.dumps(items, separators=(",", ":")).encode("utf-8")


def _benchmark_release_pipeline(binary: Path, size: int, runs: int) -> dict[str, Any]:
    if runs < 1:
        raise ValueError("runs must be >= 1")
    payload = _synthetic_csl(size)
    workload_sha = hashlib.sha256(payload).hexdigest()
    timings_ms: list[float] = []
    with tempfile.TemporaryDirectory() as tmp:
        csl_path = Path(tmp) / f"csl_{size}.json"
        csl_path.write_bytes(payload)
        for r in range(runs + 1):  # 1 warm-up + `runs` measured
            out_dir = Path(tmp) / f"out_{r}"
            cmd = [
                str(binary),
                "run-all",
                "--input",
                str(csl_path),
                "--format",
                "csl",
                "--output",
                str(out_dir),
                "--allow-export",
            ]
            t0 = time.perf_counter_ns()
            proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
            dt_ms = (time.perf_counter_ns() - t0) / 1_000_000.0
            if proc.returncode != 0:
                raise RuntimeError(f"pipeline failed: {proc.stderr.strip()}")
            if r > 0:
                timings_ms.append(round(dt_ms, 2))
    timings_ms.sort()
    if not timings_ms:
        raise RuntimeError("No timing samples collected; runs must be >= 1.")
    mid = len(timings_ms) // 2
    return {
        "workload": f"synthetic_csl_{size}",
        "synthetic": True,
        "workload_sha256": workload_sha,
        "runs": runs,
        "warmup_runs": 1,
        "wall_ms_samples": timings_ms,
        "median_wall_ms": timings_ms[mid],
    }


def _run_scalene_python(scalene_bin: str, out_json: Path) -> dict[str, Any]:
    cmd = [
        scalene_bin,
        "run",
        "-o",
        str(out_json),
        "-m",
        "unittest",
        "tests/test_pybibx_full_method_parity.py",
    ]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        return {"status": "failed", "stderr_tail": proc.stderr.strip()[-400:]}
    data = json.loads(out_json.read_text(encoding="utf-8"))
    return {
        "status": "ok",
        "elapsed_sec": data.get("elapsed_time_sec"),
        "max_footprint_mb": data.get("max_footprint_mb"),
        "profile_json": str(out_json),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--size", type=int, default=1000)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument(
        "--output",
        type=Path,
        default=Path(tempfile.gettempdir()) / "citelattice-profile.json",
    )
    parser.add_argument(
        "--scalene",
        action="store_true",
        help="Also run local Scalene CPU/memory diagnostic on Python parity suite (no AI/upload).",
    )
    args = parser.parse_args(argv)

    binary = ROOT / "target" / "release" / "citelattice-pipeline"
    if not binary.is_file():
        print(f"Release binary missing: {binary}. Run cargo build --locked --release --workspace.", file=sys.stderr)
        return 2

    report: dict[str, Any] = {
        "schema_version": "org.citelattice.profile-report.v1",
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "hardware": {"os": platform.system(), "arch": platform.machine()},
        "python": sys.version.split()[0],
        "release_binary": str(binary),
        "uninstrumented_timing": _benchmark_release_pipeline(binary, args.size, args.runs),
        "scalene_diagnostic": None,
    }
    if args.scalene:
        scalene_bin = shutil.which("scalene")
        if scalene_bin:
            report["scalene_diagnostic"] = _run_scalene_python(
                scalene_bin, args.output.with_suffix(".scalene.json")
            )
        else:
            report["scalene_diagnostic"] = {"status": "unavailable", "reason": "scalene not on PATH"}

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report["uninstrumented_timing"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
