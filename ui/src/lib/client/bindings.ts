// Generated from Rust by `make bindings`. Do not edit by hand.

export type ActivityEntry = {
	id: number,
	module: string | null,
	kind: string,
	title: string,
	detail: string,
	at: string,
	item: ItemRef | null,
	device: string,
	here: boolean,
	state: "done" | "failed" | "unconfirmed" | "started",
	count: number,
	undo: UndoToken | null,
	undoneAt: string | null,
};

export type ActivityPage = {
	entries: ActivityEntry[],
	next: number | null,
	modules: string[],
	devices: string[],
};

export type AiChoice = { use: "default" } | { use: "off" } | { use: "connection"; id: string };

export type AiConnection = {
	id: string,
	name: string,
	target: AiTarget,
	hasKey: boolean,
	status: AiStatus,
	isDefault: boolean,
	lightModel?: string | null,
};

export type AiDraft = {
	id: string | null,
	name: string,
	target: AiTarget,
	key: string | null,
	light_model?: string | null,
};

export type AiFound = {
	tool: AiTool,
	signedIn: boolean | null,
};

export type AiModuleChoice = {
	module: string,
	choice: AiChoice,
};

export type AiRequestPage = {
	requests: AiRequestRow[],
	next: number | null,
};

export type AiRequestRow = {
	id: number,
	at: string,
	name: string,
	label: string,
	connection: string,
	model: string | null,
	outcome: string,
	tokensIn: number | null,
	tokensOut: number | null,
	usd: number | null,
	workedOut: boolean,
	seconds: number | null,
	fate: string | null,
	edited: number | null,
};

export type AiStatus = { state: "untested" } | { state: "testing" } | { state: "working" } | { state: "failed"; reason: string };

export type AiTarget = { kind: "endpoint"; address: string; model: string } | { kind: "tool"; tool: AiTool; model: string | null; token_file: string | null };

export type AiTool = "claude" | "codex" | "command_code";

export type AiTotals = {
	requests: number,
	failed: number,
	tokensIn: number | null,
	tokensOut: number | null,
	fresh: number | null,
	cacheRead: number | null,
	cacheWritten: number | null,
	thinking: number | null,
	usd: number | null,
	usdWorkedOut: number | null,
	priced: number,
	noCost: number,
};

export type AiUsageDay = {
	date: string,
	module: string | null,
	name: string,
	total: AiTotals,
};

export type AiUsageGroup = {
	name: string | null,
	total: AiTotals,
};

export type AiUsageRow = {
	module: string | null,
	name: string,
	purpose: string,
	label: string,
	total: AiTotals,
	medianSeconds: number | null,
};

export type AiUsageView = {
	total: AiTotals,
	rows: AiUsageRow[],
	models: AiUsageGroup[],
	connections: AiUsageGroup[],
	days: AiUsageDay[],
	unpriced: string[],
};

export type AiView = {
	tools: boolean,
	connections: AiConnection[],
	modules: AiModuleChoice[],
};

export type AppError = {
	code: ErrorCode,
	message: string,
	details: string | null,
};

export type BrowserAccess = {
	enabled: boolean,
	state: "off" | "ready" | "not_installed" | "signed_out" | "no_certificates" | "port_in_use" | "failed",
	address: string | null,
};

export type ComingUp = {
	date: string,
	title: string,
	item: ItemRef | null,
};

export type CoreSettings = {
	theme: "system" | "light" | "dark",
	textSize: "small" | "standard" | "large" | "extra_large",
	scene: "follow" | "dawn" | "day" | "dusk" | "night",
	sidebarWidth: number,
	sidebarCollapsed: boolean,
	figuresCollapsed: boolean,
	figuresOrder: string[],
	figuresHidden: string[],
	menuBarIcon: boolean,
	openAtLogin: boolean,
};

export type DeviceKind = "android" | "browser";

export type DevicesView = {
	devices: PairedDevice[],
	pairing: PairingCode | null,
	browser: BrowserAccess,
};

export type EngineInfo = {
	version: string,
	sandbox: boolean,
	deviceName: string,
	platform: "macos" | "android" | "other",
	status: { state: "ready" } | { state: "missing"; prerequisites: Prerequisite[] } | { state: "no_engine" },
	dataFolder: string,
	notice: string | null,
	contract: string,
};

export type ErrorCode = "validation" | "not_found" | "prerequisite" | "module_failed" | "io" | "internal" | "unreachable" | "not_paired" | "ai" | "unconfirmed";

