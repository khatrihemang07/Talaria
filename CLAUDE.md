## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels, unchanged. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Architecture and design

Read `docs/architecture.md` before changing Rust or adding a module, and `design/DESIGN.md` before changing the interface. `design/reference/talaria.html` is the approved design; match it.

## Working rules

- 8 GB Mac: run cargo through `make`, and prefer `cargo check`. Build and test as much in parallel as memory allows, counting other sessions. Look at `memory_pressure` before each heavy step: at 40% free or more, `CARGO_BUILD_JOBS=4` and several builds at once; from 25% to 40%, 2 jobs; below 25%, wait. No language servers. Stop every process you start.
- Need a worktree? Use `wt switch --create <branch>`, never `git worktree add`: it shares compiled dependencies.
- This repo is public. Only invented data in code, tests, screenshots and issues.
- Test on the MacBook's built-in display only, never on the external BenQ monitor: apps and browser windows alike. The BenQ is the main display, so new windows land there; place the window first, then verify.
- Test in the Sandbox only. Never open System Settings or change permissions.
- Browser checks use the `ego-browser` skill, not agent-browser.
- Pin exact dependency versions, and add one only when needed.
