//! The shapes that cross the API. `make bindings` turns them into TypeScript.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use specta_typescript::{Number, Unknown};

/// Something the engine or a module needs, and whether this device has it.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Prerequisite {
    /// Capability id.
    pub id: String,
    /// What it is, for the user.
    pub label: String,
    /// Whether this device has it.
    pub met: bool,
}

/// Whether a module is running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum ModuleState {
    /// Turned off.
    Off,
    /// Running.
    On,
    /// Set aside after a failure; enabling again retries.
    Failed {
        /// Why, for the user.
        reason: String,
    },
}

/// A module as listed in Settings.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ModuleInfo {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// One line about it.
    pub description: String,
    /// What it needs.
    pub prerequisites: Vec<Prerequisite>,
    /// Whether it is running.
    pub status: ModuleState,
    /// The settings it declares.
    pub settings: Vec<SettingDef>,
    /// Which shape of its queries and actions it speaks.
    pub contract: String,
    /// What it may get from other modules, when the user allows it.
    pub links: Vec<ModuleLink>,
}

/// A module's way to another's offer, as its settings show it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ModuleLink {
    /// The module that gives.
    pub from: String,
    /// The setting that allows it.
    pub setting: String,
    /// Why it could not give now, such as being turned off.
    pub unavailable: Option<String>,
}

/// One setting a module declares.
#[derive(Debug, Clone, Serialize, Type)]
pub struct SettingDef {
    /// Key within the module.
    pub key: String,
    /// Label.
    pub label: String,
    /// Explanation.
    pub help: Option<String>,
    /// Heading it sits under.
    pub group: Option<String>,
    /// The control that edits it.
    pub control: SettingControl,
}

/// One option of a choice setting.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct ChoiceOption {
    /// Stored value.
    pub value: String,
    /// Shown text.
    pub label: String,
}

/// The kind of control and its default.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingControl {
    /// On or off.
    Toggle {
        /// Value until changed.
        default: bool,
    },
    /// One of a list.
    Choice {
        /// Value until changed.
        default: String,
        /// What can be chosen.
        options: Vec<ChoiceOption>,
    },
    /// Free text.
    Text {
        /// Value until changed.
        default: String,
        /// Whether line breaks are allowed.
        multiline: bool,
        /// Hint shown when empty.
        placeholder: Option<String>,
    },
}

/// The value of a module setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(untagged)]
pub enum SettingValue {
    /// A toggle.
    Bool(bool),
    /// A choice or text.
    Text(String),
}

/// Module settings by key.
pub type SettingValues = BTreeMap<String, SettingValue>;

/// Colour theme.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
#[specta(inline)]
pub enum Theme {
    /// Follow the device.
    #[default]
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// How large Talaria draws its words, on top of the system's text size.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
#[specta(inline)]
pub enum TextSize {
    /// Smaller.
    Small,
    /// As designed.
    #[default]
    Standard,
    /// Larger.
    Large,
    /// Largest.
    ExtraLarge,
}

/// The light on the landscape.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
#[specta(inline)]
pub enum Scene {
    /// Follow the time of day.
    #[default]
    Follow,
    /// Dawn.
    Dawn,
    /// Day.
    Day,
    /// Dusk.
    Dusk,
    /// Night.
    Night,
}

/// Settings of the shell itself.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
// Independent switches, stored by name.
#[allow(clippy::struct_excessive_bools)]
pub struct CoreSettings {
    /// Colour theme.
    pub theme: Theme,
    /// Text size, each device's own.
    pub text_size: TextSize,
    /// Landscape light.
    pub scene: Scene,
    /// Sidebar width in points.
    pub sidebar_width: u32,
    /// Sidebar narrowed to icons.
    pub sidebar_collapsed: bool,
    /// Home figures hidden as a panel.
    pub figures_collapsed: bool,
    /// Module ids in the order their figures appear on Home. Unlisted modules follow, in registry order.
    pub figures_order: Vec<String>,
    /// Modules whose figures are not shown.
    pub figures_hidden: Vec<String>,
    /// Show the menu bar icon.
    pub menu_bar_icon: bool,
    /// Open Talaria at login.
    pub open_at_login: bool,
}

impl Default for CoreSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            text_size: TextSize::Standard,
            scene: Scene::Follow,
            sidebar_width: 232,
            sidebar_collapsed: false,
            figures_collapsed: false,
            figures_order: Vec::new(),
            figures_hidden: Vec::new(),
            menu_bar_icon: false,
            open_at_login: false,
        }
    }
}

