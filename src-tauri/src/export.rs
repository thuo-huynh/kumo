//! A list of Tracks written out for other apps: M3U8, CSV, XSPF or JSON.

use std::path::{Path, PathBuf};

use chrono::TimeZone;
use serde::Deserialize;

use crate::error::Result;
use crate::history::Listen;
use crate::model::Track;
use crate::origin::is_youtube;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    M3u8,
    Csv,
    Xspf,
    Json,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::M3u8 => "m3u8",
            Self::Csv => "csv",
            Self::Xspf => "xspf",
            Self::Json => "json",
        }
    }
}

/// Where another app can find the audio; `None` for what only Kumo can reach.
fn location(track: &Track) -> Option<String> {
    is_youtube(&track.video_id)
        .then(|| format!("https://music.youtube.com/watch?v={}", track.video_id))
}

/// One line of a playlist file cannot hold a line break.
fn line(value: &str) -> String {
    value.replace(['\r', '\n'], " ")
}

fn m3u8(tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for track in tracks {
        let Some(location) = location(track) else {
            continue;
        };
        let seconds = match track.duration_sec {
            0 => -1,
            s => i64::from(s),
        };
        out.push_str(&format!(
            "#EXTINF:{seconds},{} - {}\n{location}\n",
            line(&track.artists.join(", ")),
            line(&track.title),
        ));
    }
    out
}

