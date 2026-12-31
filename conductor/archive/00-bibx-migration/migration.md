# Design.2 migration reconciliation — 2026-11-27

The original design.2 ZIP and preceding scaffold ZIP were recovered from the
owner's Library; both passed ZIP integrity/CRC checks. Their exact archive
identities, all 147 project paths and 28 vendored paths are recorded in
[source-manifest.json](source-manifest.json). The initial scaffold's root Git
directory contains 66 loose blobs but no commit objects, pack or recoverable
branch tip. No original commit sequence is reconstructed.

The historical catalogue is byte-exact (Git blob 70630c859c39137a3eff5ff7c93a13712a3b04b1).
All 147 IDs and family labels match the current catalogue; 73 priority
assignments differ (case-insensitive comparison). Original priorities: 89 MUST,
58 SHOULD; current: 132 must, 15 should. The historical values, titles,
definitions, sources and acceptance criteria remain distinct from current
priorities and qualification.

All seven original schema/fixture pairs are retained in
`baseline-contracts.json.gz`, a UTF-8 JSON map from original project-relative
path to original file contents. Git blob hashes for all 14 files are recorded
in the manifest; current shared-stream schema and fixture have the same Git
blob identities as the original. Other contracts are historical reference
material, not replacements for current wire contracts. Run
`python -m unittest discover -s tests -p test_track00_migration.py -v` for
hash, inventory, schema and native setup-resume checks.

The recovered original design.2 source passed 16 original design contract tests
and 6 original shared-stream tests in Python (22/22). No original Rust compiler
or native equivalence result is claimed.

## Receiving path reconciliation (design-level, not archive file-by-file)

| Historical design area | Receiving path | Disposition |
| --- | --- | --- |
| Canonical CSL and scholarly stream | contracts/interop; crates/citelattice-ingest | Scoped existing implementation; producer and durable replay held (01) |
| Outcome inventory | contracts/methods/catalog.json | All 147 IDs conserved; historical metadata retained separately |
| Method, source, result and version identities | crates/citelattice-core/src/contracts; contracts/json-schema | Existing typed contract families; complete old API parity held |
| Evidence scenes and rendering | crates/citelattice-visualize; docs/imaging.md | Annual scene slice; advanced layout, LOD and independent fidelity held (07) |
| Output and bundle contracts | crates/citelattice-export; docs/outputs.md | Scoped portable/transactional outputs; PDF and conservation held (08/12) |
| Research objects and linked ecosystem | docs/dimensions.md; docs/studies/innovation-voi.md | Planned/contract-only; no provider equivalence claimed |
| Optional backend probes | backend-probes | Existing isolated declarations; qualification held (09) |
| Citation/graph analytics | crates/citelattice-analysis; crates/citelattice-network | Newer receiving implementation; do not overwrite with scaffold |
| Conductor | vendor/gemini-conductor; conductor/ | Existing upstream gitlink retained; brownfield setup repair proposed |
| Original source files, lockfile and history | source-manifest.json; original archive | source inventory retained; exact commit history unavailable; stale dependencies not restored |

The source manifest records all original project paths and the relevant current
successor or owning track, including original track mappings. A successor is
not an API equivalence assertion. Historical runtime sketches, optional
backend dependencies, source-provider credentials and broad proposed APIs are
not silently introduced into the receiving production workspace. Remaining
native API discrepancies require intentional-difference review or tested
implementation. Existing parallel PRs and scientific acceptance gates remain
unchanged.

## Source and API crosswalk (reconciled against `main` @ `80ff286`)

### Historical Rust modules and workspace inputs

