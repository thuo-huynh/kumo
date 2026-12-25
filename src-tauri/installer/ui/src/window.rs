//! Kumo's own window over NSIS's dialog. The controls are real ones, so the keyboard and screen
//! readers know them; only how they look is drawn here.

use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{
    CloseHandle, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Environment::GetCommandLineW;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetCurrentThreadId, PROCESS_INFORMATION, STARTUPINFOW,
};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::draw::{self, Box2, Canvas};
use crate::look::{self, Look, Rgb};

#[derive(Debug, Clone, Default)]
pub struct Check {
    pub id: String,
    pub label: String,
    /// Smaller, under the label.
    pub about: String,
    pub on: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct Screen {
    pub title: String,
    pub text: String,
    /// The path, what it is, and the label of the button that changes it.
    pub folder: Option<(String, String, String)>,
    pub checks: Vec<Check>,
    pub buttons: Vec<Choice>,
    pub working: bool,
}

// In pixels at 100%.
const WIDTH: i32 = 540;
const HEIGHT: i32 = 420;
const SIDE: i32 = 48;
const BAR: i32 = 36;

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../fonts/KumoSetupTitle.ttf"),
    include_bytes!("../../fonts/KumoSetupText.ttf"),
    include_bytes!("../../fonts/KumoSetupButton.ttf"),
    include_bytes!("../../fonts/KumoSetupNumber.ttf"),
];

const FIRST_BUTTON: usize = 100;
const FIRST_CHECK: usize = 200;
const FOLDER: usize = 300;
const MINIMISE: usize = 301;
const CLOSE: usize = 302;
const TEXT: usize = 303;

const TICK: usize = 1;
/// Sent to the cover from whichever thread NSIS runs in; the screen is in `SHOW`.
const APPLY: u32 = WM_APP + 1;
/// To a window of NSIS that it has just shown.
const HIDE: u32 = WM_APP + 2;
/// NSIS's own, to the page with the progress bar: the work is over (exehead/Main.h).
const NSIS_DONE: u32 = WM_USER + 4;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Title,
    Text,
    /// Small and quiet: what a tick box is about.
    About,
    Path,
    Percent,
    Progress,
    Primary,
    Plain,
    Tick,
    Minimise,
    Close,
}

struct Control {
    hwnd: HWND,
    kind: Kind,
    hot: bool,
}

struct Fonts {
    title: HFONT,
    text: HFONT,
    small: HFONT,
    button: HFONT,
    number: HFONT,
}

struct State {
    parent: HWND,
    cover: HWND,
    dpi: i32,
    look: Look,
    plain: bool,
    colours: String,
    fonts: Fonts,
    minimise: String,
    close: String,
    back: Canvas,
    screen: Screen,
    controls: Vec<Control>,
    /// NSIS's page with the progress bar, while that is showing.
    page: HWND,
    percent: i32,
    failed: Screen,
    /// NSIS gave up and `failed` is showing; closing it is for NSIS to do.
    over: bool,
}

thread_local! {
    /// Only the thread of the window has one.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}
static COVER: AtomicIsize = AtomicIsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
static SHOW: Mutex<Option<Screen>> = Mutex::new(None);
type Answer = (String, Vec<(String, bool)>);
/// Why it is about to give up, when the script said so.
static REASON: Mutex<Option<String>> = Mutex::new(None);
static ANSWER: Mutex<Option<Answer>> = Mutex::new(None);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn colorref([r, g, b]: Rgb) -> COLORREF {
    u32::from_le_bytes([r, g, b, 0])
}

/// Never held while Windows is called in a way that comes back here.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn windows_is_light() -> bool {
    let (mut value, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    // Windows from before there was a choice is light.
    read != 0 || value != 0
}

/// Windows' own colours in high contrast, and whether it is on.
fn high_contrast() -> Option<Look> {
    unsafe {
        let mut hc: HIGHCONTRASTW = std::mem::zeroed();
        hc.cbSize = std::mem::size_of::<HIGHCONTRASTW>() as u32;
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        );
        if hc.dwFlags & HCF_HIGHCONTRASTON == 0 {
            return None;
        }
        let system = |index| {
            let [r, g, b, _] = GetSysColor(index).to_le_bytes();
            [r, g, b]
        };
        let (background, text) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
        Some(Look {
            background,
            surface: background,
            text,
            muted: text,
            accent: system(COLOR_HIGHLIGHT),
            on_accent: system(COLOR_HIGHLIGHTTEXT),
            glow1: background,
            glow2: background,
        })
    }
}

fn current_look(colours: &str) -> (Look, bool) {
    if let Some(look) = high_contrast() {
        return (look, true);
    }
    let ini = std::fs::read(colours)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    (look::choose(ini.as_deref(), windows_is_light()), false)
}

