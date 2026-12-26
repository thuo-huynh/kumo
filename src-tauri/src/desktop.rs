//! Tray icon, hiding to it, and starting with Windows.

use std::path::Path;

use sha1::{Digest, Sha1};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::plugin::TauriPlugin;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::error::{AppError, Code};
use crate::settings::{Language, Settings};

/// Given to the process Windows starts at sign-in.
pub const AUTOSTART_ARG: &str = "--autostart";
const TRAY_ID: &str = "kumo";

pub fn show<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let view: &tauri::Webview<R> = window.as_ref();
    let _ = view.show();
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Music keeps playing. The webview is hidden too, so `document.hidden` stops updates.
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.hide();
    let view: &tauri::Webview<R> = window.as_ref();
    let _ = view.hide();
}

fn menu<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<Menu<R>> {
    let labels = match language {
        Language::Vi => ["Phát / Tạm dừng", "Bài tiếp", "Mở Kumo", "Thoát"],
        Language::En => ["Play / Pause", "Next", "Open Kumo", "Quit"],
    };
    let ids = ["toggle", "next", "open", "quit"];
    let items = ids
        .iter()
        .zip(labels)
        .map(|(id, label)| MenuItem::with_id(app, *id, label, true, None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    Menu::with_items(app, &[&items[0], &items[1], &items[2], &items[3]])
}

pub fn tray<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Kumo")
        .menu(&menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            // The Player lives in the frontend.
            action => {
                let _ = app.emit("player-action", action);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// The Accent the icons were last given.
#[derive(Default)]
pub struct Tint(std::sync::Mutex<Option<[u8; 3]>>);

fn tinted<R: Runtime>(app: &AppHandle<R>) -> Option<Image<'static>> {
    let icon = app.default_window_icon()?;
    let mut rgba = icon.rgba().to_vec();
    if let Some(color) = *app.state::<Tint>().0.lock().unwrap() {
        crate::accent::tint(&mut rgba, color);
    }
    Some(Image::new_owned(rgba, icon.width(), icon.height()))
}

/// The mark alone, light on a dark taskbar and dark on a light one, as Windows' own icons are.
fn one_colour() -> Image<'static> {
    #[cfg(windows)]
    let light = crate::win::theme::taskbar_is_light();
    #[cfg(not(windows))]
    let light = false;
    let mark = tauri::include_image!("icons/tray-mark.png");
    let mut rgba = mark.rgba().to_vec();
    crate::accent::flatten(&mut rgba, if light { [27; 3] } else { [255; 3] });
    Image::new_owned(rgba, mark.width(), mark.height())
}

pub fn dress_tray<R: Runtime>(app: &AppHandle<R>, mono: bool) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_icon(if mono {
            Some(one_colour())
        } else {
            tinted(app)
        })?;
    }
    Ok(())
}

pub fn tint_icons<R: Runtime>(app: &AppHandle<R>, color: [u8; 3], mono: bool) -> tauri::Result<()> {
    *app.state::<Tint>().0.lock().unwrap() = Some(color);
    if let (Some(window), Some(icon)) = (app.get_webview_window("main"), tinted(app)) {
        window.set_icon(icon)?;
    }
    dress_tray(app, mono)
}

/// Brings Windows and the tray in line with the Settings just saved.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let menu = menu(app, settings.language).map_err(|e| e.to_string())?;
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    dress_tray(app, settings.tray_mono).map_err(|e| e.to_string())?;
    start_with_windows(app, settings.autostart)
}

/// The name of the portable copy in `folder` among the programs Windows starts. The installed
/// Kumo goes by the app's own name, so neither one's Settings touch the other's entry.
fn portable_entry(folder: &Path) -> String {
    let folder = folder.to_string_lossy().to_lowercase();
    let digest = Sha1::digest(folder.as_bytes());
    let id: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("Kumo portable {id}")
}

pub fn autostart<R: Runtime>() -> TauriPlugin<R> {
    let mut plugin = tauri_plugin_autostart::Builder::new().arg(AUTOSTART_ARG);
    if let Some(folder) = crate::update::portable() {
        plugin = plugin.app_name(portable_entry(&folder));
    }
    plugin.build()
}

/// Whether a command line kept by Windows starts `exe`. Its quotes are optional.
#[cfg_attr(not(windows), allow(dead_code))]
fn starts(command: &str, exe: &Path) -> bool {
    let (command, exe) = (
        command.trim_start().to_lowercase(),
        exe.to_string_lossy().to_lowercase(),
    );
    match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next() == Some(exe.as_str()),
        None => command
            .strip_prefix(exe.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')),
    }
}

/// Whether the entry called `name` starts this very program; true where that cannot be told.
fn ours(name: &str) -> bool {
    #[cfg(windows)]
    if let (Some(command), Ok(exe)) = (crate::win::run_key::command(name), std::env::current_exe())
    {
        return starts(&command, &exe);
    }
    let _ = name;
    true
}

/// What to do about the entry: `Some(true)` writes it, `Some(false)` removes it. One that
/// starts another copy of Kumo is only ever taken over, never removed.
fn change(wanted: bool, enabled: bool, ours: bool) -> Option<bool> {
    match (wanted, enabled, ours) {
        (true, false, _) | (true, true, false) => Some(true),
        (false, true, true) => Some(false),
        _ => None,
    }
}

