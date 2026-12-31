# E05 independent numerical comparator verification

## Outcome and evidence boundary

**Scoped E04 + live 3-way E05 numerical qualification is complete** for `contracts/methods/citation-summary.v1.json` (`h`, `g`, `total` matched 3-way across Rust, Python, and R; `i10` matched natively against all 280 independent subset-enumeration oracles).

E04 receipts are recorded in:
- [`verification/native-ci-receipt.json`](../../verification/native-ci-receipt.json)
- [`verification/dependency-review.json`](../../verification/dependency-review.json)

Live 3-way execution evidence is recorded in:
- [`verification/comparators/evidence/e05-live-3way-run.json`](../../verification/comparators/evidence/e05-live-3way-run.json)
- [`verification/comparators/results.parquet`](../../verification/comparators/results.parquet) (`pyarrow==26.0.1`, exact string integers)

## Verified results (280 synthetic cases, 0 mismatches)

| Engine | Revision / Surface | Runtime | Result |
| --- | --- | --- | --- |
| `CiteLattice` native Rust | `target/release/citelattice` (`7995868`) | `rustc 1.101.0`, macOS arm64 | **1,120 / 1,120 matched, 0 mismatches** (`h`, `g`, `i10`, `total`, including missing-count bounds & u64-overflow totals) |
| [PyBibX](https://github.com/Valdecy/pybibx/tree/c8086085a70a80042822f8886e34e98036d4e206) | `c8086085...` (`pbx_probe.h_index`, `pbx_probe.g_index`) | CPython `3.12.16` | **Executed, 0 mismatches** |
| [bibliometrix](https://github.com/massimoaria/bibliometrix/tree/ea89af04e8568146f1c6c53363d65a65a86d4213) | `ea89af04...` (`R/Hindex.R`, source-group surface) | R `4.3.0`, `dplyr 1.1.2`, `jsonlite 2.0.0` | **Executed, 0 mismatches** |

External combined row breakdown in `results.parquet`:
- `matched`: **1,337**
- `unsupported_method`: **840** (`i10` on both external surfaces, `total` on PyBibX AST surface)
- `unsupported_missing_counts`: **45**
- `unsupported_integer_range`: **12** (values exceeding IEEE 754 binary64 safe integer range in R)
- `unsupported_empty_population`: **6** (empty population in `bibliometrix::Hindex`)

No upstream GPL source is vendored in this repository; pinned upstream SHA-256 digests are verified before execution.

## 147-outcome catalogue accounting

In [`verification/comparators/outcome-status.json`](../../verification/comparators/outcome-status.json):
- `qualified`: **3** (`descriptive.citation_summary`, `citation.h_index`, `citation.g_index`)
- `unsupported`: **1** (`citation.i10_index` on external surfaces; native Rust matched 280/280 independent oracles)
- `deferred`: **143** (outside the bounded `Hindex`/AST citation-kernel comparison surface)

This establishes exact numerical parity for `citation-summary.v1` under the declared actual-N convention; it does **not** claim full external package parity, empirical superiority, or beyond-frontier performance.
