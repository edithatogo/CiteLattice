# Claim boundaries (E12)

`CiteLattice` makes **zero** beyond-frontier claims (`claimed_beyond_frontier: false`).

## Verified (scoped)
- **E01–E03 / E05:** Exact `citation-summary.v1` parity across `CiteLattice` Rust (`1,120/1,120`), `PyBibX` (`c8086085`, CPython `3.12.16`), and `bibliometrix` (`ea89af04`, R `4.3.0`) with **0 mismatches** (`1,337` external matched rows).
- **E04:** Hosted Ubuntu CI (`Contracts and Rust core`, `Bounded parser fuzzing`, `Privacy and secrets`, `Rust dependency policy`, `FAIR`, `CodeQL` `52874683260`) + local macOS arm64 qualification (`Cargo.lock`, `rust_xlsxwriter 0.107.0` / `zip v9.10.1`).
- **E06:** Live `searchright export-scholarly-stream` (`f2f5bf6b`) NDJSON replay through `EventLedger`, `DurableEventSpool` crash/restart recovery, deletion redaction, and `citelattice-analysis::analyze` handoff.
- **E08:** DAG SPC weights and triangle+tail graph metrics verified against R `igraph 1.4.3`.
- **E09:** `pyarrow==26.0.1` conservation audit (`29/29` passing).
- **E10:** Release `citelattice-pipeline` benchmarks: `18.25 ms` / `34.89 ms` / `110.64 ms` median wall time (`10.86` / `15.58` / `36.64 MB` peak RSS) at `100` / `1,000` / `5,000` records.
- **R01–R02:** Synthetic missingness-bounds ablation (`MCAR`/`MAR`/`MNAR`) and `DurableEventSpool` restart equivalence (`100` events in Rust test).
- **R04:** Live `Innovate 0.7.0a1` (`3bea229a`) + `Voiage 3.1.0` (`cbe2af5b`) synthetic study using explicit `AUD` net-benefit frames (citations are never treated as utilities).
- **E11:** RO-Crate 1.3 checksum archive (`research/replication/ro-crate-metadata.json`).

## Externally gated / not claimed
- **E07:** External S2AND dataset download & licence review (`pending_external_download_and_license_review`).
- **R03:** Ethics-approved human interpretation study (`protocol_frozen_awaiting_ethics_and_recruitment`).
- **147-outcome catalogue:** 3 qualified (`descriptive.citation_summary`, `citation.h_index`, `citation.g_index`), 1 unsupported externally (`citation.i10_index`, native-verified), 143 deferred outside the bounded citation-kernel comparison surface.
- **Empirical validity:** R04 uses synthetic bitemporal signals and hypothetical `AUD` utilities, not real-world clinical/technology adoption data.