fn start_with_windows<R: Runtime>(app: &AppHandle<R>, wanted: bool) -> Result<(), String> {
    let autostart = app.autolaunch();
    let enabled = autostart.is_enabled().map_err(|e| e.to_string())?;
    let name = match crate::update::portable() {
        Some(folder) => portable_entry(&folder),
        None => app.package_info().name.clone(),
    };
    match change(wanted, enabled, ours(&name)) {
        Some(true) => autostart.enable(),
        Some(false) => autostart.disable(),
        None => Ok(()),
    }
    .map_err(|e| e.to_string())
}

/// Up to 0.2.1 a portable copy wrote its entry under the installed Kumo's name. One that still
/// starts this copy moves to the name of its own.
pub fn move_portable_entry<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    #[cfg(windows)]
    {
        use crate::win::run_key;
        let shared = &app.package_info().name;
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if crate::update::portable().is_none()
            || !run_key::command(shared).is_some_and(|command| starts(&command, &exe))
        {
            return;
        }
        let moved = start_with_windows(app, settings.autostart)
            .and_then(|()| run_key::remove(shared).map_err(|e| e.to_string()));
        if let Err(e) = moved {
            tracing::warn!("start with Windows: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = (app, settings);
}

const HOTKEYS: [(&str, &str); 3] = [
    ("Ctrl+Alt+Space", "toggle"),
    ("Ctrl+Alt+ArrowRight", "next"),
    ("Ctrl+Alt+ArrowLeft", "previous"),
];

/// Registers what is free. Keys another program owns are left out, see `hotkeys_taken`;
/// it is an error only when none are left, and the error names them.
pub fn hotkeys<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), AppError> {
    let shortcuts = app.global_shortcut();
    shortcuts
        .unregister_all()
        .map_err(|e| AppError::new(Code::Internal, e.to_string()))?;
    if !enabled {
        return Ok(());
    }
    let mut taken = Vec::new();
    for (keys, action) in HOTKEYS {
        let registered = shortcuts.on_shortcut(keys, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app.emit("player-action", action);
            }
        });
        if let Err(e) = registered {
            tracing::warn!("global hotkey {keys}: {e}");
            taken.push(printed(keys));
        }
    }
    all_taken(&taken)
}

fn printed(keys: &str) -> String {
    keys.replace("Arrow", "")
}

fn all_taken(taken: &[String]) -> Result<(), AppError> {
    if taken.len() < HOTKEYS.len() {
        return Ok(());
    }
    Err(AppError::new(Code::HotkeyTaken, taken.join(", ")))
}

/// The global hotkeys that could not be registered. Only means something while they are on.
pub fn hotkeys_taken<R: Runtime>(app: &AppHandle<R>) -> Vec<String> {
    let shortcuts = app.global_shortcut();
    HOTKEYS
        .iter()
        .filter(|(keys, _)| !shortcuts.is_registered(*keys))
        .map(|(keys, _)| printed(keys))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_copy_and_the_installed_kumo_leave_each_other_alone() {
        // Each reads an entry of its own, so what the other wants never comes into it.
        let usb = portable_entry(Path::new(r"E:\Kumo"));
        assert_ne!(usb, "Kumo");
        assert_ne!(usb, portable_entry(Path::new(r"D:\Kumo")));
        assert_eq!(usb, portable_entry(Path::new(r"e:\kumo")));
        // An entry that a copy before 0.2.2 left under the shared name.
        assert_eq!(change(false, true, false), None);
        assert_eq!(change(true, true, false), Some(true));
    }

    #[test]
    fn the_entry_follows_the_setting() {
        assert_eq!(change(true, false, true), Some(true));
        assert_eq!(change(false, true, true), Some(false));
        assert_eq!(change(true, true, true), None);
        assert_eq!(change(false, false, true), None);
    }

    #[test]
    fn tells_which_program_an_entry_starts() {
        let exe = Path::new(r"C:\Kumo App\kumo.exe");
        for command in [
            r#""C:\Kumo App\kumo.exe" --autostart"#,
            r"c:\kumo app\KUMO.exe --autostart",
            r"C:\Kumo App\kumo.exe",
        ] {
            assert!(starts(command, exe), "{command}");
        }
        assert!(!starts(r#""D:\Kumo App\kumo.exe" --autostart"#, exe));
        assert!(!starts(r"C:\Kumo App\kumo.exe.old", exe));
    }

    #[test]
    fn fails_only_when_every_hotkey_is_taken() {
        let mut taken: Vec<String> = HOTKEYS.iter().map(|(keys, _)| printed(keys)).collect();
        let error = all_taken(&taken).unwrap_err();
        assert_eq!(error.code, Code::HotkeyTaken);
        assert_eq!(
            error.message,
            "Ctrl+Alt+Space, Ctrl+Alt+Right, Ctrl+Alt+Left"
        );
        taken.pop();
        assert!(all_taken(&taken).is_ok());
        assert!(all_taken(&[]).is_ok());
    }
}
