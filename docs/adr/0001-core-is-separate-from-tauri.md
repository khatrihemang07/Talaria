# The core knows nothing about Tauri

The engine (modules, settings, waiting items, activity) lives in `crates/talaria-core`, which has no Tauri dependency. The Mac app is a thin host around it: window, menus and one command that forwards calls. One Mac will later serve web, Android and iPad companions, so the same calls must work over a transport other than Tauri's. The sandbox dev server already uses that second path, which keeps the separation honest.

## Considered options

- **Tauri commands as the API**: less code today, but every companion feature would mean re-implementing them behind another transport.
- **A separate background service**: rejected for now. It is harder to install, update and debug, and nothing needs the engine once the app has quit.
