.PHONY: verify receipt profile

verify:
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	python3 -B -m unittest discover -s tests -v
	python3 -B -m unittest discover -s conductor/tracks/11-innovate-voiage -p test_protocol.py -v

receipt:
	python3 -B scripts/verify_harness.py --receipt /tmp/citelattice-verification-receipt.json

profile:
	cargo build --locked --release --bin citelattice-pipeline
	python3 -B scripts/profile_citelattice.py --size 1000 --runs 3 --output /tmp/citelattice-profile.json