/// Whether this device can act as the engine.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
#[specta(inline)]
pub enum EngineStatus {
    /// It can.
    Ready,
    /// It lacks something.
    Missing {
        /// What it needs.
        prerequisites: Vec<Prerequisite>,
    },
    /// This device cannot be the engine and is not connected to one, as on a phone.
    NoEngine,
}

/// The operating system Talaria runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
#[specta(inline)]
pub enum Platform {
    /// macOS.
    Macos,
    /// Android.
    Android,
    /// Anything else.
    Other,
}

/// About this engine.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    /// Talaria version.
    pub version: String,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// Name of the device.
    pub device_name: String,
    /// Operating system.
    pub platform: Platform,
    /// `no_engine`: this device cannot be the engine and is not connected to one, as on a phone.
    pub status: EngineStatus,
    /// Where data is kept.
    pub data_folder: String,
    /// Set when something was recovered at launch, such as an unreadable settings file.
    pub notice: Option<String>,
    /// Which shape of the API it speaks.
    pub contract: String,
}

/// Points at one item inside a module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ItemRef {
    /// Module id.
    pub module: String,
    /// Item id within the module.
    pub id: String,
}

impl ItemRef {
    /// A reference to `id` in `module`.
    pub fn new(module: &str, id: &str) -> Self {
        Self {
            module: module.into(),
            id: id.into(),
        }
    }
}

/// An action a row button can run directly.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct QuickAct {
    /// Action name.
    pub name: String,
    /// Its input.
    #[specta(type = Unknown)]
    pub input: Value,
}

/// Something that cannot move on until the user acts.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WaitingItem {
    /// What it is about.
    pub item: ItemRef,
    /// Title.
    pub title: String,
    /// Second line.
    pub subtitle: String,
    /// Short wait, such as "2 h" or "today".
    pub since: String,
    /// Row button label.
    pub action: String,
    /// Present when the button can act at once instead of opening the item.
    pub quick_act: Option<QuickAct>,
}

/// One part of a figure's bar.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct BarSegment {
    /// What it is.
    pub label: String,
    /// Size.
    #[specta(type = Number)]
    pub value: f64,
    /// Size as shown.
    pub display: String,
    /// The name of its colour, such as "blue", where the module says which. None takes the
    /// colours of the module's screen in turn.
    pub colour: Option<String>,
}

/// A bar split into parts.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct Bar {
    /// The parts.
    pub segments: Vec<BarSegment>,
    /// The full width of the bar.
    #[specta(type = Number)]
    pub total: f64,
}

/// A line under a figure that opens an item.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct FigureLink {
    /// Text.
    pub label: String,
    /// What it opens.
    pub item: ItemRef,
}

/// A number a module offers to Home.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Figure {
    /// The number as shown.
    pub value: String,
    /// What it counts.
    pub unit: String,
    /// A line under it.
    pub detail: Option<String>,
    /// Breakdown.
    pub bar: Option<Bar>,
    /// Shortcut to an item.
    pub link: Option<FigureLink>,
}

/// A figure and whose it is.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ModuleFigures {
    /// Module id.
    pub module: String,
    /// The figure.
    pub figure: Figure,
}

/// `date` is an ISO date.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ComingUp {
    /// ISO date.
    pub date: String,
    /// What happens.
    pub title: String,
    /// Related item.
    pub item: Option<ItemRef>,
}

/// How a change ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
#[specta(inline)]
pub enum ActivityState {
    /// It was made.
    Done,
    /// It was tried and failed.
    Failed,
    /// Talaria stopped before it could tell.
    Unconfirmed,
    /// It is running.
    Started,
}

/// One entry of Activity.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    /// Its number.
    pub id: u32,
    /// Module id; absent for Talaria itself.
    pub module: Option<String>,
    /// What sort of change.
    pub kind: String,
    /// Title.
    pub title: String,
    /// Second line.
    pub detail: String,
    /// Local date and time, such as `2026-12-26T10:20`.
    pub at: String,
    /// Related item.
    pub item: Option<ItemRef>,
    /// The device that asked.
    pub device: String,
    /// Whether that was the engine's own device.
    pub here: bool,
    /// How it ended.
    pub state: ActivityState,
    /// How many times in a row, for repeated failures.
    pub count: u32,
    /// How to take it back.
    pub undo: Option<UndoToken>,
    /// When it was taken back.
    pub undone_at: Option<String>,
}

