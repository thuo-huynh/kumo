//! Headphone correction profiles as text: AutoEq's GraphicEQ and ParametricEQ
//! files and Equalizer APO configurations. What cannot be honoured is an error with
//! its line, never a silently different sound.

use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filter {
    pub kind: Kind,
    pub hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub preamp_db: f64,
    pub filters: Vec<Filter>,
    /// A GraphicEQ curve: (Hz, dB), rising in Hz. Empty when there is none.
    pub curve: Vec<(f64, f64)>,
}

/// Far above any real profile.
pub const MAX_BYTES: usize = 64 * 1024;
const MAX_FILTERS: usize = 64;
const MAX_POINTS: usize = 2048;
const MAX_DB: f64 = 40.0;
/// Shelves and passes written without a Q.
const Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn invalid(message: impl std::fmt::Display) -> AppError {
    AppError::new(Code::InvalidInput, message.to_string())
}

fn number(text: Option<&str>, min: f64, max: f64) -> Option<f64> {
    text?.parse().ok().filter(|n: &f64| (min..=max).contains(n))
}

/// `ON PK Fc 105 Hz Gain -3.0 dB Q 0.70`, after `Filter:`. `None` if malformed.
fn filter(text: &str) -> Option<Option<Filter>> {
    let mut words = text.split_whitespace().peekable();
    match words.next()? {
        "ON" => {}
        "OFF" => return Some(None),
        _ => return None,
    }
    let kind = match words.next()? {
        "PK" | "PEQ" | "Modal" => Kind::Peak,
        "LS" | "LSC" | "LSQ" => Kind::LowShelf,
        "HS" | "HSC" | "HSQ" => Kind::HighShelf,
        "LP" | "LPQ" => Kind::LowPass,
        "HP" | "HPQ" => Kind::HighPass,
        "NO" => Kind::Notch,
        "None" => return Some(None),
        _ => return None,
    };
    let (mut hz, mut gain, mut q) = (None, None, None);
    while let Some(word) = words.next() {
        match word {
            "Fc" => hz = Some(number(words.next(), 1.0, 96_000.0)?),
            "Gain" => gain = Some(number(words.next(), -MAX_DB, MAX_DB)?),
            "Q" => q = Some(number(words.next(), 0.01, 1000.0)?),
            "BW" => {
                (words.next()? == "Oct").then_some(())?;
                let octaves = 2f64.powf(number(words.next(), 0.01, 10.0)?);
                q = Some(octaves.sqrt() / (octaves - 1.0));
            }
            "Hz" | "dB" => {}
            // The slope of a shelf, as in `LS 6dB` or `LSC 12 dB`; the Q stands for it.
            slope if matches!(kind, Kind::LowShelf | Kind::HighShelf) && hz.is_none() => {
                slope.trim_end_matches("dB").parse::<f64>().ok()?;
            }
            _ => return None,
        }
    }
    let gained = matches!(kind, Kind::Peak | Kind::LowShelf | Kind::HighShelf);
    if gained && gain.is_none() || kind == Kind::Peak && q.is_none() {
        return None;
    }
    Some(Some(Filter {
        kind,
        hz: hz?,
        gain_db: gain.unwrap_or(0.0),
        q: q.unwrap_or(Q),
    }))
}

/// `20 -0.5; 21 -0.4; …`, after `GraphicEQ:`.
fn curve(text: &str) -> Option<Vec<(f64, f64)>> {
    let points = text
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|point| {
            let mut words = point.split_whitespace();
            let hz = number(words.next(), 1.0, 96_000.0)?;
            let db = number(words.next(), -MAX_DB, MAX_DB)?;
            words.next().is_none().then_some((hz, db))
        })
        .collect::<Option<Vec<_>>>()?;
    let rising = points.windows(2).all(|w| w[0].0 < w[1].0);
    (rising && (2..=MAX_POINTS).contains(&points.len())).then_some(points)
}

pub fn parse(text: &str) -> Result<Profile> {
    if text.len() > MAX_BYTES {
        return Err(invalid("The file is too large for a profile"));
    }
    let mut profile = Profile::default();
    let mut said_something = false;
    for (index, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| invalid(format!("Line {}: {what}", index + 1));
        let (command, rest) = line.split_once(':').ok_or_else(|| bad("not a command"))?;
        let rest = rest.trim();
        match command.split_whitespace().next().unwrap_or_default() {
            "Preamp" => {
                let mut words = rest.split_whitespace();
                profile.preamp_db += number(words.next(), -MAX_DB, MAX_DB)
                    .ok_or_else(|| bad("unreadable preamp"))?;
                said_something = true;
            }
            "Filter" => {
                if let Some(filter) = filter(rest).ok_or_else(|| bad("unreadable filter"))? {
                    profile.filters.push(filter);
                    said_something = true;
                }
            }
            "GraphicEQ" => {
                if !profile.curve.is_empty() {
                    return Err(bad("a second GraphicEQ"));
                }
                profile.curve = curve(rest).ok_or_else(|| bad("unreadable GraphicEQ"))?;
                said_something = true;
            }
            // The profile is bound to a device in Kumo.
            "Device" | "Stage" => {}
            "Channel" if rest.eq_ignore_ascii_case("all") => {}
            "Channel" => return Err(bad("separate channels are not supported")),
            other => return Err(bad(&format!("\"{other}\" is not supported"))),
        }
        if profile.filters.len() > MAX_FILTERS {
            return Err(bad("too many filters"));
        }
    }
    if !said_something {
        return Err(invalid("No preamp or filter in the file"));
    }
    Ok(profile)
}
