use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::loudness::Level;
use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::Vi => "vi",
            Language::En => "en",
        }
    }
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
    /// The Theme's own.
    #[default]
    Fixed,
    Album,
    /// `accent_color`.
    Custom,
}

/// How strongly the Theme's two glows tint the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Glow {
    Off,
    Soft,
    #[default]
    Medium,
    Strong,
}

/// How the glows move while something plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GlowMotion {
    #[default]
    Clouds,
    Lava,
    Still,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Corners {
    Square,
    #[default]
    Slight,
    Medium,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SeekStyle {
    #[default]
    Wave,
    Still,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VolumeStyle {
    #[default]
    Knob,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AudioEngine {
    Webview,
    /// The Rust engine (ADR-0006).
    #[default]
    Native,
}

/// Where lyrics are looked for, in order. YouTube Music learns nothing new by it, so it is asked
/// unless turned off. NetEase only when asked for: it learns the titles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LyricsOrder {
    /// LRCLIB, then YouTube Music.
    #[default]
    Lrclib,
    YoutubeLrclib,
    LrclibOnly,
    /// LRCLIB, YouTube Music, then NetEase.
    LrclibNetease,
    /// NetEase, LRCLIB, then YouTube Music.
    NeteaseLrclib,
}

/// How a piece of a song can be heard without touching the Queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SongPreview {
    /// By holding the mouse button, from the menu and by key.
    #[default]
    Hold,
    /// From the menu and by key.
    Menu,
    Off,
}

/// Whose suggestions Home shows (ADR-0035).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HomeSource {
    /// Spotify while signed in to it, else YouTube Music.
    #[default]
    Auto,
    Youtube,
    Spotify,
}

