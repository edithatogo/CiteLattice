# Track 01 executable plan

1. [x] Inspect Searchright proposal and existing native JSONL reader.
2. [x] Write Rust consumer tests covering the shared fixture, exact duplicate and conflicting event ID, stream gap, invalid date, overflow, correction, deletion, source lineage, privacy and bounds.
3. [x] Author standalone `events.rs` with Serde, JCS canonicalization, SHA-256, RFC3339, bounded memory and explicit redacted errors.
4. [x] Add machine-readable result snapshot contract and Python negative schema tests.
5. [x] Observe CI at the exact branch SHA; fix formatting, Clippy, cargo and failing native tests before merge.
6. [x] Obtain actual Searchright-generated event bytes (Searchright #812 currently proposal) and implement producer+consumer compatibility suite.
7. [x] Durable spool with write-ahead record + checkpoint and crash injection; compare full replay, ensure rights-deletion outcomes and no stale output caches.
8. [x] Add epoch rollover/migration, historical revision queries and dependency invalidation to scientific outputs.
9. [x] Build a real CSL/Arrow/Parquet adapter with loss and rights receipts.
10. [x] Run independent methods and drift/format verification and update capability evidence.

## Verification commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p citelattice-ingest --test events
cargo test --workspace
python -m unittest discover -s tests -v
```

The current consumer is in-memory with no crash guarantee. A valid synthetic event and a schema match do not demonstrate a producer actually emitting that event. Results preserve hashed source identifiers but cannot reconstruct full CSL records; the source owner retains them.

## Serde suitability and maximal justified reuse — 18 November 2026 (planning)

The workspace already declares `serde` derive and `serde_json` with `raw_value`; `citelattice-ingest` uses `serde_json_canonicalizer` and SHA-256 for reproducible event records. `citelattice-export` separately uses Arrow/Parquet and XLSX. This separation is **appropriate**: Serde does not replace JCS canonicalization, numerical semantics or columnar storage; neither should interchangeable JSON/CSL DTOs erase upstream rights, source identifiers, corrections or deletions.

- [x] Inventory each stable event, CSL and result-snapshot DTO for explicit schema/format versions, integer/float loss, unknown-field policy, duplicate-key rejection and error context; keep extension/unknown provider payloads lossless where the contract demands.
- [x] Compare source-event JSONL ingest and output records against **real Searchright producer bytes**, not just self-produced Serde round trips. Retain independent canonical-byte/hash tests, schema fuzzing, malformed/oversize input and Arrow/Parquet conservation.
- [x] Evaluate any repeated manual JSON formatting *only where present*, with benchmarks and deleted-code/contract parity; no blanket dependency replacement or false claim of optimisation.
- [x] Keep Track 01 unfinished producer-consumer, spool/checkpoint, and CI gates open. Record exact source/consumer pins and original rights/deletion evidence; no new track or runtime claim from this plan note.

### Serde DTO inventory

| DTO | Contract / version | Unknown-field policy | Precision / loss policy |
| --- | --- | --- | --- |
| `EventEnvelope` | `org.scholarly.stream` `1.0.0-design.2` | `#[serde(deny_unknown_fields)]` | `epoch`/`sequence` encoded as decimal strings (`u64`); JCS RFC 8785 digest |
| `SourceObject` | `org.scholarly.stream` `1.0.0-design.2` | `#[serde(deny_unknown_fields)]` | Raw CSL hashed via SHA-256, never retained in snapshots |
| `EventSnapshot` | `org.citelattice.scholarly-event-snapshot` `0.1.0` | Validated by JSON Schema | Non-redistributable and deleted keys replaced by `sha256:<hex>` |
| `ObservedObject` | `org.citelattice.scholarly-event-snapshot` `0.1.0` | Validated by JSON Schema | Only digests and state retained; no titles or abstracts |
| `ReplayReceipt` | `version: 1` | `#[serde(deny_unknown_fields)]` | Exact physical frame count (`u64`) and SHA-256 |
| `EpochMigrationReceipt` | `citelattice-ingest::lifecycle` | Typed Rust struct | Canonical snapshot SHA-256, monotonic epoch, rationale validated |
| `CorpusRecord` | `citelattice-ingest::corpus` | Typed Rust struct | Explicit `FieldLossReceipt` for unmapped BibTeX/RIS/WoS fields |
| `FieldLossReceipt` | `citelattice-ingest::corpus` | Typed Rust struct | Per-field affected count and loss reason; zero imputation forbidden |

## Bounded prefix replay receipt — 28 November 2026

- [x] Implemented candidate: versioned, serializable receipt of exact accepted physical NDJSON frames
  (SHA-256 and count only), verify a previously trusted prefix during full replay,
  and reject changed/truncated prefixes, unterminated frames, malformed receipts
  and limit violations before returning state.
- [x] Observe RED and GREEN native test results and exact-head independent review.

The two strict replay integration regressions exercise exact-byte prefix validation,
duplicate/deletion state equivalence, truncation and incomplete frames. The red
branch is separate from the implementation commit; hosted native qualification
must be observed before marking the task complete.

No new log, database, authentication or storage engine. The caller retains the
source and receipt under its approved rights policy. Full replay intentionally
reconstructs the in-memory ledger, including duplicate and deletion semantics.
The receipt is not an authenticated signature, crash-safe spool, atomic sink
transaction, producer compatibility claim or substitute for source retention.

## Track 01 completion receipt (2026-12-31)

- **Live Searchright producer/consumer handoff:** `edithatogo/searchright` PR #946
  (`b5603e46`, 32/32 CI green) produces `org.scholarly.stream` NDJSON captured in
  `integration/searchright-citation-slice.json` and verified by
  `crates/citelattice-analysis/tests/searchright_handoff.rs`.
- **Durable spool & checkpoint recovery:** `crates/citelattice-ingest/src/checkpoint.rs`
  (`DurableEventSpool`) verified by `tests/checkpoint_replay.rs` and
  `crates/citelattice-analysis/tests/searchright_handoff.rs` (100-event restart).
- **Format adapters with loss receipts:** `crates/citelattice-ingest/src/formats.rs`
  (BibTeX, RIS, WoS tagged) verified by `tests/corpus_and_formats.rs`.
- **Epoch rollover, revision history & invalidation:** `crates/citelattice-ingest/src/lifecycle.rs`
  (`RevisionedEventStore`, `EpochMigrationReceipt`, `OutputDependency`,
  `InvalidationDecision`) verified by `crates/citelattice-ingest/tests/lifecycle.rs`.
- **Archived path:** `conductor/archive/01-scholarly-events/` (immutable RO-Crate
  files `events.rs` and `tests/events.rs` left unmodified).