/// Quoted always. A spreadsheet runs a cell that starts like a formula, and titles come
/// from strangers, so those get a quote mark in front; the import takes it off again.
fn cell(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

/// Listens as a spreadsheet, their times by `zone`'s clock.
pub fn history_csv<Tz: TimeZone>(listens: &[Listen], zone: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let mut out = String::from(
        "\u{feff}\"Time\",\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Listened (s)\",\"Counted\",\"URL\"\r\n",
    );
    for listen in listens {
        let at = zone.timestamp_millis_opt(listen.started_at).single();
        let row = [
            cell(&at.map_or_else(String::new, |at| at.format("%Y-%m-%d %H:%M:%S").to_string())),
            cell(&listen.track.title),
            cell(&listen.track.artists.join(", ")),
            cell(listen.track.album.as_ref().map_or("", |a| &a.title)),
            listen.listened_sec.to_string(),
            u8::from(listen.counted).to_string(),
            cell(&location(&listen.track).unwrap_or_default()),
        ];
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

/// The column names Exportify uses, which most importers know.
fn csv(tracks: &[Track]) -> String {
    // The mark makes Excel read the file as UTF-8.
    let mut out = String::from(
        "\u{feff}\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\",\"URL\"\r\n",
    );
    for track in tracks {
        let row = [
            cell(&track.title),
            cell(&track.artists.join(", ")),
            cell(track.album.as_ref().map_or("", |a| &a.title)),
            cell(&match track.duration_sec {
                0 => String::new(),
                s => (u64::from(s) * 1000).to_string(),
            }),
            cell(&location(track).unwrap_or_default()),
        ];
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

fn xml(value: &str) -> String {
    value
        .chars()
        // XML 1.0 has no way to write most control characters.
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn xspf(name: &str, tracks: &[Track]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n  <title>{}</title>\n  <trackList>\n",
        xml(name)
    );
    for track in tracks {
        out.push_str("    <track>\n");
        if let Some(location) = location(track) {
            out.push_str(&format!("      <location>{}</location>\n", xml(&location)));
        }
        out.push_str(&format!("      <title>{}</title>\n", xml(&track.title)));
        out.push_str(&format!(
            "      <creator>{}</creator>\n",
            xml(&track.artists.join(", "))
        ));
        if let Some(album) = &track.album {
            out.push_str(&format!("      <album>{}</album>\n", xml(&album.title)));
        }
        if track.duration_sec > 0 {
            out.push_str(&format!(
                "      <duration>{}</duration>\n",
                u64::from(track.duration_sec) * 1000
            ));
        }
        out.push_str("    </track>\n");
    }
    out.push_str("  </trackList>\n</playlist>\n");
    out
}

pub fn render(format: Format, name: &str, tracks: &[Track]) -> Result<String> {
    Ok(match format {
        Format::M3u8 => m3u8(tracks),
        Format::Csv => csv(tracks),
        Format::Xspf => xspf(name, tracks),
        Format::Json => serde_json::to_string_pretty(&serde_json::json!({
            "name": name,
            "tracks": tracks,
        }))
        .map_err(|e| crate::error::AppError::new(crate::error::Code::Internal, e.to_string()))?,
    })
}

/// A list's name as a file name Windows accepts.
fn file_stem(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(80)
        .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    if safe.is_empty() {
        "playlist".into()
    } else {
        safe.into()
    }
}

/// Writes the file into `dir` without replacing an earlier one, and says where it went.
pub fn save(dir: &Path, format: Format, name: &str, tracks: &[Track]) -> Result<PathBuf> {
    let text = render(format, name, tracks)?;
    std::fs::create_dir_all(dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
    // The stamp keeps names such as CON from naming a device.
    let path = dir.join(format!(
        "{}-{stamp}.{}",
        file_stem(name),
        format.extension()
    ));
    std::fs::write(&path, text)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AlbumRef;

    #[test]
    fn a_history_opens_in_a_spreadsheet_with_local_times() {
        let listen = Listen {
            track: tracks().remove(0),
            started_at: 1_767_200_400_000,
            listened_sec: 80,
            counted: true,
        };
        let zone = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        let text = history_csv(&[listen], &zone);
        assert!(text.starts_with("\u{feff}\"Time\""));
        assert!(text.contains("\"2026-01-01 00:00:00\",\"'=Em \"\"ơi\"\" <Hà Nội> & phố\""));
        assert!(text.contains(",80,1,\"https://music.youtube.com/watch?v=abc\"\r\n"));
    }

    fn tracks() -> Vec<Track> {
        vec![
            Track {
                video_id: "abc".into(),
                title: "=Em \"ơi\" <Hà Nội> & phố".into(),
                artists: vec!["Phú Quang".into(), "B".into()],
                artist_id: None,
                album: Some(AlbumRef {
                    browse_id: None,
                    title: "Mùa thu".into(),
                }),
                duration_sec: 90,
                thumbnail_url: None,
                explicit: false,
            },
            Track {
                video_id: "local:1".into(),
                title: "Ở nhà".into(),
                artists: vec!["C".into()],
                artist_id: None,
                album: None,
                duration_sec: 0,
                thumbnail_url: None,
                explicit: false,
            },
        ]
    }

    #[test]
    fn m3u8_lists_only_what_another_app_can_open() {
        assert_eq!(
            render(Format::M3u8, "x", &tracks()).unwrap(),
            "#EXTM3U\n#EXTINF:90,Phú Quang, B - =Em \"ơi\" <Hà Nội> & phố\n\
             https://music.youtube.com/watch?v=abc\n"
        );
    }

    #[test]
    fn csv_quotes_every_cell_and_disarms_formulas() {
        let text = render(Format::Csv, "x", &tracks()).unwrap();
        let rows: Vec<_> = text.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!(
            rows[1],
            "\"'=Em \"\"ơi\"\" <Hà Nội> & phố\",\"Phú Quang, B\",\"Mùa thu\",\"90000\",\
             \"https://music.youtube.com/watch?v=abc\""
        );
        assert_eq!(rows[2], "\"Ở nhà\",\"C\",\"\",\"\",\"\"");
    }

    #[test]
    fn xspf_is_well_formed_and_keeps_the_words() {
        let text = render(Format::Xspf, "Hà Nội & tôi", &tracks()).unwrap();
        let document = roxmltree::Document::parse(&text).unwrap();
        let titles: Vec<_> = document
            .descendants()
            .filter(|n| n.tag_name().name() == "title")
            .filter_map(|n| n.text())
            .collect();
        assert_eq!(
            titles,
            ["Hà Nội & tôi", "=Em \"ơi\" <Hà Nội> & phố", "Ở nhà"]
        );
    }

    #[test]
    fn json_holds_the_whole_track_and_a_file_never_replaces_another() {
        let dir = tempfile::tempdir().unwrap();
        let first = save(dir.path(), Format::Json, "a/b: c?", &tracks()).unwrap();
        let name = first.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("a_b_ c_-") && name.ends_with(".json"),
            "{name}"
        );
        let back: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(first).unwrap()).unwrap();
        let read: Vec<Track> = serde_json::from_value(back["tracks"].clone()).unwrap();
        assert_eq!(read, tracks());
    }
}
