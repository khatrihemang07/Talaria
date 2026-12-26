// Generated from Rust by `make bindings`. Do not edit by hand.

export type ActivityEntry = {
	title: string,
	detail: string,
	when: string,
	item: ItemRef | null,
	undo: UndoToken | null,
};

export type AppError = {
	code: ErrorCode,
	message: string,
	details: string | null,
};

export type ComingUp = {
	date: string,
	title: string,
	item: ItemRef | null,
};

export type CoreSettings = {
	theme: "system" | "light" | "dark",
	scene: "follow" | "dawn" | "day" | "dusk" | "night",
	sidebarWidth: number,
	sidebarCollapsed: boolean,
	figuresCollapsed: boolean,
	figuresOrder: string[],
	figuresHidden: string[],
	menuBarIcon: boolean,
	openAtLogin: boolean,
};

export type EngineInfo = {
	version: string,
	sandbox: boolean,
	deviceName: string,
	platform: "macos" | "android" | "other",
	status: { state: "ready" } | { state: "missing"; prerequisites: Prerequisite[] } | { state: "no_engine" },
	dataFolder: string,
	notice: string | null,
};

export type ErrorCode = "validation" | "not_found" | "prerequisite" | "module_failed" | "io" | "internal";

export type Figure = {
	value: string,
	unit: string,
	detail: string | null,
	bar: {
	segments: {
		label: string,
		value: number,
		display: string,
	}[],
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
};

export type ModuleState = { state: "off" } | { state: "on" } | { state: "failed"; reason: string };

export type Outcome = {
	message: string,
	undo: UndoToken | null,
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
};
