# Companion link and Activity: contract

What the parts agree on. Reasons are in ADR 0002 and ADR 0003; words are in `GLOSSARY.md`; the approved screens are `design/prototypes/devices/`.

## Core: who is calling

```rust
/// Who asked for a change. `request` is the companion's number for it.
pub struct Caller { pub device_id: Option<String>, pub device: String, pub request: Option<String> }
impl Caller { pub fn here(engine: &Engine) -> Self } // the engine's own device, device_id None, no request number
pub fn dispatch(engine: &Engine, caller: &Caller, method: &str, params: Value) -> Result<Value, AppError>
```

`METHODS` in `api.rs` is still the whole API, device methods included. Core answers those with `Prerequisite` ("Devices are not available here."); the link answers them before they reach core.

## Activity (core, `activity.rs`, `activity.db`)

- `rusqlite =0.40.2`, features `bundled` only. WAL. `user_version` for the schema version. A database that cannot be opened is moved aside, a new one is started, and `EngineInfo.notice` says so, as with settings.
- Every changing method (`module_act`, `undo`, `module_set_enabled`, `settings_set`, `module_setting_set`, `module_data_remove`, and the device methods that change something) first stores a `started` entry and then completes it. If it cannot be stored the change does not run (`Io`, "Talaria could not record this, so nothing was changed.").
- States: `started`, `done`, `failed`. At launch any `started` entry becomes `unconfirmed`. A refusal by validation, not-found or prerequisite is **removed**, not kept: nothing happened.
- `(device_id, request)` is unique. The same request number again: `done` returns the stored result without running; still running waits for it; `unconfirmed` returns `ErrorCode::Unconfirmed`, "Your Mac did not confirm this. Check before trying again."; a stored refusal is simply run again (nothing happened the first time). The stored result is what `dispatch` returned, kept for 7 days and then cleared from the entry.
- Not recorded: reading, and layout-only shell settings (`sidebarWidth`, `sidebarCollapsed`, `figuresCollapsed`, `theme`, `textSize`). They are also not subject to "cannot store, does not run".
- `Change` gains `title: String`, `detail: String`, `item: Option<ItemRef>`: how Activity shows it. Never a message body, a setting's value or a secret. Settings read "Mail settings" / "Signature changed".
- `ModuleContext::record(Note { kind, title, detail, item, failed })` for what a module does by itself. A failed note with the same module, kind and title as that module's newest entry updates its time and count instead of adding another.
- `Engine::note(&Caller, Note)` for the link (devices paired, removed; browser access).
- Undo: the token stays with the entry. A successful `undo` marks the original entry `undone_at` and leaves no entry of its own. `Manifest.undo_survives_restart: bool`; when false, a module's tokens are cleared each time it starts. A `NotFound` from `undo` clears that token.
- `module_data_remove` deletes the module's entries, then its own entry remains ("Mail", "Data removed").
- `HomeContribution.activity` and `ActivityEntry.when: String` go. `HomeView.activity` is the newest 5 entries. Sample modules seed their past through `talaria_sandbox`, which starts `activity.db` afresh whenever its sample data starts afresh.

```ts
type ActivityEntry = { id: number; module: string | null; kind: string; title: string; detail: string;
  at: string /* local "2026-12-26T10:20" */; item: ItemRef | null; device: string; here: boolean /* the engine's own device */;
  state: 'done' | 'failed' | 'unconfirmed' | 'started'; count: number; undo: UndoToken | null; undoneAt: string | null }
type ActivityPage = { entries: ActivityEntry[] /* newest first, 50 */; next: number | null /* pass as before */;
  modules: string[]; devices: string[] /* everything that can be filtered by */ }
activity_page { before?: number; module?: string /* "talaria" for the shell */; device?: string; words?: string } -> ActivityPage
```

`words`: every word must occur in title, detail, module name or device, ignoring case. `%` and `_` are literal.

## Contracts of modules

