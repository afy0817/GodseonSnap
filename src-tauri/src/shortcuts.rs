use crate::settings::ShortcutConfig;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    Region,
    Window,
    Fullscreen,
    Delayed,
    LastRegion,
    RecordRegion,
    RecordFullscreen,
    RecordWindow,
    RecordStop,
}

impl ShortcutAction {
    pub fn key(self) -> &'static str {
        match self {
            Self::Region => "region",
            Self::Window => "window",
            Self::Fullscreen => "fullscreen",
            Self::Delayed => "delayed",
            Self::LastRegion => "lastRegion",
            Self::RecordRegion => "recordRegion",
            Self::RecordFullscreen => "recordFullscreen",
            Self::RecordWindow => "recordWindow",
            Self::RecordStop => "recordStop",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutError {
    pub action: String,
    pub accelerator: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutStatus {
    pub supported: bool,
    pub reason: Option<String>,
    pub registered: Vec<String>,
    pub errors: Vec<ShortcutError>,
}

#[derive(Default)]
pub struct ShortcutRegistry {
    bindings: Mutex<HashMap<u32, ShortcutAction>>,
    status: Mutex<ShortcutStatus>,
}

impl ShortcutRegistry {
    pub fn status(&self) -> ShortcutStatus {
        self.status
            .lock()
            .expect("shortcut status lock poisoned")
            .clone()
    }

    pub fn lookup(&self, shortcut_id: u32) -> Option<ShortcutAction> {
        self.bindings
            .lock()
            .expect("shortcut bindings lock poisoned")
            .get(&shortcut_id)
            .copied()
    }

    pub fn apply(&self, app: &AppHandle, config: &ShortcutConfig, display_server: &str) -> ShortcutStatus {
        if display_server == "wayland" {
            let status = ShortcutStatus {
                supported: false,
                reason: Some(
                    "Wayland sessions do not allow arbitrary app-level global shortcuts. Use desktop shortcut settings or the tray menu."
                        .to_string(),
                ),
                registered: Vec::new(),
                errors: Vec::new(),
            };
            *self.status.lock().expect("shortcut status lock poisoned") = status.clone();
            return status;
        }

        let manager = app.global_shortcut();
        let _ = manager.unregister_all();

        let entries: [(ShortcutAction, &str); 9] = [
            (ShortcutAction::Region, config.region.trim()),
            (ShortcutAction::Window, config.window.trim()),
            (ShortcutAction::Fullscreen, config.fullscreen.trim()),
            (ShortcutAction::Delayed, config.delayed.trim()),
            (ShortcutAction::LastRegion, config.last_region.trim()),
            (ShortcutAction::RecordRegion, config.record_region.trim()),
            (ShortcutAction::RecordFullscreen, config.record_fullscreen.trim()),
            (ShortcutAction::RecordWindow, config.record_window.trim()),
            (ShortcutAction::RecordStop, config.record_stop.trim()),
        ];

        let mut next_bindings = HashMap::new();
        let mut registered = Vec::new();
        let mut errors = Vec::new();

        for (action, raw) in entries {
            if raw.is_empty() {
                continue;
            }
            let parsed = match raw.parse::<Shortcut>() {
                Ok(shortcut) => shortcut,
                Err(err) => {
                    errors.push(ShortcutError {
                        action: action.key().to_string(),
                        accelerator: raw.to_string(),
                        message: err.to_string(),
                    });
                    continue;
                }
            };

            if next_bindings.contains_key(&parsed.id()) {
                errors.push(ShortcutError {
                    action: action.key().to_string(),
                    accelerator: raw.to_string(),
                    message: "Duplicate shortcut accelerator".to_string(),
                });
                continue;
            }

            match manager.register(parsed) {
                Ok(()) => {
                    next_bindings.insert(parsed.id(), action);
                    registered.push(action.key().to_string());
                }
                Err(err) => {
                    errors.push(ShortcutError {
                        action: action.key().to_string(),
                        accelerator: raw.to_string(),
                        message: err.to_string(),
                    });
                }
            }
        }

        *self.bindings.lock().expect("shortcut bindings lock poisoned") = next_bindings;
        let status = ShortcutStatus {
            supported: true,
            reason: None,
            registered,
            errors,
        };
        *self.status.lock().expect("shortcut status lock poisoned") = status.clone();
        status
    }
}

pub fn should_trigger(state: ShortcutState) -> bool {
    matches!(state, ShortcutState::Pressed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcuts_parse_cleanly() {
        let defaults = ShortcutConfig::default();
        for raw in [
            &defaults.region,
            &defaults.window,
            &defaults.fullscreen,
            &defaults.delayed,
            &defaults.last_region,
            &defaults.record_region,
            &defaults.record_fullscreen,
            &defaults.record_window,
            &defaults.record_stop,
        ] {
            let parsed = raw.parse::<Shortcut>();
            assert!(parsed.is_ok(), "Default shortcut {raw} failed to parse");
        }
    }

    #[test]
    fn only_pressed_state_triggers_action() {
        assert!(should_trigger(ShortcutState::Pressed));
        assert!(!should_trigger(ShortcutState::Released));
    }

    #[test]
    fn windows_special_and_super_shortcuts_parse_cleanly() {
        for raw in ["PrintScreen", "Super+Shift+1", "Ctrl+Shift+1", "F9"] {
            assert!(
                raw.parse::<Shortcut>().is_ok(),
                "Shortcut {raw} failed to parse"
            );
        }
    }
}
