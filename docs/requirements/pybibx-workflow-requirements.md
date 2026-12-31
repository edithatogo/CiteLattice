# `pybibx` Workflow & Ecosystem Requirements

**Status:** formalised against the implemented native Rust workspace (`citelattice-*` 6 crates).  
**Evidence boundary:** requirements marked **Native CI-verified** have Rust implementations and automated tests; items marked **Externally gated** require upstream producer bytes, external R runtimes, or held-out empirical studies. Items excluded per `CL-009` are explicitly listed as **Won't (core)**.

## Traceability Matrix

| Req ID | Family / Capability | Owning Crate / Repo | Contract | Verification | Status |
| --- | --- | --- | --- | --- | --- |
| `PBX-REQ-001` | Canonical CSL-JSON ingestion with explicit loss receipts | `citelattice-ingest::corpus` | `corpus-record.v1.schema.json` | `corpus_and_formats.rs` | Native CI-verified |
| `PBX-REQ-002` | Searchright `pybibx-neutral-json-v1` & JSONL ingestion | `citelattice-ingest::corpus` + `searchright` | `searchright-handoff.v1.schema.json` | `corpus_and_formats.rs`, `interop_handoff.rs` | Native CI-verified (live producer bytes gated) |
| `PBX-REQ-003` | Legacy BibTeX, RIS, WoS tagged plain-text parsers with DOI-first refs | `citelattice-ingest::formats` | `corpus-record.v1.schema.json` | `corpus_and_formats.rs` | Native CI-verified |
| `PBX-REQ-004` | Event-stream replay & atomic checkpoint persistence | `citelattice-ingest::{events,checkpoint}` | `scholarly-stream.v1.schema.json` | `events.rs`, `checkpoint_replay.rs` | Native CI-verified |
| `PBX-REQ-005` | Descriptive profile, annual growth, CAGR, document types, languages | `citelattice-analysis::descriptive` | `descriptive-profile.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-006` | Full & fractional productivity (author/source/inst/country), Bradford, Lotka, Zipf, missingness audit | `citelattice-analysis::descriptive` | `descriptive-profile.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-007` | Exact `h`, actual-N `g`, `i10`, missing-count bounds, versioned CLI | `citelattice-analysis::{metrics,stream}` | `citation-request/result.v1.schema.json` | `metrics.rs`, `cli.rs`, `test_method_comparators.py` | Native CI-verified (E05 `h`/`g` matched; R blocked) |
| `PBX-REQ-008` | Extended citation indices (`e`, `m` w/ explicit ref year, `j`, self-citation sensitivity, baseline-gated MNCS/top-10%, half-life, RPYS) | `citelattice-analysis::indices` | `extended-citations.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-009` | Direct citation, co-citation, bibliographic coupling, in-degree | `citelattice-network` | `network-analytics.v1.schema.json` | `known_answers.rs` | Native CI-verified |
| `PBX-REQ-010` | Undirected co-occurrence & 6 similarity normalisations (raw, Salton, Jaccard, assoc strength, equivalence, inclusion) | `citelattice-network::cooccurrence` | `network-analytics.v1.schema.json` | `advanced_network.rs` | Native CI-verified |
| `PBX-REQ-011` | Brandes betweenness, closeness, `PageRank`, HITS, SALSA, Burt constraint/effective size, greedy modularity communities, ego networks | `citelattice-network::centrality` | `network-analytics.v1.schema.json` | `advanced_network.rs` | Native CI-verified |
| `PBX-REQ-012` | Exact SPC/SPLC/SPNP DAG traversal weights, cycle rejection, global main path, historiograph | `citelattice-network::main_path` | `network-analytics.v1.schema.json` | `advanced_network.rs` | Native CI-verified |
| `PBX-REQ-013` | XML-escaped `GraphML`, GEXF 1.3, JSON graph snapshot export | `citelattice-network::exchange` | `network-analytics.v1.schema.json` | `advanced_network.rs` | Native CI-verified |
| `PBX-REQ-014` | Offline text tokenization, bigrams, TF-IDF, seeded NMF topics, Callon strategic thematic map, period evolution | `citelattice-analysis::conceptual` | `conceptual-emergence.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-015` | `CD` disruption index, Ke et al. sleeping beauties (caller threshold), log-likelihood burst detection, Shannon/Simpson/Rao-Stirling diversity, RCA | `citelattice-analysis::emergence` | `conceptual-emergence.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-016` | Cross-domain objects (currency-isolated funding, trials, patents, policy, datasets, software, OA, retractions, imported FCR/RCR) & opt-in ethics-gated demographics | `citelattice-analysis::cross_domain` | `research-bundle-manifest.v1.schema.json` | `full_analysis_suite.rs` | Native CI-verified |
| `PBX-REQ-017` | Evidence-linked offline SVG + Vega-Lite v5 scenes (annual, RPYS, heatmap, thematic map, network, Sankey, bounds) | `citelattice-visualize` | `scene.contract.schema.json` | `annual.rs`, `scenes.rs` | Native CI-verified |
| `PBX-REQ-018` | Transactional multi-format bundle (6 Parquet tables, loss-receipted CSV, multi-sheet XLSX, CSP HTML, compilable Typst, GraphML/GEXF, W3C PROV, RO-Crate 1.3) + `citelattice-pipeline` CLI | `citelattice-export` | `research-bundle-manifest.v1.schema.json` | `portable.rs`, `full_bundle.rs` (incl. `typst compile`) | Native CI-verified |
| `PBX-REQ-019` | Typed Arrow/Parquet handoffs to `Innovate` (Bass/diffusion signals) & `Voiage` (net-benefit VOI matrices w/ utility disclaimer) | `citelattice-analysis::forecast_decision`, `citelattice-export::interop` | `innovate-signals.v1.schema.json`, `voiage-decision.v1.schema.json` | `full_analysis_suite.rs`, `interop_handoff.rs` | Native CI-verified (empirical R04 gated) |
| `PBX-REQ-020` | Remote LLM Q&A / summarisation (`ask_chatgpt_*`, `ask_gemini_*`, remote BERT/Pegasus downloads) | Out of core (`scholarly-publishing-agents` / local MCP) | N/A | N/A | **Won't (core, `CL-009`)** |
