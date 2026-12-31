# Talaria tasks. Builds and tests run through scripts/with-env.sh, which lets one heavy step run at
# a time on the whole Mac (docs/building.md) and kills the child process tree on exit or Ctrl-C.

SHELL := /bin/bash
.DEFAULT_GOAL := help
RUN := ./scripts/with-env.sh
# The dev server is behind a feature so the apps never build it.
FEATURES := --features talaria-sandbox/serve
# pnpm runs only once the interface project exists.
UI = if [ -f ui/package.json ]; then $(RUN) pnpm -C ui $(1); fi
# The statement reader, run without leaving caches in the source that the app bundles.
READER := PYTHONDONTWRITEBYTECODE=1 $(RUN) uv --directory helpers/statement-reader run --frozen

.PHONY: help verify release test-scripts test test-rust test-ui test-reader check-private test-browser lint lint-rust lint-ui fmt bindings serve check-android trim

help: ## Show this help
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  \033[1m%-14s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

verify: ## Every check, in the fastest safe order: run this before merging
	@$(RUN) ./scripts/verify.sh

release: ## Build, install and publish, in the main folder after merging (NOTES=file, DRY_RUN=1, PHONE=1)
	@./scripts/release.sh "$(NOTES)"

test-scripts: ## Tests of the scripts themselves: the release's, the longest, beside the others
	@bash scripts/tests/release.test.sh & release=$$!; status=0; \
	for t in $(filter-out %/release.test.sh,$(wildcard scripts/tests/*.test.sh)); do bash "$$t" || status=1; done; \
	for t in $(wildcard scripts/tests/*_test.py); do PYTHONDONTWRITEBYTECODE=1 python3 "$$t" || status=1; done; \
	wait $$release || status=1; exit $$status

test: test-rust test-ui $(if $(shell command -v uv),test-reader) ## Rust, interface and (with uv) reader tests

test-rust: ## Rust tests
	$(RUN) cargo test --workspace $(FEATURES)

test-ui: ## Interface tests
	$(call UI,test)

test-reader: ## Statement reader tests and lint (needs uv)
	$(READER) pytest -p no:cacheprovider
	$(READER) ruff check --no-cache .

check-private: ## Look for private identifiers (TALARIA_PRIVATE_STATEMENTS holds denylist.txt)
	@./scripts/check-private-leaks.sh

# TALARIA_REAL_AI=1 also runs whole sessions with the installed claude, which cost money;
# TALARIA_TRANSCRIPTS=<folder> keeps what they said. TALARIA_TEST_WINDOW=left,top places the window.
test-browser: ## Auto Apply against its practice pages, in ego-browser
	$(RUN) cargo test -p talaria-apply -- --ignored --test-threads=1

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
	$(RUN) cargo test -p talaria-core -p talaria-sandbox $(FEATURES) --test bindings regenerate_bindings -- --ignored

serve: ## Sandbox dev server on 127.0.0.1:47832 (ARGS="--port N --data-dir D --reset")
	$(RUN) cargo run -p talaria-sandbox --features serve --bin serve -- $(ARGS)

check-android: ## Check the Rust crates compile for Android
	@set -e; $(ANDROID_ENV); ndk="$$NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin"; \
	export CC_aarch64_linux_android="$$ndk/aarch64-linux-android24-clang" AR_aarch64_linux_android="$$ndk/llvm-ar"; \
	$(RUN) cargo check --target aarch64-linux-android -p talaria-core -p talaria-ai -p talaria-link -p talaria-mail -p talaria-money -p talaria-sandbox

trim: ## Delete old builds of our own crates, keeping compiled dependencies (YES=1 deletes)
	@$(RUN) python3 -I scripts/trim.py $(if $(YES),--yes)

# --- The apps (src-tauri). Android needs the git-ignored .env.local (ANDROID_HOME, NDK_HOME, JAVA_HOME).

SANDBOX_CONF := --config src-tauri/tauri.sandbox.conf.json
APK_OUT := target/apk
APKS := src-tauri/gen/android/app/build/outputs/apk
MAC_SIGN := set -e; env="$$(./scripts/signing-env.sh mac)"; eval "$$env"
# Tauri passes a build's options (features, configuration) through one file in the temporary folder,
# named only after the app. Two Android builds at once in different worktrees would take each
# other's: a release could be built as the Sandbox. So each worktree has a temporary folder of its own.
ANDROID_TMP := $(CURDIR)/target/android-tmp
ANDROID_ENV := set -a; . ./.env.local; set +a; mkdir -p "$(ANDROID_TMP)"; export TMPDIR="$(ANDROID_TMP)"

.PHONY: dev sandbox build build-sandbox android android-sandbox test-android android-install-sandbox setup-signing icons

dev: ## Run the Mac app with hot reload (real data)
	$(RUN) cargo tauri dev

sandbox: ## Debug Sandbox .app, signed (target/debug/bundle/macos)
	@$(MAC_SIGN); $(RUN) cargo tauri build --debug --bundles app $(SANDBOX_CONF)

build: ## Signed Mac release .app and .dmg (CI=true if the DMG layout step fails)
	@$(call UI,check:production)
	@$(MAC_SIGN); $(RUN) cargo tauri build

build-sandbox: ## Signed Mac release Sandbox .app and .dmg
	@$(MAC_SIGN); $(RUN) cargo tauri build $(SANDBOX_CONF)

android: ## Signed arm64 release APK (build only)
	@$(call UI,check:production)
	@set -e; $(ANDROID_ENV); unset TALARIA_ANDROID_SANDBOX; env="$$(./scripts/signing-env.sh android)"; eval "$$env"; \
	$(RUN) cargo tauri android build --target aarch64 --apk; \
	./scripts/check-no-test-hook.sh $(APKS)/universal/release/app-universal-release.apk; \
	./scripts/check-no-telemetry.sh $(APKS)/universal/release/app-universal-release.apk; \
	mkdir -p $(APK_OUT); cp $(APKS)/universal/release/app-universal-release.apk $(APK_OUT)/Talaria-android-arm64.apk; \
	echo "Built $(APK_OUT)/Talaria-android-arm64.apk"

android-sandbox: ## Debug Sandbox APK (build only)
	@set -e; $(ANDROID_ENV); export TALARIA_ANDROID_SANDBOX=1; \
	$(RUN) cargo tauri android build --debug --target aarch64 --apk --features sandbox \
		--config src-tauri/tauri.sandbox-android.conf.json; \
	./scripts/check-no-telemetry.sh $(APKS)/universal/debug/app-universal-debug.apk; \
	mkdir -p $(APK_OUT); cp $(APKS)/universal/debug/app-universal-debug.apk $(APK_OUT)/Talaria-Sandbox-android-arm64-debug.apk; \
	echo "Built $(APK_OUT)/Talaria-Sandbox-android-arm64-debug.apk"

test-android: ## Kotlin unit tests (needs one Android build first, for the generated Gradle files)
	@set -e; $(ANDROID_ENV); export TALARIA_ANDROID_SANDBOX=1; \
	$(RUN) ./src-tauri/gen/android/gradlew -p src-tauri/gen/android :app:testUniversalDebugUnitTest

android-install-sandbox: ## Install the Sandbox APK on the connected phone (updates only the Sandbox)
	$(RUN) adb install -r $(APK_OUT)/Talaria-Sandbox-android-arm64-debug.apk

setup-signing: ## Create the signing certificate and Android keystore (safe to re-run)
	@./scripts/setup-signing.sh

icons: ## Regenerate every icon from src-tauri/icons/source
	@./scripts/make-icons.sh
