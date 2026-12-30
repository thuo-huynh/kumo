//! The country the charts of music, podcasts and Stations start with.

/// Two capital letters.
pub fn is_code(code: &str) -> bool {
    code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase())
}

/// The region set in Windows, or the United States where it says none.
#[tauri::command]
pub fn region() -> String {
    windows()
        .filter(|code| is_code(code))
        .unwrap_or_else(|| "US".into())
}

#[cfg(windows)]
fn windows() -> Option<String> {
    let key = windows_registry::CURRENT_USER
        .open(r"Control Panel\International\Geo")
        .ok()?;
    key.get_string("Name").ok()
}

#[cfg(not(windows))]
fn windows() -> Option<String> {
    None
}
