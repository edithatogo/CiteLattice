# Track 05 specification — Source-neutral cross-domain research objects

Provide a source-neutral, typed cross-domain graph engine in `citelattice-analysis::cross_domain` supporting all Track 05 object kinds (`publication`, `grant`, `patent`, `clinical_trial`, `policy_document`, `dataset`, `software`, `report`) with:

- Directed typed relations preserving original `source_field`, `source_revision`, and optional confidence (`None` preserved as unknown, never imputed; non-finite or out-of-`[0.0, 1.0]` values rejected).
- Bitemporal observation (`observed_at`) and optional `effective_date` timestamps (RFC3339), rejecting `FutureObservationLeakage` whenever `observed_at > as_of_cutoff` even if `effective_date <= as_of_cutoff`.
- Explicit 8-state negative-space coverage (`observed`, `unobserved`, `out_of_scope`, `unlicensed`, `unresolved`, `withheld`, `explicitly_absent`, `true_zero`).
- Unresolved relation endpoints preserved explicitly in sorted deduplicated output.
- Strict default-deny export rights propagation across `metadata`, `abstracts`, `full_text`, and `derived_links`.
- Deterministic canonical JSON SHA-256 summary digest (`digest_sha256`).

Licensed Dimensions API connectivity and data redistribution entitlements are explicitly outside this source-neutral engine.
