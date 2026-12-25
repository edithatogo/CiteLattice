---
title: Source-only merge-conflict observer adoption
date: 2026-12-02
status: pending-native-acceptance
---

# Source-only merge-conflict observer adoption

## Scope and source

This task applies to edithatogo/CiteLattice, default branch main, starting from:

- Commit: `c1654c5c0453e03fde38aabdfbf8fedc2e4a5a84`
- Tree: `f8cc6874e6ea962547446b5eee375e48a6fd278b`

This scoped Conductor maintenance task adds the already-qualified central observer. Canonical CSL-JSON,
scientific methods, source/rights receipts, optional backends and analytical/export contracts remain
unchanged. It does not execute models, acquire scholarly datasets or promote scientific fidelity, live
producer compatibility or restricted-data rights. The active Track 12 and existing migration/dependency
ownership remain separate.

## Acceptance contract

The caller selects edithatogo/repository-standards at the same exact revision in its reusable workflow
reference and standards_revision input:

`815472862ddc38564816363f1d7d98a9a83306dd`

The reviewed shared workflow has Git blob 8f05c4e0f48445c1c45da0027a9f3541a2dd49f2. It runs at most two
bounded public proposals in 12 minutes, checks out only the fixed central source without persisted
credentials, and grants contents: read and pull-requests: read. The caller has one reusable job, no local
steps/checkout and no inherited secrets. It grants no repository write, PR publication, merge, model execution
or consumer acceptance authority.

PR changes, default-branch pushes, eligible workflow wake-ups, daily checks and manual invocation request
reconciliation. The three reconciliation workflow names are excluded from self-triggering. Serial concurrency
may coalesce pending events; it does not promise one run per event.

## Ownership and validation

Complete current open-PR file inventories were inspected. None owns either prepared path. Their source heads
are:

- PR #37: `545d55478971760b2b02cbc1f622ed31c8eeff16`
- PR #36: `490f381a4f861b4e7e087214a2d0050144e20e07`
- PR #35: `02e5de84b251afb83d876720cde5efcfae689329`
- PR #33: `b02d327f6c4093e80dbae0111fac2148d2c3b5a3`
- PR #31: `c85ec2ef385b0bf1289e12d3f2d311491a29929e`
- PR #30: `a6e13f3ac76c25c592a776d5adc775fb6735e58f`
- PR #29: `05088a95c9f5437eea2164eefd100c3ee3879ff2`
- PR #28: `9f0d6fa59d6e574fdfe976fda9bd39df5c3f4dda`
- PR #27: `19496d4755693f3cba681a3d7f91a8d4dffcb22a`
- PR #25: `b960b30c2934d67eca55993b28367c0bbc861fe6`
- PR #24: `ff7a3d63a735e4d26c18472dc9f737fa3d2bd123`
- PR #22: `1a712e18faf8644b9107a0174a290ea900879f9f`
- PR #19: `73bb6950e1cce3becc8a03709e9674590307ea5f`
- PR #9: `84227bcc0137b6c05fc1ad4f35f65f1135bf4e6f`

Preparation reconstructed the exact changed Git ancestor trees from complete nonrecursive tree metadata,
retaining unchanged object identities. The source view is explicitly partial. Actual
canonical-caller/shared-source validation, actionlint 1.7.12 and offline/pedantic Zizmor 1.31.1 passed. The
same immutable P8 source retains the previously exercised 16 negative controls covering pins, permissions,
execution, secrets, checkout, deadlines and event boundaries. Prepared files passed the unchanged pinned
Gitleaks 8.30.1 staged scanner; repository ignore files and inline allowances cannot waive that check. This is
not full-history privacy or native application-suite qualification.

The existing Contracts and Rust core workflow remains the native acceptance gate: Python unittest discovery,
cargo fmt/check/clippy/test. Rust is unavailable in this local environment; those application/contract suites
were not run here. Static caller validation does not substitute for them. Existing native privacy/security and
proposed-head requirements remain required.

## Plan and remaining gates

- [~] Prepare the caller and exact source evidence for native acceptance.
- [ ] Refresh default heads and complete open-PR ownership before publication.
- [ ] Pass applicable native checks and integrate through the normal repository process.
- [ ] Verify a receiving-default-branch observer run before claiming deployment.

Rollback removes the caller. No product release, upstream transfer, local-computer installation, data
publication or additional authority is implied.

## Reviewed source context

- `README.md`
- `conductor/index.md`
- `conductor/requirements.md`
- `conductor/tracks.md`
- `docs/versioning.md`
- `Cargo.toml`
- `.github/pull_request_template.md`
- `.github/workflows/contracts.yml`
- `conductor/design.md`
- `conductor/tracks/12-scientific-evaluation/plan.md`
- `.github/workflows/privacy-secrets.yml`
- `AGENTS.md`
