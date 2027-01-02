# Reconciled executable track registry

## Native Conductor registry

Only materialized executable tracks are listed here; the full 00–12 roadmap below is retained. Existing PR ownership is unchanged.

- [~] **Track: 07 — Scientific imaging** *Link: [Track 07](tracks/07-scientific-imaging/index.md)*
- [~] **Track: 12 — Scientific evaluation** *Link: [Track 12](tracks/12-scientific-evaluation/index.md)*

## Full roadmap

| Track | Status | Outcome | Proof |
| --- | --- | --- | --- |
| 00 — [bibx design.2 migration](archive/00-bibx-migration/index.md) | Archived (complete); original archive/catalogue/7 historical contract pairs retained; source/API crosswalk & intentional differences reconciled; native workspace & conflict observer verified on main | Import and reconcile useful previous source/contracts/history; use CiteLattice crate and repo names | Change manifest, complete compile/test, conflict observer and documented API parity/intentional differences |
| 01 — [Searchright + formats](archive/01-scholarly-events/index.md) | Archived (complete); live Searchright handoff (`b5603e46`), `DurableEventSpool`, BibTeX/RIS/WoS adapters, and `lifecycle.rs` (epoch rollover, revision history, invalidation) verified | Canonical CSL, proposed stream, Arrow/Parquet, other reference formats | Producer/consumer golden fixtures, compiled replay tests, durable checkpoint and lifecycle tests |
| 02 — Methods registry | Scoped kernels implemented (`descriptive`, `indices`, `metrics`, `E05` 3-way parity on `h`/`g`/`i10`); broader 147-item catalogue remains inventoried | bibliometrix/PyBibX/Dimensions/lower-friction outcome definition and oracles | Publication references, independent numerical outputs |
| 03 — Entity and graph analytics | Scoped baseline verified (`cooccurrence`, `centrality`, `main_path`, `exchange`, S2AND `E07`, R `igraph` `E08`) | Stable IDs, coauthors/coupling/co-citation/main paths | Source vs result comparison, incremental/full replay |
| 04 — Local inference and dynamics | Deterministic baselines implemented (`conceptual`, `emergence`); optional local model inference remains planned | Topic/novelty/semantic change optional embeddings | Model revisions, calibration and transparent baseline comparison |
| 05 — [Dimensions research objects](archive/05-dimensions-research-objects/index.md) | Archived (source-neutral graph, bitemporal as-of, negative-space coverage & default-deny rights verified; licensed Dimensions API access remains an external entitlement gate) | Grants, patents, trials, policy, datasets, cross-domain links | Rights, typed relationships, coverage/uncertainty |
| 06 — Versioning and reproducible outputs | Versioned identities, RO-Crate `E11`, and output invalidation (`lifecycle.rs`) verified (scoped) | Separate source/method/table/scene/render versions, complete data exports | Invalidation, schema and bundle round trips |
| 07 — Beyond-frontier imaging | Items 1–7 verified (`scenes.rs` LOD/uncertainty/alignment + E09 conservation); item 8 human study HREC-ready, recruitment pending | Mark-to-row lineage, multiverse comparisons, LOD, uncertainty and accessibility | Geometry, disclosure, conservation, LOD, alignment and uncertainty tests |
| 08 — Reporting and distribution | Transactional Parquet/XLSX/CSP-hardened HTML/Typst/RO-Crate writer (`citelattice-export`), HTML-escaping regression (`full_bundle.rs`), and `E09` audit verified (scoped); external PDF qualification pending | Reproducible XLSX/PDF/HTML/RO-Crate packages | Format validation and snapshot checks |
| 09 — Dependency evaluation | Audited `Cargo.lock` in `verification/dependency-review.json` and `rust-dependency-policy.yml` (`repository-standards@d436cc88`); backend substitutions gated on evidence | Polars/graph/datafusion/render/backend substitutions only on evidence | Isolated compile, security, benchmark and parity |
| 10 — [Lean agent harness/security](archive/10-parser-fuzzing/index.md) | Parser fuzzing archived (`53091250572`); aligned with `repository-standards@d436cc88`, `verification-receipt.v1.schema.json`, `zizmor`/`ast-grep` (0 findings), `Scorecard` (`53234740141` success), CodeQL, privacy/secrets & dependency review (`PR #70` `2915dd0`); mutation/adaptive-CI future scope | CodeQL, Gitleaks, deny/audit/vet, fuzz/property/mutation with adaptive CI | Exact revision observed hosted CI |
| 11 — Innovate/Voiage research | Synthetic protocol (`test_protocol.py`, 27 tests) wired into hosted `Contracts and Rust core` CI + empirical `OWID`/`OpenAlex` `R04` run verified (scoped); preregistered external study pending | Hold-out prediction, decision-value estimation | Registered/frozen protocol and independent analysis |
| 12 — [Scientific evaluation](tracks/12-scientific-evaluation/spec.md) | E01–E12, R01–R02, R04 verified (scoped); R03 HREC package ready (human recruitment pending) | Citation kernels plus E01–E12/R01–R04 verification/research programme | Live 3-way E05, live Searchright E06, S2AND E07, R `igraph` E08, E10 benchmarks, empirical OWID+OpenAlex+`Innovate`/`Voiage` R04, RO-Crate E11 & claim boundaries E12 |
| 13 — [Full `pybibx` method parity & contracts](archive/13-pybibx-full-parity/index.md) | Archived (all 138 public `pbx.py` methods mapped: 76 native, 18 offline deterministic, 12 delegated to `searchright`, 32 excluded per `CL-009`) | Complete `pybibx` requirements, schemas, Rust modules (`transforms`, `pybibx_workflows`, `embeddings`), scenes & parity test | `pybibx-method-parity.v1.json`, `test_pybibx_full_method_parity.py`, `transforms.rs`, `pybibx_parity.rs` |
| 14 — [Systematic bibliometric software search](archive/14-bibliometric-software-search/index.md) | Archived (`searchright compile` 6 dialects; 520 live retrieved -> 510 retained after `searchright deduplicate`) | Reproducible multi-database search receipts & landmark software/review DOIs | `docs/evaluation/bibliometric-software-search/{strategy.yaml,manifest.json,deduplication-summary.json}` |
| 15 — [Bibliometric feature matrix & drift gate](archive/15-bibliometric-feature-matrix/index.md) | Archived (13 tools × 22 capabilities Draft 2020-12 contract + deterministic renderer) | Canonical feature matrix comparing `CiteLattice` & `searchright` against bibliometric landscape | `bibliometric-feature-matrix.v1.json`, `render_feature_matrix.py --check`, `test_bibliometric_feature_matrix.py` |
| 16 — [Multi-library high-ROI features](archive/16-multilibrary-features/index.md) | Archived (8 zero-new-dep native Rust additions: Leiden, VOSviewer JSON, SCP/MCP, `authorProdOverTime`, Multi-RPYS, `CiteSpace` sigma, MCA SVD, 3-Fields Sankey) | Close high-ROI gaps from `VOSviewer`, `bibliometrix`, `CRExplorer`, and `CiteSpace` | `leiden_and_vosviewer.rs`, `multilibrary_features.rs`, `scenes.rs` |

