# `CiteLattice` Architecture & Design (`pybibx` Consolidation)

## 1. Six-Crate Acyclic Workspace DAG

```
citelattice-core       (contract types, versioning, zero internal deps)
   ▲           ▲
   │           │
citelattice-ingest    citelattice-network    (petgraph, co-occurrence, centralities, main paths, GraphML/GEXF)
   ▲                       ▲
   └───────────┬───────────┘
               │
       citelattice-analysis   (descriptive, citations, conceptual/NMF, emergence, cross-domain, forecast/VOI)
               ▲
               │
       citelattice-visualize  (evidence-linked SVG + Vega-Lite v5 scenes)
               ▲
               │
       citelattice-export     (Parquet, CSV w/ loss receipt, XLSX, HTML, Typst, PROV/RO-Crate, interop, CLI)
```

- **Zero circular Rust dependencies** both internally and across the ecosystem (`Searchright`, `Sourceright`, `CiteWeft`, `Innovate`, `Voiage`).
- **Two binaries:**
  - `citelattice` (`citelattice-analysis`): narrow RFC-8785 / JSONL `citation-summary` CLI.
  - `citelattice-pipeline` (`citelattice-export`): end-to-end offline pipeline (`ingest` and `run-all`) supporting `csl`, `searchright`, `pybibx-neutral`, `bibtex`, `ris`, and `wos`.

## 2. Ecosystem Integration Boundaries

| Peer | Direction | Exchange Format & Contract |
| --- | --- | --- |
| `edithatogo/searchright` | Upstream → `CiteLattice` | `pybibx-neutral-json-v1`, `org.searchright.bibliographic-record.v1` JSONL, proposed `org.scholarly.stream` (`searchright-handoff.v1.schema.json`) |
| `edithatogo/sourceright` | Upstream reference integrity | Pre-verified citation IDs & DOIs |
| `edithatogo/citeweft` | Upstream extraction | Pre-extracted abstracts/spans |
| `edithatogo/innovate` | `CiteLattice` → Downstream | `innovate_signals.parquet` + `innovate-handoff.v1.json` (`innovate-signals.v1.schema.json`) |
| `edithatogo/voiage` | `CiteLattice` → Downstream | `voiage_decision_inputs.parquet` + `voiage-handoff.v1.json` (`voiage-decision.v1.schema.json`) |
| Downstream institutional consumers (external) | Applied institutional consumer | Downstream RIMS snapshot & BI reporting layer |

## 3. Core Scientific & Safety Invariants

1. **No silent imputation:** Missing years, DOIs, affiliations, references, and citation counts remain `None` / empty and are reported in `MissingnessAudit` and `FieldLossReceipt`.
2. **Explicit bounds, not confidence intervals:** Missing citation counts yield exact monotone `[lower, upper]` identification intervals for `h`, actual-N `g`, and `i10`.
3. **No wall-clock leakage:** `m_index` and citation half-life require an explicit caller-supplied `reference_year`.
4. **No unrepresentative normalisation:** `mncs` / `top_10pct_share` require explicit caller-supplied `(field, year)` baselines.
5. **No hidden thresholds or mixed currencies:** Sleeping-beauty detection requires a caller-declared threshold; funding totals are grouped strictly by ISO-4217 currency.
6. **Ethics-gated demographics:** `analyze_demographics_opt_in` accepts only explicit caller-supplied mappings, preserves `"unknown"` rates, and embeds a mandatory non-self-reported disclosure string.
7. **Default-deny network & remote models (`CL-009`):** No HTTP clients, remote LLM calls, telemetry, or model downloads exist in any crate.
8. **Transactional content-addressed export:** Every bundle and interop artifact is staged in a sibling temp dir, SHA-256 digested, verified, and atomically renamed into place. Export denial (`ExportApproval::Denied`) is side-effect-free.

## 4. Full 138-Method `pybibx` Coverage (`pybibx-method-parity.v1.json`)

All 138 public methods in `edithatogo/pybibx/pybibx/base/pbx.py` (`b177ac68a951961bc7cca1db17962647ab30bbc8`) are mapped in [`contracts/methods/pybibx-method-parity.v1.json`](../../contracts/methods/pybibx-method-parity.v1.json):

- **`implemented_native` (76):** Rust kernels across `citelattice-ingest::transforms`, `citelattice-analysis::{descriptive,metrics,indices,conceptual,emergence,pybibx_workflows}`, `citelattice-network`, and `citelattice-visualize::scenes` (incl. `build_ranked_bars_scene` and `build_scatter_projection_scene`).
- **`implemented_offline_deterministic` (18):** Zero-network, zero-RNG TF-IDF/LSA embeddings, analogies, doc retrieval, topic reduction, author-topic mapping, and extractive summaries in `citelattice-analysis::embeddings` (explicitly disclosing non-neural provenance).
- **`delegated_searchright` (12):** Acquisition, batching, dataframe/file persistence, and OpenAlex API helpers owned by `edithatogo/searchright` (`CL-018`).
- **`excluded_cl009_remote_llm` (32):** Remote LLM Q&A and neural downloads (`query_chatgpt`, `summarize_abst_{peg,chatgpt,gemini}`, 14 `ask_chatgpt_*`, 14 `ask_gemini_*`) excluded per `CL-009`.
