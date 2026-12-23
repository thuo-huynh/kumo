//! Whether the taskbar is light or dark, and when that changes.

use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, HKEY, REG_NOTIFY_CHANGE_LAST_SET};
use windows_registry::CURRENT_USER;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn taskbar_is_light() -> bool {
    CURRENT_USER
        .open(KEY)
        .and_then(|key| key.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|light| light != 0)
}

/// Calls `changed` after each change of Windows' colours, from a thread that sleeps in between.
pub fn watch(changed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let Ok(key) = CURRENT_USER.open(KEY) else {
            return;
        };
        loop {
            let waited = unsafe {
                RegNotifyChangeKeyValue(
                    HKEY(key.as_raw()),
                    false,
                    REG_NOTIFY_CHANGE_LAST_SET,
                    None,
                    false,
                )
            };
            if waited.is_err() {
                return;
            }
            changed();
        }
    });
}
