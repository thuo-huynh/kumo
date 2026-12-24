//! What `installer.nsi` calls. Arguments and results go over NSIS's own stack.

use std::ffi::c_void;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{GlobalFree, HMODULE, HWND};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GPTR};

use crate::window::{self, Check, Choice, Screen};

#[repr(C)]
pub struct Entry {
    next: *mut Entry,
    text: [u16; 1],
}

struct Stack {
    top: *mut *mut Entry,
    /// Characters an entry holds.
    size: usize,
}

impl Stack {
    unsafe fn pop(&self) -> String {
        let entry = *self.top;
        if entry.is_null() {
            return String::new();
        }
        let text = std::ptr::addr_of!((*entry).text).cast::<u16>();
        let length = (0..self.size).take_while(|&i| *text.add(i) != 0).count();
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        *self.top = (*entry).next;
        GlobalFree(entry.cast::<c_void>());
        value
    }

    unsafe fn push(&self, value: &str) {
        let entry = GlobalAlloc(GPTR, std::mem::size_of::<Entry>() + self.size * 2).cast::<Entry>();
        if entry.is_null() {
            return;
        }
        let text = std::ptr::addr_of_mut!((*entry).text).cast::<u16>();
        // The memory comes zeroed, so the text ends by itself.
        for (i, unit) in value.encode_utf16().take(self.size - 1).enumerate() {
            *text.add(i) = unit;
        }
        (*entry).next = *self.top;
        *self.top = entry;
    }
}

/// The screen being put together, and the boxes ticked on the last one shown.
static NEXT: Mutex<Option<Screen>> = Mutex::new(None);
static TICKED: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

fn building(change: impl FnOnce(&mut Screen)) {
    change(NEXT.lock().unwrap().get_or_insert_with(Screen::default));
}

/// What NSIS offers a plugin (exehead/api.h).
#[repr(C)]
pub struct Extra {
    flags: *mut c_void,
    execute: *mut c_void,
    validate: *mut c_void,
    keep: Option<unsafe extern "system" fn(HMODULE, unsafe extern "C" fn(i32) -> usize) -> i32>,
}

unsafe extern "C" fn told(message: i32) -> usize {
    const UNLOADING: i32 = 1;
    if message == UNLOADING {
        window::stop();
    }
    0
}

/// `start <colours file> <name of the minimise button> <of the close button>`, from `.onGUIInit`.
///
/// # Safety
/// For NSIS to call.
#[no_mangle]
pub unsafe extern "C" fn start(
    parent: HWND,
    size: i32,
    _variables: *mut u16,
    top: *mut *mut Entry,
    extra: *mut Extra,
) {
    let stack = Stack {
        top,
        size: size as usize,
    };
    let (colours, minimise, close) = (stack.pop(), stack.pop(), stack.pop());
    // The windows call back into this DLL, so NSIS must not unload it after each call.
    let mut own: HMODULE = std::ptr::null_mut();
    let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    GetModuleHandleExW(how, told as *const () as *const u16, &mut own);
    if let Some(keep) = (*extra).keep {
        keep(own, told);
    }
    window::start(parent, &colours, minimise, close);
}

macro_rules! exports {
    ($($(#[$doc:meta])* $name:ident |$parent:ident, $stack:ident| $body:block)*) => {$(
        $(#[$doc])*
        /// # Safety
        /// For NSIS to call.
        #[no_mangle]
        pub unsafe extern "C" fn $name($parent: HWND, size: i32, _variables: *mut u16, top: *mut *mut Entry, _extra: *mut c_void) {
            let $stack = Stack { top, size: size as usize };
            $body
        }
    )*};
}

exports! {
    /// `screen <title> <text>` begins one; the calls below add to it and `ask` shows it.
    screen |_parent, stack| {
        let (title, text) = (stack.pop(), stack.pop());
        *NEXT.lock().unwrap() = Some(Screen { title, text, ..Screen::default() });
    }
    /// `folder <path> <name of the field> <label of its button>`; the button answers `folder`.
    folder |_parent, stack| {
        let folder = (stack.pop(), stack.pop(), stack.pop());
        building(|s| s.folder = Some(folder));
    }
    /// `check <id> <label> <explanation> <0 or 1>`
    check |_parent, stack| {
        let check = Check { id: stack.pop(), label: stack.pop(), about: stack.pop(), on: stack.pop() == "1" };
        building(|s| s.checks.push(check));
    }
    /// `button <id> <label>`; the first is the one Enter presses.
    button |_parent, stack| {
        let button = Choice { id: stack.pop(), label: stack.pop() };
        building(|s| s.buttons.push(button));
    }
    /// Shows the screen and waits. Leaves the id of the button pressed, or `close`.
    ask |_parent, stack| {
        let screen = NEXT.lock().unwrap().take().unwrap_or_default();
        let (answer, ticked) = window::ask(screen);
        *TICKED.lock().unwrap() = ticked;
        stack.push(&answer);
    }
    /// `ticked <id>` leaves 1 or 0.
    ticked |_parent, stack| {
        let id = stack.pop();
        let on = TICKED.lock().unwrap().iter().any(|(name, on)| *name == id && *on);
        stack.push(if on { "1" } else { "0" });
    }
    /// `progress <title> <text> <title when it fails> <text when it fails> <retry> <close>`,
    /// from the function NSIS calls when its page with the progress bar shows.
    progress |_parent, stack| {
        let (title, text) = (stack.pop(), stack.pop());
        let failed = Screen {
            title: stack.pop(),
            text: stack.pop(),
            buttons: vec![
                Choice { id: "retry".into(), label: stack.pop() },
                Choice { id: "close".into(), label: stack.pop() },
            ],
            ..Screen::default()
        };
        window::progress(title, text, failed);
    }
    /// `say <text>` changes the line under the title while it works.
    say |_parent, stack| {
        window::say(stack.pop());
    }
    /// `fail <text>` says why, before the `Abort` that shows it.
    fail |_parent, stack| {
        window::fail(stack.pop());
    }
}
