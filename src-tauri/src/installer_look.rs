//! The colours of the Theme showing, kept where Kumo's installer and uninstaller find them.
//! An INI file, because they read it before Kumo runs and without knowing the Themes.

use std::path::Path;

use serde::Deserialize;

use crate::error::{AppError, Code, Result};
use crate::settings::Theme;

/// Beside `settings.json`. `installer/ui/src/look.rs` reads it.
pub const FILE: &str = "installer-theme.ini";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Colours {
    pub background: String,
    pub surface: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub on_accent: String,
    /// The two glows at their middle, already mixed with the background.
    pub glow1: String,
    pub glow2: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Look {
    pub mode: Theme,
    pub dark: Colours,
    pub light: Colours,
}

impl Look {
    fn ini(&self) -> Result<String> {
        let mode = match self.mode {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::System => "system",
        };
        let mut ini = format!("[kumo]\r\nmode={mode}\r\n");
        for (name, colours) in [("dark", &self.dark), ("light", &self.light)] {
            ini.push_str(&format!("[{name}]\r\n"));
            for (key, colour) in [
                ("background", &colours.background),
                ("surface", &colours.surface),
                ("text", &colours.text),
                ("muted", &colours.muted),
                ("accent", &colours.accent),
                ("onAccent", &colours.on_accent),
                ("glow1", &colours.glow1),
                ("glow2", &colours.glow2),
            ] {
                if crate::accent::parse_hex(colour).is_none() {
                    return Err(AppError::new(Code::InvalidInput, "Not a colour"));
                }
                ini.push_str(&format!("{key}={}\r\n", colour.to_lowercase()));
            }
        }
        Ok(ini)
    }

    /// Leaves a file that already says this alone.
    pub fn keep(&self, dir: &Path) -> Result<()> {
        let ini = self.ini()?;
        let path = dir.join(FILE);
        if std::fs::read(&path).is_ok_and(|old| old == ini.as_bytes()) {
            return Ok(());
        }
        std::fs::create_dir_all(dir)?;
        let temp = path.with_extension("ini.tmp");
        std::fs::write(&temp, ini)?;
        std::fs::rename(&temp, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        let colours = |first: &str| Colours {
            background: first.into(),
            surface: "#1A1815".into(),
            text: "#F3EDE4".into(),
            muted: "#A69E93".into(),
            accent: "#DDFF47".into(),
            on_accent: "#0F0D0B".into(),
            glow1: "#404A11".into(),
            glow2: "#1D2B15".into(),
        };
        Look {
            mode: Theme::System,
            dark: colours("#0C0B0A"),
            light: colours("#F6F1E9"),
        }
    }

    #[test]
    fn keeps_both_sets_of_colours_and_the_mode() {
        let dir = tempfile::tempdir().unwrap();
        look().keep(&dir.path().join("new")).unwrap();
        let ini = std::fs::read_to_string(dir.path().join("new").join(FILE)).unwrap();
        assert!(ini.starts_with("[kumo]\r\nmode=system\r\n[dark]\r\nbackground=#0c0b0a\r\n"));
        assert!(ini.contains("[light]\r\nbackground=#f6f1e9\r\nsurface=#1a1815\r\n"));
        assert_eq!(ini.matches("onAccent=#0f0d0b").count(), 2);
    }

    #[test]
    fn writes_only_what_changed_and_only_colours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        look().keep(dir.path()).unwrap();
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        look().keep(dir.path()).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            written
        );

        let mut bad = look();
        bad.dark.accent = "red\r\n[light]".into();
        assert!(bad.keep(dir.path()).is_err());
        let mut other = look();
        other.mode = Theme::Light;
        other.keep(dir.path()).unwrap();
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("mode=light"));
    }
}
