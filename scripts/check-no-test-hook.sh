#!/usr/bin/env bash
# Fails if an APK holds the Sandbox's way of pairing without a camera. Run on the real app's APK.
set -uo pipefail
apk=$1
[ -f "$apk" ] || { echo "No such APK: $apk" >&2; exit 2; }

# grep reads all of it (no -q), so unzip is never cut off and pipefail stays meaningful.
holds() { unzip -p "$apk" "$1" | grep -a "$2" >/dev/null; }

for part in 'classes*.dex' 'lib/arm64-v8a/libtalaria_lib.so'; do
  unzip -l "$apk" "$part" >/dev/null || { echo "$apk has no $part" >&2; exit 2; }
done
if holds 'classes*.dex' talaria_pair || holds 'classes*.dex' nativeSandboxPair ||
  holds 'lib/arm64-v8a/libtalaria_lib.so' nativeSandboxPair; then
  echo "$apk holds the Sandbox's pairing hook. It must not be released." >&2
  exit 1
fi
