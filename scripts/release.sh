#!/usr/bin/env bash
# Releases Talaria from the main folder, once the pull request with the version bump is merged.
#   make release NOTES=<file>     or     scripts/release.sh <notes-file>
#   DRY_RUN=1   build and check signatures, then stop: nothing installed, tagged or published
#   PHONE=1     build the phone app even if nothing in it changed
# Safe to run again after a failure: it carries on from target/release-out/<version>/state.
# See docs/releasing.md.
#
# For the tests: TALARIA_APP, TALARIA_DATA_DIR, TALARIA_BACKUPS, TALARIA_WAIT_SECONDS,
# TALARIA_POLL_SECONDS and TALARIA_QUIT_SECONDS.
set -euo pipefail

# In braces, so that bash reads all of it before it runs any: a pull may change this file
# while it waits.
{
usage() { sed -n '2,7s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; }
die() {
  echo "release: $*" >&2
  exit 1
}

case "${1:-}" in
  -h | --help) usage && exit 0 ;;
  "") usage >&2 && exit 2 ;;
esac
[ -s "$1" ] || die "the notes file is missing or empty: $1"
NOTES="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$ROOT"
APP=${TALARIA_APP:-/Applications/Talaria.app}
ASIDE="$APP.before-update"
TRASH="$APP.old-to-delete"
DATA=${TALARIA_DATA_DIR:-$HOME/Library/Application Support/com.hemang.talaria}
BACKUPS=${TALARIA_BACKUPS:-$HOME/.talaria}
WAIT_SECONDS=${TALARIA_WAIT_SECONDS:-900}
POLL_SECONDS=${TALARIA_POLL_SECONDS:-5}
QUIT_SECONDS=${TALARIA_QUIT_SECONDS:-30}
ID=com.hemang.talaria
MAC_APP_OUT=target/release/bundle/macos/Talaria.app
APK_BUILT=target/apk/Talaria-android-arm64.apk

# --- Small helpers

json() { /usr/bin/python3 -I -c "import json,sys; d=json.load(sys.stdin); $1"; }
file_version() { json 'print(d["version"])' <"$1"; }
app_version() { /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$1/Contents/Info.plist" 2>/dev/null; }
newer() { # <a> <b>: a is a later version than b
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)" = "$1" ]
}

# What has been done for a version, so that a second run carries on.
state_get() { # <key> [version]
  sed -n "s/^$1 //p" "target/release-out/${2:-$VERSION}/state" 2>/dev/null | tail -n 1 || true
}
state_set() { # <key> <value>
  mkdir -p "$OUT"
  echo "$1 $2" >>"$OUT/state"
}

android_tool() { # <name> <path under ANDROID_HOME>
  command -v "$1" 2>/dev/null && return 0
  local home
  home=$(set -a && [ -f ./.env.local ] && . ./.env.local >/dev/null 2>&1; printf %s "${ANDROID_HOME:-}")
  [ -x "$home/$2" ] || die "$1 was not found; set ANDROID_HOME in .env.local"
  printf '%s\n' "$home/$2"
}

certificate() { # <apk>: the SHA-256 of the certificate that signed it, after verifying it
  local out
  # apksigner needs the JAVA_HOME of .env.local.
  out=$(set -a && { [ ! -f ./.env.local ] || . ./.env.local; } && "$APKSIGNER" verify --print-certs "$1") || return 1
  printf '%s\n' "$out" | sed -n 's/.*certificate SHA-256 digest: *//p' | head -n 1 | grep .
}

# The SHA-256 of an app's program: two builds can carry the same version number.
program_of() { # <app>
  local name
  name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$1/Contents/Info.plist" 2>/dev/null) || return 1
  [ -f "$1/Contents/MacOS/$name" ] || return 1
  shasum -a 256 "$1/Contents/MacOS/$name" | awk '{ print $1 }'
}

record_installed() {
  echo "$VERSION $(program_of "$APP")" >"$BACKUPS/installed"
}