/// Equalizer gains the user saved under a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub gains: Vec<i8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub accent_mode: AccentMode,
    /// The close button hides to the tray instead of quitting.
    pub close_to_tray: bool,
    /// The tray icon in one colour, light or dark after the taskbar.
    pub tray_mono: bool,
    pub autostart: bool,
    /// Only for a launch made by Windows at sign-in.
    pub start_hidden: bool,
    pub notify_track_change: bool,
    pub global_hotkeys: bool,
    /// Keyboard shortcuts changed from their defaults, as the frontend names them.
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// The dark and the light Theme in use, by id; empty is the default of each.
    pub dark_theme: String,
    pub light_theme: String,
    /// The Themes the user made; the frontend validates them.
    pub themes: Vec<Value>,
    pub glow: Glow,
    pub glow_motion: GlowMotion,
    /// Seconds the glows take around the window; 0 means 90.
    pub glow_lap_sec: u16,
    pub corners: Corners,
    /// Empty is Kumo's own font.
    pub font: String,
    /// `#rrggbb`, for `AccentMode::Custom`.
    pub accent_color: String,
    pub seek_style: SeekStyle,
    pub volume_style: VolumeStyle,
    /// No light travelling around the window while something plays.
    pub edge_light_off: bool,
    /// The background of the Theme last shown, for the window before its page is drawn.
    pub window_color: String,
    /// The links under "More" in the sidebar are showing.
    pub sidebar_more: bool,
    /// Before M5: a preset id and the one Theme of the user's own. Moved into the
    /// fields above by the frontend, then left empty.
    pub theme_preset: String,
    pub custom_theme: Option<Value>,
    /// Percent; 0 means 100.
    pub ui_scale: u16,
    pub compact: bool,
    pub sidebar_collapsed: bool,
    /// Pixels; 0 means the default width.
    pub sidebar_width: u16,
    /// Hidden and ordered Home shelves, and pins.
    pub home: Option<Value>,
    pub home_source: HomeSource,
    /// Two letters, for the charts of music, podcasts and Stations; empty follows Windows.
    pub country: String,
    /// The country Spotify last showed the charts of, which is that of the account.
    pub spotify_country: String,
    pub library_view: String,
    pub library_sort: String,
    pub sponsor_block: bool,
    /// Empty follows Windows, `direct` ignores it, else `http://` or `socks5://`.
    pub proxy: String,
    /// Hide explicit Tracks from automatic playback.
    pub skip_explicit: bool,
    /// The first-run screen has been seen.
    pub welcomed: bool,
    pub audio_engine: AudioEngine,
    /// The equalizer, only heard through the native engine.
    pub eq_enabled: bool,
    /// dB per band, lowest first; empty is flat.
    pub eq_gains: Vec<i8>,
    pub eq_presets: Vec<EqPreset>,
    /// Every Track at about the same loudness (native engine).
    pub normalize: bool,
    /// How loud that is.
    pub loudness: Level,
    /// Seconds of crossfade between Tracks (native engine); 0 is gapless.
    pub crossfade_sec: u8,
    /// Beat-matched transitions where both tempos are sure (native engine).
    pub auto_mix: bool,
    /// Percent of normal speed; 0 means 100.
    pub playback_speed: u16,
    /// The same for podcasts and audiobooks.
    pub spoken_speed: u16,
    /// Cut pauses in spoken words short (native engine).
    pub trim_silence: bool,
    /// Even out voices in spoken words (native engine).
    pub voice_boost: bool,
    /// The native engine's output device; empty follows Windows.
    pub output_device: String,
    /// WASAPI exclusive mode, native engine only.
    pub wasapi_exclusive: bool,
    /// Headphone crossfeed, native engine only.
    pub crossfeed: bool,
    /// Stop at the end of the Queue instead of playing similar Tracks.
    pub autoplay_off: bool,
    pub song_preview: SongPreview,
    /// Premium's 256 kbps audio when signed in to YouTube.
    pub max_quality: bool,
    /// Write what is heard into the listening history of the signed-in YouTube account.
    pub youtube_history: bool,
    /// Show Latin letters under lyrics in other scripts.
    pub romanize_lyrics: bool,
    pub lyrics_order: LyricsOrder,
    /// Leave the lyrics of a music video without times where only its song has them.
    pub lyrics_fit_off: bool,
    /// Show what is playing on the user's Discord status.
    pub discord_presence: bool,
    /// While hosting a Jam, let whoever sees that status join it.
    pub discord_jam: bool,
    /// Where new downloads go; empty is Kumo's own folder.
    pub download_dir: String,
    pub downloads_paused: bool,
    /// Megabytes of played songs to keep; 0 keeps none.
    pub song_cache_mb: u32,
}

/// Applies the stored fields one at a time, so a bad one cannot reset the others.
fn lenient(stored: serde_json::Map<String, Value>) -> Settings {
    let mut settings = Settings::default();
    for (key, value) in stored {
        let Ok(Value::Object(mut candidate)) = serde_json::to_value(&settings) else {
            break;
        };
        candidate.insert(key, value);
        if let Ok(next) = serde_json::from_value(Value::Object(candidate)) {
            settings = next;
        }
    }
    settings
}

pub struct SettingsRepo {
    path: PathBuf,
}

impl SettingsRepo {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// A missing or unreadable file gives the defaults. A value this version does not
    /// understand resets only its own field.
    pub fn get(&self) -> Settings {
        std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map(lenient)
            .unwrap_or_default()
    }

    /// Written to a temporary file first, so a crash never leaves half a file.
    pub fn set(&self, settings: &Settings) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(settings)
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
            close_to_tray: true,
            ..Settings::default()
        };
        repo.set(&changed).unwrap();
        assert_eq!(repo.get(), changed);
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::write(&path, "{ nope").unwrap();
        assert_eq!(repo.get(), Settings::default());
        std::fs::write(
            &path,
            r#"{"language":"fr","theme":"light","glow":"strong","gone":1}"#,
        )
        .unwrap();
        // A file from before the glows moved gets the default motion.
        let kept = Settings {
            theme: Theme::Light,
            glow: Glow::Strong,
            glow_motion: GlowMotion::Clouds,
            ..Settings::default()
        };
        assert_eq!(repo.get(), kept);
    }
}
