use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use talaria_core::{Device, ErrorCode, Now, Platform};

use super::*;

/// How the Mac is answering.
#[derive(Default, PartialEq)]
enum Line {
    #[default]
    Up,
    Away,
    Slow,
}

/// The Mac: its settings differ from the phone's defaults everywhere.
#[derive(Default)]
struct Mac {
    paired: bool,
    line: Line,
    removed: bool,
    asked: Mutex<Vec<(String, Value)>>,
}

fn mac_settings() -> Value {
    json!({ "theme": "dark", "scene": "night", "sidebarWidth": 300, "sidebarCollapsed": true,
            "figuresCollapsed": true, "figuresOrder": ["mail"], "figuresHidden": [],
            "menuBarIcon": true, "openAtLogin": true })
}

impl Remote for &'static Mac {
    fn status(&self) -> CompanionStatus {
        CompanionStatus {
            paired: self.paired,
            engine_name: (self.paired || self.removed).then(|| "Example Mac".into()),
            reachable: self.line != Line::Away,
            removed: self.removed,
        }
    }
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        if self.line == Line::Away {
            return Err(AppError::new(ErrorCode::Unreachable, "Away."));
        }
        if self.line == Line::Slow {
            std::thread::sleep(Duration::from_millis(200));
        }
        self.asked.lock().unwrap().push((method.into(), params));
        Ok(mac_settings())
    }
    fn saved(&self, _: &str, _: Value) -> Option<Saved> {
        Some(Saved {
            value: mac_settings(),
            at: 1_000,
        })
    }
    fn pair_link(&self, link: &str) -> Result<CompanionStatus, AppError> {
        self.asked
            .lock()
            .unwrap()
            .push(("pair_link".into(), link.into()));
        Ok(self.status())
    }
    fn pair_code(&self, _: &str, _: &str) -> Result<CompanionStatus, AppError> {
        Ok(self.status())
    }
    fn unpair(&self) {}
}

fn phone(mac: Mac, sandbox: bool) -> (Phone<&'static Mac>, &'static Mac, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let device = Device {
        version: "0.1.0".into(),
        sandbox,
        device_name: "Example phone".into(),
        platform: Platform::Android,
        can_be_engine: false,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-01-02".into(),
            time: "10:20".into(),
        }),
    };
    let engine = Engine::new(folder.path(), Vec::new(), device).unwrap();
    let mac: &'static Mac = Box::leak(Box::new(mac));
    let phone = Phone {
        engine: Arc::new(engine),
        remote: mac,
        name: "Example phone".into(),
        sandbox,
        scan: Box::new(|| Ok("talaria://pair?v=1".into())),
        checking: Box::new(|| {}),
        patience: Duration::from_millis(20),
    };
    (phone, mac, folder)
}

fn paired() -> Mac {
    Mac {
        paired: true,
        ..Mac::default()
    }
}

#[test]
fn an_unpaired_phone_answers_for_itself() {
    let (phone, mac, _folder) = phone(Mac::default(), false);
    let settings = phone.call("settings_get", Value::Null).unwrap();
    assert_eq!(settings["theme"], "system");
    assert!(mac.asked.lock().unwrap().is_empty());
    assert_eq!(phone.device().role, "none");
    assert_eq!(phone.saved("settings_get", Value::Null), None);
}

#[test]
fn the_sandbox_runs_its_samples_until_paired() {
    assert_eq!(phone(Mac::default(), true).0.device().role, "samples");
    assert_eq!(phone(paired(), true).0.device().role, "companion");
}

#[test]
fn a_removed_phone_still_names_the_mac() {
    let removed = Mac {
        removed: true,
        ..Mac::default()
    };
    let device = phone(removed, false).0.device();
    assert_eq!(device.role, "none");
    assert!(device.removed);
    assert_eq!(device.engine_name.as_deref(), Some("Example Mac"));
}

#[test]
fn look_and_layout_are_the_phones_own_and_the_rest_the_macs() {
    let (phone, _, _folder) = phone(paired(), false);
    let expected = json!({ "theme": "system", "scene": "night", "sidebarWidth": 232,
        "sidebarCollapsed": false, "figuresCollapsed": false, "figuresOrder": ["mail"],
        "figuresHidden": [], "menuBarIcon": true, "openAtLogin": true });
    assert_eq!(phone.call("settings_get", Value::Null).unwrap(), expected);
    assert_eq!(
        phone.saved("settings_get", Value::Null).unwrap().value,
        expected
    );
}

#[test]
fn a_patch_is_split_and_the_theme_never_reaches_the_mac() {
    let (phone, mac, _folder) = phone(paired(), false);
    let patch = json!({ "patch": { "theme": "light", "scene": "day" } });
    let settings = phone.call("settings_set", patch).unwrap();
    assert_eq!(settings["theme"], "light");
    assert_eq!(
        *mac.asked.lock().unwrap(),
        vec![(
            "settings_set".to_string(),
            json!({ "patch": { "scene": "day" } })
        )]
    );
}

#[test]
fn the_theme_can_be_changed_while_the_mac_is_away() {
    let away = Mac {
        line: Line::Away,
        ..paired()
    };
    let (phone, _, _folder) = phone(away, false);
    let patch = json!({ "patch": { "theme": "light" } });
    let settings = phone.call("settings_set", patch).unwrap();
    assert_eq!(settings["theme"], "light");
    assert_eq!(settings["scene"], "night");
}

#[test]
fn a_change_the_mac_cannot_make_leaves_the_phones_alone() {
    let away = Mac {
        line: Line::Away,
        ..paired()
    };
    let (phone, _, _folder) = phone(away, false);
    let patch = json!({ "patch": { "theme": "light", "scene": "day" } });
    let error = phone.call("settings_set", patch).unwrap_err();
    assert_eq!(error.code, ErrorCode::Unreachable);
    let own = phone.local("settings_get", Value::Null).unwrap();
    assert_eq!(own["theme"], "system");
}

#[test]
fn only_pairing_links_are_passed_on() {
    let (phone, mac, _folder) = phone(Mac::default(), false);
    let error = phone.pair_link("https://example.com").unwrap_err();
    assert_eq!(error.code, ErrorCode::Validation);
    assert!(mac.asked.lock().unwrap().is_empty());
    phone.pair_scan().unwrap();
    assert_eq!(
        *mac.asked.lock().unwrap(),
        vec![("pair_link".to_string(), json!("talaria://pair?v=1"))]
    );
}

#[test]
fn the_interface_is_told_when_a_change_is_slow_to_be_answered() {
    let slow = Mac {
        line: Line::Slow,
        ..paired()
    };
    let (mut phone, _, _folder) = phone(slow, false);
    let told = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&told);
    phone.checking = Box::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    phone.call("home", Value::Null).unwrap();
    assert_eq!(told.load(Ordering::SeqCst), 0);
    phone.call("undo", Value::Null).unwrap();
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

#[test]
fn a_failed_test_pairing_is_logged_without_its_details() {
    let error = AppError {
        details: Some("connect 192.0.2.7:47421".into()),
        ..AppError::new(ErrorCode::Unreachable, "Your Mac cannot be reached.")
    };
    assert_eq!(
        failure_line(&error),
        "Pairing from the test hook failed (Unreachable): Your Mac cannot be reached."
    );
}