unsafe fn font(name: &str, size: i32, dpi: i32) -> HFONT {
    CreateFontW(
        -(size * dpi / 96),
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_TT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        0,
        wide(name).as_ptr(),
    )
}

unsafe fn fonts(dpi: i32) -> Fonts {
    Fonts {
        title: font("Kumo Setup Title", 36, dpi),
        text: font("Kumo Setup Text", 15, dpi),
        small: font("Kumo Setup Text", 13, dpi),
        button: font("Kumo Setup Button", 14, dpi),
        number: font("Kumo Setup Number", 13, dpi),
    }
}

impl State {
    fn px(&self, value: i32) -> i32 {
        value * self.dpi / 96
    }

    fn font(&self, kind: Kind) -> HFONT {
        match kind {
            Kind::Title => self.fonts.title,
            Kind::About => self.fonts.small,
            Kind::Percent => self.fonts.number,
            Kind::Primary | Kind::Plain => self.fonts.button,
            _ => self.fonts.text,
        }
    }

    unsafe fn measure(&self, text: &str, kind: Kind, width: i32) -> SIZE {
        let dc = GetDC(std::ptr::null_mut());
        let old = SelectObject(dc, self.font(kind));
        let mut area = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: 0,
        };
        let text = wide(text);
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut area,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        ReleaseDC(std::ptr::null_mut(), dc);
        SIZE {
            cx: area.right,
            cy: area.bottom,
        }
    }
}

/// Takes NSIS's dialog over: from `.onGUIInit`, before anything shows.
pub fn start(parent: HWND, colours: &str, minimise: String, close: String) {
    unsafe {
        // Only for this process, and gone with it.
        for font in FONTS {
            let count = 0u32;
            AddFontMemResourceEx(
                font.as_ptr().cast(),
                font.len() as u32,
                std::ptr::null(),
                &count,
            );
        }
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("KumoSetup");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(cover_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        RegisterClassW(&wc);

        let dpi = (GetDpiForWindow(parent) as i32).max(96);
        let (look, plain) = current_look(colours);
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                parent,
                cover: std::ptr::null_mut(),
                dpi,
                look,
                plain,
                colours: colours.to_owned(),
                fonts: fonts(dpi),
                minimise,
                close,
                back: Canvas::new(1, 1, look.background),
                screen: Screen::default(),
                controls: Vec::new(),
                page: std::ptr::null_mut(),
                percent: 0,
                failed: Screen::default(),
                over: false,
            })
        });
        THREAD.store(GetCurrentThreadId(), SeqCst);

        // What NSIS put there stays, for NSIS, but is never seen.
        let mut child = GetWindow(parent, GW_CHILD);
        while !child.is_null() {
            hide(child);
            child = GetWindow(child, GW_HWNDNEXT);
        }
        SetWindowSubclass(parent, Some(parent_proc), 1, 0);
        let style = GetWindowLongW(parent, GWL_STYLE);
        SetWindowLongW(
            parent,
            GWL_STYLE,
            style | (WS_MINIMIZEBOX | WS_CLIPCHILDREN) as i32,
        );
        dress(parent, &look);

        let cover = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0,
            0,
            WIDTH * dpi / 96,
            HEIGHT * dpi / 96,
            parent,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        COVER.store(cover as isize, SeqCst);
        with(|s| s.cover = cover);
        place(parent, dpi, None);
    }
}

/// Before NSIS lets go of this plugin; its window is gone by then.
pub fn stop() {
    COVER.store(0, SeqCst);
    STATE.with(|s| s.borrow_mut().take());
}

/// The size of the design, in the middle of the screen unless Windows says where.
unsafe fn place(parent: HWND, dpi: i32, at: Option<(i32, i32)>) {
    let (w, h) = (WIDTH * dpi / 96, HEIGHT * dpi / 96);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(
        MonitorFromWindow(parent, MONITOR_DEFAULTTONEAREST),
        &mut info,
    );
    let work = info.rcWork;
    let (x, y) = at.unwrap_or((
        (work.left + work.right - w) / 2,
        (work.top + work.bottom - h) / 2,
    ));
    SetWindowPos(
        parent,
        std::ptr::null_mut(),
        x,
        y,
        w,
        h,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
}

/// The frame Windows still draws: its shadow, round corners and border.
unsafe fn dress(parent: HWND, look: &Look) {
    const DARK: u32 = 20;
    const CORNERS: u32 = 33;
    const BORDER: u32 = 34;
    let set = |attribute: u32, value: u32| {
        // Windows 10 does not know the last two, which is no harm.
        DwmSetWindowAttribute(parent, attribute, (&value as *const u32).cast(), 4);
    };
    set(DARK, !look.is_light() as u32);
    set(CORNERS, 2);
    set(
        BORDER,
        colorref(look::mix(look.text, 0.22, look.background)),
    );
    let margins = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: 0,
        cyBottomHeight: 1,
    };
    DwmExtendFrameIntoClientArea(parent, &margins);
}

