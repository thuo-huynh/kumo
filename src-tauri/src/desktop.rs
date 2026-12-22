//! Tray icon, hiding to it, and starting with Windows.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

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

pub fn tint_icons<R: Runtime>(app: &AppHandle<R>, color: [u8; 3]) -> tauri::Result<()> {
    let Some(icon) = app.default_window_icon() else {
        return Ok(());
    };
    let mut rgba = icon.rgba().to_vec();
    crate::accent::tint(&mut rgba, color);
    let tinted = tauri::image::Image::new_owned(rgba, icon.width(), icon.height());
    if let Some(window) = app.get_webview_window("main") {
        window.set_icon(tinted.clone())?;
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_icon(Some(tinted))?;
    }
    Ok(())
}

/// Brings Windows and the tray in line with the Settings just saved.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> Result<(), String> {
    hotkeys(app, settings.global_hotkeys)?;
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let menu = menu(app, settings.language).map_err(|e| e.to_string())?;
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    let autostart = app.autolaunch();
    let enabled = autostart.is_enabled().map_err(|e| e.to_string())?;
    match (settings.autostart, enabled) {
        (true, false) => autostart.enable(),
        (false, true) => autostart.disable(),
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

const HOTKEYS: [(&str, &str); 3] = [
    ("Ctrl+Alt+Space", "toggle"),
    ("Ctrl+Alt+ArrowRight", "next"),
    ("Ctrl+Alt+ArrowLeft", "previous"),
];

/// Fails when another program already owns one of the keys.
pub fn hotkeys<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;
    if !enabled {
        return Ok(());
    }
    for (keys, action) in HOTKEYS {
        shortcuts
            .on_shortcut(keys, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = app.emit("player-action", action);
                }
            })
            .map_err(|e| format!("{keys}: {e}"))?;
    }
    Ok(())
}
