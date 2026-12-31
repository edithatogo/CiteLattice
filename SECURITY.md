# Security policy

## Supported versions

The default branch (`main`) is the active development baseline of `CiteLattice`. Include the affected commit SHA in any report so the maintainer can confirm its status.

## Reporting a vulnerability

Report suspected vulnerabilities privately via the repository **Security** tab (**Report a vulnerability**) on GitHub. Do **not** open a public issue with vulnerability details, proofs of concept, logs, or restricted bibliographic payloads.

If private reporting is unavailable, open an issue requesting a private contact route without including sensitive details.

## Security boundaries

- `unsafe_code = "forbid"` is enforced across the Rust workspace.
- Default-deny network, telemetry, remote LLM calls, and model downloads (`CL-009`).
- Errors intentionally exclude raw titles, abstracts, and restricted metadata.
- Dependency advisories are checked continuously via `deny.toml` and `rust-dependency-policy.yml`.
