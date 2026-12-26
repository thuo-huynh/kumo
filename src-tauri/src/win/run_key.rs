//! The list of programs Windows starts at sign-in.

use windows_registry::CURRENT_USER;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The command line kept under `name`.
pub fn command(name: &str) -> Option<String> {
    CURRENT_USER.open(KEY).ok()?.get_string(name).ok()
}

pub fn remove(name: &str) -> windows_registry::Result<()> {
    CURRENT_USER.create(KEY)?.remove_value(name)
}