/// A page of Activity.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ActivityPage {
    /// Newest first, at most 50.
    pub entries: Vec<ActivityEntry>,
    /// Pass as `before` for the next page.
    pub next: Option<u32>,
    /// Every module that can be filtered by; `talaria` is the shell.
    pub modules: Vec<String>,
    /// Every device that can be filtered by.
    pub devices: Vec<String>,
}

/// Something done without being asked through the API, to keep in Activity.
/// Never put a message body, a setting's value or a secret in it.
#[derive(Debug, Clone, Default)]
pub struct Note {
    /// What sort of thing.
    pub kind: String,
    /// Title.
    pub title: String,
    /// Second line.
    pub detail: String,
    /// Related item.
    pub item: Option<ItemRef>,
    /// Whether it did not work.
    pub failed: bool,
}

/// Who asked for a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// The paired device's id; absent for the engine's own device.
    pub device_id: Option<String>,
    /// The device's name.
    pub device: String,
    /// The companion's number for this change.
    pub request: Option<String>,
}

impl Caller {
    /// The engine's own device.
    pub fn here(engine: &crate::Engine) -> Self {
        Self {
            device_id: None,
            device: engine.device_name().into(),
            request: None,
        }
    }
}

/// What a paired device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    /// The Android app.
    Android,
    /// A web browser.
    Browser,
}

/// A companion the engine recognises.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: DeviceKind,
    /// Whether it is connected now.
    pub connected: bool,
    /// When it was last heard from.
    pub last_seen: Option<String>,
    /// Whether it is the one asking.
    pub current: bool,
}

/// The code being shown to pair a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PairingCode {
    /// What may use it.
    pub kind: DeviceKind,
    /// SVG path data of the QR code.
    pub qr: String,
    /// Modules per side.
    pub qr_size: u32,
    /// Where the engine is reached.
    pub address: String,
    /// The code to type.
    pub code: String,
    /// Time before it runs out.
    pub seconds_left: u32,
}

/// Why browsers can or cannot connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
#[specta(inline)]
pub enum BrowserState {
    /// Turned off.
    Off,
    /// Browsers can connect.
    Ready,
    /// Tailscale is not installed.
    NotInstalled,
    /// Tailscale is signed out.
    SignedOut,
    /// Tailscale has no HTTPS certificates.
    NoCertificates,
    /// The port is used by something else.
    PortInUse,
    /// It did not work.
    Failed,
}

/// Access from web browsers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct BrowserAccess {
    /// Whether the user turned it on.
    pub enabled: bool,
    /// How it is going.
    pub state: BrowserState,
    /// Where to point a browser.
    pub address: Option<String>,
}

/// Paired devices and how to add one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DevicesView {
    /// Paired devices.
    pub devices: Vec<PairedDevice>,
    /// The code being shown, if any.
    pub pairing: Option<PairingCode>,
    /// Access from web browsers.
    pub browser: BrowserAccess,
}

/// A new thing to notice.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct FreshRow {
    /// What it opens.
    pub item: ItemRef,
    /// Title.
    pub title: String,
    /// Second line.
    pub subtitle: String,
    /// When, as shown.
    pub when: String,
}

/// A module's newest things, at most three.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct Fresh {
    /// Module id.
    pub module: String,
    /// Section heading.
    pub heading: String,
    /// The rows.
    pub rows: Vec<FreshRow>,
}

/// The current date and time on the engine.
#[derive(Debug, Clone, Serialize, Type)]
#[specta(inline)]
pub struct Now {
    /// ISO date.
    pub date: String,
    /// 24-hour time.
    pub time: String,
}

/// Everything Home shows.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    /// Engine time.
    pub now: Now,
    /// Waiting items, longest waiting first.
    pub waiting: Vec<WaitingItem>,
    /// Figures in the user's order.
    pub figures: Vec<ModuleFigures>,
    /// Newest unread or new things a module wants noticed, at most three.
    pub fresh: Vec<Fresh>,
    /// Soonest first.
    pub coming_up: Vec<ComingUp>,
    /// Newest first.
    pub activity: Vec<ActivityEntry>,
}

/// Takes one action back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct UndoToken {
    /// Module id.
    pub module: String,
    /// The module's own token.
    pub token: String,
}

/// The result of changing something.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Outcome {
    /// What happened, for the user.
    pub message: String,
    /// Present where it can be undone.
    pub undo: Option<UndoToken>,
}
