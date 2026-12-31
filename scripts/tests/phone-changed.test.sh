#!/usr/bin/env bash
# Tests of scripts/phone-changed.sh at its command line, in temporary repositories with a stub cargo.
set -uo pipefail

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/phone-changed.sh"
TMP="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$TMP"' EXIT
export HOME="$TMP/home" GIT_CONFIG_NOSYSTEM=1
mkdir -p "$HOME" "$TMP/bin"
export PATH="$TMP/bin:$PATH"
git config --global user.name Tester
git config --global user.email tester@example.invalid
git config --global init.defaultBranch main

# The phone app holds talaria-app and talaria-core; talaria-mail is the Mac's alone.
cat >"$TMP/bin/cargo" <<'EOF'
#!/bin/sh
[ -f "$PWD/.cargo-fails" ] && exit 101
echo "talaria-app v1.0.0 ($PWD/src-tauri)"
echo "serde v1.0.0"
echo "talaria-core v1.0.0 ($PWD/crates/talaria-core)"
echo "talaria-core v1.0.0 ($PWD/crates/talaria-core) (*)"
EOF
chmod +x "$TMP/bin/cargo"

put() { mkdir -p "$(dirname "$1")" && printf '%s\n' "$2" >"$1"; }

lock() { # <our version> <third-party version>
  cat <<EOF
[[package]]
name = "serde"
version = "$2"
source = "registry+https://example.invalid/index"

[[package]]
name = "talaria-app"
version = "$1"

[[package]]
name = "talaria-core"
version = "$1"
EOF
}
conf() { printf '{\n  "productName": "Talaria",\n  "version": "%s",\n  "identifier": "%s"\n}\n' "$1" "$2"; }
toml() { printf '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "%s"\nedition = "2024"\n\n[workspace.dependencies]\nserde = { version = "%s" }\n' "$1" "$2"; }

REPO="$TMP/repo"
git init -q "$REPO"
cd "$REPO" || exit 1
toml 1.0.0 1.0 >Cargo.toml
lock 1.0.0 1.0.0 >Cargo.lock
mkdir -p src-tauri ui
conf 1.0.0 a >src-tauri/tauri.conf.json
conf 1.0.0 a >ui/package.json
put ui/src/app.ts a
put crates/talaria-core/src/lib.rs a
put crates/modules/mail/src/lib.rs a
put Makefile a
git add -A && git commit -qm base && git tag base

FAILED=0
COUNT=0
# check <name> <wanted output, as a pattern> <wanted status> [command that changes the repo]
check() {
  local name=$1 want=$2 status=$3 out got
  shift 3
  git reset -q --hard base && git clean -qfd
  "$@"
  git add -A && git commit -qm "$name" --allow-empty
  out=$("$SCRIPT" base 2>/dev/null)
  got=$?
  COUNT=$((COUNT + 1))
  # shellcheck disable=SC2254
  case "$out" in
    $want) [ "$got" = "$status" ] && return 0 ;;
  esac
  echo "FAIL $name: status $got, output: $out"
  FAILED=$((FAILED + 1))
}

versions() { toml 1.0.1 1.0 >Cargo.toml; lock 1.0.1 1.0.0 >Cargo.lock; conf 1.0.1 a >src-tauri/tauri.conf.json; conf 1.0.1 a >ui/package.json; }
mac_fix() { versions; put crates/modules/mail/src/lib.rs b; put docs/x.md b; }

check "nothing changed" "no" 0 true
check "only our version" "no" 0 versions
check "a Mac-only crate with a version bump" "no" 0 mac_fix
check "interface" "yes: *ui/src/app.ts*" 0 put ui/src/app.ts b
check "interface test" "no" 0 put ui/src/app.test.ts b
check "interface test helpers" "no" 0 put ui/src/test/setup.ts b
check "src-tauri" "yes: *src-tauri*" 0 put src-tauri/src/lib.rs b
check "src-tauri tests" "yes: *" 0 put src-tauri/tests/a.rs b
check "configuration besides the version" "yes: *tauri.conf.json*" 0 eval 'conf 1.0.1 b >src-tauri/tauri.conf.json'
check "package.json besides the version" "yes: *ui/package.json*" 0 eval 'conf 1.0.1 b >ui/package.json'
check "a dependency in Cargo.toml" "yes: *Cargo.toml*" 0 eval 'toml 1.0.1 2.0 >Cargo.toml'
check "a third-party version in Cargo.lock" "yes: *Cargo.lock*" 0 eval 'lock 1.0.1 1.0.1 >Cargo.lock'
check "toolchain" "yes: *" 0 put rust-toolchain.toml b
check "cargo configuration" "yes: *" 0 put .cargo/config.toml b
check "Makefile" "yes: *Makefile*" 0 put Makefile b
check "a build script" "yes: *" 0 put scripts/with-env.sh b
check "an unknown script" "yes: *" 0 put scripts/new-step.sh b
check "the release scripts" "no" 0 eval 'put scripts/release.sh b; put scripts/trim.py b; put scripts/verify.sh b; put scripts/tests/a.sh b'
check "a phone crate" "yes: *talaria-core*" 0 put crates/talaria-core/src/lib.rs b
check "a phone crate's tests" "no" 0 put crates/talaria-core/tests/a.rs b
check "a deleted file of a phone crate" "yes: *" 0 rm crates/talaria-core/src/lib.rs
check "cargo cannot say" "" 2 eval 'put crates/talaria-core/src/lib.rs b; put .cargo-fails x'

COUNT=$((COUNT + 3))
"$SCRIPT" no-such-ref >/dev/null 2>&1
[ $? = 2 ] || { echo "FAIL an unknown ref"; FAILED=$((FAILED + 1)); }
"$SCRIPT" >/dev/null 2>&1
[ $? = 2 ] || { echo "FAIL no argument"; FAILED=$((FAILED + 1)); }
git reset -q --hard base && git clean -qfd
put ui/src/app.ts b && git commit -qam later && git tag later && git reset -q --hard base
[ "$("$SCRIPT" base later)" = "yes: ui/src/app.ts changed" ] || { echo "FAIL a given to-ref"; FAILED=$((FAILED + 1)); }

echo "phone-changed: $COUNT tests, $FAILED failed"
[ "$FAILED" = 0 ]
