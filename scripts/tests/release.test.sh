#!/usr/bin/env bash
# Tests of scripts/release.sh at its command line. Everything it could touch is invented and in a
# temporary folder: the repository and its origin, HOME, the installed app, its data, the backups,
# and stubs of gh, make, adb, codesign, apksigner, osascript, open, pgrep, lsof, hdiutil,
# df, ditto and cargo.
# The real scripts/with-env.sh runs the stub cargo, with a lock of its own.
set -uo pipefail

SCRIPTS="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(cd "$(mktemp -d)" && pwd -P)"
trap 'pkill -f "$TMP/lingering" 2>/dev/null; rm -rf "$TMP"' EXIT
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL="$TMP/gitconfig"
git config --global user.name Tester
git config --global user.email tester@example.invalid
git config --global init.defaultBranch main

BIN="$TMP/bin"
mkdir -p "$BIN"
export PATH="$BIN:$PATH" TOOLS="$TMP"
unset DRY_RUN PHONE ANDROID_HOME MAKEFLAGS MAKELEVEL

stub() { # <name>, the script on standard input
  { echo '#!/bin/bash'; cat; } >"$BIN/$1"
  chmod +x "$BIN/$1"
}

stub gh <<'EOF'
# Releases are folders of $STUB/releases; $STUB/latest names the last one.
echo "gh $*" >>"$STUB/calls"
[ "$1" = release ] || exit 2
cmd=$2
shift 2
tag=""
case "${1:-}" in v*) tag=$1; shift ;; esac
dir="$STUB/releases/${tag:-$(cat "$STUB/latest")}"
case $cmd in
  view)
    [ -d "$dir" ] || { echo "release not found" >&2; exit 1; }
    /usr/bin/python3 -I - "$dir" <<'PY'
import hashlib, json, os, sys
d = sys.argv[1]
assets = [{"name": n, "size": os.path.getsize(os.path.join(d, n)), "digest": "sha256:" + hashlib.sha256(open(os.path.join(d, n), "rb").read()).hexdigest()}
          for n in sorted(os.listdir(d))]
print(json.dumps({"tagName": os.path.basename(d), "assets": assets, "isDraft": False}))
PY
    ;;
  download)
    while [ $# -gt 0 ]; do
      case $1 in --pattern) name=$2; shift ;; --dir) into=$2; shift ;; esac
      shift
    done
    cp "$dir/$name" "$into/"
    ;;
  create | upload)
    [ -f "$STUB/gh-$cmd-fails" ] && exit 1
    mkdir -p "$dir"
    while [ $# -gt 0 ]; do
      case $1 in
        --title | --notes-file) shift ;;
        --clobber) ;;
        *)
          # An upload that breaks off leaves a part of the first file behind.
          if [ -f "$STUB/gh-breaks-off" ]; then
            head -c 2 "$1" >"$dir/$(basename "$1")"
            echo "$tag" >"$STUB/latest"
            exit 1
          fi
          cp "$1" "$dir/"
          ;;
      esac
      shift
    done
    echo "$tag" >"$STUB/latest"
    ;;
esac
EOF

stub make <<'EOF'
echo "make $* CI=${CI:-}" >>"$STUB/calls"
[ -f "$STUB/make-fails" ] && exit 1
# Something that outlives the release must not keep its lock.
[ -f "$STUB/linger" ] && { "$TOOLS/lingering" >/dev/null 2>&1 & }
version=$(sed -n 's/.*"version": "\(.*\)".*/\1/p' src-tauri/tauri.conf.json)
# What another session does to the folder or the installed app while a build runs.
[ -f "$STUB/$1-moves-head" ] && git commit -q --allow-empty -m "another session"
[ -f "$STUB/$1-changes-a-file" ] && echo other >>ui/app.ts
[ -f "$STUB/$1-installs-another" ] && echo "another build" >"$TALARIA_APP/Contents/MacOS/talaria-app"
case $1 in
  build)
    mkdir -p target/release/bundle/dmg
    "$TOOLS/app" target/release/bundle/macos/Talaria.app "$version"
    echo "dmg $version" >"target/release/bundle/dmg/Talaria_${version}_aarch64.dmg"
    ;;
  android)
    mkdir -p target/apk
    printf '%s\n%s\n' "$(cat "$STUB/certificate")" "$version" >target/apk/Talaria-android-arm64.apk
    ;;
