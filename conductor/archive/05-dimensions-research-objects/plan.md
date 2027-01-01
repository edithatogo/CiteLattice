# Track 05 execution plan

- [x] Inventory candidate Dimensions object kinds, directed links, temporal roles, and rights classes (`inventory.md`).
- [x] Add synthetic stream rights transport validation (`tests/test_track05_rights_transport.py`).
- [x] Implement source-neutral typed cross-domain graph engine in `crates/citelattice-analysis/src/cross_domain.rs` (`build_research_object_graph`).
- [x] Enforce bitemporal `as_of_cutoff` integrity, explicit 8-state negative-space coverage, unresolved endpoint preservation, and default-deny export rights propagation.
- [x] Add Rust integration tests covering all object kinds, negative-space states, future-observation leakage, rights denials, invalid confidence, and digest determinism (`crates/citelattice-analysis/tests/research_objects.rs`).
- [x] Preserve all 47 RO-Crate SHA-256 digests (`Cargo.lock` and hashed source files untouched).

> **External gate:** Licensed Dimensions API entitlement/credentials and per-provider legal clearance are not claimed by this archive.
