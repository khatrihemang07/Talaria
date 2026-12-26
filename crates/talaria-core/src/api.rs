//! The whole API, shared by every transport.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{AppError, Caller, Engine, ErrorCode, SettingValue, UndoToken};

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
    let _ = caller;
    match method {
        "engine_info" => read::<NoParams>(params).and_then(|_| reply(engine.info())),
        "modules_list" => read::<NoParams>(params).and_then(|_| reply(engine.modules())),
        "module_set_enabled" => {
            let p: SetEnabled = read(params)?;
            reply(engine.set_enabled(&p.id, p.enabled)?)
        }
        "settings_get" => read::<NoParams>(params).and_then(|_| reply(engine.settings())),
        "settings_set" => {
            let p: SetSettings = read(params)?;
            reply(engine.set_settings(&p.patch)?)
        }
        "module_settings_get" => {
            let p: Id = read(params)?;
            reply(engine.module_settings(&p.id)?)
        }
        "module_setting_set" => {
            let p: SetModuleSetting = read(params)?;
            reply(engine.set_module_setting(&p.id, &p.key, p.value)?)
        }
        "module_data_remove" => {
            let p: Id = read(params)?;
            reply(engine.remove_data(&p.id)?)
        }
        "home" => read::<NoParams>(params).and_then(|_| reply(engine.home())),
        "module_query" => {
            let p: ModuleCall = read(params)?;
            engine.query(&p.module, &p.name, p.input)
        }
        "module_act" => {
            let p: ModuleCall = read(params)?;
            reply(engine.act(&p.module, &p.name, p.input)?)
        }
        "undo" => {
            let p: Undo = read(params)?;
            reply(engine.undo(&p.undo)?)
        }
        "activity_page" => reply(engine.activity_page()),
        "devices_list" | "device_pair_start" | "device_pair_cancel" | "device_remove"
        | "browser_access_set" => Err(AppError::new(
            ErrorCode::Prerequisite,
            "Devices are not available here.",
        )),
        _ => Err(AppError::not_found(format!(
            "There is no method called {method}."
        ))),
    }
}
