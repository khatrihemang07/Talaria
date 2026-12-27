# Releasing Talaria

Released on GitHub only: no Apple or Play account, no notarising, no auto-update. Release only when the owner says the work is finished.

## Once per machine

1. `make setup-signing`. It creates the keychain `talaria-signing.keychain-db` with the "Talaria Dev" certificate, and the Android keystore `~/.talaria/release.keystore`. Passwords go to the login keychain (`talaria-*`). Safe to run again.
2. Back up the keystore outside this Mac. Without it, installed Android apps can never be updated.
3. For Android, create `.env.local` (git-ignored) with `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `NDK_HOME`, `JAVA_HOME` and `GRADLE_OPTS`.

## A release

1. Push the branch, open a pull request and merge it with a merge commit.
2. Bump the version in `Cargo.toml`, `ui/package.json` and `src-tauri/tauri.conf.json`.
3. Commit `chore(release): vX.Y.Z`.
4. `make build`. If the DMG layout step fails, use `CI=true make build`.
5. `make android`. Building the Sandbox deletes the release DMG, so copy it out first if you need both.
6. Check the signatures:
   ```sh
   codesign --verify --deep --strict --verbose=2 target/release/bundle/macos/Talaria.app
   codesign -dvv target/release/bundle/macos/Talaria.app   # Authority=Talaria Dev
   "$ANDROID_HOME"/build-tools/36.0.0/apksigner verify --print-certs target/apk/Talaria-android-arm64.apk
   ```
   The APK's SHA-256 must match the keystore's, and be the same as the last release's.
7. Add an annotated tag: `git tag -a vX.Y.Z -m "Talaria X.Y.Z"`, and push it.
8. `gh release create vX.Y.Z` with these files and notes grouped as New, Improvements and Fixes:
   - `target/release/bundle/dmg/Talaria_X.Y.Z_aarch64.dmg`, uploaded as `Talaria-X.Y.Z-macos-aarch64.dmg`
   - `target/apk/Talaria-android-arm64.apk`, uploaded as `Talaria-X.Y.Z-android-arm64.apk`
9. Install the app in `/Applications`.

The Sandbox is never released.
