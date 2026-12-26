# Companions use a live link, not sync

A companion asks the engine for everything and the engine makes every change; the companion keeps only a read-only saved copy of what it last saw. We chose this over Mnemora's peer-to-peer sync because Talaria has one engine by definition, and because a module then works on every companion without any code of its own.

Only the companion ever connects. The Android app proves the Mac by a key learned at pairing and tries the addresses it knows (Wi-Fi, the `.local` name, Tailscale). A browser cannot hold a key that way, so it uses the Mac's Tailscale HTTPS address and needs Tailscale.

## Considered options

- **Two-way sync**: rejected. Every module would need merge rules, deletion markers and conflicts, and a phone still could not do the modules' work.
- **Queueing changes made while the engine is unreachable**: left out for now. An approval sent hours late may no longer be right.
- **Finding the Mac by searching the network**: rejected. Many routers block it, macOS and Android ask permission for it, and the pairing code already carries the addresses.
- **Plain HTTP on home Wi-Fi for browsers**: rejected. Mail and payments would be readable on the network, and iPadOS trusts no certificate for a home address.

## Consequences

- When the Mac is asleep or Talaria is closed, companions can only read their saved copy. Talaria does not keep the Mac awake.
- A paired device can do everything the Mac can. A lost one keeps that power until it is removed, and keeps its saved copy until it next reaches the Mac.
- A change whose answer is lost is asked for again under the same number, and the engine performs it at most once.