esac
EOF

stub codesign <<'EOF'
if [ "$1" = -dvv ]; then
  echo "Authority=$(cat "$STUB/authority")" >&2
else
  [ -f "${@: -1}/Contents/MacOS/talaria-app" ]
fi
EOF
stub hdiutil <<'EOF'
echo "hdiutil $*" >>"$STUB/calls"
[ "$1" = attach ] || { rm -rf "${@: -1}"/Talaria.app; exit 0; }
while [ $# -gt 1 ]; do
  [ "$1" = -mountpoint ] && at=$2
  shift
done
"$TOOLS/app" "$at/Talaria.app" "$(awk '{ print $2 }' "$1")"
EOF
stub lsof <<'EOF'
[ -f "$STUB/db-users" ] && cat "$STUB/db-users"
EOF
stub apksigner <<'EOF'
echo "Signer #1 certificate SHA-256 digest: $(head -n 1 "${@: -1}")"
EOF
stub adb <<'EOF'
echo "adb $*" >>"$STUB/calls"
case "$*" in
  devices) echo "List of devices attached"; cat "$STUB/devices" ;;
  *install*)
    # A cable that drops: fails as many times as the file has lines.
    if [ -s "$STUB/adb-drops" ]; then
      sed -i '' 1d "$STUB/adb-drops"
      echo "adb: failed to read copy: EOF" >&2
      exit 1
    fi
    sed -n 2p "${@: -1}" >"$STUB/phone-version"
    ;;
  *dumpsys*)
    [ -f "$STUB/phone-version" ] && echo "    versionName=$(cat "$STUB/phone-version")" ||
      echo "Unable to find package: ${@: -1}"
    ;;
esac
EOF
stub pgrep <<'EOF'
[ -f "$STUB/running" ] && echo 100
EOF
stub osascript <<'EOF'
echo "osascript quit" >>"$STUB/calls"
[ -f "$STUB/wont-quit" ] || rm -f "$STUB/running"
# An app that has quit holds no database.
[ -f "$STUB/running" ] || { grep -qx 100 "$STUB/db-users" 2>/dev/null && rm "$STUB/db-users"; }
# A development build started, or a commit made, while the app was quitting.
[ -f "$STUB/quit-starts-dev" ] && echo 4242 >"$STUB/db-users"
[ -f "$STUB/quit-moves-head" ] && git commit -q --allow-empty -m "another session"
exit 0
EOF
stub open <<'EOF'
echo "open $*" >>"$STUB/calls"
touch "$STUB/running"
EOF
stub ditto <<'EOF'
echo "ditto $*" >>"$STUB/calls"
[ -f "$STUB/no-clone" ] && [ "$1" = --clone ] && exit 1
[ -f "$STUB/copy-fails" ] && [ "$2" = "$TALARIA_APP" ] && { mkdir -p "$2"; exit 1; }
exec /usr/bin/ditto "$@"
EOF
stub df <<'EOF'
printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/x 1 1 %s 1%% /\n' "$(cat "$STUB/free")"
EOF
stub cargo <<'EOF'
if [ "$1" = tree ]; then
  echo "talaria-app v1.0.0 ($PWD/src-tauri)"
  exit
fi
echo "cargo $*" >>"$STUB/calls"
echo "invented cargo output"
[ ! -f "$STUB/cargo-fails" ]
EOF

# An invented app of a version.
cat >"$TMP/app" <<'EOF'
#!/bin/bash
mkdir -p "$1/Contents/MacOS"
echo "program $2" >"$1/Contents/MacOS/talaria-app"
printf '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>CFBundleExecutable</key><string>talaria-app</string><key>CFBundleShortVersionString</key><string>%s</string></dict></plist>\n' "$2" >"$1/Contents/Info.plist"
EOF
printf '#!/bin/bash\nsleep 20\n' >"$TMP/lingering"
chmod +x "$TMP/app" "$TMP/lingering"

versions() { # <tauri.conf.json> <package.json>
  printf '{\n  "version": "%s"\n}\n' "$1" >src-tauri/tauri.conf.json
  printf '{\n  "version": "%s"\n}\n' "$2" >ui/package.json
}
commit() { git add -A && git commit -qm "$1" && git push -q origin main; }

