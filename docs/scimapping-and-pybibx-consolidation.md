# Consolidation of `scimapping` and Full `pybibx` Workflow Roadmap

**Status:** roadmap consolidation only — **every unimplemented capability listed below remains `planned` / `inventoried_not_implemented`**. This document adds no runtime implementation, method qualification, or parity claim.

## Source pins

| Source | Revision / Location | Role after consolidation |
| --- | --- | --- |
| [`edithatogo/scimapping`](https://github.com/edithatogo/scimapping) (`scimapper/{scisourcer,sciwrangler,sciprocessor}`) | `d7cabd6e416f49af24ba3652eb75c35f47f868ce` | **Superseded & archived.** (`scisourcer`, `sciwrangler`, and `sciprocessor` were sub-packages inside `scimapping`, not separate repositories.) |
| [`edithatogo/pybibx`](https://github.com/edithatogo/pybibx) | `pybibx/base/pbx.py` (210 methods) | **Retained unarchived** as an external comparator/reference surface (see E05 [method parity](evaluation/method-parity.md)). |

## Ownership boundaries (aligned with CL-018)

| Repository | Owned responsibilities |
| --- | --- |
| [`edithatogo/searchright`](https://github.com/edithatogo/searchright) | Absorbs `scisourcer`, `sciwrangler`, and the acquisition/filtering/deduplication/CSL-JSON/event-stream side of `pybibx`. See `docs/research/portfolio-reuse.md` in Searchright. |
| [`edithatogo/sourceright`](https://github.com/edithatogo/sourceright) | Citation-string parsing and reference integrity verification. |
| [`edithatogo/citeweft`](https://github.com/edithatogo/citeweft) | Abstract and full-text document extraction. |
| **`edithatogo/CiteLattice`** *(canonical)* | Absorbs `sciprocessor` and the analytical, network, temporal-dynamics, visualization, and reproducible-export `pybibx` workflows. |
| [`edithatogo/careops`](https://github.com/edithatogo/careops) | Applied CHHHS Power Platform RIMS consumer (`modules/careops-rims/`). |
| `edithatogo/chhhs-bibliometrics` *(private)* | Applied non-Power-Platform `Searchright -> CiteLattice` institutional bibliometry workflows and bridge scripts (`scripts/run_citelattice_bridge.py`). |

## `sciprocessor` capability absorption

Source inventories reviewed: `scimapping` `roadmap.md`, `docs/todo.md`, `docs/sciprocessor_research.md`, `PROTOCOL.md`, and `docs/systematic_reviews_paper.md`.

| `scimapping` / `sciprocessor` capability | Prior state | Target CiteLattice track(s) | Status & boundary |
| --- | --- | --- | --- |
| `PybibxAnalyzer` (co-authorship, keyword co-occurrence, citation analysis) | Conceptual / mocked wrapper | Track 02, Track 03, Track 12 (E05 comparator) | `planned` (only `h`/`g`/`i10`/totals core + bounded co-authors SVG baseline on `main`; E05 probes `h`/`g` only) |
| `FundingAnalyzer` (structured funding fields, CrossRef `funding_entries`, funder name normalization, optional secondary NLP over acknowledgements) | Initial NLP prototype (`spaCy`) | Track 05 (Dimensions & cross-domain research objects) + Track 04 (optional offline NLP) | `planned`; upstream CrossRef funding enrichment belongs to Searchright (`sciwrangler`) |
| `GenderAnalyzer` (author gender inference with `custom_gender_map`, breakdowns by year/venue/field) | Prototype using `gender-guesser` | Track 02 / Track 03 (opt-in, ethics-gated demographic indicator) | `planned`; mandatory ethics/limitations disclosure & coverage bounds; never conflated with self-reported identity |
| Planned advanced analyses (bibliographic coupling, co-citation, institutional/country collaboration networks, thematic evolution, burst detection, LDA/NMF/BERTopic topic modeling, visualization) | Research notes / TODO | Track 02, Track 03, Track 04, Track 07 | `planned` / `inventoried_not_implemented` |
| Iterative academic review protocol (`PROTOCOL.md`) & methodology manuscript plan (`docs/systematic_reviews_paper.md`) | Draft / process doc | Track 12 (Scientific evaluation) | `planned`; feeds formal E01–E12/R01–R04 review and independent evaluation |

## Full `pybibx` (210-method) workflow crosswalk (`Searchright -> CiteLattice`)

| Workflow family | Representative `pbx.py` methods | Owner & target track(s) | Current status |
| --- | --- | --- | --- |
| 1. Ingestion, filtering, dedup, entity merging/normalization | `merge_database`, `filter_bib`, `clean_doi`, `fuzzy_matcher`, `merge_{author,institution,country,language,source,reference}`, `normalize_entities`, `openalex_citation_*` | **Searchright** (acquisition, dedup, CSL-JSON stream) + **CiteLattice** Track 01 (archived) & Track 03 (entity resolution/dictionary) | Track 01 complete (live Searchright `b5603e46`, `DurableEventSpool`, `formats.rs`, `lifecycle.rs`); S2AND `E07` evaluated |
| 2. Corpus health, EDA & productivity profiling | `eda_bib`, `health_bib`, `profiling_*`, `*_productivity`, `term_growth`, `get_top_ngrams`, `plot_evolution_year*`, `sankey_diagram`, `tree_map`, `word_cloud_plot`, `plot_heatmap_y_per_x`, `plot_bars` | **CiteLattice** Track 02 (Descriptive) + Track 07 (Vega-Lite/SVG scenes) | Scoped `descriptive.rs` + `scenes.rs` (annual, RPYS, Sankey, bounds, LOD, uncertainty, temporal alignment) verified on `main` |
| 3. Citation impact & temporal indices | `h_index`, `g_index`, `m_index`, `e_index`, `j_index`, self-citations, `plot_citation_trajectory`, `plot_rpys`, `detect_sleeping_beauties`/`detect_princes` (explicit criteria required), `disruption_index`, `reference_diversity` | **CiteLattice** Track 02 & Track 12 | Scoped `indices.rs`, `emergence.rs`, `metrics.rs` + live 3-way `E05` parity (`h`/`g`/`i10`) verified on `main` |
| 4. Networks & citation structure | `network_collab`, `network_sim`, `network_adj*`, `network_hist`, `analyze_hist_citations`, `plot_co_citation_network`, `top_cited_co_references`, `salsa`, `main_path_analysis`, `collaboration_impact`, `collaboration_brokerage` | **CiteLattice** Track 03 | Scoped `citelattice-network` (`cooccurrence`, `centrality`, `main_path`, `exchange`) + R `igraph` `E08` cross-check verified on `main` |
| 5. Dynamics, emergence & portfolio | `temporal_sg`, `portfolio_analysis`, `specialization_analysis`, `burst_detection`, `knowledge_diffusion` | **CiteLattice** Track 04 & Track 11 (`Innovate`/`Voiage` Arrow/Parquet interop) | Scoped `emergence.rs`, `forecast_decision.rs`, Track 11 synthetic protocol + empirical `OWID`/`OpenAlex` `R04` verified |
| 6. Local text, embeddings & topic modeling | `clear_text`, `dtm_tf_idf`, `docs_projection`, `create_embeddings`, `topics_*`, `graph_topics*`, `word_embeddings*` | **CiteLattice** Track 04 (opt-in offline models; CL-009 default-deny remote downloads) | `planned` |
| 7. Remote LLM Q&A / summarization | `summarize_abst_{peg,chatgpt,gemini}`, `summarize_ext_bert`, `ask_{chatgpt,gemini}_*` | **Out of CiteLattice core** (per CL-009 default-deny network/telemetry) | Excluded from core; belongs in optional downstream agent layer (e.g. `scholarly-publishing-agents` / local MCP) consuming verified CiteLattice tables/RO-Crate bundles |

## Current gap summary

- `contracts/methods/catalog.json` retains all **147 inventoried outcomes** (never promoted by documentation edits).
- Tracks `00` and `01` are archived complete; Tracks `02–04`, `06–08`, `10–12` have scoped implementations verified on `main` (`E04–E12`, `R01–R02`, `R04`, `lifecycle.rs`, `scenes.rs` LOD/uncertainty/alignment).
- Remaining external/planned gates: `R03` / Track 07 item 8 human perception recruitment (HREC/OSF package ready), licensed Dimensions connectors (Track 05), optional offline model inference (Track 04), and mutation/adaptive-CI harness expansion (Track 10). `claimed_beyond_frontier: false`.
