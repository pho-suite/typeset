//! Small local UI preferences: theme, language and panel layout.
//!
//! These are per-user, not per-project. A missing or corrupt file falls back to defaults; a write
//! replaces the file atomically. Nothing secret is stored here.

use std::path::Path;

use pho_typeset_project::Engine;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThemeChoice {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeChoice {
    pub(crate) fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
            ThemeChoice::System => egui::ThemePreference::System,
        }
    }

    pub(crate) fn from_preference(preference: egui::ThemePreference) -> Self {
        match preference {
            egui::ThemePreference::Light => ThemeChoice::Light,
            egui::ThemePreference::Dark => ThemeChoice::Dark,
            egui::ThemePreference::System => ThemeChoice::System,
        }
    }
}

/// Non-secret AI connection choices; keys stay in the environment or OS keychain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredAi {
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub base_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct UiSettings {
    pub theme: ThemeChoice,
    /// Native title bar fallback on supported Linux/Windows.
    pub system_title_bar: bool,
    pub language: Option<String>,
    pub show_left: bool,
    pub build_on_save: bool,
    pub engine: Option<Engine>,
    /// Wrap long source lines to the editor width, as the editor does by default.
    pub line_wrap: bool,
    pub pane_layout: crate::PaneLayout,
    /// Code or Visual, as last chosen.
    pub editor_view: crate::EditorMode,
    pub breadcrumbs: bool,
    pub equation_preview: bool,
    pub autosave: bool,
    pub editor_font_size: f32,
    pub halt_on_error: bool,
    pub draft_mode: bool,
    /// Local grammar rule ids the user chose not to see.
    pub ignored_grammar_rules: Vec<String>,
    /// Provider, model and base URL last configured; never a secret.
    pub ai: Option<StoredAi>,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            system_title_bar: false,
            language: None,
            show_left: true,
            build_on_save: false,
            engine: None,
            line_wrap: true,
            pane_layout: crate::PaneLayout::Split,
            editor_view: crate::EditorMode::Source,
            breadcrumbs: true,
            equation_preview: true,
            autosave: true,
            editor_font_size: 13.0,
            halt_on_error: false,
            draft_mode: false,
            ignored_grammar_rules: Vec::new(),
            ai: None,
        }
    }
}

pub(crate) fn load(dir: &Path) -> UiSettings {
    std::fs::read_to_string(dir.join("ui.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub(crate) fn save(dir: &Path, settings: &UiSettings) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_string_pretty(settings) else { return };
    let path = dir.join("ui.json");
    let temp = dir.join("ui.json.tmp");
    if std::fs::write(&temp, text).is_ok() {
        let _ = std::fs::rename(temp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_corrupt_files_fall_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("pho-typeset-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), UiSettings::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ui.json"), "{ not json").unwrap();
        assert_eq!(load(&dir), UiSettings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_connection_choices_roundtrip_without_secrets() {
        let settings = UiSettings {
            ai: Some(StoredAi { provider: "openai".into(), model: "gpt-5.2".into(), base_url: String::new() }),
            ..UiSettings::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        assert!(!text.to_lowercase().contains("api_key"));
        assert_eq!(serde_json::from_str::<UiSettings>(&text).unwrap(), settings);
        let old = serde_json::from_str::<UiSettings>("{}").unwrap();
        assert!(old.ai.is_none());
    }
}
