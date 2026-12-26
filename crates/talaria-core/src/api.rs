//! The whole API, shared by every transport.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::activity::Filter;
use crate::{AiChoice, AiDraft, AppError, Caller, Engine, ErrorCode, SettingValue, UndoToken};

/// Every method with its parameters and result, as TypeScript.
pub const METHODS: &[(&str, &str, &str)] = &[
    ("engine_info", "null", "EngineInfo"),
    ("modules_list", "null", "ModuleInfo[]"),
    (
        "module_set_enabled",
        "{ id: string; enabled: boolean }",
        "ModuleInfo[]",
    ),
    ("settings_get", "null", "CoreSettings"),
    (
        "settings_set",
        "{ patch: Partial<CoreSettings> }",
        "CoreSettings",
    ),
    (
        "module_settings_get",
        "{ id: string }",
        "Record<string, SettingValue>",
    ),
    (
        "module_setting_set",
        "{ id: string; key: string; value: SettingValue }",
        "Record<string, SettingValue>",
    ),
    ("module_data_remove", "{ id: string }", "Outcome"),
    ("home", "null", "HomeView"),
    (
        "module_query",
        "{ module: string; name: string; input: unknown }",
        "unknown",
    ),
    (
        "module_act",
        "{ module: string; name: string; input: unknown }",
        "Outcome",
    ),
    ("undo", "{ undo: UndoToken }", "Outcome"),
    (
        "activity_page",
        "{ before?: number; module?: string; device?: string; words?: string }",
        "ActivityPage",
    ),
    ("devices_list", "null", "DevicesView"),
    ("device_pair_start", "{ kind: DeviceKind }", "DevicesView"),
    ("device_pair_cancel", "null", "DevicesView"),
    ("device_remove", "{ id: string }", "DevicesView"),
    ("browser_access_set", "{ enabled: boolean }", "DevicesView"),
    ("ai_view", "null", "AiView"),
    ("ai_usage", "{ period: \"month\" | \"all\" }", "AiUsageView"),
    ("ai_requests", "{ before?: number }", "AiRequestPage"),
    ("ai_found", "null", "AiFound[]"),
    (
        "ai_models",
        "{ address: string; key: string | null; id: string | null }",
        "string[]",
    ),
    ("ai_connection_save", "{ draft: AiDraft }", "AiView"),
    ("ai_connection_remove", "{ id: string }", "Outcome"),
    ("ai_connection_test", "{ id: string }", "AiView"),
    ("ai_default_set", "{ id: string }", "AiView"),
    (
        "ai_module_set",
        "{ module: string; choice: AiChoice }",
        "AiView",
    ),
];

