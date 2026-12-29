//! The mouse and the keyboard while the menu is open: the menu has them, the
//! game does not.
//!
//! The runner reads both from the system (`GetAsyncKeyState`, raw input) as
//! long as `GetForegroundWindow` says its window has the focus. While the menu
//! is open that function tells the runner and the title "no window", as in the
//! moment of a switch: they let go of all keys and of the mouse, as with
//! Alt+Tab, and take them again after. What comes as messages of the window is
//! taken out of its queue. A controller is read elsewhere and still reaches the
//! game.
//!
//! All of this is there only while the menu is open: [`open`] sets the hooks,
//! [`drained`] takes them out again. With the menu closed nothing of ours is in
//! the way of any input. (One case: another mod put its own hook over ours
//! meanwhile. Taking ours out would take out its too, so ours stays then, and
//! only passes on.) Nothing here has to do with a controller: no XInput,
//! GameInput, DirectInput, raw input or window procedure is touched.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicUsize, Ordering::*};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use minhook::MinHook;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCSTR, s, w};

use super::{callers, guarded, memory, watch};
use crate::hotkey::Mods;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    /// The place in the window, 0..1 across and down.
    Move(f32, f32),
    Down(f32, f32),
    Up,
    Wheel(f32),
    /// A virtual key, and what is held with it.
    Key(i32, Mods),
    /// Shift alone.
    Shift(bool),
    Letter(char),
}

const CLOSED: u8 = 0;
const OPEN: u8 = 1;
/// Closed, but keys are still down that the game must not see.
const DRAINING: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(CLOSED);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static HOOK: AtomicUsize = AtomicUsize::new(0);
/// Our own message to the window's thread: the cursor's turn.
static OURS: AtomicUsize = AtomicUsize::new(0);
static FOREGROUND: AtomicUsize = AtomicUsize::new(0);
static SET_CURSOR: AtomicUsize = AtomicUsize::new(0);
/// Keys and buttons that were down as the menu opened: the game had them go
/// down, so it gets the message of their going up.
static BEFORE: Mutex<[bool; 256]> = Mutex::new([false; 256]);
static QUEUE: Mutex<Vec<Input>> = Mutex::new(Vec::new());
static CAME: Condvar = Condvar::new();

