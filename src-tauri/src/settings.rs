use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentMode {
    #[default]
    Fixed,
    Album,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub accent_mode: AccentMode,
}

pub struct SettingsRepo {
    path: PathBuf,
}

impl SettingsRepo {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// A missing or unreadable file, or an unknown value, gives the defaults.
    pub fn get(&self) -> Settings {
        std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Written to a temporary file first, so a crash never leaves half a file.
    pub fn set(&self, settings: Settings) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(&settings)
            .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
        let temp = self.path.with_extension("json.tmp");
        std::fs::write(&temp, json)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip_and_recovers_from_broken_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let repo = SettingsRepo::new(path.clone());
        assert_eq!(repo.get(), Settings::default());
        let changed = Settings {
            language: Language::En,
            theme: Theme::System,
            accent_mode: AccentMode::Album,
        };
        repo.set(changed).unwrap();
        assert_eq!(repo.get(), changed);
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::write(&path, "{ nope").unwrap();
        assert_eq!(repo.get(), Settings::default());
        std::fs::write(&path, r#"{"language":"fr"}"#).unwrap();
        assert_eq!(repo.get(), Settings::default());
    }
}