unsafe fn hide(window: HWND) {
    SetWindowSubclass(window, Some(hidden_proc), 1, 0);
    ShowWindow(window, SW_HIDE);
    // `hidden_proc` says where to.
    SetWindowPos(
        window,
        std::ptr::null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
}

/// Keeps NSIS from showing what the cover replaces, and hears when its work is over.
unsafe extern "system" fn hidden_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // Out of sight as well as hidden: an update from Kumo begins on the page that installs, before
    // NSIS shows its dialog, and what is shown inside a hidden dialog never asks about its place.
    if message == WM_WINDOWPOSCHANGING {
        let position = &mut *(l as *mut WINDOWPOS);
        position.flags =
            (position.flags & !(SWP_SHOWWINDOW | SWP_NOMOVE)) | SWP_NOZORDER | SWP_NOCOPYBITS;
        (position.x, position.y) = (-32000, -32000);
        return 0;
    }
    // And hidden again, for the Tab key not to land there.
    if message == WM_SHOWWINDOW && w != 0 {
        PostMessageW(window, HIDE, 0, 0);
    }
    if message == HIDE {
        ShowWindow(window, SW_HIDE);
        return 0;
    }
    let result = DefSubclassProc(window, message, w, l);
    if message == NSIS_DONE && with(|s| s.page == window) == Some(true) {
        // It stays on this page only when something went wrong.
        let cancel = GetDlgItem(GetParent(window), IDCANCEL);
        if w != 0 || IsWindowEnabled(cancel) != 0 {
            let failed = with(|s| {
                s.over = true;
                s.failed.clone()
            });
            let mut failed = failed.unwrap_or_default();
            if let Some(reason) = REASON.lock().unwrap().take() {
                failed.text = reason;
            }
            show(failed);
        }
    }
    result
}

unsafe extern "system" fn parent_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match message {
        // No title bar: the cover draws one.
        WM_NCCALCSIZE if w != 0 => return 0,
        WM_NCHITTEST => {
            let hit = DefSubclassProc(window, message, w, l);
            let mut point = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ScreenToClient(window, &mut point);
            let bar = with(|s| s.px(BAR)).unwrap_or(BAR);
            return if point.y < bar || hit == HTCAPTION as isize {
                HTCAPTION as isize
            } else {
                HTCLIENT as isize
            };
        }
        // There is no frame to draw active or not.
        WM_NCACTIVATE => return DefSubclassProc(window, message, w, -1),
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            let cover = COVER.load(SeqCst) as HWND;
            MoveWindow(cover, 0, 0, l as i16 as i32, (l >> 16) as i16 as i32, 1);
        }
        WM_DPICHANGED => {
            let dpi = (w & 0xffff) as i32;
            let to = &*(l as *const RECT);
            with(|s| {
                s.dpi = dpi;
                s.fonts = fonts(dpi);
            });
            place(window, dpi, Some((to.left, to.top)));
            again();
            return 0;
        }
        WM_SYSCOLORCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED => {
            let changed = with(|s| {
                let (look, plain) = current_look(&s.colours);
                let changed = (look, plain) != (s.look, s.plain);
                (s.look, s.plain) = (look, plain);
                changed.then_some(look)
            });
            if let Some(Some(look)) = changed {
                dress(window, &look);
                again();
            }
        }
        WM_CLOSE => {
            press("close");
            return 0;
        }
        // Enter and Esc arrive here, whichever loop is running.
        WM_COMMAND => {
            command(w & 0xffff);
            return 0;
        }
        _ => {}
    }
    DefSubclassProc(window, message, w, l)
}

/// Shows the same screen again, for another size or other colours, with its boxes as ticked.
fn again() {
    let ticks = ticks();
    let screen = with(|s| {
        let mut screen = s.screen.clone();
        for check in &mut screen.checks {
            check.on = ticks.iter().any(|(id, on)| *id == check.id && *on);
        }
        screen
    });
    if let Some(screen) = screen {
        unsafe { show(screen) };
    }
}

fn ticks() -> Vec<(String, bool)> {
    let boxes = with(|s| {
        (
            s.cover,
            s.screen
                .checks
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
        )
    });
    let Some((cover, ids)) = boxes else {
        return Vec::new();
    };
    ids.into_iter()
        .enumerate()
        .map(|(i, id)| {
            let state = unsafe {
                SendMessageW(
                    GetDlgItem(cover, (FIRST_CHECK + i) as i32),
                    BM_GETCHECK,
                    0,
                    0,
                )
            };
            (id, state == BST_CHECKED as isize)
        })
        .collect()
}