export type Figure = {
	value: string,
	unit: string,
	detail: string | null,
	bar: {
	segments: ({
		label: string,
		value: number,
		display: string,
		colour: string | null,
	})[],
	total: number,
} | null,
	link: {
	label: string,
	item: ItemRef,
} | null,
};

export type HomeView = {
	now: {
		date: string,
		time: string,
	},
	waiting: WaitingItem[],
	figures: ModuleFigures[],
	fresh: {
		module: string,
		heading: string,
		rows: {
			item: ItemRef,
			title: string,
			subtitle: string,
			when: string,
		}[],
	}[],
	comingUp: ComingUp[],
	activity: ActivityEntry[],
};

export type ItemRef = {
	module: string,
	id: string,
};

export type ModuleFigures = {
	module: string,
	figure: Figure,
};

export type ModuleInfo = {
	id: string,
	name: string,
	description: string,
	prerequisites: Prerequisite[],
	status: ModuleState,
	settings: SettingDef[],
	contract: string,
	links: ModuleLink[],
};

export type ModuleLink = {
	from: string,
	setting: string,
	unavailable: string | null,
};

export type ModuleState = { state: "off" } | { state: "on" } | { state: "failed"; reason: string };

export type Outcome = {
	message: string,
	undo: UndoToken | null,
};

export type PairedDevice = {
	id: string,
	name: string,
	kind: DeviceKind,
	connected: boolean,
	lastSeen: string | null,
	current: boolean,
};

export type PairingCode = {
	kind: DeviceKind,
	qr: string,
	qrSize: number,
	address: string,
	code: string,
	secondsLeft: number,
};

export type Prerequisite = {
	id: string,
	label: string,
	met: boolean,
};

export type SettingControl = { type: "toggle"; default: boolean } | { type: "choice"; default: string; options: {
	value: string,
	label: string,
}[] } | { type: "text"; default: string; multiline: boolean; placeholder: string | null };

export type SettingDef = {
	key: string,
	label: string,
	help: string | null,
	group: string | null,
	control: SettingControl,
};

export type SettingValue = boolean | string;

export type UndoToken = {
	module: string,
	token: string,
};

export type WaitingItem = {
	item: ItemRef,
	title: string,
	subtitle: string,
	since: string,
	action: string,
	quickAct: {
	name: string,
	input: unknown,
} | null,
};

/** Every call: method name, its parameters and its result. */
export type Api = {
	engine_info: { params: null; result: EngineInfo };
	modules_list: { params: null; result: ModuleInfo[] };
	module_set_enabled: { params: { id: string; enabled: boolean }; result: ModuleInfo[] };
	settings_get: { params: null; result: CoreSettings };
	settings_set: { params: { patch: Partial<CoreSettings> }; result: CoreSettings };
	module_settings_get: { params: { id: string }; result: Record<string, SettingValue> };
	module_setting_set: { params: { id: string; key: string; value: SettingValue }; result: Record<string, SettingValue> };
	module_data_remove: { params: { id: string }; result: Outcome };
	home: { params: null; result: HomeView };
	module_query: { params: { module: string; name: string; input: unknown }; result: unknown };
	module_act: { params: { module: string; name: string; input: unknown }; result: Outcome };
	undo: { params: { undo: UndoToken }; result: Outcome };
	activity_page: { params: { before?: number; module?: string; device?: string; words?: string }; result: ActivityPage };
	devices_list: { params: null; result: DevicesView };
	device_pair_start: { params: { kind: DeviceKind }; result: DevicesView };
	device_pair_cancel: { params: null; result: DevicesView };
	device_remove: { params: { id: string }; result: DevicesView };
	browser_access_set: { params: { enabled: boolean }; result: DevicesView };
	ai_view: { params: null; result: AiView };
	ai_usage: { params: { period: "month" | "all" }; result: AiUsageView };
	ai_requests: { params: { before?: number }; result: AiRequestPage };
	ai_found: { params: null; result: AiFound[] };
	ai_models: { params: { address: string; key: string | null; id: string | null }; result: string[] };
	ai_connection_save: { params: { draft: AiDraft }; result: AiView };
	ai_connection_remove: { params: { id: string }; result: Outcome };
	ai_connection_test: { params: { id: string }; result: AiView };
	ai_default_set: { params: { id: string }; result: AiView };
	ai_module_set: { params: { module: string; choice: AiChoice }; result: AiView };
};

export const CONTRACT = "2d632376458a";