# One world for all tests, built once and copied back before each.
make_world() {
  local w="$TMP/world"
  export STUB="$w/stub"
  mkdir -p "$w/stub/releases/v1.0.0" "$w/home" "$w/data/modules/apply" "$w/data/modules/mail"
  git init -q --bare "$w/origin.git"
  git clone -q "$w/origin.git" "$w/repo" 2>/dev/null
  cd "$w/repo" || exit 1
  mkdir -p scripts src-tauri ui crates
  cp "$SCRIPTS/release.sh" "$SCRIPTS/phone-changed.sh" "$SCRIPTS/with-env.sh" scripts/
  echo 'target/' >.gitignore
  echo a >ui/app.ts
  versions 1.0.0 1.0.0
  git add -A && git commit -qm one && git tag -a v1.0.0 -m "Talaria 1.0.0" && git push -q origin main v1.0.0
  versions 1.0.1 1.0.1
  echo b >ui/app.ts
  commit two
  echo "Fixes: an invented one." >"$w/notes.md"
  echo v1.0.0 >"$w/stub/latest"
  printf 'CERT\n1.0.0\n' >"$w/stub/releases/v1.0.0/Talaria-1.0.0-android-arm64.apk"
  echo "dmg 1.0.0" >"$w/stub/releases/v1.0.0/Talaria-1.0.0-macos-aarch64.dmg"
  echo CERT >"$w/stub/certificate"
  echo "Talaria Dev" >"$w/stub/authority"
  echo 99999999 >"$w/stub/free"
  printf 'PHONE1\tdevice\n' >"$w/stub/devices"
  "$TMP/app" "$w/Talaria.app" 1.0.0
  echo "invented" >"$w/data/settings.json"
  sqlite3 "$w/data/ai.db" "CREATE TABLE request (id INTEGER PRIMARY KEY, outcome TEXT);
    INSERT INTO request (outcome) VALUES ('ok')"
  sqlite3 "$w/data/modules/apply/apply.db" "CREATE TABLE job (id INTEGER PRIMARY KEY, data TEXT);
    INSERT INTO job (data) VALUES ('{\"state\":\"queued\"}'), ('{\"state\":\"running\",\"removed\":true}')"
  sqlite3 "$w/data/modules/mail/mail.db" "CREATE TABLE outbox (id INTEGER PRIMARY KEY, state TEXT)"
  cd "$TMP" || exit 1
  mv "$w" "$TMP/pristine"
}

fresh() { # <number>: a copy of the world of its own
  W="$TMP/world-$1"
  cd "$TMP" || exit 1
  cp -Rp "$TMP/pristine" "$W"
  cd "$W/repo" || exit 1
  git remote set-url origin "$W/origin.git"
  export STUB="$W/stub" HOME="$W/home" TALARIA_APP="$W/Talaria.app" TALARIA_DATA_DIR="$W/data"
  export TALARIA_BACKUPS="$W/backups" TALARIA_WAIT_SECONDS=0 TALARIA_POLL_SECONDS=0 TALARIA_QUIT_SECONDS=0
  export HEAVY_STEP_LOCK="$W/heavy.lock"
  unset DRY_RUN PHONE HEAVY_STEP_HELD
}

NAME=""
OUT=""
STATUS=0
release() {
  OUT=$(./scripts/release.sh "$W/notes.md" 2>&1)
  STATUS=$?
}
fail() {
  echo "FAIL $NAME: $1"
  printf '%s\n' "$OUT" | sed 's/^/    /' | tail -n 15
}
passes() { [ "$STATUS" = 0 ] || fail "status $STATUS, wanted success"; }
fails() { [ "$STATUS" != 0 ] || fail "succeeded, wanted a failure"; }
says() { case "$OUT" in *"$1"*) ;; *) fail "does not say: $1" ;; esac; }
called() { grep -q -- "$1" "$STUB/calls" 2>/dev/null || fail "not called: $1"; }
not_called() { ! grep -q -- "$1" "$STUB/calls" 2>/dev/null || fail "called: $1"; }
installed() {
  local found
  found=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$TALARIA_APP/Contents/Info.plist")
  [ "$found" = "$1" ] || fail "installed $found, wanted $1"
}
program() { cat "$TALARIA_APP/Contents/MacOS/talaria-app"; }
sum() { shasum -a 256 "$1" | awk '{ print $1 }'; }
# A release that was published while work was running.
published_only() {
  touch "$STUB/running"
  sqlite3 "$TALARIA_DATA_DIR/ai.db" "INSERT INTO request (outcome) VALUES (NULL)"
  release
  passes
  says "NOT INSTALLED"
  rm "$STUB/running"
  : >"$STUB/calls"
}
published() { [ -f "$STUB/releases/v1.0.1/$1" ] || fail "not published: $1"; }
untouched() {
  installed 1.0.0
  not_called "release create"
  [ -z "$(git ls-remote --tags origin v1.0.1)" ] || fail "a tag was pushed"
  [ -z "$(git tag -l v1.0.1)" ] || fail "a tag was made"
}
warmed() {
  called "cargo test --workspace --features talaria-sandbox/serve --no-run"
  called "cargo clippy --workspace --all-targets --features talaria-sandbox/serve -- -D warnings"
}
# A release whose changes leave the phone app as it was.
phone_unchanged() {
  git revert --no-edit HEAD >/dev/null
  versions 1.0.1 1.0.1
  commit bump
}
refused() { # <what it says>
  release
  fails
  says "$1"
  not_called "^make"
  not_called "release create"
}