fn command(id: usize) {
    const OK: usize = IDOK as usize;
    const CANCEL: usize = IDCANCEL as usize;
    let button = |i: usize| with(|s| s.screen.buttons.get(i).map(|b| b.id.clone())).flatten();
    match id {
        OK => {
            if let Some(first) = button(0) {
                press(&first);
            }
        }
        CANCEL | CLOSE => press("close"),
        FOLDER => press("folder"),
        MINIMISE => {
            if let Some(parent) = with(|s| s.parent) {
                unsafe { ShowWindow(parent, SW_MINIMIZE) };
            }
        }
        FIRST_BUTTON..FIRST_CHECK => {
            if let Some(id) = button(id - FIRST_BUTTON) {
                press(&id);
            }
        }
        _ => {}
    }
}

/// Answers the screen. While NSIS works there is nothing to answer, and once it gave up
/// nobody is waiting for one.
fn press(id: &str) {
    let Some((working, over, parent)) = with(|s| (s.screen.working, s.over, s.parent)) else {
        return;
    };
    if working {
        return;
    }
    let ticked = ticks();
    *ANSWER.lock().unwrap() = Some((id.to_owned(), ticked));
    if over {
        if id == "retry" {
            run_again();
        }
        unsafe { DefSubclassProc(parent, WM_COMMAND, IDCANCEL as usize, 0) };
    }
    unsafe { PostMessageW(parent, WM_NULL, 0, 0) };
}

/// From the start, the way this one was: NSIS cannot take back what it gave up on.
fn run_again() {
    unsafe {
        // By its whole path: what was typed to start it may not lead there from this folder.
        let mut program = vec![0u16; 32768];
        GetModuleFileNameW(
            std::ptr::null_mut(),
            program.as_mut_ptr(),
            program.len() as u32,
        );
        let mut start: STARTUPINFOW = std::mem::zeroed();
        start.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut process: PROCESS_INFORMATION = std::mem::zeroed();
        let started = CreateProcessW(
            program.as_ptr(),
            GetCommandLineW() as *mut u16,
            std::ptr::null(),
            std::ptr::null(),
            0,
            0,
            std::ptr::null(),
            std::ptr::null(),
            &start,
            &mut process,
        );
        if started != 0 {
            CloseHandle(process.hThread);
            CloseHandle(process.hProcess);
        }
    }
}

