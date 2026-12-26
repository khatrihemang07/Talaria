#!/usr/bin/env bash
# One-time creation of Talaria's locally generated signing identities. There is no Apple or
# Play account; these keep every build signed the same way, so updates stay the same app.
#
#   macOS   : keychain talaria-signing.keychain-db holding a self-signed "Talaria Dev" certificate.
#   Android : release keystore at ~/.talaria/release.keystore.
#
# Safe to re-run: nothing that already exists is replaced. A new Android key could never update
# an installed copy, so this script never re-creates one. Passwords live in your login keychain
# (talaria-*), are read back by scripts/signing-env.sh, and are never printed.
#
# Usage: ./scripts/setup-signing.sh
set -euo pipefail

APP_DIR="$HOME/.talaria"
CERT_NAME="Talaria Dev"
KEYCHAIN="$HOME/Library/Keychains/talaria-signing.keychain-db"
KEYCHAIN_SERVICE="talaria-signing-keychain"
KEYSTORE_PATH="$APP_DIR/release.keystore"
KEYSTORE_SERVICE="talaria-android-keystore"
KEY_ALIAS="talaria"

# keytool must come from the same JDK the Android build uses.
JDK="/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home"
if [ -d "$JDK" ]; then
  export JAVA_HOME="$JDK" PATH="$JDK/bin:$PATH"
fi

secret_get() { security find-generic-password -s "$1" -a "$USER" -w 2>/dev/null; }
# Without -U an existing item is never replaced.
secret_set() { security add-generic-password -s "$1" -a "$USER" -w "$2" -T /usr/bin/security; }
# The stored password for a service, creating one only if there is none.
secret_ensure() {
  local value
  if ! value="$(secret_get "$1")"; then
    value="$(openssl rand -base64 24)"
    secret_set "$1" "$value"
  fi
  printf '%s' "$value"
}

# The user's keychain search list, one path per element, spaces preserved.
read_search_list() {
  SEARCH_LIST=()
  local line
  while IFS= read -r line; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line#\"}"
    line="${line%\"}"
    if [ -n "$line" ]; then SEARCH_LIST+=("$line"); fi
  done < <(security list-keychains -d user)
}

echo "==> macOS: signing keychain"
read_search_list
BEFORE=("${SEARCH_LIST[@]}")
if [ -f "$KEYCHAIN" ]; then
  if ! KEYCHAIN_PASS="$(secret_get "$KEYCHAIN_SERVICE")"; then
    echo "    $KEYCHAIN exists but its password is not in your login keychain."
    echo "    Delete it yourself (security delete-keychain) and re-run to recreate."
    exit 1
  fi
  echo "    $KEYCHAIN already exists, keeping it"
  security unlock-keychain -p "$KEYCHAIN_PASS" "$KEYCHAIN"
else
  KEYCHAIN_PASS="$(secret_ensure "$KEYCHAIN_SERVICE")"
  security create-keychain -p "$KEYCHAIN_PASS" "$KEYCHAIN"
  security unlock-keychain -p "$KEYCHAIN_PASS" "$KEYCHAIN"
  security set-keychain-settings -u "$KEYCHAIN" # never auto-lock
  echo "    created $KEYCHAIN"
fi

# Put the list back exactly as it was, with ours appended if it was not already there.
# (create-keychain may have touched it.)
present=0
for k in "${BEFORE[@]}"; do
  if [ "$k" = "$KEYCHAIN" ]; then present=1; fi
done
if [ "$present" = 0 ]; then
  security list-keychains -d user -s "${BEFORE[@]}" "$KEYCHAIN"
  echo "    added to the keychain search list"
fi

echo "==> macOS: code-signing certificate"
if security find-certificate -c "$CERT_NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "    '$CERT_NAME' already present, keeping it"
else
  WORK_DIR="$(mktemp -d)"
  trap 'rm -rf "$WORK_DIR"' EXIT
  export P12_PASS="$KEYCHAIN_PASS"
  # Apple's LibreSSL: Homebrew OpenSSL 3 writes PKCS12 that `security import` rejects.
  /usr/bin/openssl req -x509 -newkey rsa:2048 \
    -keyout "$WORK_DIR/key.pem" -out "$WORK_DIR/cert.pem" \
    -days 3650 -nodes -subj "/CN=$CERT_NAME" \
    -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=codeSigning" 2>/dev/null
  /usr/bin/openssl pkcs12 -export -out "$WORK_DIR/cert.p12" \
    -inkey "$WORK_DIR/key.pem" -in "$WORK_DIR/cert.pem" -passout env:P12_PASS
  security import "$WORK_DIR/cert.p12" -P "$KEYCHAIN_PASS" -T /usr/bin/codesign -k "$KEYCHAIN" >/dev/null
  # Without this every codesign run asks for the keychain password.
  security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PASS" "$KEYCHAIN" >/dev/null
  unset P12_PASS
  echo "    '$CERT_NAME' installed (self-signed: listed by 'security find-identity -p codesigning' without -v)"
fi

echo "==> Android: release keystore"
command -v keytool >/dev/null || { echo "keytool not found: brew install openjdk@21"; exit 1; }
if [ -f "$KEYSTORE_PATH" ]; then
  echo "    $KEYSTORE_PATH already exists, not touching it"
  if ! secret_get "$KEYSTORE_SERVICE" >/dev/null; then
    echo "    WARNING: its password is not in your login keychain (service $KEYSTORE_SERVICE)."
    echo "    Add it yourself: security add-generic-password -s $KEYSTORE_SERVICE -a \"\$USER\" -w"
  fi
else
  mkdir -p "$APP_DIR"
  chmod 700 "$APP_DIR"
  # One password for store and key: PKCS12 keystores ignore a different key password.
  STORE_PASS="$(secret_ensure "$KEYSTORE_SERVICE")"
  export STORE_PASS
  keytool -genkeypair -keystore "$KEYSTORE_PATH" -alias "$KEY_ALIAS" \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass:env STORE_PASS -keypass:env STORE_PASS \
    -dname "CN=Talaria, OU=Dev, O=Talaria" >/dev/null 2>&1
  chmod 600 "$KEYSTORE_PATH"
  echo "    created $KEYSTORE_PATH"
  echo "    Its certificate fingerprint:"
  keytool -list -v -keystore "$KEYSTORE_PATH" -alias "$KEY_ALIAS" -storepass:env STORE_PASS \
    | grep -E "SHA-?256:" | sed 's/^[[:space:]]*/      /'
  unset STORE_PASS
  echo
  echo "    LOSE THIS KEYSTORE AND INSTALLED APPS CAN NEVER BE UPDATED, ONLY REINSTALLED."
  if [ -t 0 ]; then
    read -r -p "    Folder to copy a backup into (USB drive, cloud folder), Enter to skip: " BACKUP_DIR
    if [ -n "$BACKUP_DIR" ]; then
      mkdir -p "$BACKUP_DIR"
      cp -n "$KEYSTORE_PATH" "$BACKUP_DIR/talaria-release.keystore"
      echo "    copied to $BACKUP_DIR/talaria-release.keystore"
    fi
  else
    echo "    REMINDER: back up $KEYSTORE_PATH somewhere outside this Mac."
  fi
  echo "    Its password is in your login keychain. To copy it into a password manager:"
  echo "      security find-generic-password -s $KEYSTORE_SERVICE -a \"\$USER\" -w"
fi

echo "==> Done."