# Running work: published, not installed, and the next run installs.
busy_case() { # <database> <statement>
  touch "$STUB/running"
  sqlite3 "$TALARIA_DATA_DIR/$1" "$2"
  release
  passes
  says "NOT INSTALLED, because work was still running"
  installed 1.0.0
  not_called "osascript"
  published Talaria-1.0.1-macos-aarch64.dmg
  warmed
}

case_1() { # help
  NAME="help"
  OUT=$(./scripts/release.sh --help 2>&1)
  STATUS=$?
  passes
  says "make release NOTES="
}

case_2() { # refuses an empty notes file
  NAME="refuses an empty notes file"
  : >"$W/notes.md"
  refused "notes file"
}

case_3() { # refuses a worktree
  NAME="refuses a worktree"
  git worktree add -q "$W/other" -b other 2>/dev/null
  cd "$W/other" || exit 1
  refused "worktree"
}

case_4() { # refuses another branch
  NAME="refuses another branch"
  git checkout -qb other
  refused "not on branch main"
}

case_5() { # refuses changed tracked files, not untracked ones
  NAME="refuses changed tracked files, not untracked ones"
  echo x >untracked
  echo c >ui/app.ts
  refused "tracked files are changed"
}

case_6() { # refuses a HEAD that is not origin/main
  NAME="refuses a HEAD that is not origin/main"
  git commit -q --allow-empty -m local
  refused "not origin/main"
}

case_7() { # refuses differing versions
  NAME="refuses differing versions"
  versions 1.0.1 1.0.2
  commit differ
  refused "version differs"
}

case_8() { # refuses a version that is not newer
  NAME="refuses a version that is not newer"
  versions 1.0.0 1.0.0
  commit back
  refused "not newer"
}

case_9() { # refuses a tag that is here
  NAME="refuses a tag that is here"
  git tag v1.0.1
  refused "already exists here"
}

case_10() { # refuses a tag that is on GitHub
  NAME="refuses a tag that is on GitHub"
  git tag v1.0.1 && git push -q origin v1.0.1 && git tag -d v1.0.1 >/dev/null
  git config remote.origin.tagOpt --no-tags
  git config fetch.pruneTags false
  release
  fails
  says "tag v1.0.1 already exists"
  not_called "^make"
}

case_11() { # refuses another installed version
  NAME="refuses another installed version"
  "$TMP/app" "$TALARIA_APP" 0.9.0
  refused "Another session"
}

case_12() { # refuses a second release at the same time
  NAME="refuses a second release at the same time"
  mkdir -p "$TALARIA_BACKUPS"
  exec 8>>"$TALARIA_BACKUPS/release.lock"
  /usr/bin/lockf -s -t 0 8
  refused "another release is running"
  exec 8>&-
}

case_13() { # warns when the disk is nearly full; DRY_RUN stops before installing
  NAME="warns when the disk is nearly full; DRY_RUN stops before installing"
  echo 1000 >"$STUB/free"
  export DRY_RUN=1
  release
  passes
  says "WARNING: only"
  says "nothing was installed, tagged or published"
  untouched
  not_called "adb .*install"
  not_called "cargo test"
  [ -f target/release-out/1.0.1/Talaria-1.0.1-macos-aarch64.dmg ] || fail "no disk image kept"
  [ -f target/release-out/1.0.1/Talaria-1.0.1-android-arm64.apk ] || fail "no APK kept"
  unset DRY_RUN
  : >"$STUB/calls"
  release
  passes
  not_called "^make"
  installed 1.0.1
}