| Historical source (`source-manifest.json`) | Receiving successor on `main` @ `80ff286` | Disposition |
| --- | --- | --- |
| `src/lib.rs` | 6-crate workspace (`citelattice-core`, `citelattice-ingest`, `citelattice-network`, `citelattice-analysis`, `citelattice-visualize`, `citelattice-export`) | `intentional_difference` — replaced umbrella crate with bounded `#![forbid(unsafe_code)]` crates |
| `crates/bibx-core/{Cargo.toml,src/lib.rs,src/contracts/mod.rs}` | `crates/citelattice-core/{Cargo.toml,src/lib.rs,src/contracts/{mod,source}.rs}` | `implemented_successor` — core workspace contract crate boundary and source/rights types |
| `crates/bibx-core/src/contracts/{common,versioning}.rs` | `crates/citelattice-core/src/contracts/{source,versioning}.rs` | `implemented_successor` — versioned `Revision`, source/rights policy, and content-digest identities |
| `crates/bibx-core/src/contracts/{academic,exchange,ingestion}.rs` | `crates/citelattice-ingest/src/{corpus,events,formats,checkpoint}.rs` | `implemented_successor` — Searchright JSONL, scholarly stream consumer, `DurableEventSpool` |
| `crates/bibx-core/src/contracts/{analysis,metrics}.rs` | `crates/citelattice-analysis/src/{descriptive,indices,metrics,conceptual,emergence,cross_domain,forecast_decision,stream,types,validate}.rs` + `bin/citelattice.rs` | `implemented_successor` — deterministic citation/descriptive/network/forecast kernels and bounded JSONL CLI |
| `crates/bibx-core/src/contracts/graph.rs` | `crates/citelattice-network/src/{lib,centrality,cooccurrence,exchange,main_path}.rs` | `implemented_successor` — bounded Petgraph co-citation, coupling, co-occurrence, centrality, and main-path analytics |
| `crates/bibx-core/src/contracts/imaging.rs` | `crates/citelattice-core/src/contracts/imaging.rs` + `crates/citelattice-visualize/src/{lib,scenes}.rs` | `implemented_successor` — evidence-linked annual scenes, Vega-Lite v5, and static SVG with render receipts |
| `crates/bibx-core/src/contracts/reporting.rs` | `crates/citelattice-core/src/contracts/outputs.rs` + `crates/citelattice-export/src/{lib,bundle,interop}.rs` + `bin/citelattice-pipeline.rs` | `implemented_successor` — transactional Parquet, XLSX, Typst source, and interop handoff manifests |
| `crates/bibx-core/src/contracts/ecosystem.rs` | `crates/citelattice-analysis/src/cross_domain.rs` + Track 05 scope | `deferred_to_track` — typed cross-domain contract present; broader Dimensions object adapters remain in Track 05 |
| `crates/bibx-core/src/contracts/inference.rs` | `crates/citelattice-analysis/src/{conceptual,emergence}.rs` + Track 04 scope | `deferred_to_track` — deterministic baselines present; optional local model inference remains in Track 04 |
| `crates/bibx-core/src/contracts/pipeline.rs` | `crates/citelattice-ingest/src/checkpoint.rs` + `crates/citelattice-export/src/bin/citelattice-pipeline.rs` | `implemented_successor` — durable spool replay and bounded end-to-end pipeline binary |
| `crates/bibx-core/src/contracts/study.rs` | `crates/citelattice-analysis/src/forecast_decision.rs` + Track 11/12 scope | `deferred_to_track` — interop signal/decision contracts present; formal study protocol remains in Track 11/12 |
| `crates/bibx-adapters/{Cargo.toml,src/*}` | `backend-probes/` (excluded from root workspace) | `intentional_difference` — optional Polars/GPU/LLM adapters quarantined under Track 09 |
| `crates/bibx-conductor/{Cargo.toml,src/lib.rs}` | `vendor/gemini-conductor` (`6e8f9a86`) + `.agents/plugins/conductor` + `citelattice-ingest::checkpoint::DurableEventSpool` | `intentional_difference` — historical sketch replaced by pinned repository-local Conductor plugin and durable spool |
| `crates/bibx-tracks/{Cargo.toml,src/lib.rs}` | `conductor/tracks.md` + `conductor/tracks/*` | `intentional_difference` — historical dispatch sketch replaced by Markdown Conductor registry |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Root `Cargo.toml` (Edition 2024, Resolver 3) + current `Cargo.lock` | `intentional_difference` — stale archive manifests not restored |

### Historical `contracts/proposals/*.v1.schema.json` crosswalk

| Historical schema (`baseline-contracts.json.gz`) | Current receiving contract | Disposition |
| --- | --- | --- |
| `scholarly-stream.v1.schema.json` + `scholarly-stream-upsert.json` | `contracts/interop/scholarly-stream.v1.schema.json` + `contracts/interop/examples/scholarly-stream-upsert.json` | Byte-exact match; exercised by `citelattice-ingest::events` and `crates/citelattice-analysis/tests/searchright_handoff.rs` |
| `analysis-run.v1.schema.json` | `contracts/json-schema/citation-request.v1.schema.json`, `citation-result.v1.schema.json`, `citelattice-core::contracts::versioning` | Retained as immutable historical reference; superseded by typed Rust contracts and current JSON Schemas |
| `document-bundle.v1.schema.json` | `contracts/json-schema/research-bundle-manifest.v1.schema.json`, `citelattice-core::contracts::outputs` | Retained as immutable historical reference; superseded by transactional export manifests |
| `evidence-scene.v1.schema.json` | `contracts/json-schema/scene.contract.schema.json`, `citelattice-core::contracts::imaging` | Retained as immutable historical reference; superseded by evidence-linked scene contracts |
| `method.v1.schema.json` | `contracts/json-schema/method.contract.schema.json`, `contracts/methods/citation-summary.v1.json`, `citelattice-core::contracts::methods` | Retained as immutable historical reference; superseded by active method registry contracts |
| `render-receipt.v1.schema.json` | `citelattice-core::contracts::imaging::RenderReceiptContract` | Retained as immutable historical reference; superseded by native render-receipt struct |
| `table.v1.schema.json` | `contracts/json-schema/table.contract.schema.json`, `citelattice-export` Arrow/Parquet writer | Retained as immutable historical reference; superseded by typed table contracts |

### Key intentional differences

1. **Workspace modularity:** Six bounded `#![forbid(unsafe_code)]` crates replace the single `src/lib.rs` umbrella crate.
2. **Optional backend isolation:** Polars, GPU, LLM, and remote-inference adapters are excluded from the root workspace in `backend-probes/` (Track 09).
3. **Conductor and runtime recovery:** `bibx-conductor` and `bibx-tracks` sketches are replaced by the pinned `vendor/gemini-conductor` (`6e8f9a860bcdd6a2c423473c12e745200688c633`) plugin and `citelattice-ingest::checkpoint::DurableEventSpool`.
4. **Toolchain and lockfile:** Rust Edition 2024 / Cargo Resolver 3 and the current audited `Cargo.lock` supersede stale archive dependency manifests.
5. **Claim boundary:** Closing Track 00 confirms source reconciliation, documented intentional differences, and native workspace/observer verification only. It does **not** promote scientific certification or beyond-frontier claims (`claimed_beyond_frontier: false`).