/// The methods of [`METHODS`] that only the link can answer.
pub const DEVICE_METHODS: [&str; 5] = [
    "devices_list",
    "device_pair_start",
    "device_pair_cancel",
    "device_remove",
    "browser_access_set",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetEnabled {
    id: String,
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetSettings {
    patch: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetModuleSetting {
    id: String,
    key: String,
    value: SettingValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModuleCall {
    module: String,
    name: String,
    #[serde(default)]
    input: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Undo {
    undo: UndoToken,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    before: Option<u32>,
    module: Option<String>,
    device: Option<String>,
    words: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    period: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Older {
    before: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Models {
    address: String,
    key: Option<String>,
    id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveConnection {
    draft: AiDraft,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetModuleAi {
    module: String,
    choice: AiChoice,
}

/// Reads a call's parameters or a module's input; `null` counts as empty.
pub fn read<T: DeserializeOwned>(params: Value) -> Result<T, AppError> {
    let params = if params.is_null() {
        Value::Object(Map::new())
    } else {
        params
    };
    serde_json::from_value(params).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::validation("The request was not understood.")
    })
}

fn reply(result: impl Serialize) -> Result<Value, AppError> {
    serde_json::to_value(result).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::new(ErrorCode::Internal, "The reply could not be written.")
    })
}

/// Runs `method` with `params` against `engine`, for `caller`.
pub fn dispatch(
    engine: &Engine,
    caller: &Caller,
    method: &str,
    params: Value,
) -> Result<Value, AppError> {
    match method {
        "engine_info" => read::<NoParams>(params).and_then(|_| reply(engine.info())),
        "modules_list" => read::<NoParams>(params).and_then(|_| reply(engine.modules())),
        "module_set_enabled" => {
            let p: SetEnabled = read(params)?;
            reply(engine.set_enabled(caller, &p.id, p.enabled)?)
        }
        "settings_get" => read::<NoParams>(params).and_then(|_| reply(engine.settings())),
        "settings_set" => {
            let p: SetSettings = read(params)?;
            reply(engine.set_settings(caller, &p.patch)?)
        }
        "module_settings_get" => {
            let p: Id = read(params)?;
            reply(engine.module_settings(&p.id)?)
        }
        "module_setting_set" => {
            let p: SetModuleSetting = read(params)?;
            reply(engine.set_module_setting(caller, &p.id, &p.key, p.value)?)
        }
        "module_data_remove" => {
            let p: Id = read(params)?;
            reply(engine.remove_data(caller, &p.id)?)
        }
        "home" => read::<NoParams>(params).and_then(|_| reply(engine.home())),
        "module_query" => {
            let p: ModuleCall = read(params)?;
            engine.query(&p.module, &p.name, p.input)
        }
        "module_act" => {
            let p: ModuleCall = read(params)?;
            reply(engine.act(caller, &p.module, &p.name, p.input)?)
        }
        "undo" => {
            let p: Undo = read(params)?;
            reply(engine.undo(caller, &p.undo)?)
        }
        "activity_page" => {
            let p: Page = read(params)?;
            reply(engine.activity_page(&Filter {
                before: p.before,
                module: p.module.as_deref(),
                device: p.device.as_deref(),
                words: p.words.as_deref(),
            })?)
        }
        _ if DEVICE_METHODS.contains(&method) => Err(AppError::new(
            ErrorCode::Prerequisite,
            "Devices are not available here.",
        )),
        _ => ai(engine, caller, method, params),
    }
}

/// The `ai_*` methods, and the answer for a method there is none of.
fn ai(engine: &Engine, caller: &Caller, method: &str, params: Value) -> Result<Value, AppError> {
    match method {
        "ai_view" => read::<NoParams>(params).and_then(|_| reply(engine.ai_view())),
        "ai_usage" => {
            let p: Usage = read(params)?;
            reply(engine.ai_usage(&p.period)?)
        }
        "ai_requests" => {
            let p: Older = read(params)?;
            reply(engine.ai_requests(p.before)?)
        }
        "ai_found" => read::<NoParams>(params).and_then(|_| reply(engine.ai_found()?)),
        "ai_models" => {
            let p: Models = read(params)?;
            reply(engine.ai_models(&p.address, p.key.as_deref(), p.id.as_deref())?)
        }
        "ai_connection_save" => {
            let p: SaveConnection = read(params)?;
            reply(engine.ai_connection_save(caller, &p.draft)?)
        }
        "ai_connection_remove" => {
            let p: Id = read(params)?;
            reply(engine.ai_connection_remove(caller, &p.id)?)
        }
        "ai_connection_test" => {
            let p: Id = read(params)?;
            reply(engine.ai_connection_test(&p.id)?)
        }
        "ai_default_set" => {
            let p: Id = read(params)?;
            reply(engine.ai_default_set(caller, &p.id)?)
        }
        "ai_module_set" => {
            let p: SetModuleAi = read(params)?;
            reply(engine.ai_module_set(caller, &p.module, &p.choice)?)
        }
        _ => Err(AppError::not_found(format!(
            "There is no method called {method}."
        ))),
    }
}