case_14() { # a whole release, with the phone
  NAME="a whole release, with the phone"
  touch "$STUB/running" "$STUB/linger"
  release
  passes
  called "make build CI=true"
  called "make android"
  called "osascript quit"
  called "open $TALARIA_APP"
  installed 1.0.1
  published Talaria-1.0.1-macos-aarch64.dmg
  published Talaria-1.0.1-android-arm64.apk
  [ "$(git cat-file -t v1.0.1)" = tag ] || fail "the tag is not annotated"
  [ -n "$(git ls-remote --tags origin v1.0.1)" ] || fail "the tag was not pushed"
  [ "$(cat "$STUB/phone-version")" = 1.0.1 ] || fail "the phone was not updated"
  [ -f "$TALARIA_BACKUPS/before-1.0.1/data/settings.json" ] || fail "the data was not backed up"
  [ -d "$TALARIA_BACKUPS/before-1.0.1/Talaria.app" ] || fail "the old app was not backed up"
  [ "$(stat -f %Lp "$TALARIA_BACKUPS/before-1.0.1")" = 700 ] || fail "the backup is not owner-only"
  says "Backups"
  says "total:"
  called "ditto --clone $TALARIA_DATA_DIR "
  called "ditto --clone $TALARIA_APP "
  echo "written since" >>"$TALARIA_DATA_DIR/settings.json"
  [ "$(cat "$TALARIA_BACKUPS/before-1.0.1/data/settings.json")" = invented ] || fail "the backup changed with the original"
  warmed
  says "The release is done"
  [ "${OUT##*total:}" != "${OUT##*The release is done}" ] && case "${OUT##*total:}" in *"The release is done"*) ;; *) fail "warmed before the summary" ;; esac
  grep -q "invented cargo output" target/release-out/1.0.1/warm.log || fail "no log"
  /usr/bin/lockf -s -t 0 "$TALARIA_BACKUPS/release.lock" true || fail "a child still holds the lock"
  pkill -f "$TMP/lingering"
  release
  fails
  says "already released"
}

case_15() { # the phone is skipped when nothing in it changed
  NAME="the phone is skipped when nothing in it changed"
  phone_unchanged
  echo 1.0.0 >"$STUB/phone-version"
  release
  passes
  says "Changed since the phone app 1.0.0? no"
  not_called "make android"
  not_called "adb .*install"
  says "has 1.0.0 already"
  installed 1.0.1
  published Talaria-1.0.0-android-arm64.apk
  [ ! -f "$STUB/releases/v1.0.1/Talaria-1.0.1-android-arm64.apk" ] || fail "an APK of 1.0.1 was published"
}

case_16() { # PHONE=1 builds it anyway
  NAME="PHONE=1 builds it anyway"
  git revert --no-edit HEAD >/dev/null
  versions 1.0.1 1.0.1
  commit bump
  export PHONE=1 DRY_RUN=1
  release
  passes
  called "make android"
}

case_17() { # an APK signed by another certificate stops it
  NAME="an APK signed by another certificate stops it"
  echo OTHER >"$STUB/certificate"
  release
  fails
  says "certificate differs"
  untouched
}

case_18() { # an app not signed by Talaria Dev stops it
  NAME="an app not signed by Talaria Dev stops it"
  echo Someone >"$STUB/authority"
  release
  fails
  says "not signed by Talaria Dev"
  untouched
}

case_19() { # a failed build, then a second run
  NAME="a failed build, then a second run"
  touch "$STUB/make-fails"
  release
  fails
  says "FAILED in step 'build'"
  untouched
  rm "$W/stub/make-fails"
  release
  passes
  installed 1.0.1
  published Talaria-1.0.1-macos-aarch64.dmg
}

case_20() { # waits for an AI request
  NAME="waits for an AI request"
  busy_case ai.db "INSERT INTO request (outcome) VALUES (NULL)"
}

case_21() { # waits for a mail being sent
  NAME="waits for a mail being sent"
  busy_case modules/mail/mail.db "INSERT INTO outbox (state) VALUES ('sending')"
}