detach_release() {
  [ -n "$MOUNT" ] || return 0
  hdiutil detach "$MOUNT" >/dev/null 2>&1 || hdiutil detach -force "$MOUNT" >/dev/null 2>&1 || true
  rm -f "$DOWNLOAD"/*.dmg
  rmdir "$MOUNT" "$DOWNLOAD" 2>/dev/null || true
  MOUNT=""
}

# Sets RELEASED to the SHA-256 of the program in a release's disk image.
released_program() { # <version>
  local name=Talaria-$1-macos-aarch64.dmg
  DOWNLOAD=$(mktemp -d)
  gh release download "v$1" --pattern "$name" --dir "$DOWNLOAD" || die "cannot download $name to compare the installed app with"
  MOUNT=$DOWNLOAD/mount
  mkdir "$MOUNT"
  hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$MOUNT" "$DOWNLOAD/$name" >/dev/null ||
    die "cannot open $name to compare the installed app with"
  RELEASED=$(program_of "$MOUNT/Talaria.app") || RELEASED=""
  detach_release
  [ -n "$RELEASED" ] || die "there is no program in $name"
}

# Untracked files where the apps are built from would be built in, and the apps are public.
no_untracked_inputs() {
  local found
  found=$(git ls-files --others --exclude-standard -- src-tauri crates helpers ui \
    ':(exclude)ui/node_modules' ':(exclude)ui/dist') || die "cannot list the untracked files"
  [ -z "$found" ] ||
    die "untracked files would get into the app. Remove, commit or ignore them:"$'\n'"$found"
}

# What is built, and tagged, is COMMIT and nothing else.
same_source() {
  [ "$(git rev-parse HEAD)" = "$COMMIT" ] ||
    die "HEAD moved from ${COMMIT:0:9} during the release. Run again once main is settled."
  [ -z "$(git status --porcelain --untracked-files=no)" ] ||
    die "tracked files changed during the release. Undo the change and run again."
  no_untracked_inputs
}

must_build_from_commit() { # <what>
  [ "$(git rev-parse HEAD)" = "$COMMIT" ] ||
    die "$1 cannot be built again: HEAD is not ${COMMIT:0:9}, which $VERSION is made from. Bump the version, merge, and release that; to install $VERSION itself, take the disk image from its release."
}

whole() { app_version "$1" >/dev/null && codesign --verify --deep --strict "$1" >/dev/null 2>&1; }

# The commit a tag stands for, here and on GitHub; nothing when there is none.
local_tag() { git rev-parse -q --verify "refs/tags/$1^{commit}" || true; }
remote_tag() {
  local found
  found=$(git ls-remote --tags origin "refs/tags/$1" "refs/tags/$1^{}") || die "cannot list the tags on GitHub"
  printf '%s\n' "$found" | awk '/\^\{\}$/ { peeled = $1 } NF { first = $1 } END { print peeled ? peeled : first }'
}

# The release of a tag as JSON; nothing when there is none.
release_of() {
  local out err
  err=$(mktemp)
  if out=$(gh release view "$1" --json tagName,assets,isDraft 2>"$err"); then
    printf '%s\n' "$out"
  elif ! grep -qi 'not found' "$err"; then
    cat "$err" >&2
    rm -f "$err"
    die "cannot ask GitHub about $1"
  fi
  rm -f "$err"
}

# --- 1. Checks

preflight() {
  local git_dir common head latest_json left here there tagged
  git_dir=$(cd "$(git rev-parse --git-dir)" && pwd -P)
  common=$(cd "$(git rev-parse --git-common-dir)" && pwd -P)
  [ "$git_dir" = "$common" ] || die "this is a worktree; release from the main folder"
  [ "$(git branch --show-current)" = main ] || die "not on branch main"
  [ -z "$(git status --porcelain --untracked-files=no)" ] || die "tracked files are changed"
  no_untracked_inputs
  git fetch --quiet --tags origin main || die "git fetch failed"
  head=$(git rev-parse HEAD)
  [ "$head" = "$(git rev-parse refs/remotes/origin/main)" ] || die "HEAD is not origin/main"

  VERSION=$(file_version src-tauri/tauri.conf.json)
  [ "$VERSION" = "$(file_version ui/package.json)" ] ||
    die "the version differs between src-tauri/tauri.conf.json and ui/package.json"
  printf '%s\n' "$VERSION" | grep -qxE '[0-9]+\.[0-9]+\.[0-9]+' || die "not a version: $VERSION"
  OUT=target/release-out/$VERSION
  TAG=v$VERSION

  latest_json=$(gh release view --json tagName,assets,isDraft) || die "cannot read the last release from GitHub"
  LATEST=$(printf '%s\n' "$latest_json" | json 'print(d["tagName"].lstrip("v"))')

  [ "$(state_get done)" = 1 ] && [ "$LATEST" = "$VERSION" ] &&
    die "$TAG is already released. There is nothing to do; a new release needs a newer version."

  here=$(local_tag "$TAG")
  there=$(remote_tag "$TAG")
  RESUME=0
  COMMIT=$(state_get commit)
  if [ -n "$COMMIT" ]; then
    if [ "$COMMIT" = "$head" ] || [ "$LATEST" = "$VERSION" ]; then
      RESUME=1
    elif [ -n "$(state_get mac_installing)$here$there" ]; then
      die "$VERSION was begun from commit ${COMMIT:0:9} (installed or tagged) but not published, and main has moved. Bump the version, merge, and run again."
    else
      rm -rf "target/release-out/$VERSION"
    fi
  fi

  if [ "$RESUME" = 1 ]; then
    LAST=$(state_get last)
    [ "$LATEST" = "$LAST" ] || [ "$LATEST" = "$VERSION" ] ||
      die "$LATEST was released since $VERSION was begun. Bump the version, merge, and run again."
    echo "Carrying on with $VERSION."
  else
    COMMIT=$head
    LAST=$LATEST
    newer "$VERSION" "$LAST" || die "$VERSION is not newer than the last release, $LAST"
    [ -z "$here" ] || die "the tag $TAG already exists here"
    [ -z "$there" ] || die "the tag $TAG already exists on GitHub"
  fi
  for tagged in "$here" "$there"; do
    [ -z "$tagged" ] || [ "$tagged" = "$COMMIT" ] || die "the tag $TAG is on another commit"
  done

  if [ -e "$ASIDE" ] || [ -e "$TRASH" ]; then
    if whole "$APP"; then
      rm -rf "$ASIDE" "$TRASH"
      echo "Removed the old app that an earlier install left behind."
    elif [ -e "$ASIDE" ]; then
      die "an earlier install was cut off. Put the old app back, then run again: rm -rf '$APP' && mv '$ASIDE' '$APP'"
    else
      die "$APP is not whole. Install it again from its release, or from $BACKUPS, then run again."
    fi
  fi
  INSTALLED=$(app_version "$APP") || die "cannot read the version of $APP"
  left=$(cat "$BACKUPS/left-behind" 2>/dev/null || true)
  if [ "$INSTALLED" = "$LAST" ]; then
    :
  elif [ "$INSTALLED" = "$VERSION" ] && [ -n "$(state_get mac_installing)" ]; then
    :
  elif [ "$left" = "$INSTALLED $LAST" ]; then
    echo "$INSTALLED is still installed: $LAST was published while the app was in use."
  elif [ -n "$(state_get mac_installing "$INSTALLED")" ] && newer "$INSTALLED" "$LAST"; then
    echo "$INSTALLED, installed by an earlier run, was never published."
  else
    die "$APP is $INSTALLED, not the last release, $LAST. Another session may have installed an unmerged build."
  fi

  # The same number does not make it the same app.
  local recorded expected
  INSTALLED_PROGRAM=$(program_of "$APP") || die "cannot read the program of $APP"
  recorded=$(cat "$BACKUPS/installed" 2>/dev/null || true)
  if [ "${recorded%% *}" = "$INSTALLED" ]; then
    expected=${recorded#* }
  elif [ "$INSTALLED" = "$VERSION" ]; then
    expected=$(program_of "$OUT/Talaria.app") || die "there is nothing to compare the installed $VERSION with"
  else
    released_program "$INSTALLED"
    expected=$RELEASED
  fi
  [ "$INSTALLED_PROGRAM" = "$expected" ] ||
    die "$APP says $INSTALLED but is not the program of the $INSTALLED that was released or installed by this script. Another session may have installed an unmerged build. Once you know it can go, install $INSTALLED from its release, delete $BACKUPS/installed and run again."

  local free
  free=$(df -Pk "$ROOT" | awk 'NR == 2 { print $4 }')
  if [ "$free" -lt $((15 * 1024 * 1024)) ]; then
    echo "WARNING: only $((free / 1024 / 1024)) GB free. 'make trim YES=1' frees some."
  fi
  [ "$RESUME" = 1 ] || {
    state_set commit "$COMMIT"
    state_set last "$LAST"
  }
  echo "Releasing $VERSION after $LAST."
}

# --- 2. The phone

phone_decision() {
  local answer asset
  APKSIGNER=$(android_tool apksigner build-tools/36.0.0/apksigner)
  LAST_JSON=$(release_of "v$LAST")
  [ -n "$LAST_JSON" ] || die "there is no release v$LAST"
  asset=$(printf '%s\n' "$LAST_JSON" | json '
import re
print(next((a["name"] for a in d["assets"] if re.fullmatch(r"Talaria-\d+\.\d+\.\d+-android-arm64\.apk", a["name"])), ""))')
  [ -n "$asset" ] || die "the release v$LAST has no APK to compare the signature with"
  LAST_APK=$asset
  APK_VERSION=${LAST_APK#Talaria-}
  APK_VERSION=${APK_VERSION%-android-arm64.apk}

  PHONE_BUILD=$(state_get phone)
  if [ "${PHONE:-}" = 1 ]; then
    [ "$(git rev-parse HEAD)" = "$COMMIT" ] ||
      die "PHONE=1 cannot build: HEAD is not ${COMMIT:0:9}, which $VERSION is made from. Run without PHONE=1; for a new phone app, bump the version and release again."
    PHONE_BUILD=build
    echo "PHONE=1: the phone app is built."
  elif [ -z "$PHONE_BUILD" ]; then
    if answer=$(./scripts/phone-changed.sh "v$APK_VERSION" "$COMMIT"); then
      echo "Changed since the phone app $APK_VERSION? $answer"
      case "$answer" in no) PHONE_BUILD=skip ;; *) PHONE_BUILD=build ;; esac
    else
      echo "Cannot tell what changed since $APK_VERSION, so the phone app is built."
      PHONE_BUILD=build
    fi
  else
    echo "Decided before: $PHONE_BUILD."
  fi
  state_set phone "$PHONE_BUILD"
  DMG=$OUT/Talaria-$VERSION-macos-aarch64.dmg
  if [ "$PHONE_BUILD" = build ]; then
    APK=$OUT/Talaria-$VERSION-android-arm64.apk
  else
    APK=$OUT/$LAST_APK
  fi
}

# --- 3. Build. Later builds overwrite these files, so they are copied at once.

build() {
  mkdir -p "$OUT"
  if [ "$(state_get built_mac)" = 1 ] && [ -f "$DMG" ] && [ -d "$OUT/Talaria.app" ]; then
    echo "The Mac app is built already."
  else
    local dmg=target/release/bundle/dmg/Talaria_${VERSION}_aarch64.dmg
    must_build_from_commit "the Mac app"
    rm -f "$dmg"
    CI=true make build
    same_source
    rm -rf "$OUT/Talaria.app"
    ditto "$MAC_APP_OUT" "$OUT/Talaria.app"
    cp "$dmg" "$DMG"
    state_set built_mac 1
  fi

  rm -rf "$OUT/last"
  mkdir -p "$OUT/last"
  gh release download "v$LAST" --pattern "$LAST_APK" --dir "$OUT/last"

  if [ "$PHONE_BUILD" = skip ]; then
    cp "$OUT/last/$LAST_APK" "$APK"
  elif [ "$(state_get built_apk)" = 1 ] && [ -f "$APK" ]; then
    echo "The phone app is built already."
  else
    must_build_from_commit "the phone app"
    rm -f "$APK_BUILT"
    make android
    same_source
    cp "$APK_BUILT" "$APK"
    state_set built_apk 1
  fi
}

# --- 4. Signatures

signatures() {
  local signed last_certificate this_certificate digest
  codesign --verify --deep --strict "$OUT/Talaria.app" || die "the app's signature does not verify"
  signed=$(codesign -dvv "$OUT/Talaria.app" 2>&1) || die "cannot read the app's signature"
  printf '%s\n' "$signed" | grep -qx 'Authority=Talaria Dev' || die "the app is not signed by Talaria Dev"
  [ "$(app_version "$OUT/Talaria.app")" = "$VERSION" ] || die "the built app is not version $VERSION"
  [ -f "$DMG" ] || die "there is no disk image"

  last_certificate=$(certificate "$OUT/last/$LAST_APK") || die "the last release's APK does not verify"
  this_certificate=$(certificate "$APK") || die "the APK does not verify"
  [ "$this_certificate" = "$last_certificate" ] ||
    die "the APK's certificate differs from the last release's; phones could not update"

  # What GitHub says it holds, for the APK taken from there.
  digest=$(printf '%s\n' "$LAST_JSON" | json "
print(next((a.get('digest') or '' for a in d['assets'] if a['name'] == '$LAST_APK'), ''))")
  [ -z "$digest" ] || [ "$digest" = "sha256:$(shasum -a 256 "$OUT/last/$LAST_APK" | awk '{ print $1 }')" ] ||
    die "the downloaded APK is not the one in the release"
  echo "Signed: Talaria Dev, APK certificate $this_certificate"
}

# --- 5 and 6. Install on the Mac

running() { pgrep -f '/Talaria\.app/Contents/MacOS/' >/dev/null 2>&1; }

rows() { # <database> <query counting rows>
  [ -f "$1" ] || {
    echo 0
    return
  }
  /usr/bin/sqlite3 -readonly -cmd '.timeout 3000' "$1" "$2" 2>/dev/null || echo '?'
}

# What the app is doing, read only; nothing when it is idle. What cannot be read counts as work.
work() {
  local jobs asked mails
  jobs=$(rows "$DATA/modules/apply/apply.db" "SELECT count(*) FROM job
    WHERE json_extract(data, '\$.state') = 'running' AND NOT IFNULL(json_extract(data, '\$.removed'), 0)")
  asked=$(rows "$DATA/ai.db" "SELECT count(*) FROM request WHERE outcome IS NULL")
  mails=$(rows "$DATA/modules/mail/mail.db" "SELECT count(*) FROM outbox WHERE state = 'sending'")
  [ "$jobs $asked $mails" = "0 0 0" ] ||
    echo "Auto Apply jobs running: $jobs, AI requests in progress: $asked, mails being sent: $mails"
}

# Processes other than the installed app that have the data's databases open, such as a
# development build, which has the same data folder.
others_using_data() {
  local lsof file dbs=() users mine
  while IFS= read -r file; do dbs+=("$file"); done < <(find "$DATA" -type f -name '*.db' 2>/dev/null)
  [ ${#dbs[@]} -gt 0 ] || return 1
  lsof=$(command -v lsof || echo /usr/sbin/lsof)
  [ -x "$lsof" ] || die "lsof was not found"
  users=$("$lsof" -t -- "${dbs[@]}" 2>/dev/null || true)
  [ -n "$users" ] || return 1
  mine=$(pgrep -f '/Talaria\.app/Contents/MacOS/' 2>/dev/null || true)
  printf '%s\n' "$users" | grep -qvxF -e "${mine:-none}"
}

# Waits until nothing has been at work twice in a row, or gives up.
wait_until_idle() {
  local until=$((SECONDS + WAIT_SECONDS)) quiet=0 doing said=""
  while :; do
    doing=""
    if running; then doing=$(work); fi
    if others_using_data; then
      doing+="Another process is using the app's data (a development build?)."
    fi
    if [ -z "$doing" ]; then
      running || return 0
      quiet=$((quiet + 1))
      [ "$quiet" -lt 2 ] || return 0
    else
      quiet=0
      [ "$doing" = "$said" ] || echo "Waiting. $doing"
      said=$doing
      [ "$SECONDS" -lt "$until" ] || return 1
    fi
    sleep "$POLL_SECONDS"
  done
}

quit_app() {
  osascript -e 'with timeout of 20 seconds' -e "tell application id \"$ID\" to quit" -e 'end timeout' || true
  local until=$((SECONDS + QUIT_SECONDS))
  while running; do
    [ "$SECONDS" -lt "$until" ] || return 1
    sleep 1
  done
}

already_installed() {
  [ "$(app_version "$APP")" = "$VERSION" ] && [ "$(program_of "$APP")" = "$(program_of "$OUT/Talaria.app")" ]
}

# Still the app the checks looked at.
app_unchanged() {
  [ "$(app_version "$APP")" = "$INSTALLED" ] && [ "$(program_of "$APP")" = "$INSTALLED_PROGRAM" ] && return 0
  CHANGED=1
  NOT_INSTALLED="$APP changed since the checks; another session may have installed a build"
  echo "Not installing: $NOT_INSTALLED."
  return 1
}

reopen() {
  [ "$REOPEN" = 1 ] || return 0
  REOPEN=0
  open "$APP" || echo "WARNING: the app did not open; open it yourself."
}

wait_for_work() {
  NOT_INSTALLED=""
  already_installed && return 0
  wait_until_idle || NOT_INSTALLED="work was still running after $((WAIT_SECONDS / 60)) minutes"
}

# A complete copy that shares its disk space with the original until either changes (an APFS
# clone), or a full copy where that cannot be had.
copy_for_backup() { # <folder> <new folder>
  ditto --clone "$1" "$2" 2>/dev/null && return
  rm -rf "$2"
  cp -c -R -p "$1" "$2" 2>/dev/null && return
  rm -rf "$2"
  ditto "$1" "$2"
}

back_up() {
  local into=$BACKUPS/before-$VERSION n=1
  while [ -e "$into" ]; do
    n=$((n + 1))
    into=$BACKUPS/before-$VERSION-$n
  done
  (umask 077 && mkdir -p "$into")
  chmod 700 "$into"
  if [ -d "$DATA" ]; then copy_for_backup "$DATA" "$into/data"; fi
  copy_for_backup "$APP" "$into/Talaria.app"
  echo "Backed up to $into"
}

put_old_back() {
  rm -rf "$APP"
  mv "$ASIDE" "$APP"
}

install_mac() {
  if [ -n "$NOT_INSTALLED" ]; then
    echo "Not installing: $NOT_INSTALLED."
    return
  fi
  if already_installed; then
    record_installed
    echo "$VERSION is installed already."
    return
  fi
  app_unchanged || return 0
  if running; then
    REOPEN=1
    if ! quit_app; then
      REOPEN=0
      NOT_INSTALLED="the app did not quit within $QUIT_SECONDS seconds"
      echo "Not installing: $NOT_INSTALLED."
      return
    fi
  fi
  if others_using_data; then
    NOT_INSTALLED="another process is using the app's data"
    echo "Not installing: $NOT_INSTALLED."
    reopen
    return
  fi
  back_up
  app_unchanged || {
    reopen
    return
  }
  state_set mac_installing 1
  SWAPPING=1
  mv "$APP" "$ASIDE"
  ditto "$OUT/Talaria.app" "$APP" || die "copying the new app failed; the old one is put back"
  [ "$(app_version "$APP")" = "$VERSION" ] && codesign --verify --deep --strict "$APP" ||
    die "the copied app is not right; the old one is put back"
  record_installed
  SWAPPING=0
  # Renamed first: a half-deleted app must never look like one to put back.
  mv "$ASIDE" "$TRASH"
  rm -rf "$TRASH"
  rm -f "$BACKUPS/left-behind"
  REOPEN=0
  open "$APP" || echo "WARNING: the app did not open; open it yourself."
  echo "Installed $VERSION in $APP"
}

# The app's version on the connected device; nothing when it is not there.
phone_version() {
  local out
  out=$("$ADB" -s "$DEVICE" shell dumpsys package "$ID") || die "cannot ask the phone"
  printf '%s\n' "$out" | tr -d '\r' | sed -n 's/^ *versionName=//p' | head -n 1
}

put_on_phone() { # <version>: installs $APK, which holds it
  # A USB connection can drop during the copy, so it gets a second try.
  "$ADB" -s "$DEVICE" install -r "$APK" || {
    echo "The phone did not take it. Trying once more."
    sleep "$POLL_SECONDS"
    "$ADB" -s "$DEVICE" install -r "$APK" || die "installing on the phone failed"
  }
  [ "$(phone_version)" = "$1" ] || die "the phone does not report version $1"
}

install_phone() {
  if [ "$PHONE_BUILD" = build ] && [ "$(state_get phone_installed)" = 1 ]; then
    PHONE_SAID="$VERSION installed by an earlier run"
    echo "Phone: $PHONE_SAID"
    return
  fi
  local count found
  ADB=$(android_tool adb platform-tools/adb)
  DEVICE=$("$ADB" devices | awk -F '\t' '$2 == "device" { print $1 }')
  count=$(printf '%s' "$DEVICE" | grep -c . || true)
  if [ "$PHONE_BUILD" = build ]; then
    if [ "$count" != 1 ]; then
      PHONE_SAID="NOT installed: $count devices connected. Connect one and: adb install -r $APK"
    else
      put_on_phone "$VERSION"
      state_set phone_installed 1
      PHONE_SAID="$VERSION installed"
    fi
  # Not built: the phone may still have missed an earlier release.
  elif [ "$count" != 1 ]; then
    PHONE_SAID="not checked, $count devices connected. It needs $APK_VERSION; if it is older: adb install -r $APK"
  else
    found=$(phone_version)
    if [ -z "$found" ]; then
      PHONE_SAID="not installed: the app is not on the connected device"
    elif [ "$found" = "$APK_VERSION" ]; then
      PHONE_SAID="has $APK_VERSION already; the phone app did not change"
    elif newer "$found" "$APK_VERSION"; then
      PHONE_SAID="left alone: it has $found, newer than $APK_VERSION"
    else
      put_on_phone "$APK_VERSION"
      PHONE_SAID="updated from $found to $APK_VERSION, which it had missed"
    fi
  fi
  echo "Phone: $PHONE_SAID"
}

# --- 7. Tag and publish

publish() {
  local json have file size digest wrong=()
  json=$(release_of "$TAG")
  if [ -z "$json" ]; then
    [ -n "$(local_tag "$TAG")$(remote_tag "$TAG")" ] || same_source
    [ -n "$(local_tag "$TAG")" ] || git tag -a "$TAG" -m "Talaria $VERSION" "$COMMIT"
    [ -n "$(remote_tag "$TAG")" ] || git push --quiet origin "refs/tags/$TAG"
    gh release create "$TAG" --title "Talaria $VERSION" --notes-file "$NOTES" "$DMG" "$APK"
    return
  fi
  # An upload that broke off leaves a file of the right name: compare what it holds.
  for file in "$DMG" "$APK"; do
    size=$(stat -f %z "$file")
    digest=sha256:$(shasum -a 256 "$file" | awk '{ print $1 }')
    have=$(printf '%s\n' "$json" | json "
for a in d['assets']:
    if a['name'] == '$(basename "$file")':
        print(a.get('size'), a.get('digest') or '$digest')")
    [ "$have" = "$size $digest" ] || wrong+=("$file")
  done
  if [ ${#wrong[@]} -gt 0 ]; then
    gh release upload "$TAG" "${wrong[@]}" --clobber
  fi
  if [ "$(printf '%s\n' "$json" | json 'print(d.get("isDraft", False))')" = True ]; then
    gh release edit "$TAG" --draft=false
  fi
  echo "$TAG is published."
}

# --- 8. Summary

summary() {
  echo
  echo "== Talaria $VERSION"
  printf '%s' "$TIMES"
  echo "  total: ${SECONDS}s"
  echo "GitHub: $TAG published with $(basename "$DMG") and $(basename "$APK")"
  echo "Phone: $PHONE_SAID"
  if [ "$CHANGED" = 1 ]; then
    echo "Mac: NOT INSTALLED, because $NOT_INSTALLED."
    echo "     Find out what is installed there, then run the same command again."
  elif [ -n "$NOT_INSTALLED" ]; then
    echo "$(app_version "$APP") $VERSION" >"$BACKUPS/left-behind"
    echo "Mac: NOT INSTALLED, because $NOT_INSTALLED. $APP is still $(app_version "$APP")."
    echo "     When the app is free, run the same command again to install it."
  else
    echo "Mac: $VERSION installed in $APP"
    state_set done 1
  fi
  local old=("$BACKUPS"/before-*)
  if [ -e "${old[0]}" ]; then
    echo "Backups (never deleted by this script):"
    du -sh "${old[@]}"
  fi
}

# New worktrees copy this folder's target/, and a release builds only its release profile.
warm() {
  local log=$OUT/warm.log failed=0
  STEP=""
  echo
  echo "The release is done. Now compiling tests and lint so that new worktrees start warm (log: $log)."
  ./scripts/with-env.sh cargo test --workspace --features talaria-sandbox/serve --no-run >"$log" 2>&1 || failed=1
  ./scripts/with-env.sh cargo clippy --workspace --all-targets --features talaria-sandbox/serve \
    -- -D warnings >>"$log" 2>&1 || failed=1
  [ "$failed" = 0 ] || echo "WARNING: the warm-up failed; see $log. The release itself is done."
}

# ---

TIMES=""
STEP=""
SWAPPING=0
REOPEN=0
CHANGED=0
MOUNT=""

finish() {
  local status=$?
  trap - EXIT
  set +e
  detach_release
  [ "$SWAPPING" = 1 ] && [ -e "$ASIDE" ] && put_old_back
  [ "$REOPEN" = 1 ] && open "$APP"
  if [ "$status" != 0 ] && [ -n "$STEP" ]; then
    echo "release: FAILED in step '$STEP'. Running the same command again is safe and carries on." >&2
  fi
  exit "$status"
}

step() { # <name> <function>
  STEP=$1
  local from=$SECONDS
  echo
  echo "== $1"
  "$2"
  echo "-- $1: $((SECONDS - from))s"
  TIMES+="  $1: $((SECONDS - from))s"$'\n'
}

main() {
  trap finish EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  step "checks" preflight
  step "phone" phone_decision
  step "build" build
  step "signatures" signatures
  if [ "${DRY_RUN:-}" = 1 ]; then
    echo
    echo "DRY_RUN: nothing was installed, tagged or published. The files are in $ROOT/$OUT"
    return
  fi
  step "wait for work" wait_for_work
  step "install on the Mac" install_mac
  step "install on the phone" install_phone
  step "publish" publish
  summary
  warm
}

# One release at a time. The lock is on descriptor 9 of this shell, which only waits: everything
# runs in a subshell that has closed it, so no child can keep the lock.
(umask 077 && mkdir -p "$BACKUPS")
exec 9>>"$BACKUPS/release.lock"
/usr/bin/lockf -s -t 0 9 || die "another release is running"
trap : TERM
(
  exec 9>&-
  main
)
exit $?
}