thread_local! {
    /// How often we raised the cursor's count on this thread.
    static RAISED: Cell<u32> = const { Cell::new(0) };
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One of our two detours.
struct Detour {
    at: usize,
    ours: usize,
    original: &'static AtomicUsize,
    called: &'static watch::Called,
    /// The function's first bytes without ours, and with it.
    plain: Vec<u8>,
    with: Vec<u8>,
    on: bool,
}

const HEAD: usize = 16;
static DETOURS: Mutex<Vec<Detour>> = Mutex::new(Vec::new());
const WHAT: [&str; 2] = ["the question for the window in front", "the mouse cursor"];
/// How often the menu had the input, for the report.
static OPENED: AtomicU32 = AtomicU32::new(0);

impl Detour {
    fn head(&self) -> Option<Vec<u8>> {
        memory::read(self.at, HEAD)
    }

    fn set(&mut self, what: &'static str, proof: watch::Proof) -> Result<(), String> {
        if self.on {
            // (Left in the last time: is it still in the way to the function?)
            return Ok(());
        }
        let said = |e: minhook::MH_STATUS| format!("{e:?}");
        let at = self.at as *mut c_void;
        // SAFETY: an export of user32 with the signature of ours. What it was
        // made of before is taken down only while it is out, and has been
        // since the menu closed.
        unsafe {
            if self.head().is_none_or(|h| h != self.plain) {
                // (New, or somebody has a hook of his own there now: ours goes
                // over that one, and calls it.)
                if !self.plain.is_empty() {
                    MinHook::remove_hook(at).map_err(said)?;
                }
                self.plain = Vec::new();
                watch::before(what, self.at);
                let plain = self.head().ok_or("not readable")?;
                self.original.store(MinHook::create_hook(at, self.ours as *mut c_void).map_err(said)? as usize, Release);
                self.plain = plain;
            }
            MinHook::enable_hook(at).map_err(said)?;
        }
        (self.on, self.with) = (true, self.head().unwrap_or_default());
        watch::code(what, self.at, self.called, proof);
        Ok(())
    }

    /// Takes it out, if nobody came after it.
    fn unset(&mut self, what: &'static str) {
        if !self.on {
            return;
        }
        if self.head().is_none_or(|h| h != self.with) {
            static SAID: AtomicU32 = AtomicU32::new(0);
            if SAID.fetch_add(1, Relaxed) < 2 {
                crate::say!("input: another mod's hook lies over ours at {what}: ours stays in and only passes on");
            }
            return;
        }
        // SAFETY: a hook of ours; its way to the original stays for a thread
        // that is in it still.
        if unsafe { MinHook::disable_hook(self.at as *mut c_void) }.is_ok() {
            self.on = false;
            watch::gone(self.at);
        }
    }
}

/// Sets the detours. Without them the menu does not open.
fn install() -> Result<(), String> {
    let mut all = lock(&DETOURS);
    if all.is_empty() {
        // SAFETY: questions by name.
        let user = unsafe { GetModuleHandleW(w!("user32.dll")) }.map_err(|e| e.to_string())?;
        let find = |name: PCSTR| unsafe { GetProcAddress(user, name) }.map(|f| f as usize).ok_or("not in user32");
        let of = |at, ours, original, called| Detour { at, ours, original, called, plain: Vec::new(), with: Vec::new(), on: false };
        *all = vec![
            of(find(s!("GetForegroundWindow"))?, foreground as *const () as usize, &FOREGROUND, &CALLED[0]),
            of(find(s!("SetCursor"))?, set_cursor as *const () as usize, &SET_CURSOR, &CALLED[1]),
        ];
        // SAFETY: a name for a message.
        OURS.store(unsafe { RegisterWindowMessageW(w!("LuciaNylon menu")) } as usize, Release);
    }
    let ask = watch::Proof::Try(|| _ = unsafe { GetForegroundWindow() });
    for ((d, what), proof) in all.iter_mut().zip(WHAT).zip([ask, watch::Proof::None]) {
        d.set(what, proof).map_err(|e| format!("{what}: {e}"))?;
    }
    Ok(())
}

fn uninstall() {
    for (d, what) in lock(&DETOURS).iter_mut().zip(WHAT) {
        d.unset(what);
    }
}

/// What of ours is in the way of input now, for the report.
pub fn state() -> String {
    let menu = ["closed", "open", "closing"][STATE.load(Acquire) as usize % 3];
    let detours = lock(&DETOURS);
    let on: Vec<&str> = detours.iter().zip(["GetForegroundWindow", "SetCursor"]).filter(|(d, _)| d.on).map(|(_, n)| n).collect();
    let on = if on.is_empty() { "none".into() } else { on.join(" and ") };
    let messages = if HOOK.load(Acquire) != 0 { "held back" } else { "untouched" };
    format!("menu {menu} (opened {}x); hooks set now: {on}; the window's messages: {messages}; controller: never touched", OPENED.load(Relaxed))
}

/// What the system says.
fn real_foreground() -> usize {
    // SAFETY: set before the detour led here.
    unsafe {
        match FOREGROUND.load(Acquire) {
            f if f != 0 && STATE.load(Acquire) != CLOSED => std::mem::transmute::<usize, unsafe extern "system" fn() -> usize>(f)(),
            _ => GetForegroundWindow().0 as usize,
        }
    }
}

/// The function behind our detour, for the detour itself.
fn behind_foreground() -> usize {
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn() -> usize>(FOREGROUND.load(Acquire))() }
}

/// They were called lately ([`watch`]).
static CALLED: [watch::Called; 2] = [const { watch::Called::new() }; 2];

unsafe extern "system" fn foreground() -> usize {
    CALLED[0].tell();
    let real = behind_foreground();
    if STATE.load(Acquire) == CLOSED || real != WINDOW.load(Relaxed) {
        return real;
    }
    if guarded("the focus", || Some(callers::game())) == Some(true) { 0 } else { real }
}

fn arrow() -> usize {
    // SAFETY: the system's own cursor, shared.
    unsafe { LoadCursorW(None, IDC_ARROW) }.map_or(0, |c| c.0 as usize)
}

unsafe extern "system" fn set_cursor(cursor: usize) -> usize {
    CALLED[1].tell();
    let ours = STATE.load(Acquire) == OPEN && real_foreground() == WINDOW.load(Relaxed);
    // SAFETY: set before the detour led here.
    unsafe {
        let real: unsafe extern "system" fn(usize) -> usize = std::mem::transmute(SET_CURSOR.load(Acquire));
        real(if ours { arrow() } else { cursor })
    }
}

/// The window in front, as the system has it, whatever we tell the game.
pub fn front() -> HWND {
    HWND(real_foreground() as *mut c_void)
}

/// Whether the game's window has the focus.
pub fn focused() -> bool {
    let at = WINDOW.load(Relaxed);
    at != 0 && real_foreground() == at
}

pub fn down(key: i32) -> bool {
    // SAFETY: a question.
    unsafe { GetAsyncKeyState(key) < 0 }
}