case_22() { # waits for an Auto Apply job
  NAME="waits for an Auto Apply job"
  busy_case modules/apply/apply.db "INSERT INTO job (data) VALUES ('{\"state\":\"running\"}')"
  sqlite3 "$TALARIA_DATA_DIR/modules/apply/apply.db" "DELETE FROM job"
  : >"$STUB/calls"
  release
  passes
  installed 1.0.1
  not_called "^make"
  not_called "release create"
}

case_23() { # the next release accepts the app left behind
  NAME="the next release accepts the app left behind"
  touch "$STUB/running"
  echo garbage >"$TALARIA_DATA_DIR/ai.db"
  release
  passes
  says "NOT INSTALLED"
  versions 1.0.2 1.0.2
  commit next
  rm "$W/stub/running"
  release
  passes
  says "published while the app was in use"
  installed 1.0.2
}

case_24() { # an app that does not quit is left alone
  NAME="an app that does not quit is left alone"
  touch "$STUB/running" "$STUB/wont-quit"
  release
  passes
  says "NOT INSTALLED, because the app did not quit"
  installed 1.0.0
  published Talaria-1.0.1-macos-aarch64.dmg
}

case_25() { # a failed copy puts the old app back; a second run finishes
  NAME="a failed copy puts the old app back; a second run finishes"
  touch "$STUB/running" "$STUB/copy-fails"
  release
  fails
  says "the old one is put back"
  installed 1.0.0
  [ ! -e "$TALARIA_APP.before-update" ] || fail "the old app was left aside"
  [ -f "$STUB/running" ] || fail "the old app was not opened again"
  not_called "release create"
  rm "$W/stub/copy-fails"
  release
  passes
  installed 1.0.1
  published Talaria-1.0.1-macos-aarch64.dmg
  [ -d "$TALARIA_BACKUPS/before-1.0.1" ] && [ -d "$TALARIA_BACKUPS/before-1.0.1-2" ] || fail "an older backup was replaced"
}

case_26() { # no phone connected is not a failure
  NAME="no phone connected is not a failure"
  : >"$STUB/devices"
  release
  passes
  says "NOT installed: 0 devices"
  installed 1.0.1
  published Talaria-1.0.1-android-arm64.apk
}

case_27() { # publishing fails; a second run publishes without installing again
  NAME="publishing fails; a second run publishes without installing again"
  touch "$STUB/gh-create-fails"
  release
  fails
  says "FAILED in step 'publish'"
  installed 1.0.1
  rm "$W/stub/gh-create-fails"
  : >"$STUB/calls"
  release
  passes
  not_called "^make"
  not_called "osascript"
  not_called "adb .*install"
  published Talaria-1.0.1-macos-aarch64.dmg
}

case_28() { # installed but unpublished, and main moved: says to bump
  NAME="installed but unpublished, and main moved: says to bump"
  touch "$STUB/gh-create-fails"
  release
  git commit -q --allow-empty -m more && git push -q origin main
  rm "$W/stub/gh-create-fails"
  release
  fails
  says "Bump the version"
  versions 1.0.2 1.0.2
  commit next
  release
  passes
  says "was never published"
  installed 1.0.2
}

case_100() { # a phone that missed an update gets the last APK
  NAME="a phone that missed an update gets the last APK"
  phone_unchanged
  echo 0.9.0 >"$STUB/phone-version"
  release
  passes
  called "adb -s PHONE1 install -r target/release-out/1.0.1/Talaria-1.0.0-android-arm64.apk"
  [ "$(cat "$STUB/phone-version")" = 1.0.0 ] || fail "the phone was not updated"
  says "Phone: updated from 0.9.0 to 1.0.0"
}

case_101() { # a phone without the app is left without it
  NAME="a phone without the app is left without it"
  phone_unchanged
  release
  passes
  not_called "adb .*install"
  says "the app is not on the connected device"
}

case_102() { # a newer app on the phone is left alone
  NAME="a newer app on the phone is left alone"
  phone_unchanged
  echo 1.5.0 >"$STUB/phone-version"
  release
  passes
  not_called "adb .*install"
  says "has 1.5.0, newer than 1.0.0"
}

case_103() { # no phone and no build says what it needs
  NAME="no phone and no build says what it needs"
  phone_unchanged
  : >"$STUB/devices"
  release
  passes
  says "not checked, 0 devices connected. It needs 1.0.0"
}

