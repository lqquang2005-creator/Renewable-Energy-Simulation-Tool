//! Cross-platform UI preferences persistence (ThemeMode, sidebar/panel collapse state).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Theme: System",
            Self::Light => "Theme: Light",
            Self::Dark => "Theme: Dark",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPreferences {
    pub theme_mode: ThemeMode,
    pub sidebar_collapsed: bool,
    pub customer_panel_collapsed: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            sidebar_collapsed: false,
            customer_panel_collapsed: false,
        }
    }
}

#[cfg(target_arch = "wasm32")]
const WASM_PREFS_KEY: &str = "energy_sim.ui_prefs.v1";

pub fn load_ui_prefs() -> UiPreferences {
    #[cfg(target_arch = "wasm32")]
    {
        let raw = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(WASM_PREFS_KEY).ok().flatten());
        raw.and_then(|json| serde_json::from_str::<UiPreferences>(&json).ok())
            .unwrap_or_default()
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(path) = native_prefs_path() else {
            return UiPreferences::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return UiPreferences::default();
        };
        serde_json::from_str::<UiPreferences>(&raw).unwrap_or_default()
    }
}

pub fn save_ui_prefs(prefs: &UiPreferences) {
    let Ok(json) = serde_json::to_string_pretty(prefs) else {
        return;
    };

    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(WASM_PREFS_KEY, &json);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(path) = native_prefs_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, json);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_prefs_path() -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("com", "energy-sim", "energy-sim")?;
    Some(dirs.config_dir().join("ui_prefs.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_cycles_system_light_dark() {
        assert_eq!(ThemeMode::System.next(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.next(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.next(), ThemeMode::System);
    }

    #[test]
    fn ui_prefs_roundtrip_and_partial_defaults() {
        let prefs = UiPreferences {
            theme_mode: ThemeMode::Dark,
            sidebar_collapsed: true,
            customer_panel_collapsed: false,
        };
        let json = serde_json::to_string(&prefs).unwrap();
        let parsed: UiPreferences = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, prefs);

        let partial: UiPreferences = serde_json::from_str(r#"{"theme_mode":"Light"}"#).unwrap();
        assert_eq!(partial.theme_mode, ThemeMode::Light);
        assert!(!partial.sidebar_collapsed);
        assert!(!partial.customer_panel_collapsed);
    }
}