/// Takes mouse and keyboard from the game shown in `window`.
pub fn open(window: usize) -> Result<(), String> {
    if let Err(e) = install() {
        uninstall();
        return Err(format!("the game's input cannot be held back: {e}"));
    }
    if HOOK.load(Acquire) == 0 {
        let at = HWND(window as *mut c_void);
        // SAFETY: a hook of the window's own thread, in this process.
        unsafe {
            let thread = GetWindowThreadProcessId(at, None);
            let hook = match thread {
                0 => Err("the game's window is gone".into()),
                _ => SetWindowsHookExW(WH_GETMESSAGE, Some(message), None, thread).map_err(|e| format!("the window's messages: {e}")),
            };
            let hook = hook.inspect_err(|_: &String| uninstall())?;
            HOOK.store(hook.0 as usize, Release);
        }
        let mut before = lock(&BEFORE);
        for (key, was) in before.iter_mut().enumerate() {
            *was = key > 0 && down(key as i32);
        }
    }
    WINDOW.store(window, Release);
    OPENED.fetch_add(1, Relaxed);
    lock(&QUEUE).clear();
    STATE.store(OPEN, Release);
    tell(true);
    Ok(())
}

/// The menu is closed: the game gets the input once nothing is held.
pub fn close() {
    if STATE.compare_exchange(OPEN, DRAINING, AcqRel, Relaxed).is_ok() {
        tell(false);
    }
}

/// Gives the input back if nothing is held any more, or if `now`.
pub fn drained(now: bool) -> bool {
    match STATE.load(Acquire) {
        CLOSED => true,
        OPEN => false,
        _ => {
            if !now && (1..=0xFE).any(down) {
                return false;
            }
            STATE.store(CLOSED, Release);
            let hook = HOOK.swap(0, AcqRel);
            if hook != 0 {
                // SAFETY: a hook of ours.
                unsafe {
                    let _ = UnhookWindowsHookEx(HHOOK(hook as *mut c_void));
                    // The game puts its own cursor back.
                    let at = WINDOW.load(Relaxed);
                    let _ = PostMessageW(Some(HWND(at as *mut c_void)), WM_SETCURSOR, WPARAM(at), LPARAM(HTCLIENT as isize));
                }
            }
            uninstall();
            true
        }
    }
}

pub fn closed() -> bool {
    STATE.load(Acquire) == CLOSED
}

fn tell(open: bool) {
    let at = HWND(WINDOW.load(Relaxed) as *mut c_void);
    // SAFETY: a message without pointers.
    unsafe {
        let _ = PostMessageW(Some(at), OURS.load(Relaxed) as u32, WPARAM(open as usize), LPARAM(0));
    }
}

/// What came since the last time; waits for something up to `most`.
pub fn wait(most: Duration) -> Vec<Input> {
    let queue = lock(&QUEUE);
    let (mut queue, _) = CAME.wait_timeout_while(queue, most, |q| q.is_empty()).unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *queue)
}

fn push(i: Input) {
    if STATE.load(Acquire) != OPEN {
        return;
    }
    let mut queue = lock(&QUEUE);
    if let (Some(last @ Input::Move(..)), Input::Move(..)) = (queue.last_mut(), i) {
        *last = i;
    } else if queue.len() < 1000 {
        queue.push(i);
    }
    CAME.notify_one();
}

unsafe extern "system" fn message(code: i32, how: WPARAM, at: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && how.0 == PM_REMOVE.0 as usize && STATE.load(Acquire) != CLOSED {
        // SAFETY: the system's message, ours to change during the call.
        let m = unsafe { &mut *(at.0 as *mut MSG) };
        if guarded("a message", || Some(ours(m))) == Some(true) {
            m.message = WM_NULL;
            (m.wParam, m.lParam) = (WPARAM(0), LPARAM(0));
        }
    }
    // SAFETY: the next hook, with the same arguments.
    unsafe { CallNextHookEx(None, code, how, at) }
}

/// Where `m` is in the window.
fn place(m: &MSG) -> Option<(f32, f32)> {
    let window = HWND(WINDOW.load(Relaxed) as *mut c_void);
    let mut p = [POINT { x: i32::from(m.lParam.0 as i16), y: i32::from((m.lParam.0 >> 16) as i16) }];
    let mut r = RECT::default();
    // SAFETY: questions about windows, into places of ours.
    unsafe {
        if m.hwnd != window {
            MapWindowPoints(Some(m.hwnd), Some(window), &mut p);
        }
        GetClientRect(window, &mut r).ok()?;
    }
    (r.right > 0 && r.bottom > 0).then(|| ((p[0].x as f32 + 0.5) / r.right as f32, (p[0].y as f32 + 0.5) / r.bottom as f32))
}

/// Whether the key or button that goes up now went down before the menu.
fn earlier(key: usize) -> bool {
    std::mem::take(&mut lock(&BEFORE)[key & 255])
}

