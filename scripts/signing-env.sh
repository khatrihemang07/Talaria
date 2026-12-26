#!/usr/bin/env bash
# Prints `export` lines for the signing identities made by setup-signing.sh, for use as
#   eval "$(scripts/signing-env.sh mac|android)"
# Secrets come from the login keychain, never from disk. Fails if signing is not set up.
set -uo pipefail

KEYCHAIN="$HOME/Library/Keychains/talaria-signing.keychain-db"
KEYSTORE="$HOME/.talaria/release.keystore"

secret() { security find-generic-password -s "$1" -a "$USER" -w 2>/dev/null; }
missing() { echo "Signing is not set up: run make setup-signing." >&2; echo "exit 1"; exit 1; }

case "${1:-}" in
  mac)
    [ -f "$KEYCHAIN" ] && pass=$(secret talaria-signing-keychain) || missing
    security unlock-keychain -p "$pass" "$KEYCHAIN" 2>/dev/null || missing
    printf 'export APPLE_SIGNING_IDENTITY=%q\n' "Talaria Dev"
    ;;
  android)
    [ -f "$KEYSTORE" ] && pass=$(secret talaria-android-keystore) || missing
    printf 'export TALARIA_KEYSTORE_PATH=%q\n' "$KEYSTORE"
    printf 'export TALARIA_KEYSTORE_PASSWORD=%q\n' "$pass"
    printf 'export TALARIA_KEY_ALIAS=%q\n' "talaria"
    ;;
  *)
    echo "usage: signing-env.sh mac|android" >&2
    exit 2
    ;;
esac