Each planned track should have one small implementation PR at a time. Avoid automatic phase/subissue multiplication. Do not claim the previous scaffold has been migrated until it is actually present and compiling.

See [scimapping and full pybibx consolidation](../docs/scimapping-and-pybibx-consolidation.md) for the consolidated roadmap mapping archived `edithatogo/scimapping` (`sciprocessor`) capabilities and the full `pybibx` workflow across existing tracks 01–07, 11, and 12 (no track statuses changed).

### Verified source increments (not scientific-method certification)

Track 12 coordinates the [citation analysis plan](tracks/12-scientific-evaluation/plan.md),
with responsibilities in 01/02/06/07/09/10/11. `citelattice-analysis` contains
source-authored h/g/i10/totals, missing-count bounds, versioned fingerprints and
bounded request JSONL. The 147-item catalogue remains an inventory; this narrow
method profile and its evidence are in `contracts/methods/citation-summary.v1.json`.
No other track's historical status is promoted by these files.

### Verified integration decisions (2026-11-12)

- [PR #10](https://github.com/edithatogo/CiteLattice/pull/10): bounded coauthors and safe complete SVG — merged; `rust-core` and `schemas` passed.
- [PR #11](https://github.com/edithatogo/CiteLattice/pull/11): staged/verified transactional scientific package — merged; both required jobs passed.
- [PR #13](https://github.com/edithatogo/CiteLattice/pull/13): annual evidence-linked scene/Vega-Lite/SVG — merged; both required jobs passed.
- [PR #12](https://github.com/edithatogo/CiteLattice/pull/12): bounded single-epoch scholarly event consumer — merged; both required jobs passed.
- [PR #9](https://github.com/edithatogo/CiteLattice/pull/9) remains **draft** until offline runners, tools, model assets and real scans are independently qualified; no mock-only promotion.
- [Searchright #812](https://github.com/edithatogo/searchright/pull/812) remains **unmerged**: `rustix` advisory fixed, but 259 cargo-vet exemptions expired. No automatic extension or source-audit claim.

These are scoped compiler/tests/schema outcomes. They do **not** establish live Searchright producer compatibility, portable crash recovery, complete independent bibliometrix/PyBibX validation, safety certification or beyond-frontier research performance. [Exact CI evidence](../verification/ci-acceptance-2026-11-12.json) is separate from Conductor planning.


### Next executable dependency order

1. Searchright actual event producer and CiteLattice consumer-driven conformance at pinned source revisions; embargo rights and lost-reference coverage are explicit.
2. Durable source-event spool and checkpoint/recovery with power-loss, duplicate and deletion tests; match full replay.
3. Independent table-to-Parquet/XLSX/Vega-Lite/SVG/Typst semantic and disclosure audits; source-to-mark conservation.
4. Pinned bibliometrix/PyBibX method oracles and source-coverage/author-resolution validation before new algorithm families.
5. Execute E01–E12 and R01–R04 with held-out comparative protocols. Never promote beyond-frontier from code presence or a visually attractive chart.
