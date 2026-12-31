"""Tests of scripts/trim.py at its command line, on an invented target/ with a stub cargo.

    python3 scripts/tests/trim_test.py
"""

import fcntl
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "trim.py"
METADATA = {
    "packages": [
        {"name": "talaria-app", "targets": [
            {"name": "talaria_lib"}, {"name": "talaria-app"}, {"name": "build-script-build"}]},
        {"name": "talaria-core", "targets": [{"name": "talaria_core"}, {"name": "engine"}]},
    ]
}


class Trim(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name).resolve() / "repo"
        (self.root / "scripts").mkdir(parents=True)
        shutil.copy(SCRIPT, self.root / "scripts/trim.py")
        stubs = Path(self.tmp.name) / "bin"
        stubs.mkdir()
        (stubs / "metadata.json").write_text(json.dumps(METADATA))
        cargo = stubs / "cargo"
        cargo.write_text(f'#!/bin/sh\nexec cat "{stubs}/metadata.json"\n')
        cargo.chmod(0o755)
        self.heavy = Path(self.tmp.name) / "heavy.lock"
        self.env = dict(os.environ, PATH=f"{stubs}:{os.environ['PATH']}",
                        HEAVY_STEP_LOCK=str(self.heavy))
        self.env.pop("HEAVY_STEP_HELD", None)
        self.clock = 1_000_000
        self.number = 0

    def tearDown(self):
        self.tmp.cleanup()

    def file(self, path, text="x", age=None):
        path = self.root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        self.clock += 10
        os.utime(path, (age or self.clock, age or self.clock))
        return path

    def unit(self, package, stem, kind="lib", ext=("rlib", "rmeta", "d"), profile="target/debug",
             features="[]", deps=(), clippy=False, value=None):
        """One compiled unit, newer than those made before it. Returns its files."""
        self.number += 1
        digest = f"{self.number:016x}"
        value = value if value is not None else 1000 + self.number
        record = {"features": features, "profile": 1, "target": 2, "compile_kind": 0,
                  "deps": [[1, name, False, v] for name, v in deps]}
        base = f"{profile}/.fingerprint/{package}-{digest}"
        made = [self.file(f"{base}/{kind}-{stem}", value.to_bytes(8, "little").hex()),
                self.file(f"{base}/{kind}-{stem}.json", json.dumps(record))]
        for e in ext:
            prefix = "lib" if e in ("rlib", "rmeta") else ""
            suffix = f".{e}" if e else ""
            text = "# env-dep:CLIPPY_ARGS" if clippy and e == "d" else "x" * 5000
            made.append(self.file(f"{profile}/deps/{prefix}{stem}-{digest}{suffix}", text))
        return made

    def trim(self, *args):
        done = subprocess.run([sys.executable, str(self.root / "scripts/trim.py"), *args],
                              env=self.env, capture_output=True, text=True, timeout=20)
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout

    def gone(self, files):
        self.assertEqual([f for f in files if f.exists()], [])

    def kept(self, files):
        self.assertEqual([f for f in files if not f.exists()], [])

    def test_a_dry_run_deletes_nothing(self):
        old = self.unit("talaria-core", "talaria_core")
        new = self.unit("talaria-core", "talaria_core")
        out = self.trim()
        self.assertIn("Would delete", out)
        self.kept(old + new)

    def test_only_the_newest_of_like_builds_is_kept(self):
        old = self.unit("talaria-core", "talaria_core") + self.unit("talaria-core", "talaria_core")
        new = self.unit("talaria-core", "talaria_core")
        self.assertIn("Deleted", self.trim("--yes"))
        self.gone(old)
        self.kept(new)

    def test_variants_that_live_side_by_side_are_all_kept(self):
        live = [
            self.unit("talaria-core", "talaria_core"),
            self.unit("talaria-core", "talaria_core", kind="test-lib", ext=("", "d")),
            self.unit("talaria-core", "talaria_core", ext=("rmeta", "d")),
            self.unit("talaria-core", "talaria_core", ext=("rmeta", "d"), clippy=True),
            self.unit("talaria-core", "talaria_core", features='["serve"]'),
            self.unit("talaria-core", "talaria_core", deps=[("serde", 7)]),
            self.unit("talaria-core", "engine", kind="test-integration-test", ext=("", "d")),
            self.unit("talaria-core", "talaria_core", profile="target/release"),
            self.unit("talaria-core", "talaria_core", profile="target/a-platform/release"),
        ]
        self.trim("--yes")
        for unit in live:
            self.kept(unit)

    def test_our_own_dependencies_do_not_make_a_variant(self):
        old = self.unit("talaria-app", "talaria_lib", deps=[("talaria_core", 1), ("serde", 7)])
        new = self.unit("talaria-app", "talaria_lib", deps=[("talaria_core", 2), ("serde", 7)])
        self.trim("--yes")
        self.gone(old)
        self.kept(new)

    def test_third_party_files_are_never_touched(self):
        theirs = self.unit("serde", "serde") + self.unit("serde", "serde")
        # A library of theirs that is called like a test of ours.
        theirs += self.unit("engine", "engine") + self.unit("engine", "engine")
        self.trim("--yes")
        self.kept(theirs)

    def test_hyphens_build_scripts_and_their_folders(self):
        folders = []
        for _ in range(2):
            made = self.unit("talaria-app", "talaria_app", kind="bin", ext=("", "d"))
            script = self.unit("talaria-app", "build-script-build", kind="build-script", ext=())
            digest = f"{self.number:016x}"
            out = self.file(f"target/debug/build/talaria-app-{digest}/build_script_build-{digest}")
            folders.append((made, script, out))
        self.trim("--yes")
        self.gone(folders[0][0] + folders[0][1] + [folders[0][2]])
        self.kept(folders[1][0] + folders[1][1] + [folders[1][2]])

    def test_files_of_ours_that_cargo_no_longer_knows(self):
        self.unit("talaria-core", "talaria_core")
        orphan = self.file("target/debug/deps/libtalaria_core-ffffffffffffffff.rlib")
        theirs = self.file("target/debug/deps/libother-eeeeeeeeeeeeeeee.rlib")
        unhashed = self.file("target/debug/deps/libtalaria_lib.a")
        self.trim("--yes")
        self.gone([orphan])
        self.kept([theirs, unhashed])

    def test_old_bundles_apks_and_releases(self):
        dmg = "target/release/bundle/dmg"
        self.file("target/release/.fingerprint/serde-1111111111111111/x")
        old = [self.file(f"{dmg}/Talaria_1.0.0_aarch64.dmg"),
               self.file("target/release/bundle/macos/rw.12.Talaria_1.0.1_aarch64.dmg"),
               self.file("target/apk/Talaria-1.0.0-android-arm64.apk"),
               self.file("target/release-out/1.9.0/a.dmg")]
        new = [self.file(f"{dmg}/Talaria_1.0.1_aarch64.dmg"),
               self.file(f"{dmg}/Talaria Sandbox_1.0.0_aarch64.dmg"),
               self.file("target/release/bundle/macos/Talaria.app/Contents/Info.plist"),
               self.file("target/apk/Talaria-1.0.1-android-arm64.apk"),
               self.file("target/apk/Talaria-Sandbox-android-arm64-debug.apk"),
               self.file("target/release-out/1.10.0/a.dmg")]
        self.trim("--yes")
        self.gone(old)
        self.kept(new)

    def test_links_are_not_followed(self):
        outside = Path(self.tmp.name) / "outside"
        outside.mkdir()
        (outside / "libtalaria_core-ffffffffffffffff.rlib").write_text("x")
        (outside / "1.0.0").mkdir()
        self.unit("talaria-core", "talaria_core")
        os.symlink(outside, self.root / "target/debug/examples")
        os.symlink(outside, self.root / "target/elsewhere")
        os.symlink(outside, self.root / "target/release-out")
        self.trim("--yes")
        self.assertEqual(len(list(outside.iterdir())), 2)

    def held(self, path):
        handle = open(path, "a")
        self.addCleanup(handle.close)
        fcntl.flock(handle, fcntl.LOCK_EX)
        return handle

    def test_waits_for_the_heavy_step_lock(self):
        old = self.unit("talaria-core", "talaria_core")
        self.unit("talaria-core", "talaria_core")
        lock = self.held(self.heavy)
        running = subprocess.Popen(
            [sys.executable, str(self.root / "scripts/trim.py"), "--yes"], env=self.env,
            stdout=subprocess.PIPE, text=True)
        self.addCleanup(running.kill)
        self.assertIn("waiting", running.stdout.readline())
        time.sleep(0.3)
        self.kept(old)
        lock.close()
        out, _ = running.communicate(timeout=20)
        self.assertEqual(running.returncode, 0, out)
        self.gone(old)

    def test_a_dry_run_and_a_holder_of_the_lock_do_not_wait(self):
        old = self.unit("talaria-core", "talaria_core")
        self.unit("talaria-core", "talaria_core")
        self.held(self.heavy)
        self.trim()
        self.env["HEAVY_STEP_HELD"] = "1"
        self.trim("--yes")
        self.gone(old)

    def test_a_profile_that_cargo_has_locked_is_left_alone(self):
        for name in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
            profile = f"target/{name[1:]}"
            old = self.unit("talaria-core", "talaria_core", profile=profile)
            self.unit("talaria-core", "talaria_core", profile=profile)
            lock = self.held(self.root / profile / name)
            self.assertIn("a build is running", self.trim("--yes"))
            self.kept(old)
            lock.close()

    def test_a_target_that_is_a_link_is_refused(self):
        os.symlink(self.tmp.name, self.root / "target")
        done = subprocess.run([sys.executable, str(self.root / "scripts/trim.py"), "--yes"],
                              env=self.env, capture_output=True, text=True, timeout=20)
        self.assertNotEqual(done.returncode, 0)


if __name__ == "__main__":
    unittest.main()