/// Shows a screen and waits for its answer, in whichever thread NSIS is.
pub fn ask(screen: Screen) -> Answer {
    let cover = COVER.load(SeqCst) as HWND;
    let closed = || ("close".to_owned(), Vec::new());
    if cover.is_null() {
        return closed();
    }
    ANSWER.lock().unwrap().take();
    *SHOW.lock().unwrap() = Some(screen);
    unsafe {
        SendMessageW(cover, APPLY, 0, 0);
        if GetCurrentThreadId() != THREAD.load(SeqCst) {
            loop {
                if let Some(answer) = ANSWER.lock().unwrap().take() {
                    return answer;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let parent = GetParent(cover);
        ShowWindow(parent, SW_SHOW);
        SetForegroundWindow(parent);
        focus_first();
        let mut message: MSG = std::mem::zeroed();
        loop {
            if let Some(answer) = ANSWER.lock().unwrap().take() {
                return answer;
            }
            if GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) <= 0 {
                PostQuitMessage(message.wParam as i32);
                return closed();
            }
            if IsDialogMessageW(parent, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

pub fn progress(title: String, text: String, failed: Screen) {
    let Some((parent, cover)) = with(|s| (s.parent, s.cover)) else {
        return;
    };
    unsafe {
        let mut page = GetWindow(parent, GW_CHILD);
        while !page.is_null() {
            // The page is the one dialog among them.
            let mut class = [0u16; 16];
            let length = GetClassNameW(page, class.as_mut_ptr(), 16) as usize;
            if String::from_utf16_lossy(&class[..length]) == "#32770" {
                break;
            }
            page = GetWindow(page, GW_HWNDNEXT);
        }
        if !page.is_null() {
            hide(page);
        }
        with(|s| {
            s.page = page;
            s.failed = failed;
            s.percent = 0;
        });
        show(Screen {
            title,
            text,
            working: true,
            ..Screen::default()
        });
        SetWindowPos(
            cover,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        SetTimer(cover, TICK, 60, None);
    }
}

pub fn say(text: String) {
    let cover = COVER.load(SeqCst) as HWND;
    if !cover.is_null() {
        unsafe { SetDlgItemTextW(cover, TEXT as i32, wide(&text).as_ptr()) };
    }
}

pub fn fail(text: String) {
    *REASON.lock().unwrap() = Some(text);
}

/// How far NSIS says it is. Its bar counts the steps of the script, and nearly all the time goes
/// into the one that writes Kumo's program: then its line of text ends in how much is written.
unsafe fn tick() {
    let Some((page, before)) = with(|s| (s.page, s.percent)) else {
        return;
    };
    let bar = GetDlgItem(page, 1004);
    let whole = SendMessageW(bar, PBM_GETRANGE, 0, 0).max(1);
    let steps = (SendMessageW(bar, PBM_GETPOS, 0, 0) * 100 / whole) as i32;
    let line = window_text(GetDlgItem(page, 1006));
    let written = crate::trailing_percent(&line).unwrap_or(0) * 95 / 100;
    let percent = steps.max(written).clamp(before, 100);
    if percent == before {
        return;
    }
    let shown = with(|s| {
        s.percent = percent;
        s.controls
            .iter()
            .filter(|c| matches!(c.kind, Kind::Percent | Kind::Progress))
            .map(|c| (c.hwnd, c.kind))
            .collect::<Vec<_>>()
    });
    for (window, kind) in shown.unwrap_or_default() {
        if kind == Kind::Percent {
            SetWindowTextW(window, wide(&format!("{percent}%")).as_ptr());
        } else {
            SendMessageW(window, PBM_SETPOS, percent as usize, 0);
        }
        InvalidateRect(window, std::ptr::null(), 0);
    }
}

unsafe fn focus_first() {
    let cover = COVER.load(SeqCst) as HWND;
    let first = GetDlgItem(cover, FIRST_BUTTON as i32);
    SetFocus(if first.is_null() { cover } else { first });
}

/// Puts a screen on the cover in place of the one before.
unsafe fn show(screen: Screen) {
    let Some((cover, old)) = with(|s| (s.cover, std::mem::take(&mut s.controls))) else {
        return;
    };
    SendMessageW(cover, WM_SETREDRAW, 0, 0);
    for control in old {
        DestroyWindow(control.hwnd);
    }
    let Some(made) = with(|s| {
        s.screen = screen.clone();
        lay_out(s, &screen)
    }) else {
        return;
    };
    // Outside the borrow: a control's first messages already come back here.
    for piece in made {
        let hwnd = CreateWindowExW(
            0,
            wide(piece.class).as_ptr(),
            wide(&piece.text).as_ptr(),
            WS_CHILD | WS_VISIBLE | piece.style,
            piece.at.left,
            piece.at.top,
            piece.at.right - piece.at.left,
            piece.at.bottom - piece.at.top,
            cover,
            piece.id as HMENU,
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        if piece.kind == Kind::Tick {
            let on = screen
                .checks
                .get(piece.id - FIRST_CHECK)
                .is_some_and(|c| c.on);
            SendMessageW(
                hwnd,
                BM_SETCHECK,
                if on { BST_CHECKED as usize } else { 0 },
                0,
            );
        }
        if piece.kind == Kind::Progress {
            SendMessageW(
                hwnd,
                PBM_SETPOS,
                with(|s| s.percent).unwrap_or(0) as usize,
                0,
            );
        }
        if piece.kind == Kind::Close {
            EnableWindow(hwnd, !screen.working as i32);
        }
        with(|s| {
            s.controls.push(Control {
                hwnd,
                kind: piece.kind,
                hot: false,
            })
        });
        SetWindowSubclass(hwnd, Some(control_proc), 1, 0);
    }
    SendMessageW(cover, WM_SETREDRAW, 1, 0);
    RedrawWindow(
        cover,
        std::ptr::null(),
        std::ptr::null_mut(),
        RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE,
    );
    focus_first();
}

struct Piece {
    class: &'static str,
    text: String,
    style: u32,
    id: usize,
    kind: Kind,
    at: RECT,
}

/// Where everything goes, from the top down, and the background with what never changes on it.
unsafe fn lay_out(s: &mut State, screen: &Screen) -> Vec<Piece> {
    let px = |v: i32| v * s.dpi / 96;
    let (width, height) = (px(WIDTH), px(HEIGHT));
    let (left, inner) = (px(SIDE), width - 2 * px(SIDE));
    let mut pieces = Vec::new();
    let mut add = |class: &'static str,
                   text: &str,
                   style: u32,
                   id: usize,
                   kind: Kind,
                   x: i32,
                   y: i32,
                   w: i32,
                   h: i32| {
        pieces.push(Piece {
            class,
            text: text.to_owned(),
            style,
            id,
            kind,
            at: RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
        });
    };
    /// SS_NOPREFIX, so that an & stays one.
    const LABEL: u32 = 0x80;
    const BUTTON: u32 = WS_TABSTOP | BS_PUSHBUTTON as u32;

    let mut back = draw::backdrop(width, height, &s.look);
    let mark = px(74) as f32;
    draw::mark(&mut back, left as f32, px(66) as f32, mark, s.look.accent);

    let title = s.measure(&screen.title, Kind::Title, inner);
    let mut y = px(132);
    // A title too long for one line pushes the rest down.
    add(
        "STATIC",
        &screen.title,
        LABEL,
        0,
        Kind::Title,
        left,
        y,
        inner,
        title.cy,
    );
    y += title.cy + px(8);
    let text = s.measure(&screen.text, Kind::Text, inner);
    // Room for a second line while it works, as the text changes then.
    let tall = if screen.working { px(24) } else { text.cy };
    add(
        "STATIC",
        &screen.text,
        LABEL,
        TEXT,
        Kind::Text,
        left,
        y,
        inner,
        tall,
    );
    y += tall + px(20);

    if screen.working {
        add(
            "msctls_progress32",
            &screen.title,
            0,
            0,
            Kind::Progress,
            left,
            y,
            inner,
            px(8),
        );
        add(
            "STATIC",
            &format!("{}%", s.percent),
            LABEL,
            0,
            Kind::Percent,
            left,
            y + px(18),
            px(80),
            px(20),
        );
    }
    if let Some((path, name, change)) = &screen.folder {
        let button = s.measure(change, Kind::Plain, inner).cx + px(32);
        let field = Box2 {
            x: left as f32,
            y: y as f32,
            w: inner as f32,
            h: px(44) as f32,
        };
        let line = look::mix(
            s.look.text,
            if s.plain { 1.0 } else { 0.24 },
            s.look.background,
        );
        back.fill(field, px(10) as f32, s.look.surface, 0.55);
        back.stroke(field, px(10) as f32, (px(1)).max(1) as f32, line, 1.0);
        add(
            "STATIC",
            &format!("{name}: {path}"),
            LABEL,
            0,
            Kind::Path,
            left + px(14),
            y + px(11),
            inner - button - px(24),
            px(22),
        );
        add(
            "BUTTON",
            change,
            BUTTON,
            FOLDER,
            Kind::Plain,
            left + inner - button - px(5),
            y + px(6),
            button,
            px(32),
        );
        y += px(44) + px(16);
    }
    for (i, check) in screen.checks.iter().enumerate() {
        add(
            "BUTTON",
            &check.label,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            FIRST_CHECK + i,
            Kind::Tick,
            // Room for the ring of the focus around the box.
            left - px(6),
            y,
            inner + px(6),
            px(28),
        );
        y += px(30);
        if !check.about.is_empty() {
            let about = s.measure(&check.about, Kind::About, inner - px(30)).cy;
            add(
                "STATIC",
                &check.about,
                LABEL,
                0,
                Kind::About,
                left + px(30),
                y,
                inner - px(30),
                about,
            );
            y += about + px(8);
        }
    }
    // The name of the window, for the eye: Windows has it as the title already.
    let name = window_text(s.parent);
    add(
        "STATIC",
        &name,
        LABEL,
        0,
        Kind::About,
        px(20),
        px(10),
        width / 2,
        px(18),
    );
    // The buttons keep room for the ring of the focus; what is drawn lines up with the text.
    let mut x = left - px(3);
    for (i, button) in screen.buttons.iter().enumerate() {
        let w = (s.measure(&button.label, Kind::Primary, inner).cx + px(44)).max(px(104));
        let kind = if i == 0 { Kind::Primary } else { Kind::Plain };
        add(
            "BUTTON",
            &button.label,
            BUTTON,
            FIRST_BUTTON + i,
            kind,
            x,
            height - px(76),
            w,
            px(42),
        );
        x += w + px(10);
    }
    add(
        "BUTTON",
        &s.minimise,
        BUTTON,
        MINIMISE,
        Kind::Minimise,
        width - px(92),
        0,
        px(46),
        px(BAR),
    );
    add(
        "BUTTON",
        &s.close,
        BUTTON,
        CLOSE,
        Kind::Close,
        width - px(46),
        0,
        px(46),
        px(BAR),
    );
    s.back = back;
    pieces
}

unsafe extern "system" fn cover_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        APPLY => {
            let screen = SHOW.lock().unwrap().take();
            if let Some(screen) = screen {
                show(screen);
            }
            0
        }
        WM_TIMER => {
            tick();
            0
        }
        // To be dragged by its bar, which is the parent's to answer.
        WM_NCHITTEST => {
            let mut point = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ScreenToClient(window, &mut point);
            let bar = with(|s| s.px(BAR)).unwrap_or(BAR);
            if point.y < bar {
                HTTRANSPARENT as isize
            } else {
                HTCLIENT as isize
            }
        }
        WM_COMMAND => {
            // Only a press, not the news of a control being painted or focused.
            if (w >> 16) & 0xffff == BN_CLICKED as usize {
                command(w & 0xffff);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(window, &mut paint);
            let back = with(|s| s.back.clone());
            if let Some(back) = back {
                put(dc, &back);
            }
            EndPaint(window, &paint);
            0
        }
        _ => DefWindowProcW(window, message, w, l),
    }
}

fn header(canvas: &Canvas) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = canvas.width;
    // From the top down.
    info.bmiHeader.biHeight = -canvas.height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info
}

unsafe fn put(dc: HDC, canvas: &Canvas) {
    let info = header(canvas);
    let (w, h) = (canvas.width, canvas.height);
    SetDIBitsToDevice(
        dc,
        0,
        0,
        w as u32,
        h as u32,
        0,
        0,
        0,
        h as u32,
        canvas.pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}

unsafe extern "system" fn control_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let hot = |on: bool| {
        let changed = with(|s| {
            s.controls
                .iter_mut()
                .find(|c| c.hwnd == window)
                .is_some_and(|c| std::mem::replace(&mut c.hot, on) != on)
        });
        if changed == Some(true) {
            InvalidateRect(window, std::ptr::null(), 0);
        }
    };
    match message {
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(window, &mut paint);
            draw_control(window, dc);
            EndPaint(window, &paint);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        // Empty places of the bar drag the window; a text there is none.
        WM_MOUSEMOVE => {
            hot(true);
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
        }
        WM_MOUSELEAVE => hot(false),
        _ => {}
    }
    let result = DefSubclassProc(window, message, w, l);
    // Some of these paint by themselves, the way Windows' own buttons look; this comes after.
    if matches!(
        message,
        WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_ENABLE
            | WM_SETTEXT
            | WM_UPDATEUISTATE
            | BM_SETSTATE
            | BM_SETCHECK
            | BM_SETSTYLE
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_CAPTURECHANGED
    ) {
        InvalidateRect(window, std::ptr::null(), 0);
    }
    result
}

unsafe fn window_text(window: HWND) -> String {
    let mut text = vec![0u16; GetWindowTextLengthW(window) as usize + 1];
    let length = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) as usize;
    String::from_utf16_lossy(&text[..length])
}

unsafe fn draw_control(window: HWND, dc: HDC) {
    let mut area: RECT = std::mem::zeroed();
    GetClientRect(window, &mut area);
    let mut origin = POINT { x: 0, y: 0 };
    MapWindowPoints(window, GetParent(window), &mut origin, 1);
    let state = SendMessageW(window, BM_GETSTATE, 0, 0) as u32;
    let text = window_text(window);
    let focused = GetFocus() == window
        && SendMessageW(window, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0;
    let enabled = IsWindowEnabled(window) != 0;
    let (width, height) = (area.right, area.bottom);
    if width <= 0 || height <= 0 {
        return;
    }
    let drawn = with(|s| {
        let control = s.controls.iter().find(|c| c.hwnd == window)?;
        let (kind, hot) = (control.kind, control.hot && enabled);
        let look = s.look;
        let pressed = matches!(
            kind,
            Kind::Primary | Kind::Plain | Kind::Tick | Kind::Minimise | Kind::Close
        ) && state & BST_PUSHED != 0;
        let mut canvas = s.back.part(origin.x, origin.y, width, height);
        let one = (s.dpi as f32 / 96.0).max(1.0);
        let whole = Box2 {
            x: 0.0,
            y: 0.0,
            w: width as f32,
            h: height as f32,
        };
        let line = look::mix(look.text, if s.plain { 1.0 } else { 0.24 }, look.background);
        // Where the text goes, how, and in which colour.
        let mut at = area;
        let mut how = DT_NOPREFIX;
        let mut ink = look.text;
        match kind {
            Kind::Title => how |= DT_WORDBREAK,
            Kind::Text | Kind::About => {
                how |= DT_WORDBREAK;
                ink = look.muted;
            }
            Kind::Percent => ink = look.muted,
            Kind::Path => how |= DT_PATH_ELLIPSIS | DT_SINGLELINE | DT_VCENTER,
            Kind::Progress => {
                let radius = height as f32 / 2.0;
                canvas.fill(whole, radius, look.text, 0.14);
                let done = Box2 {
                    w: whole.w * s.percent as f32 / 100.0,
                    ..whole
                };
                if done.w > 0.0 {
                    canvas.fill(
                        Box2 {
                            w: done.w.max(whole.h),
                            ..done
                        },
                        radius,
                        look.accent,
                        1.0,
                    );
                }
                if s.plain {
                    canvas.stroke(whole, radius, one, look.text, 1.0);
                }
            }
            Kind::Primary | Kind::Plain => {
                how |= DT_CENTER | DT_VCENTER | DT_SINGLELINE;
                // Inside its ring for the keyboard.
                let gap = 3.0 * one;
                let shape = Box2 {
                    x: gap,
                    y: gap,
                    w: whole.w - 2.0 * gap,
                    h: whole.h - 2.0 * gap,
                };
                let radius = shape.h / 2.0;
                let (press, over) = (
                    if pressed { 0.12 } else { 0.0 },
                    if hot { 0.10 } else { 0.0 },
                );
                if kind == Kind::Primary {
                    let toward = if look.is_light() { [0; 3] } else { [255; 3] };
                    let lit = look::mix(toward, over, look.accent);
                    canvas.fill(shape, radius, look::mix([0; 3], press, lit), 1.0);
                    ink = look.on_accent;
                } else {
                    canvas.fill(shape, radius, look.text, over * 0.8 + press * 0.6);
                    canvas.stroke(shape, radius, one, line, 1.0);
                }
                if focused {
                    canvas.stroke(whole, whole.h / 2.0, 1.5 * one, look.text, 1.0);
                }
            }
            Kind::Tick => {
                let side = 18.0 * one;
                let square = Box2 {
                    x: 7.0 * one,
                    y: (whole.h - side) / 2.0,
                    w: side,
                    h: side,
                };
                if state & BST_CHECKED != 0 {
                    canvas.fill(square, 5.0 * one, look.accent, 1.0);
                    let p = |x: f32, y: f32| (square.x + side * x, square.y + side * y);
                    canvas.line(p(0.24, 0.53), p(0.43, 0.71), 1.9 * one, look.on_accent);
                    canvas.line(p(0.43, 0.71), p(0.77, 0.32), 1.9 * one, look.on_accent);
                } else {
                    if hot || pressed {
                        canvas.fill(square, 5.0 * one, look.text, 0.10);
                    }
                    canvas.stroke(
                        square,
                        5.0 * one,
                        1.5 * one,
                        look::mix(look.text, if s.plain { 1.0 } else { 0.55 }, look.background),
                        1.0,
                    );
                }
                at.left = s.px(36);
                how |= DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
                if focused {
                    canvas.stroke(whole, 6.0 * one, 1.5 * one, look.text, 1.0);
                }
            }
            Kind::Minimise | Kind::Close => {
                let red = [0xc4, 0x2b, 0x1c];
                let mut stroke = if enabled {
                    look.muted
                } else {
                    look::mix(look.muted, 0.4, look.background)
                };
                if hot || pressed {
                    if kind == Kind::Close && !s.plain {
                        canvas.fill(whole, 0.0, red, if pressed { 0.85 } else { 1.0 });
                        stroke = [255; 3];
                    } else {
                        canvas.fill(whole, 0.0, look.text, if pressed { 0.14 } else { 0.08 });
                        stroke = look.text;
                    }
                }
                let (cx, cy, r) = (
                    (whole.w / 2.0).floor() + 0.5,
                    (whole.h / 2.0).floor() + 0.5,
                    4.5 * one,
                );
                if kind == Kind::Close {
                    canvas.line((cx - r, cy - r), (cx + r, cy + r), one, stroke);
                    canvas.line((cx - r, cy + r), (cx + r, cy - r), one, stroke);
                } else {
                    canvas.line((cx - r, cy), (cx + r, cy), one, stroke);
                }
                if focused {
                    canvas.stroke(whole, 4.0 * one, 1.5 * one, look.text, 1.0);
                }
            }
        }
        let words = !matches!(kind, Kind::Progress | Kind::Minimise | Kind::Close);
        Some((
            canvas,
            words.then_some((
                at,
                how,
                ink,
                s.font(kind),
                if kind == Kind::Title { -s.px(1) } else { 0 },
                kind,
            )),
        ))
    });
    let Some(Some((canvas, words))) = drawn else {
        return;
    };
    // Together on a bitmap, so that nothing flickers.
    let memory = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, width, height);
    let old = SelectObject(memory, bitmap);
    put(memory, &canvas);
    if let Some((mut at, how, ink, font, spacing, kind)) = words {
        let before = SelectObject(memory, font);
        SetBkMode(memory, TRANSPARENT as i32);
        SetTextColor(memory, colorref(ink));
        SetTextCharacterExtra(memory, spacing);
        // The field says what it is only to a screen reader.
        let shown = match kind {
            Kind::Path => text
                .split_once(": ")
                .map_or(text.as_str(), |(_, path)| path),
            _ => text.as_str(),
        };
        let mut shown = wide(shown);
        // Room for the dots DrawText may put in.
        shown.resize(shown.len() + 4, 0);
        DrawTextW(memory, shown.as_mut_ptr(), -1, &mut at, how);
        SelectObject(memory, before);
    }
    BitBlt(dc, 0, 0, width, height, memory, 0, 0, SRCCOPY);
    SelectObject(memory, old);
    DeleteObject(bitmap);
    DeleteDC(memory);
}
