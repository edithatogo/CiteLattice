# Track 13 specification — Full `pybibx` method parity

- Map all 138 public methods from `edithatogo/pybibx/pybibx/base/pbx.py` (`b177ac68a951961bc7cca1db17962647ab30bbc8`) with zero omissions or duplicates.
- Implement missing native ingestion transforms (`citelattice-ingest::transforms`), analytical workflows (`citelattice-analysis::pybibx_workflows`), deterministic offline TF-IDF/LSA embeddings & extractive summarization (`citelattice-analysis::embeddings`), and two scene builders (`build_ranked_bars_scene`, `build_scatter_projection_scene`).
- Zero new crate dependencies; `Cargo.lock`, all 47 RO-Crate hashed files, and the 147 IDs in `contracts/methods/catalog.json` remain untouched.
- Remote LLM Q&A / neural downloads (32 methods) stay excluded per `CL-009`; acquisition/batching/persistence (12 methods) stay delegated to `edithatogo/searchright` per `CL-018`.
