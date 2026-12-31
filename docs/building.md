# Building and testing fast on this Mac

An M2 with 8 GB, often shared by several sessions in several repos. Measured on 30 and 31 Dec 2026, with a one-line change.

## What was slow, and what holds now

| Mistake | Cost | Now |
|---|---|---|
| Releases were built in worktrees, which were then removed with their compiled code. New worktrees had nothing to copy | Mac app 543 s instead of 123 s | `make release` builds in the main folder; its `target/` is never deleted |
| Several builds and test suites at once | The same Mac app took 508 s. Two full sessions left 6% of memory free, and correct code failed its tests | One heavy step at a time on the whole Mac |
| Git gives every file of a new worktree a new date, so all our crates compiled again, and each worktree took 4.3 GB of its own | First test compile about 50 s | `scripts/keep-dates.sh` keeps the main folder's dates: 13 s, and 0.9 GB |
| The version was bumped in `Cargo.toml` | Every crate of ours compiled again (Mac app 123 s instead of 63 s), and each bump left about 3 GB | It stays `0.0.0` there; the real one is in `src-tauri/tauri.conf.json` and `ui/package.json` |
| The 70 Rust test programs ran one after another | 162 s instead of 47 s | `make verify` runs six at a time, longest first |
| The Rust and interface tests ran side by side | 374 s for every check, and 24 tests passed only when run again alone | `make verify` runs the two suites in turn, then the light checks together: 159 s |
| The interface tests used 2 workers | 180 s beside the Rust tests; 83 s in turn with 4 workers on threads | Set in `ui/vite.config.ts`. 6 or 8 workers saved about 10 s and made the Mac swap |
| The phone app and both Sandboxes were built for every release | The Sandboxes alone took 11 of 27 minutes for 0.15.0 | The phone app only when it is affected, a Sandbox only for testing |

A new worktree with a one-line change now takes 17 s to compile the tests, 10 s to lint and 49 s to build the Mac app. Before, the app alone took 543 s.

## One heavy step at a time

`scripts/with-env.sh` takes one lock for the whole Mac, `~/Library/Caches/heavy-step.lock`, before cargo builds, checks and tests, Gradle and the interface tests. What stays open (`make serve`, `make dev`) and short steps such as the interface build do not wait. Who comes first goes first. It says who holds the lock, and frees it however it ends. Whoever has it uses 8 jobs. Another repo joins by using the same lock file in its own wrapper.

Free memory alone does not say whether there is room: it still read 45% while the load was 95 on 8 cores.

## Do not

- Run the two test suites side by side, even in one session.
- Run more test programs at once: 8 and 12 were slower than 6, and timing-sensitive tests failed.
- Build the apps during the checks: it gained nothing, even for one session.
- Share one `target/` between worktrees: they overwrite each other's crates and app bundles, so a release could hold another branch's code.
- Blame the code for a test that failed under load. `make verify` runs a failed test again alone and names it. One that keeps needing this is a test to repair.

## Disk

A copied `target/` takes no space until a build changes a file: a new worktree adds about 1 GB. Old builds of our own crates are never deleted by cargo. `make trim` shows what old builds can go, and `make trim YES=1` deletes them.
