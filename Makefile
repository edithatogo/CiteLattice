.PHONY: verify

verify:
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	python3 -B -m unittest discover -s tests -v
