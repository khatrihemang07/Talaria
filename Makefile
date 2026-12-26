# Talaria tasks. Every build runs with CARGO_BUILD_JOBS=2 (8 GB dev machine) through
# scripts/with-env.sh, which kills the whole child process tree on exit or Ctrl-C.

SHELL := /bin/bash
.DEFAULT_GOAL := help
RUN := ./scripts/with-env.sh
# The dev server is behind a feature so the apps never build it.
FEATURES := --features talaria-sandbox/serve
# pnpm runs only once the interface project exists.
UI = if [ -f ui/package.json ]; then $(RUN) pnpm -C ui $(1); fi

.PHONY: help test test-rust test-ui lint lint-rust lint-ui fmt bindings serve check-android trim

help: ## Show this help
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  \033[1m%-14s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

test: test-rust test-ui ## Rust and interface tests

test-rust: ## Rust tests
	$(RUN) cargo test --workspace $(FEATURES)

test-ui: ## Interface tests
	$(call UI,test)

lint: lint-rust lint-ui ## clippy, rustfmt and the interface checks

lint-rust: ## clippy -D warnings and rustfmt check
	$(RUN) cargo clippy --workspace --all-targets $(FEATURES) -- -D warnings
	$(RUN) cargo fmt --all --check

lint-ui: ## Interface lint and type check
	$(call UI,lint)
	$(call UI,check)

fmt: ## Format Rust code
	$(RUN) cargo fmt --all

bindings: ## Regenerate the TypeScript from the Rust types
	$(RUN) cargo test --workspace $(FEATURES) --test bindings regenerate_bindings -- --ignored

serve: ## Sandbox dev server on 127.0.0.1:47832 (ARGS="--port N --data-dir D --reset")
	$(RUN) cargo run -p talaria-sandbox --features serve --bin serve -- $(ARGS)

check-android: ## Check the Rust crates compile for Android
	$(RUN) cargo check --target aarch64-linux-android -p talaria-core -p talaria-sandbox

trim: ## Free disk, keeping compiled dependencies
	@rm -rf target/*/incremental target/*/*/incremental target/doc target/*/doc; du -sh target 2>/dev/null || true
