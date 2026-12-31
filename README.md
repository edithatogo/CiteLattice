# CiteLattice

**Contract-first, Rust-native bibliometrics, scientometrics and research-system mapping.**

CiteLattice is the canonical successor to the `bibx` architectural prototype.
**Status: native CI-verified scoped analytical, network, ingestion, export and visualisation slices; not a complete or independently scientifically validated scientometrics engine.**
Do not infer method coverage, zero-copy behaviour, Searchright runtime compatibility, or beyond-frontier scientific performance from schemas alone.

## Boundaries

- Searchright owns acquisition, review lifecycle, deduplication and source receipts.
- Sourceright owns reference integrity; CiteWeft owns document extraction.
- CiteLattice owns scientific methods, entity/graph analytics, table/scene/report contracts, and independent comparisons.
- Innovate owns innovation diffusion, competition and substitution models; Voiage owns decision uncertainty and value-of-information models. Interoperate via versioned Arrow/Parquet and explicit scientific metadata; no mandatory or circular source dependencies.

## Standards, inputs and outputs

- Scholarly input: **CSL-JSON** (canonical bibliographic record), versioned `org.scholarly.stream` JSONL envelope for changes, RIS/BibTeX/NBIB/PubMed XML via optional adapters (prefer Searchright interchange).
- Analytical tabular: Apache Arrow IPC / Parquet with explicit schemas, null semantics, units, currencies, DOI/ORCID/ROR identifiers, provenance and content digests. CSV is a labelled lossy/flattened export.
- Graph exchange: GraphML, GEXF and JSON graph snapshots via optional adapters; stable IDs must be mapped to dense graph indexes with epoch-specific dictionary.
- Semantic: JSON-LD, W3C PROV and RO-Crate; Frictionless Data Package/Croissant metadata as optional descriptions, not an alternative to typed Arrow.
- Figures: Vega-Lite JSON for ordinary plots; evidence-linked scientific scenes with deterministic SVG/PNG, optional HTML/WebGPU; image/tile provenance and accessible data tables.
- Publications: Excel via rust_xlsxwriter, HTML, PDF via Typst, and complete RO-Crate results package. Workbook is **not** the canonical large-dataset store.

## Key documents

- [Conductor entry](conductor/index.md) with traceable requirements, workstreams and dependencies.
- [Scientific capability matrix](docs/capabilities.md), [dependency plan](conductor/dependencies.md) and [versioning](docs/versioning.md).
- [Scientific imaging and accessibility](docs/imaging.md).
- [Searchright producer/consumer integration](docs/searchright.md).
- [Innovate/Voiage research protocol](docs/studies/innovation-voi.md).

## Developer status

Core Rust contracts live in `crates/citelattice-core`. Heavy backend dependency probes live in an **excluded** optional workspace `backend-probes`; no untested dependency is forced into the default build. Contract schemas/fixtures are exercised in CI.

**Implemented native Rust workspace (all 6 crates, zero network, zero `unsafe`, `clippy::pedantic` clean):**
- `citelattice-core`: contract types and versioning (`repository-standards` aligned).
- `citelattice-ingest`: canonical CSL-JSON, Searchright `pybibx-neutral-json-v1` & JSONL, BibTeX, RIS, WoS tagged plain-text parsers with explicit `FieldLossReceipt`s, bounded event-stream consumer, and atomic `DurableEventSpool` checkpoints.
- `citelattice-network`: direct citation, co-citation, bibliographic coupling, co-occurrence with 6 similarity normalisations, Brandes betweenness, closeness, `PageRank`, HITS, SALSA, Burt brokerage, greedy modularity communities, ego networks, exact SPC/SPLC/SPNP main paths, historiographs, and XML-escaped `GraphML`/GEXF/JSON export.
- `citelattice-analysis`: descriptive profiling, full/fractional productivity, Bradford/Lotka/Zipf, missingness audit, `h`/`g`/`i10`/`e`/`m`/`j` citation indices, self-citation sensitivity, baseline-gated MNCS/top-10%, half-life, RPYS, offline tokenization/bigrams/TF-IDF/NMF topics/Callon thematic map/evolution, `CD` disruption, sleeping beauties, bursts, diversity/RCA, cross-domain research objects (currency-isolated funding, trials, patents, policy, datasets, software, OA, retractions, imported FCR/RCR), opt-in ethics-gated demographics, and Bass/EVPI/EVPPI/ENBS kernels.
- `citelattice-visualize`: evidence-linked offline SVG + Vega-Lite v5 scenes (annual, RPYS, heatmap, Callon thematic map, network, Sankey, uncertainty bounds).
- `citelattice-export`: transactional multi-table Parquet, loss-receipted CSV, multi-sheet XLSX, CSP-hardened offline HTML, compilable Typst source, `GraphML`/GEXF, W3C PROV, RO-Crate 1.3 bundles, typed Arrow/Parquet handoffs for **`Innovate`** (`innovate-handoff.v1.json`) and **`Voiage`** (`voiage-handoff.v1.json`), and the end-to-end **`citelattice-pipeline`** CLI.

**Formal docs & contracts:** [pybibx workflow requirements](docs/requirements/pybibx-workflow-requirements.md), [6-crate architecture & ecosystem design](docs/design/pybibx-architecture.md), [scimapping consolidation crosswalk](docs/scimapping-and-pybibx-consolidation.md), and 9 Draft 2020-12 JSON Schemas under `contracts/`.

**Still externally gated:** live Searchright producer bytes (`E06`), R `bibliometrix` lock (`E05`), held-out empirical studies (`E10–E12`, `R01–R04`), and remote LLM Q&A/summarisation (explicitly excluded from core per `CL-009`).

The earlier `bibx` design.2 archive contains a more extensive initial API sketch and coverage inventory. Migration is tracked in Conductor: do not discard useful definitions or claim all files have been imported.

## Verification and research programme

[Track 12](conductor/tracks/12-scientific-evaluation/spec.md) sets out independent
method comparisons, missingness/identity stress tests, incremental/full replay,
evidence-linked imaging and the Innovate/Voiage study. It has an executable plan
and machine-readable task dependencies, without a second issue hierarchy.
The current source is not described as beyond-frontier; each such claim requires
a prespecified, held-out comparative result and scoped independent reproduction.


## Experimental evidence-linked imaging

`citelattice-visualize` (merged and native CI-verified) builds scoped annual mark-to-source scenes, declarative Vega-Lite, offline SVG, accessible exact integer rows and self-check render receipts. No global citation coverage, independent scientific visualisation validation, or GPU capability is claimed. See `conductor/tracks/07-scientific-imaging/`.

## Proposed scholarly change-event consumer

`citelattice-ingest::events` implements a bounded, single-epoch, in-memory consumer for proposed `org.scholarly.stream/1.0.0-design.2` envelopes, with canonical payload digests, revision/sequence validation, privacy-minimised state and correction/deletion semantics. It is **not** a qualified live Searchright producer connection, durable event spool, full CSL validator or established scientific-method comparison. See [Track 01](conductor/tracks/01-scholarly-events/spec.md).
