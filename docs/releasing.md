# Releasing Talaria

Released on GitHub only: no Apple or Play account, no notarising, no auto-update.

## When

- Every fix gets its own release. A fix the owner asked for goes out without asking, once its tests pass.
- Features and design changes wait for the owner's word. Once they have said to merge and release, do not ask again.
- Sandboxes are for testing. None is built or published for a release.

## Once per machine

1. `make setup-signing`. It creates the keychain `talaria-signing.keychain-db` with the "Talaria Dev" certificate, and the Android keystore `~/.talaria/release.keystore`. Passwords go to the login keychain (`talaria-*`). Safe to run again.
2. Back up the keystore outside this Mac. Without it, installed Android apps can never be updated.
3. For Android, create `.env.local` (git-ignored) with `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `NDK_HOME`, `JAVA_HOME` and `GRADLE_OPTS`.

## A release

1. On the branch, bump the version in `src-tauri/tauri.conf.json` and `ui/package.json`, and nowhere else: `Cargo.toml` stays at `0.0.0`. Commit `chore(release): vX.Y.Z`.
2. Push, open a pull request and merge it with a merge commit.
3. Write the notes to a file outside the repository, grouped as New, Improvements and Fixes.
4. In the main folder, on an up-to-date `main`:
   ```sh
   make release NOTES=<file>
   ```
   `DRY_RUN=1` builds and checks signatures, then stops. `PHONE=1` builds the phone app whatever changed.

It checks the folder, the versions and the installed app; builds; checks signatures; waits up to 15 minutes while Auto Apply, AI or a mail being sent is at work, or another process has the app's databases open (`make dev`, for one); quits the app, backs it and its data up to `~/.talaria/before-X.Y.Z`, installs; updates a connected phone; tags and publishes. Backups are never deleted by it; they are APFS clones, so they take little space until the originals change (`du` counts them in full).

Last, after the summary, it compiles the tests and lint in the main folder, so that new worktrees copy a warm `target/`. The release is done by then: a failure there is only a warning (`target/release-out/X.Y.Z/warm.log`).

It stops rather than guess:

- Untracked files that are not ignored under `src-tauri/`, `crates/`, `helpers/` or `ui/` would be built into a public app: they are listed.
- The installed app is compared by its program, not only its version, with what was recorded after the last install (`~/.talaria/installed`), or else with the last release's disk image. It is compared again just before it is replaced.
- Everything is built from one commit. If `HEAD` or a tracked file changes meanwhile, it stops; and nothing is built later from a newer `HEAD`, so bump the version then.

If it fails, run the same command again: it carries on (state in `target/release-out/X.Y.Z/`), or says what to do. If the app was busy or would not quit, the release is published but **not installed**: run the command again when it is free.

## The phone app

It is built only when something it is made of changed since the last APK: `ui/` other than tests, `src-tauri/`, `Cargo.toml`, `Cargo.lock`, the toolchain and cargo settings, the `Makefile` and the scripts an Android build uses, and the workspace crates `cargo tree` puts in the Android app. `scripts/phone-changed.sh <tag>` says which. The version lines alone do not count, and when in doubt it builds.

Otherwise the release carries the last APK under its own version, and the phone stays at that version. A connected phone with an older one (it missed a release) gets that APK; a phone without the app is left without it. This is safe because nothing the app is made of differs, and the Mac and a companion agree by contracts generated from the code, not by version (`docs/architecture.md`, "Contracts").

## By hand, if the script cannot be used

1. `CI=true make build`, then copy the DMG and app out of `target/release/bundle` (a later build may delete them). `make android` if the phone app is affected.
2. Check:
   ```sh
   codesign --verify --deep --strict --verbose=2 target/release/bundle/macos/Talaria.app
   codesign -dvv target/release/bundle/macos/Talaria.app   # Authority=Talaria Dev
   "$ANDROID_HOME"/build-tools/36.0.0/apksigner verify --print-certs target/apk/Talaria-android-arm64.apk
   ```
   The APK's SHA-256 must be the keystore's, the same as in the last release.
3. Quit the app, back up it and `~/Library/Application Support/com.hemang.talaria`, install in `/Applications`.
4. `git tag -a vX.Y.Z -m "Talaria X.Y.Z"` and push it.
5. `gh release create vX.Y.Z` with `Talaria-X.Y.Z-macos-aarch64.dmg` and `Talaria-X.Y.Z-android-arm64.apk` (or the last APK, under its own name).
