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

- 8 GB Mac: one heavy step at a time across all sessions and repos. Build and test only through `make` or `./scripts/with-env.sh cargo …`, which wait their turn. Why: `docs/building.md`.
- Subagents build and test, each in its own worktree when they build side by side; the main session briefs, reviews and integrates. They use the session's model unless the user names another.
- Use the Mac as fully as is safe: run light work (reading, editing, reviews, device checks) side by side. Heavy steps queue by themselves.
- Test what you changed while working; run `make verify` once before merging.
- Release with `make release` in the main folder after merging: `docs/releasing.md`. Never delete that folder's `target/`; free disk with `make trim YES=1`.
- Worktrees: `wt switch --create <branch>`, never `git worktree add`. Remove them once merged, never with unsaved work.
- No language servers. Stop every process you start.
- This repo is public. Only invented data in code, tests, screenshots and issues.
- Test on the MacBook's built-in display only, never on the external BenQ monitor: apps and browser windows alike. The BenQ is the main display, so new windows land there; place the window first, then verify.
- Test in the Sandbox only. Never open System Settings or change permissions.
- Browser checks use the `ego-browser` skill, not agent-browser.
- Pin exact dependency versions, and add one only when needed.
