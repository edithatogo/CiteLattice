# Track 00 implementation plan

## Foundation and baseline
- [x] Restore read-only conflict checks on completion of `Contracts and Rust core`.
      Verify the observer and native checks separately on the receiving branch.
      The observer has no authority to approve a scientific change.
- [x] Verify existing pinned upstream submodule and initial CiteLattice main.
- [x] Compare all 147 design.2 outcome IDs to the current method inventory;
      preserve the exact historical catalogue separately.
- [x] Repair missing brownfield Conductor context and native track links; run
      the upstream resume script and verify all checklist members, plugin pin
      and style-guide identity on the exact hosted checkout.

## Source migration
- [x] Recover both original archives, check CRC, hash and enumerate all original
      paths; record that historical root Git commit history is unrecoverable.
- [x] Record a source-by-source reconciliation and retain all seven original
      schema/fixture pairs byte-exactly as non-production reference contracts.
- [x] Independently review the source/API crosswalk; resolve any useful missing
      APIs or document intentional differences without promoting scientific
      methods or overwriting current implementations.
- [x] Observe updated-head native build, lint, schema and parity evidence;
      reconcile receiving-main CI after integration.
- [x] Close Track 00 only when its original acceptance gates pass.

The source acquisition blocker is resolved. The old scaffold contains 66 loose
root Git blobs but no commit objects or recoverable branch tip; no synthetic
history is created. Original design.2 Python checks passed 22/22; this is not
evidence of Rust compilation or native API equivalence. Agent-host activation
and exact updated-head qualification remain separate.

## Observed setup receipt (historical, 2026-11-27)

At `35ef3876434adf9954e5b1f367d76ff227a29156`, hosted schema job
`140232230823` in run `45915076179` checked out the pinned upstream submodule
and passed all 22 Python tests, including the actual upstream resume checklist.
Rust job `140232230474` and FAIR/privacy runs `45915076189` / `45915076161`
also passed. New changes require a fresh receipt. The local setup instructions
now use the whole suite and the native registry labels the three partially
implemented tracks as in progress. The detailed archival API reconciliation
and full historical source are not part of this public change. Track 00 remains
open; do not infer archive-wide API parity or receiving-main integration.

## Track 00 completion receipt

At `main` @ `80ff2867fda4848cbcaa5ffc571d0c9ef93fa77e`:

- **Hosted `Contracts and Rust core`:** run `52890505902` (`success`) —
  `rust-core` job `163741087191` (`success`: `cargo fmt`, `cargo check --locked`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`,
  `cargo test --locked --workspace`) and `schemas` job `163741087475` (`success`,
  initialized pinned submodule `6e8f9a860bcdd6a2c423473c12e745200688c633`).
- **Read-only `Merge conflict reconciliation` observer** (`contents: read`,
  `pull-requests: read`; `workflow_run` on `Contracts and Rust core`): run
  `52890774558` (`success`, job `163741952351`) and push run `52890506460`
  (`success`).
- **Accompanying `main` checks:** `Privacy and secrets` (`52890505876`),
  `FAIR research software assessment` (`52890505959`), `Coverage`
  (`52890505913`), `CodeQL` (`52890505037`) — all `success`.
- **Local verification (2026-12-31, submodule initialized to `6e8f9a860bcdd6a2c423473c12e745200688c633`):**
  - `cargo fmt --all -- --check`, `cargo check --locked --workspace`,
    `cargo clippy --locked --workspace --all-targets -- -D warnings`, and
    `cargo test --locked --workspace`: **75 passed, 0 failed, 0 ignored**.
  - Python `unittest discover -s tests -v` (with `jsonschema==4.26.0`,
    `rfc3339-validator==0.1.4`, `six==1.17.0`, and E09 readers from
    `verification/outputs/requirements.txt`): **87 passed, 0 failed, 0 skipped**.
- **Source/API crosswalk:** reconciled against `main` @ `80ff286` in
  [migration.md](migration.md). Track 00 directory is archived at
  `conductor/archive/00-bibx-migration/`, preserving the immutable historical
  artifacts (`source-manifest.json`, `baseline-contracts.json.gz`,
  `baseline-capability-coverage.json`), with `tests/test_conductor_setup.py`
  and `tests/test_track00_migration.py` updated to verify the archived location.
  Scientific certification and beyond-frontier claims remain separate
  (`claimed_beyond_frontier: false`).

## Phase: Review Fixes
- [x] Task: Apply review suggestions 10f5b54
