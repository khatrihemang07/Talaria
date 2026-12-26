#!/usr/bin/env bash
# Fails if an APK's manifest registers any part of Google's telemetry uploader, which the QR
# scanner's library would add. Needs ANDROID_HOME.
set -uo pipefail
apk=$1
[ -f "$apk" ] || { echo "No such APK: $apk" >&2; exit 2; }
aapt=$(ls -d "${ANDROID_HOME:?}"/build-tools/*/aapt2 | tail -1)

manifest=$("$aapt" dump xmltree --file AndroidManifest.xml "$apk") || exit 2
# Something that is always there, so an unreadable manifest is not taken for a clean one.
grep -q "MainActivity" <<<"$manifest" || { echo "Could not read the manifest of $apk" >&2; exit 2; }
if grep -q "com.google.android.datatransport" <<<"$manifest"; then
  echo "$apk registers Google's telemetry uploader (see AndroidManifest.xml)." >&2
  exit 1
fi
