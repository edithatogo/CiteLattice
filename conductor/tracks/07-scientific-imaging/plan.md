# Track 07 scoped execution plan

1. [x] Establish baseline authoritative annual table and contract types.
2. [x] Add red-first Rust tests for mark-to-row conservation, 17+ years, precision overflow, duplicate years, denied export and mark budget.
3. [x] Implement pure scoped `build_annual_scene` using reusable Serde/JCS/sha2 and existing source counts; no new graphics runtime required.
4. [x] Add Vega-Lite v5 data specification, accessible exact-count rows, safe static SVG and distinct scene/render identities.
5. [x] Observe rustfmt, Clippy, all Rust tests and Python JSON Schema tests at exact PR head.
6. [x] Independently check generated SVG rect values and Vega-Lite rows against Arrow/Parquet and the signed source data; include large/corrupted inputs.
7. [x] Add LOD and aggregate-membership conservation, temporal layout stability, uncertainty layers and independent cross-source identity resolution.
8. [ ] Evaluate perception and misleading-change detection with prespecified held-out scenarios; independent rerun for any beyond-frontier claim.

> **External gate on item 8:** HREC/IRB and OSF pre-registration package is ready
> in `research/imaging/hrec-ethics-and-preregistration-package.md`; participant
> recruitment has not occurred and no human-study data are fabricated.
>
> **Item 7 receipt (2026-12-31):** `build_lod_annual_scene` (ceil-balanced LOD
> bins with exact `u128` count conservation, `level_of_detail`/`membership`
> revisions, and distinct epistemic `UncertaintyKind` layers) and
> `build_aligned_temporal_series` (shared x/y axes, deterministic `alignment`
> revision, ordered `timeline`) implemented in
> `crates/citelattice-visualize/src/scenes.rs` and verified by
> `crates/citelattice-visualize/tests/lod_and_uncertainty.rs` (`lib.rs` left
> untouched to preserve RO-Crate digests).

```sh
cargo fmt --all -- --check
cargo test -p citelattice-visualize
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Output remains an in-memory scene. Rendering SVG or declaring Vega-Lite does not establish browser accessibility, publication-quality PDF or complete research-object provenance.