/// Takes a message for the menu; false: it goes on to the game.
fn ours(m: &MSG) -> bool {
    let key = m.wParam.0;
    let side = || if (m.wParam.0 >> 16) & 0xFFFF == 1 { VK_XBUTTON1 } else { VK_XBUTTON2 }.0 as usize;
    match m.message {
        n if n as usize == OURS.load(Relaxed) => {
            cursor(m.wParam.0 == 1);
            true
        }
        WM_MOUSEMOVE => {
            if let Some((x, y)) = place(m) {
                push(Input::Move(x, y));
            }
            true
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            if let Some((x, y)) = place(m) {
                // SAFETY: on the window's thread.
                unsafe { SetCapture(m.hwnd) };
                push(Input::Down(x, y));
            }
            true
        }
        WM_LBUTTONUP => {
            if earlier(VK_LBUTTON.0 as usize) {
                return false;
            }
            // SAFETY: on the window's thread.
            unsafe {
                let _ = ReleaseCapture();
            }
            push(Input::Up);
            true
        }
        WM_RBUTTONUP => !earlier(VK_RBUTTON.0 as usize),
        WM_MBUTTONUP => !earlier(VK_MBUTTON.0 as usize),
        WM_XBUTTONUP => !earlier(side()),
        WM_MOUSEWHEEL => {
            push(Input::Wheel(f32::from((m.wParam.0 >> 16) as i16) / WHEEL_DELTA as f32));
            true
        }
        WM_MOUSEFIRST..=WM_MOUSELAST => true,
        WM_INPUT => {
            // SAFETY: the system frees the input's memory there.
            unsafe { DefWindowProcW(m.hwnd, m.message, m.wParam, m.lParam) };
            true
        }
        // Alt+F4 and Alt+Enter are the window's.
        WM_SYSKEYDOWN | WM_SYSKEYUP if key == VK_F4.0 as usize || key == VK_RETURN.0 as usize => false,
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // SAFETY: a question of the thread's own keyboard state.
            let mods = Mods::read(|k| unsafe { GetKeyState(k) } < 0);
            if key == VK_SHIFT.0 as usize {
                push(Input::Shift(true));
            } else {
                push(Input::Key(key as i32, mods));
            }
            if m.message == WM_KEYDOWN {
                letters(m).into_iter().for_each(|c| push(Input::Letter(c)));
            }
            true
        }
        WM_KEYUP | WM_SYSKEYUP => {
            if key == VK_SHIFT.0 as usize {
                push(Input::Shift(false));
            }
            !earlier_key(key)
        }
        WM_CHAR | WM_DEADCHAR | WM_SYSCHAR | WM_SYSDEADCHAR | WM_UNICHAR => true,
        _ => false,
    }
}

/// As [`earlier`], for a key: messages name Shift, Ctrl and Alt without side.
fn earlier_key(key: usize) -> bool {
    let sides = match key {
        0x10 => [0xA0, 0xA1],
        0x11 => [0xA2, 0xA3],
        0x12 => [0xA4, 0xA5],
        _ => [key, key],
    };
    let was = earlier(key);
    // (One side may stay down.)
    let gone = sides.map(|s| !down(s as i32) && earlier(s));
    was || gone[0] || gone[1]
}

/// The letters a key makes with the keyboard's layout.
fn letters(m: &MSG) -> Vec<char> {
    let mut state = [0u8; 256];
    let mut to = [0u16; 8];
    // SAFETY: the thread's own keyboard; `to` has the room said. Bit 2 of the
    // flags: the keyboard's state (a dead key) is left as it is.
    let n = unsafe {
        if GetKeyboardState(&mut state).is_err() {
            return Vec::new();
        }
        let layout = GetKeyboardLayout(GetCurrentThreadId());
        ToUnicodeEx(m.wParam.0 as u32, (m.lParam.0 >> 16) as u32 & 0xFF, &state, &mut to, 4, Some(layout))
    };
    let n = n.clamp(0, to.len() as i32) as usize;
    char::decode_utf16(to[..n].iter().copied()).filter_map(Result::ok).filter(|c| !c.is_control()).collect()
}

/// On the window's thread: the arrow for the menu, and back.
fn cursor(open: bool) {
    // SAFETY: the thread's own cursor count; bounded.
    unsafe {
        if !open {
            for _ in 0..RAISED.replace(0) {
                ShowCursor(false);
            }
            let _ = ReleaseCapture();
            return;
        }
        let _ = ClipCursor(None);
        let mut count = ShowCursor(true);
        if count > 0 {
            // (Visible as it was.)
            ShowCursor(false);
        } else {
            let mut raised = 1;
            while count < 0 && raised < 32 {
                count = ShowCursor(true);
                raised += 1;
            }
            RAISED.set(RAISED.get() + raised);
        }
        SetCursor(LoadCursorW(None, IDC_ARROW).ok());
    }
}

#[cfg(test)]
mod tests;
