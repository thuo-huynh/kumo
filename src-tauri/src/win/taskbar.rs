//! Previous, Play/Pause and Next under the taskbar thumbnail.

use std::cell::RefCell;

use tauri::{AppHandle, Emitter, Manager};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_DISABLED, THBF_ENABLED,
    THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, RegisterWindowMessageW, HICON, WM_COMMAND,
};

const PREVIOUS: u32 = 1;
const TOGGLE: u32 = 2;
const NEXT: u32 = 3;
const SIZE: usize = 32;

struct Buttons {
    taskbar: ITaskbarList3,
    window: HWND,
    created_message: u32,
    icons: [HICON; 4],
    playing: bool,
    enabled: bool,
    emit: Box<dyn Fn(&'static str)>,
}

thread_local! {
    // Only ever touched on the thread that owns the window.
    static BUTTONS: RefCell<Option<Buttons>> = const { RefCell::new(None) };
}

/// A white glyph, drawn from a test of each pixel's position.
fn icon(inside: impl Fn(i32, i32) -> bool) -> windows::core::Result<HICON> {
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        if inside((i % SIZE) as i32, (i / SIZE) as i32) {
            pixel.fill(255);
        }
    }
    let mask = [0u8; SIZE * SIZE / 8];
    unsafe {
        CreateIcon(
            None,
            SIZE as i32,
            SIZE as i32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr(),
        )
    }
}

/// A right-pointing triangle filling `left..right`.
fn triangle(x: i32, y: i32, left: i32, right: i32) -> bool {
    x >= left && x < right && (y - 16).abs() * (right - left) <= (right - x) * 10
}

fn bar(x: i32, y: i32, left: i32) -> bool {
    x >= left && x < left + 4 && (6..26).contains(&y)
}

fn icons() -> windows::core::Result<[HICON; 4]> {
    Ok([
        icon(|x, y| bar(x, y, 6) || triangle(31 - x, y, 6, 22))?,
        icon(|x, y| triangle(x, y, 9, 26))?,
        icon(|x, y| bar(x, y, 8) || bar(x, y, 20))?,
        icon(|x, y| bar(x, y, 22) || triangle(x, y, 6, 22))?,
    ])
}

impl Buttons {
    fn list(&self) -> [THUMBBUTTON; 3] {
        let [previous, play, pause, next] = self.icons;
        let toggle = if self.playing { pause } else { play };
        [
            (PREVIOUS, previous, "Previous"),
            (TOGGLE, toggle, "Play / Pause"),
            (NEXT, next, "Next"),
        ]
        .map(|(id, icon, tip)| {
            let mut button = THUMBBUTTON {
                dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                iId: id,
                hIcon: icon,
                dwFlags: if self.enabled {
                    THBF_ENABLED
                } else {
                    THBF_DISABLED
                },
                ..Default::default()
            };
            for (slot, unit) in button.szTip.iter_mut().zip(tip.encode_utf16()) {
                *slot = unit;
            }
            button
        })
    }

    fn add(&self) {
        // Fails until the taskbar button exists; `TaskbarButtonCreated` then retries.
        unsafe {
            if self
                .taskbar
                .ThumbBarAddButtons(self.window, &self.list())
                .is_err()
            {
                let _ = self
                    .taskbar
                    .ThumbBarUpdateButtons(self.window, &self.list());
            }
        }
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    BUTTONS.with(|slot| {
        // Adding buttons can send messages back here; those find it already borrowed.
        let Ok(slot) = slot.try_borrow() else { return };
        let Some(buttons) = slot.as_ref() else { return };
        if message == buttons.created_message {
            buttons.add();
        } else if message == WM_COMMAND && (wparam.0 >> 16) as u32 == THBN_CLICKED {
            match (wparam.0 & 0xffff) as u32 {
                PREVIOUS => (buttons.emit)("previous"),
                TOGGLE => (buttons.emit)("toggle"),
                NEXT => (buttons.emit)("next"),
                _ => {}
            }
        }
    });
    DefSubclassProc(window, message, wparam, lparam)
}

fn install(window: HWND, emit: Box<dyn Fn(&'static str)>) -> windows::core::Result<()> {
    unsafe {
        let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        taskbar.HrInit()?;
        let buttons = Buttons {
            taskbar,
            window,
            created_message: RegisterWindowMessageW(w!("TaskbarButtonCreated")),
            icons: icons()?,
            playing: false,
            enabled: false,
            emit,
        };
        SetWindowSubclass(window, Some(procedure), 1, 0).ok()?;
        buttons.add();
        BUTTONS.set(Some(buttons));
    }
    Ok(())
}

/// Call on the main thread, once the window exists.
pub fn setup(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let handle = app.clone();
    let emit = Box::new(move |action| {
        let _ = handle.emit("player-action", action);
    });
    let result = window
        .hwnd()
        .map_err(|e| e.to_string())
        .and_then(|hwnd| install(hwnd, emit).map_err(|e| e.to_string()));
    if let Err(e) = result {
        tracing::warn!("taskbar buttons: {e}");
    }
}

/// Shows Play or Pause, and greys the buttons while there is nothing to play.
pub fn update(app: &AppHandle, playing: bool, enabled: bool) {
    let _ = app.run_on_main_thread(move || {
        BUTTONS.with(|slot| {
            if let Some(buttons) = slot.borrow_mut().as_mut() {
                buttons.playing = playing;
                buttons.enabled = enabled;
            }
            if let Some(buttons) = slot.borrow().as_ref() {
                unsafe {
                    let _ = buttons
                        .taskbar
                        .ThumbBarUpdateButtons(buttons.window, &buttons.list());
                }
            }
        });
    });
}