case_104() { # a backup is complete when cloning is not possible
  NAME="a backup is complete when cloning is not possible"
  touch "$STUB/no-clone"
  release
  passes
  [ "$(cat "$TALARIA_BACKUPS/before-1.0.1/data/settings.json")" = invented ] || fail "the data was not backed up"
  [ -f "$TALARIA_BACKUPS/before-1.0.1/data/modules/apply/apply.db" ] || fail "the backup is not complete"
  [ -f "$TALARIA_BACKUPS/before-1.0.1/Talaria.app/Contents/Info.plist" ] || fail "the old app was not backed up"
  installed 1.0.1
}

case_105() { # a failed warm-up only warns
  NAME="a failed warm-up only warns"
  touch "$STUB/cargo-fails"
  release
  passes
  warmed
  says "WARNING: the warm-up failed"
  installed 1.0.1
}

case_200() { # an unmerged build with the same version is not overwritten
  NAME="an unmerged build with the same version is not overwritten"
  echo "unmerged" >"$TALARIA_APP/Contents/MacOS/talaria-app"
  refused "is not the program of"
  called "hdiutil attach -readonly -nobrowse"
  called "hdiutil detach"
  [ "$(program)" = unmerged ] || fail "the app was overwritten"
}

case_201() { # an install is recorded, and the next release compares with the record
  NAME="an install is recorded, and the next release compares with the record"
  release
  passes
  [ "$(cat "$TALARIA_BACKUPS/installed")" = "1.0.1 $(sum "$TALARIA_APP/Contents/MacOS/talaria-app")" ] || fail "not recorded"
  versions 1.0.2 1.0.2
  commit next
  : >"$STUB/calls"
  release
  passes
  not_called "hdiutil"
  installed 1.0.2
}

case_202() { # an app that differs from the record stops the release
  NAME="an app that differs from the record stops the release"
  mkdir -p "$TALARIA_BACKUPS"
  echo "1.0.0 0000" >"$TALARIA_BACKUPS/installed"
  refused "is not the program of"
}

case_203() { # an app installed during the build is left, and said
  NAME="an app installed during the build is left, and said"
  touch "$STUB/android-installs-another"
  release
  passes
  says "NOT INSTALLED, because $TALARIA_APP changed since the checks"
  [ "$(program)" = "another build" ] || fail "the app was overwritten"
  [ ! -f "$TALARIA_BACKUPS/left-behind" ] || fail "recorded as left behind"
}

case_204() { # build moves-head: the result is not kept
  NAME="build moves-head: the result is not kept"
  touch "$STUB/build-moves-head"
  release
  fails
  says "during the release"
  untouched
  ! grep -q "^built_mac 1" target/release-out/1.0.1/state || fail "the build was kept as good"
}

case_205() { # android changes-a-file: the result is not kept
  NAME="android changes-a-file: the result is not kept"
  touch "$STUB/android-changes-a-file"
  release
  fails
  says "during the release"
  untouched
  ! grep -q "^built_apk 1" target/release-out/1.0.1/state || fail "the build was kept as good"
}

case_206() { # a commit made before tagging stops it
  NAME="a commit made before tagging stops it"
  touch "$STUB/running" "$STUB/quit-moves-head"
  release
  fails
  says "during the release"
  not_called "release create"
  [ -z "$(git tag -l v1.0.1)" ] || fail "a tag was made"
}

case_207() { # PHONE=1 never builds from a newer HEAD
  NAME="PHONE=1 never builds from a newer HEAD"
  phone_unchanged
  published_only
  git commit -q --allow-empty -m newer && git push -q origin main
  export PHONE=1
  release
  fails
  says "without PHONE=1"
  not_called "^make"
  not_called "release upload"
  unset PHONE
  release
  passes
  not_called "^make"
  installed 1.0.1
}

case_208() { # files that are gone are not built again from a newer HEAD
  NAME="files that are gone are not built again from a newer HEAD"
  published_only
  git commit -q --allow-empty -m newer && git push -q origin main
  rm -rf target/release-out/1.0.1/Talaria.app
  release
  fails
  says "cannot be built again"
  not_called "^make"
}

case_209() { # a half-deleted old app is removed, not put back
  NAME="a half-deleted old app is removed, not put back"
  mkdir -p "$TALARIA_APP.old-to-delete/Contents"
  release
  passes
  [ ! -e "$TALARIA_APP.old-to-delete" ] || fail "not removed"
  installed 1.0.1
}