`make bindings` also writes `contract`, the first 12 hex digits of the SHA-256 of a module's generated TypeScript, for Rust (`Manifest.contract: &'static str`, from a generated `contracts.rs`) and for the interface (`export const CONTRACT` in the module's `types.ts`). `ModuleInfo.contract` and `EngineInfo.contract` (of `bindings.ts`) carry them. The staleness test covers both files.

## Device methods

```ts
type DeviceKind = 'android' | 'browser'
type PairedDevice = { id: string; name: string; kind: DeviceKind; connected: boolean; lastSeen: string | null; current: boolean }
type PairingCode = { kind: DeviceKind; qr: string /* SVG path data */; qrSize: number /* modules per side */; address: string; code: string /* "4821 0937" */; secondsLeft: number }
type BrowserAccess = { enabled: boolean; state: 'off' | 'ready' | 'not_installed' | 'signed_out' | 'no_certificates' | 'port_in_use' | 'failed'; address: string | null }
type DevicesView = { devices: PairedDevice[]; pairing: PairingCode | null; browser: BrowserAccess }
devices_list null -> DevicesView
device_pair_start { kind: DeviceKind } -> DevicesView     // replaces any code being shown
device_pair_cancel null -> DevicesView
device_remove { id: string } -> DevicesView
browser_access_set { enabled: boolean } -> DevicesView
```

`pairing` becomes null when used, cancelled, run out (120 s) or after three wrong tries. Any change raises the engine's change signal.

## The link crate, `crates/talaria-link`

No Tauri. Depends on `talaria-core`. Two halves, `engine` and `companion`, over shared `net` and `pair`.

```rust
pub struct LinkConfig { data_dir: PathBuf, sandbox: bool, app_port: u16, browser_port: u16, https_port: u16, web: Arc<dyn WebFiles>, tailscale: Arc<dyn Tailscale>, addresses: Arc<dyn Addresses>, pace: Pace }
Link::start(engine: Arc<Engine>, config: LinkConfig) -> Result<Arc<Link>, AppError>
link.dispatch(&Caller, method, params) -> Result<Value, AppError>   // everything the host's own window calls
link.changed(changes)     // the host calls it from the engine's change listener
link.on_change(f)         // devices or pairing changed
link.stop()

Companion::open(data_dir, sandbox, vault: Arc<dyn Vault>, pace) -> Companion
companion.status() -> CompanionStatus      // { paired, engineName, reachable, removed }
companion.pair_link(&str) / pair_code(address, code) -> Result<CompanionStatus, AppError>
companion.unpair()
companion.call(method, params) -> Result<Value, AppError>  // Unreachable when it cannot be reached
companion.saved(method, params) -> Option<Saved { value, at, contract, current: Option<bool> }>
companion.foreground(bool); companion.network_changed(); companion.on_change(f)    // told whose data changed; a change of status says everything
companion.on_checking(f)   // a change's answer was lost and is being asked for again; once per change
```

New `ErrorCode`s: `unreachable`, `not_paired`, `unconfirmed`.

Ports (app, browser, https): real 47411, 47412, 47413; Sandbox 47421, 47422, 47423. If the app port is taken, use a free one and say it in the pairing code and `/hello`.

### Transport

HTTP/1.1 through `hyper`. TLS 1.3 only (`rustls`, `ring`). Both sides show a self-signed Ed25519 certificate and check only the key. An unknown client key is let in only while an Android code is showing, and then only to `/hello` and `/pair`. Limits: body 1 MB in, 16 MB out; header 16 KB; 64 connections; 10 s to finish a request's head and body.

- `GET /hello` -> `{ product: "talaria", protocol: 1, sandbox, version, contract, name, boot, addresses }`. This shape never changes. `boot` is new at each launch.
- `POST /call` `{ request?, method, params }` -> 200 result, or 4xx/5xx `AppError`. 401 `not_paired` for a removed device. 202 `{}` when the change with this request number is still running: the companion asks again shortly, for as long as it is told so.
- `GET /changes`: `text/event-stream`. `event: changed`, `event: removed`, and a comment every 10 s. The companion gives up after 25 s of silence.

The engine's side of the link counts the changes to what the engine holds (not those to devices or connections). `<boot>.<count>` names what it holds: the count only grows while the engine runs. It is sent as the header `talaria-state` of a `/call` answer, read before the answer was made so that the answer is at least that new, and of the `/changes` response, and as `{"state": …}` in the data of each `changed` event. An older engine sends none and an older companion ignores it. `/hello` does not carry it.

`changed` data may also name the modules that alone changed since what this stream said last: `{"state": …, "modules": ["mail"]}`. Without `modules` anything may have changed: settings, AI, devices, a module on or off, data removed, or a stream so far behind that the link's short log of changes no longer holds what it missed. An older engine sends no list and an older companion ignores it, so both keep working. A companion reads `engine_info`, `modules_list` and Home again after any change, and of the modules only those named.

The companion alone connects. It tries every known address at once and keeps the first that completes TLS with the pinned key, retries with backoff while in the foreground, drops pooled connections on resume and on a network change, and replaces its address list from `/hello` on each connect. Addresses given out: private IPv4, Tailscale's, and `<LocalHostName>.local`; never VM, container or other VPN interfaces.

Changes carry a request number (128 random bits, hex). When an answer is lost or slow the companion sends the same number again, and returns `unconfirmed` only after 30 s without reaching the engine. An answer of 202 counts as reaching it. Reads are simply retried once.

### Pairing

The QR for Android holds `talaria://pair?v=1&s=<0|1 sandbox>&k=<key hex>&p=<port>&a=<addr,addr>&t=<secret>`. For a browser, `https://<name>:<https_port>/pair#<secret>`. Secret: 128 random bits, base64url.

