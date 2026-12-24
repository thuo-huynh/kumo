//! The colours to wear: those Kumo left in `installer-theme.ini`, else Volt or Paper.

pub type Rgb = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub background: Rgb,
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
    /// The two glows at their middle, already mixed with the background.
    pub glow1: Rgb,
    pub glow2: Rgb,
}

/// The defaults of `src/lib/themes.ts`, as `installerLook` gives them at the default glow.
pub const VOLT: Look = Look {
    background: [0x0c, 0x0b, 0x0a],
    surface: [0x1a, 0x18, 0x15],
    text: [0xf3, 0xed, 0xe4],
    muted: [0xc1, 0xba, 0xaf],
    accent: [0xdd, 0xff, 0x47],
    on_accent: [0x0f, 0x0d, 0x0b],
    glow1: [0x40, 0x4b, 0x11],
    glow2: [0x1d, 0x2b, 0x15],
};
pub const PAPER: Look = Look {
    background: [0xf6, 0xf1, 0xe9],
    surface: [0xff, 0xff, 0xff],
    text: [0x1c, 0x18, 0x13],
    muted: [0x66, 0x5d, 0x51],
    accent: [0x4f, 0x63, 0x00],
    on_accent: [0xff, 0xff, 0xff],
    glow1: [0xe2, 0xea, 0xa2],
    glow2: [0xf4, 0xd9, 0xba],
};

fn colour(value: &str) -> Option<Rgb> {
    let digits = value
        .strip_prefix('#')
        .filter(|d| d.len() == 6 && d.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// `share` (0 to 1) of `top` over `bottom`.
pub fn mix(top: Rgb, share: f32, bottom: Rgb) -> Rgb {
    std::array::from_fn(|i| {
        (top[i] as f32 * share + bottom[i] as f32 * (1.0 - share)).round() as u8
    })
}

fn luminance(colour: Rgb) -> f32 {
    let [r, g, b] = colour.map(|c| {
        let v = c as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Look {
    pub fn is_light(&self) -> bool {
        luminance(self.background) > 0.4
    }

    /// Whether what it writes can be read. The file could have been changed by hand.
    fn reads(&self) -> bool {
        let ground = [self.background, self.glow1, self.glow2];
        ground
            .iter()
            .all(|&g| contrast(self.text, g) >= 4.0 && contrast(self.muted, g) >= 4.0)
            && contrast(self.on_accent, self.accent) >= 4.0
            && contrast(self.accent, self.background) >= 3.0
    }
}

/// `windows_light` is what Windows wants apps to be, for a machine without the file and for
/// the mode that follows it. A file that is not whole counts as none.
pub fn choose(ini: Option<&str>, windows_light: bool) -> Look {
    let plain = |light: bool| if light { PAPER } else { VOLT };
    let Some(ini) = ini else {
        return plain(windows_light);
    };
    let value = |section: &str, key: &str| {
        let mut inside = false;
        ini.lines().map(str::trim).find_map(|line| {
            if let Some(name) = line.strip_prefix('[') {
                inside = name.trim_end_matches(']') == section;
                return None;
            }
            let (k, v) = line.split_once('=')?;
            (inside && k.trim() == key).then(|| v.trim().to_owned())
        })
    };
    let light = match value("kumo", "mode").as_deref() {
        Some("dark") => false,
        Some("light") => true,
        _ => windows_light,
    };
    let section = if light { "light" } else { "dark" };
    let get = |key: &str| value(section, key).as_deref().and_then(colour);
    let kept = || {
        Some(Look {
            background: get("background")?,
            surface: get("surface")?,
            text: get("text")?,
            muted: get("muted")?,
            accent: get("accent")?,
            on_accent: get("onAccent")?,
            glow1: get("glow1")?,
            glow2: get("glow2")?,
        })
    };
    kept().filter(Look::reads).unwrap_or(plain(light))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(name: &str, look: &Look) -> String {
        let hex = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        format!(
            "[{name}]\r\nbackground={}\r\nsurface={}\r\ntext={}\r\nmuted={}\r\naccent={}\r\nonAccent={}\r\nglow1={}\r\nglow2={}\r\n",
            hex(look.background), hex(look.surface), hex(look.text), hex(look.muted), hex(look.accent), hex(look.on_accent), hex(look.glow1), hex(look.glow2)
        )
    }
    const DUSK: Look = Look {
        background: [0x0e, 0x09, 0x08],
        accent: [0xff, 0x94, 0x66],
        ..VOLT
    };
    const SNOW: Look = Look {
        background: [0xec, 0xef, 0xf4],
        accent: [0x2f, 0x5f, 0x9e],
        ..PAPER
    };
    fn ini(mode: &str) -> String {
        format!(
            "[kumo]\r\nmode={mode}\r\n{}{}",
            section("dark", &DUSK),
            section("light", &SNOW)
        )
    }

    #[test]
    fn the_first_install_follows_windows() {
        assert_eq!(choose(None, false), VOLT);
        assert_eq!(choose(None, true), PAPER);
        assert!(PAPER.is_light() && !VOLT.is_light());
        assert!(PAPER.reads() && VOLT.reads());
    }

    #[test]
    fn a_later_one_wears_the_theme_in_use() {
        for windows_light in [true, false] {
            assert_eq!(choose(Some(&ini("dark")), windows_light), DUSK);
            assert_eq!(choose(Some(&ini("light")), windows_light), SNOW);
        }
        assert_eq!(choose(Some(&ini("system")), false), DUSK);
        assert_eq!(choose(Some(&ini("system")), true), SNOW);
    }

    #[test]
    fn a_file_that_is_not_whole_or_cannot_be_read_gives_the_defaults() {
        assert_eq!(choose(Some(""), true), PAPER);
        assert_eq!(choose(Some("\u{0}\u{1}garbage"), false), VOLT);
        assert_eq!(
            choose(Some(&ini("dark").replace("muted=", "mooted=")), true),
            VOLT
        );
        assert_eq!(
            choose(Some(&ini("light").replace("#2f5f9e", "blue")), false),
            PAPER
        );
        assert_eq!(
            choose(
                Some(&ini("dark").replace("text=#f3ede4", "text=#0e0908")),
                true
            ),
            VOLT
        );
    }
}
