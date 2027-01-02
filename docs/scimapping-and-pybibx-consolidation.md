# Consolidation of `scimapping` and Full `pybibx` Workflow Roadmap

**Status:** Reconciled against `CiteLattice` `main` (`450aed4`) and [`contracts/methods/pybibx-method-parity.v1.json`](../contracts/methods/pybibx-method-parity.v1.json). All 138 public methods in `edithatogo/pybibx/pybibx/base/pbx.py` (`b177ac68a951961bc7cca1db17962647ab30bbc8`) are mapped; `claimed_beyond_frontier: false`.

## Source pins

| Source | Revision / Location | Role after consolidation |
| --- | --- | --- |
| [`edithatogo/scimapping`](https://github.com/edithatogo/scimapping) (`scimapper/{scisourcer,sciwrangler,sciprocessor}`) | `d7cabd6e416f49af24ba3652eb75c35f47f868ce` | **Superseded & archived.** (`scisourcer`, `sciwrangler`, and `sciprocessor` were sub-packages inside `scimapping`, not separate repositories.) |
| [`edithatogo/pybibx`](https://github.com/edithatogo/pybibx) | `b177ac68a951961bc7cca1db17962647ab30bbc8` (`pybibx/base/pbx.py`, 138 public / 195 total class methods) | **Retained unarchived** as an external comparator/reference surface (see E05 [method parity](evaluation/method-parity.md) and [`pybibx-method-parity.v1.json`](../contracts/methods/pybibx-method-parity.v1.json)). |

## Ownership boundaries (aligned with CL-018)

| Repository | Owned responsibilities |
| --- | --- |
| [`edithatogo/searchright`](https://github.com/edithatogo/searchright) | Absorbs `scisourcer`, `sciwrangler`, and the acquisition/filtering/deduplication/CSL-JSON/event-stream side of `pybibx`. See `docs/research/portfolio-reuse.md` in Searchright. |
| [`edithatogo/sourceright`](https://github.com/edithatogo/sourceright) | Citation-string parsing and reference integrity verification. |
| [`edithatogo/citeweft`](https://github.com/edithatogo/citeweft) | Abstract and full-text document extraction. |
| **`edithatogo/CiteLattice`** *(canonical)* | Absorbs `sciprocessor` and the analytical, network, temporal-dynamics, visualization, and reproducible-export `pybibx` workflows. |
| [`edithatogo/careops`](https://github.com/edithatogo/careops) | Applied CHHHS Power Platform RIMS consumer (`modules/careops-rims/`). |
| `edithatogo/chhhs-bibliometrics` *(private)* | Applied non-Power-Platform `Searchright -> CiteLattice` institutional bibliometry workflows and standalone Research Intelligence Observatory. |

## `sciprocessor` capability absorption

Source inventories reviewed: `scimapping` `roadmap.md`, `docs/todo.md`, `docs/sciprocessor_research.md`, `PROTOCOL.md`, and `docs/systematic_reviews_paper.md`.

| `scimapping` / `sciprocessor` capability | Prior state | Target CiteLattice track(s) | Status & boundary |
| --- | --- | --- | --- |
| `PybibxAnalyzer` (co-authorship, keyword co-occurrence, citation analysis) | Conceptual / mocked wrapper | Track 02, Track 03, Track 12 (E05), Track 13 | Implemented in Rust (`descriptive.rs`, `metrics.rs`, `citelattice-network`, `pybibx_workflows.rs`); live 3-way `E05` parity formally qualified on `h`/`g`/`i10` |
| `FundingAnalyzer` (structured funding fields, CrossRef `funding_entries`, funder name normalization) | Initial NLP prototype (`spaCy`) | Track 05 (archived) | Source-neutral cross-domain graph, currency-isolated funding & default-deny rights implemented in `cross_domain.rs`; live licensed connectors remain external |
| `GenderAnalyzer` (author gender inference with `custom_gender_map`, breakdowns by year/venue/field) | Prototype using `gender-guesser` | Track 02 / Track 05 | Opt-in ethics-gated `analyze_demographics_opt_in` in `cross_domain.rs` (caller-supplied map only; mandatory non-self-reported disclosure) |
| Advanced analyses (bibliographic coupling, co-citation, collaboration networks, thematic evolution, burst detection, NMF topics, visualization) | Research notes / TODO | Track 02, Track 03, Track 04, Track 07, Track 13 | Implemented in Rust (`cooccurrence.rs`, `centrality.rs`, `main_path.rs`, `conceptual.rs`, `emergence.rs`, `embeddings.rs`, `scenes.rs`); optional neural ONNX/candle models remain future scope |
| Iterative academic review protocol (`PROTOCOL.md`) & methodology manuscript plan (`docs/systematic_reviews_paper.md`) | Draft / process doc | Track 12 (Scientific evaluation) | `E01–E12`, `R01–R02`, `R04` verified scoped; `R03` human study recruitment externally gated |

## Full `pybibx` (138 public methods) workflow crosswalk (`Searchright -> CiteLattice`)

Exact per-method mapping lives in [`contracts/methods/pybibx-method-parity.v1.json`](../contracts/methods/pybibx-method-parity.v1.json): **76 `implemented_native`**, **18 `implemented_offline_deterministic`**, **12 `delegated_searchright`**, **32 `excluded_cl009_remote_llm`**.

| Workflow family | Representative `pbx.py` methods | Owner & target track(s) | Current status |
| --- | --- | --- | --- |
| 1. Ingestion, filtering, dedup, entity merging/normalization | `merge_database`, `filter_bib`, `clean_doi`, `fuzzy_matcher`, `merge_{author,institution,country,language,source,reference}`, `normalize_entities`, `openalex_citation_*` | **Searchright** (acquisition/persistence, 12 methods) + **CiteLattice** Track 01 & Track 13 (`transforms.rs`) | Archived complete (live Searchright `b5603e46`, `DurableEventSpool`, `formats.rs`, `lifecycle.rs`, `transforms.rs`); S2AND `E07` evaluated |
| 2. Corpus health, EDA & productivity profiling | `eda_bib`, `health_bib`, `profiling_*`, `*_productivity`, `term_growth`, `get_top_ngrams`, `plot_evolution_year*`, `sankey_diagram`, `tree_map`, `word_cloud_plot`, `plot_heatmap_y_per_x`, `plot_bars` | **CiteLattice** Track 02, Track 07 & Track 13 | Implemented (`descriptive.rs`, `pybibx_workflows.rs`, `scenes.rs` incl. `build_ranked_bars_scene`, `build_aligned_temporal_series`, LOD/uncertainty) |
| 3. Citation impact & temporal indices | `h_index`, `g_index`, `m_index`, `e_index`, `j_index`, `ref_citation_matrix`, `plot_citation_trajectory`, `plot_rpys`, `detect_sleeping_beauties`/`detect_princes`, `disruption_index`, `reference_diversity` | **CiteLattice** Track 02, Track 12 & Track 13 | Implemented (`metrics.rs`, `indices.rs`, `emergence.rs`, `pybibx_workflows.rs`); live 3-way `E05` parity qualified on `h`/`g`/`i10` |
| 4. Networks & citation structure | `network_collab`, `network_sim`, `network_adj*`, `network_hist`, `analyze_hist_citations`, `plot_co_citation_network`, `top_cited_co_references`, `salsa`, `main_path_analysis`, `collaboration_impact`, `collaboration_brokerage` | **CiteLattice** Track 03 & Track 13 | Implemented (`citelattice-network`, `pybibx_workflows.rs`); R `igraph` `E08` cross-checked |
| 5. Dynamics, emergence & portfolio | `temporal_sg`, `portfolio_analysis`, `specialization_analysis`, `burst_detection`, `knowledge_diffusion` | **CiteLattice** Track 04, Track 11 & Track 13 | Implemented (`emergence.rs`, `pybibx_workflows.rs`, `forecast_decision.rs`); Track 11 synthetic protocol (27 tests) wired into CI + empirical `R04` run |
| 6. Offline text, TF-IDF, LSA embeddings & topic modeling | `clear_text`, `dtm_tf_idf`, `docs_projection`, `create_embeddings`, `topics_*`, `graph_topics*`, `word_embeddings*`, `summarize_ext_bert` | **CiteLattice** Track 04, Track 07 & Track 13 | Implemented offline deterministic (`embeddings.rs`, `conceptual.rs`, `build_scatter_projection_scene`) with explicit non-neural disclosure; optional local ONNX/candle models remain future scope |
| 7. Remote LLM Q&A / neural downloads | `query_chatgpt`, `summarize_abst_{peg,chatgpt,gemini}`, `ask_{chatgpt,gemini}_*` (32 methods) | **Out of CiteLattice core** (`CL-009` default-deny network/telemetry) | Excluded from core; belongs in optional downstream agent layer (`scholarly-publishing-agents` / local MCP) |

## Current gap summary

- `contracts/methods/catalog.json` retains all **147 inventoried outcomes** unchanged.
- `contracts/methods/pybibx-method-parity.v1.json` maps all **138 public `pybibx` methods** with zero omissions, verified by `tests/test_pybibx_full_method_parity.py`.
- Archived tracks on `main`: **`00`**, **`01`**, **`05`**, **`10`** (parser-fuzzing increment), and **`13`** (full `pybibx` method parity).
- Remaining external/future gates: `R03` / Track 07 item 8 human perception recruitment (HREC/OSF package ready), licensed Dimensions API credentials (Track 05), optional neural ONNX/candle embeddings (Track 04), broader `E05` 3-way numerical parity beyond `h`/`g`/`i10`, and mutation/adaptive-CI harness expansion (Track 10). `claimed_beyond_frontier: false`.