One exchange for Android, QR or typed: SPAKE2, password = secret or the 8 digits, then an HMAC each way over the transcript, which includes both TLS keys. With a QR the pinned key is also checked in TLS before anything is sent. Then names are swapped and both sides store the other.

A browser sends `{ secret }` or `{ code }` to `POST /pair` over the Tailscale address and may add `touch: true` when its screen is touched (an iPad's Safari calls itself a Mac, and is then named an iPad). It gets a 256-bit token in a cookie: `Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age` 400 days, renewed on use. Only its SHA-256 is stored.

Every wrong try counts, whichever way it came; the third ends the code. Sandbox and real refuse each other with a sentence saying so.

Stored on the Mac: `devices.json` and `link-key.pk8`, both mode 0600, written to a temporary file and renamed. `lastSeen` is stored at most once a minute.

### Removal

A companion erases what it keeps when the engine answers it with 401, not on `event: removed` alone: the event makes it ask again at once. The app listener keeps running until each removed Android device has been sent that 401, and for 60 s after, so a lost answer is asked for again. A removal the companion asked for itself (`device_remove` of its own id, or unpairing) leaves no "removed" notice, and pairing again clears an earlier one. The engine gives the companion its id in the last pairing answer.

### Browsers

The browser listener binds 127.0.0.1 only and runs while browser access is on. Every request must name the Tailscale host in `Host`, and `Origin` when present must match; changes need `content-type: application/json`. Interface files are public; `/call` and `/changes` need the cookie. Responses carry a strict `Content-Security-Policy`, `X-Content-Type-Options`, `Referrer-Policy: no-referrer` and `frame-ancestors 'none'`.

Tailscale is run through its command-line tool, looked for in fixed places, never through a shell. Read `status --json` and `serve status --json` first. Add only our own `https_port`; if that port already points elsewhere the state is `port_in_use` and nothing is touched. Turning access off removes only that port. Never Funnel.

### Saved copy

Successful `engine_info`, `modules_list`, `settings_get`, `home` and `module_query`, by method and parameters, with the time read. The newest 200 `module_query` answers beyond each module's `list`. One AES-256-GCM file per entry, names hashed; the key comes from the `Vault` (Android Keystore on a phone). Each entry keeps the contract it was read under: the module's for `module_query`, the engine's for the rest, taken from the `talaria-contract` header of the `/call` answer. Nothing is dropped when the Mac's contracts change: an old module shows its last copy, read only, and the interface shows only what it can read. A newer answer takes an entry's place only when the interface asked for it, which it does not for a module it has set aside. Each entry also keeps the `talaria-state` of its answer. It is `current` when that is what the open change stream last said the engine holds; while there is no stream, no numbered copy is current; an entry without a number is not judged. A change that names its modules leaves as current as before every `module_query` copy of the other modules, and the copy of `settings_get`; the copies of `engine_info`, `modules_list` and `home` must still match the state itself. For this the companion reads the two parts of a state, the start of the engine and its count: a copy stays current if it is of the same start and was read no earlier than the stream began, than the last change without a list, and than the last change that named its module. A new stream, another start of the engine or a change without a list leaves only the rule above. It is read on a cold start, at once and before the engine is asked, whether or not it is known to be current, with changes off until the engine has answered; when the engine does not answer; and also while a module's answer to a new view is on its way: the copy of that very question is shown meanwhile, and the answer then takes its place. While an answer to a new view is on its way, a copy that is not current is not shown, and neither is one read before this device last changed the module. An unjudged copy is not shown if anything may have changed since it was read, except Transactions', which records the past. Erased on removal and on unpairing, never otherwise.

## Interface: this device and the engine

`Transport` gains the device it runs on. `EngineInfo.platform` is about the engine only; nothing about layout, keys or menus may read it.

```ts
type DeviceInfo = { platform: 'macos' | 'android' | 'web'; name: string;
  role: 'engine' | 'companion' | 'samples' | 'none' /* none: not connected to anything */;
  engineName: string | null; removed: boolean; canPair: boolean }
transport.device(): Promise<DeviceInfo>
transport.saved?(method, params): Promise<{ value: unknown; at: number; contract: string; current?: boolean } | null>
transport.pair?: { scan(): Promise<DeviceInfo>; code(address: string | null, code: string): Promise<DeviceInfo>; leave(): Promise<DeviceInfo> }
```

Tauri commands behind it: `device`, `saved`, `pair_scan`, `pair_code`, `pair_leave`. Events `device-changed`, and `checking` while a lost answer is asked for again. In a browser: `/hello`, `/pair`, and `401` means `role: 'none'`.

`theme` and `textSize` are this device's own: a companion never sends them to the Mac.