case_210() { # an old app left aside beside a whole new one is removed
  NAME="an old app left aside beside a whole new one is removed"
  "$TOOLS/app" "$TALARIA_APP.before-update" 0.9.0
  release
  passes
  [ ! -e "$TALARIA_APP.before-update" ] || fail "not removed"
  case "$OUT" in *"Put the old app back"*) fail "advises putting the old app back" ;; esac
  installed 1.0.1
}

case_211() { # an app that is not whole can be put back
  NAME="an app that is not whole can be put back"
  "$TOOLS/app" "$TALARIA_APP.before-update" 1.0.0
  rm "$TALARIA_APP/Contents/MacOS/talaria-app"
  refused "Put the old app back"
  [ -e "$TALARIA_APP.before-update" ] || fail "the old app was removed"
}

case_212() { # untracked files that would be built in are listed
  NAME="untracked files that would be built in are listed"
  mkdir -p ui/src crates helpers src-tauri design
  echo x >ui/src/private-notes.txt
  echo x >helpers/scratch.py
  refused "ui/src/private-notes.txt"
  says "helpers/scratch.py"
}

case_213() { # untracked files elsewhere are fine
  NAME="untracked files elsewhere are fine"
  mkdir -p design .commandcode ui/node_modules ui/dist
  echo x >design/a && echo x >.commandcode/b && echo x >ui/node_modules/c && echo x >ui/dist/d
  release
  passes
}

case_214() { # a broken upload is replaced
  NAME="a broken upload is replaced"
  touch "$STUB/gh-breaks-off"
  release
  fails
  rm "$STUB/gh-breaks-off"
  release
  passes
  called "release upload v1.0.1 .*--clobber"
  for file in target/release-out/1.0.1/Talaria-1.0.1-*; do
    cmp -s "$file" "$STUB/releases/v1.0.1/$(basename "$file")" || fail "wrong on GitHub: $(basename "$file")"
  done
}

case_215() { # a development build using the data is work
  NAME="a development build using the data is work"
  echo 4242 >"$STUB/db-users"
  release
  passes
  says "NOT INSTALLED, because work was still running"
  says "using the app's data"
  installed 1.0.0
  [ ! -e "$TALARIA_BACKUPS/before-1.0.1" ] || fail "the data was backed up while in use"
}

case_216() { # the app's own use of its data is not work
  NAME="the app's own use of its data is not work"
  touch "$STUB/running"
  echo 100 >"$STUB/db-users"
  release
  passes
  installed 1.0.1
}

case_217() { # a development build started while quitting stops the install
  NAME="a development build started while quitting stops the install"
  touch "$STUB/running" "$STUB/quit-starts-dev"
  release
  passes
  says "NOT INSTALLED"
  installed 1.0.0
  [ ! -e "$TALARIA_BACKUPS/before-1.0.1" ] || fail "the data was backed up while in use"
  called "open $TALARIA_APP"
}

case_218() { # a phone whose connection drops once is tried again
  NAME="a phone whose connection drops once is tried again"
  echo drop >"$STUB/adb-drops"
  PHONE=1 release
  passes
  [ "$(cat "$STUB/phone-version")" = 1.0.1 ] || fail "the phone was not updated"
}

case_219() { # a phone that fails twice stops the release, and the next run finishes it
  NAME="a phone that fails twice stops the release, and the next run finishes it"
  printf 'drop\ndrop\n' >"$STUB/adb-drops"
  PHONE=1 release
  fails
  says "installing on the phone failed"
  not_called "gh release create"
  release
  passes
  [ "$(cat "$STUB/phone-version")" = 1.0.1 ] || fail "the phone was not updated"
}

make_world

# The cases run side by side, a few at a time, each in its own world.
ran=0
for case in $(declare -F | awk '$3 ~ /^case_/ { print $3 }'); do
  (fresh "${case#case_}" && "$case") >"$TMP/$case.out" 2>&1 &
  ran=$((ran + 1))
  [ $((ran % 12)) = 0 ] && wait
done
wait
cat "$TMP"/case_*.out
failed=$(cat "$TMP"/case_*.out | grep -c '^FAIL ')
echo "release: $ran tests, $failed failed"
[ "$failed" = 0 ]
