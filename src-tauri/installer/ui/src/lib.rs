//! The window of Kumo's installer and uninstaller, called from `installer.nsi` as `kumo_ui::…`.
//! NSIS keeps doing the work; this covers its dialog with Kumo's own screens (ADR-0032).

pub mod draw;
pub mod look;
#[cfg(windows)]
mod plugin;
#[cfg(windows)]
mod window;

/// 45 from `Extract: kumo.exe... 45%`.
#[cfg(any(windows, test))]
fn trailing_percent(line: &str) -> Option<i32> {
    let rest = line.trim_end().strip_suffix('%')?;
    let last = rest.rsplit(|c: char| !c.is_ascii_digit()).next()?;
    last.parse().ok().filter(|n| *n <= 100)
}

#[cfg(test)]
#[test]
fn reads_how_much_is_written() {
    assert_eq!(trailing_percent("Extract: kumo.exe... 45%"), Some(45));
    assert_eq!(trailing_percent("Giải nén: mp3.dll... 7%"), Some(7));
    assert_eq!(trailing_percent("Extract: kumo.exe"), None);
    assert_eq!(trailing_percent("%"), None);
}
