//! The runner's swap chain: where the menu is put into each picture before it
//! is presented.
//!
//! The runner makes its swap chain by a DXGI factory, with DLSS frame
//! generation by Streamline's stand-in for one. We take the method that makes
//! it in the factory's table, and in the swap chain's table those that present,
//! resize, and set the colour space. With frame generation the picture is thus
//! drawn before the generator has it: it sees the menu as it does the HUD.
//!
//! With the menu closed a present costs a few atomic stores.
//!
//! A swap chain the runner itself asked for is the game's. Another mod may stand
//! between (MFGUnlocker): then none is, and one of the others' may be the game's.
//! Those are only noted as they are made ([`offered`]), and one is taken when it
//! has presented pictures to the game's window ([`chosen`]), whoever made it. Of a
//! wrapper and the chain within it one is taken: a picture gets the menu once.
//! One that was made before we looked is known by its pictures alone
//! ([`unseen_one`]): another's helper (VISE makes one) shows us the methods that
//! all of them share.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::time::Duration;

use minhook::MinHook;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{IUnknown, Interface, s, w};

use super::{callers, copies, guarded, memory, watch};
use crate::menu::glass::{Glass, Light, Picture};

/// `IDXGIFactory2::CreateSwapChainForHwnd`.
const CREATE: usize = 15;
/// Of a swap chain's table: Present, Present1, ResizeBuffers, ResizeBuffers1,
/// SetColorSpace1.
const SLOTS: [usize; 5] = [8, 22, 13, 39, 38];

/// Tables taken over and what was in them.
struct Table {
    at: AtomicUsize,
    was: [AtomicUsize; 5],
}
static FACTORIES: [Table; 4] = [const { Table { at: AtomicUsize::new(0), was: [const { AtomicUsize::new(0) }; 5] } }; 4];
static CHAINS: [Table; 4] = [const { Table { at: AtomicUsize::new(0), was: [const { AtomicUsize::new(0) }; 5] } }; 4];
static TAKING: Mutex<()> = Mutex::new(());

static UPGRADE: AtomicUsize = AtomicUsize::new(0);

/// The chain presented to the game's window, and its window.
static CHAIN: AtomicUsize = AtomicUsize::new(0);
pub static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Its size: width in the high half.
static SIZE: AtomicU64 = AtomicU64::new(0);
/// When it was presented last, in ms of the system's clock.
static LAST: AtomicU64 = AtomicU64::new(0);
/// The menu is to be drawn.
static VISIBLE: AtomicBool = AtomicBool::new(false);
/// Drawing failed: no menu any more.
static FAILED: AtomicBool = AtomicBool::new(false);
/// Whose swap chains were made that are not the runner's own.
static OTHERS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Pictures with the menu in them.
pub static DRAWN: AtomicU64 = AtomicU64::new(0);

/// The panel, for the presenting thread.
pub static PICTURE: Mutex<Picture> = Mutex::new(Picture {
    width: 0,
    height: 0,
    at: (0, 0),
    scale: 1.0,
    px: Vec::new(),
    fresh: 0..0,
});

/// A swap chain another module made.
struct Other {
    chain: usize,
    window: usize,
    queue: ID3D12CommandQueue,
    /// The module that made it.
    by: usize,
    /// Made while another one was being made: the chain within a wrapper.
    inner: bool,
    space: i32,
    /// Pictures presented by itself, not from within another's present.
    pictures: u32,
    last: u64,
}
static OFFERED: Mutex<Vec<Other>> = Mutex::new(Vec::new());
/// There are some.
static ANY: AtomicBool = AtomicBool::new(false);
/// The runner made a swap chain itself: others' do not count.
static OWN: AtomicBool = AtomicBool::new(false);
/// The runner is making one now, on any thread.
static MAKING: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Swap chains being made on this thread, one within the other.
    static WITHIN: Cell<u32> = const { Cell::new(0) };
    /// Presents under way on this thread, and whether one is the game's.
    static PRESENTING: Cell<(u32, bool)> = const { Cell::new((0, false)) };
}

#[derive(Default)]
struct State {
    queue: Option<ID3D12CommandQueue>,
    glass: Option<Glass>,
    space: i32,
}
static STATE: Mutex<State> = Mutex::new(State { queue: None, glass: None, space: 0 });

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn was(tables: &[Table; 4], this: usize, i: usize) -> usize {
    // SAFETY: a live object of the caller's; its first word is its table.
    let table = unsafe { *(this as *const usize) };
    // (Another mod may have given the object a copy of the table: then the
    // first one's methods do.)
    let t = tables.iter().find(|t| t.at.load(Acquire) == table).unwrap_or(&tables[0]);
    t.was[i].load(Acquire)
}

const MAKE: &str = "the making of the swap chain";
const PRESENT: &str = "the presenting of pictures";
const SIZING: &str = "the swap chain's size";
static CALLED: [watch::Called; 3] = [const { watch::Called::new() }; 3];

/// For [`watch`]: what a slot is for, and how a missing call would show.
fn about(ours: usize) -> (&'static str, &'static watch::Called, watch::Proof) {
    if ours == create as *const () as usize {
        (MAKE, &CALLED[0], watch::Proof::None)
    } else if [present as *const () as usize, present1 as *const () as usize].contains(&ours) {
        (PRESENT, &CALLED[1], watch::Proof::Work(shown))
    } else {
        (SIZING, &CALLED[2], watch::Proof::None)
    }
}

/// The game's window is there to be seen.
fn shown() -> bool {
    let window = HWND(WINDOW.load(Acquire) as *mut c_void);
    // SAFETY: questions about a window.
    unsafe { !window.is_invalid() && IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

fn take(tables: &'static [Table; 4], object: usize, slots: &[(usize, usize)]) -> Result<bool, String> {
    let _one = lock(&TAKING);
    let table = memory::read_pointer(object).ok_or("no object")?;
    if tables.iter().any(|t| t.at.load(Acquire) == table) {
        return Ok(false);
    }
    let free = tables.iter().find(|t| t.at.load(Acquire) == 0).ok_or("too many kinds of it")?;
    for (i, (slot, _)) in slots.iter().enumerate() {
        let f = memory::read_pointer(table + 8 * slot).filter(|f| memory::is_code(*f)).ok_or("its table is not of the form known")?;
        free.was[i].store(f, Release);
    }
    free.at.store(table, Release);
    for (i, (slot, ours)) in slots.iter().enumerate() {
        let (what, called, proof) = about(*ours);
        watch::before(what, free.was[i].load(Acquire));
        memory::put_pointer(table + 8 * slot, *ours)?;
        watch::slot(what, table + 8 * slot, *ours, called, proof);
    }
    Ok(true)
}

/// Waits for Streamline and takes its factory; the system's at once.
pub fn install() -> Result<(), String> {
    // SAFETY: plain creation; the table it leads to is of the module dxgi.dll,
    // which stays.
    let factory: IDXGIFactory2 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }.map_err(|e| format!("no DXGI factory: {e}"))?;
    let _held = std::mem::ManuallyDrop::new(factory.clone());
    take(&FACTORIES, factory.as_raw() as usize, &[(CREATE, create as *const () as usize)]).map_err(|e| format!("the DXGI factory: {e}"))?;
    std::thread::Builder::new()
        .name("LuciaNylon streamline".into())
        .spawn(|| guarded("Streamline", || streamline().map_err(|e| crate::say!("WARN  menu: Streamline: {e}")).ok()))
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn streamline() -> Result<(), String> {
    // (It is loaded once, before the swap chain; without it there is none.)
    while CHAIN.load(Acquire) == 0 {
        // SAFETY: a question by name, and an export of the module.
        let at = unsafe { GetModuleHandleW(w!("sl.interposer.dll")).ok().and_then(|m| GetProcAddress(m, s!("slUpgradeInterface"))) };
        if let Some(at) = at {
            let at = at as *mut c_void;
            // SAFETY: a function of that signature; ours leads to the original.
            unsafe {
                let original = MinHook::create_hook(at, upgrade as *mut c_void).map_err(|e| format!("{e:?}"))?;
                UPGRADE.store(original as usize, Release);
                MinHook::enable_hook(at).map_err(|e| format!("{e:?}"))?;
            }
            crate::say!("menu: Streamline is there");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    Ok(())
}

unsafe extern "C" fn upgrade(object: *mut *mut c_void) -> i32 {
    // SAFETY: set before the detour led here; the caller's own argument.
    let result = unsafe {
        let real: unsafe extern "C" fn(*mut *mut c_void) -> i32 = std::mem::transmute(UPGRADE.load(Acquire));
        real(object)
    };
    if result == 0 && !object.is_null() {
        guarded("Streamline's factory", || {
            // SAFETY: a live COM object the call gave.
            let proxy = unsafe { *object };
            let factory = unsafe { IUnknown::from_raw_borrowed(&proxy) }?.cast::<IDXGIFactory2>().ok()?;
            match take(&FACTORIES, factory.as_raw() as usize, &[(CREATE, create as *const () as usize)]) {
                Ok(true) => crate::say!("menu: Streamline's factory leads to us"),
                Ok(false) => {}
                Err(e) => crate::say!("WARN  menu: Streamline's factory: {e}"),
            }
            Some(())
        });
    }
    result
}

type Create = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, *mut *mut c_void) -> i32;

unsafe extern "system" fn create(this: usize, queue: usize, window: usize, desc: usize, full: usize, output: usize, out: *mut *mut c_void) -> i32 {
    CALLED[0].tell();
    let by = callers::caller();
    let runner = callers::is_runner(by);
    let inner = WITHIN.replace(WITHIN.get() + 1) > 0;
    MAKING.fetch_add(usize::from(runner), AcqRel);
    // SAFETY: the method that was in the table, and the caller's arguments.
    let hr = unsafe {
        let real: Create = std::mem::transmute(was(&FACTORIES, this, 0));
        real(this, queue, window, desc, full, output, out)
    };
    WITHIN.set(WITHIN.get() - 1);
    MAKING.fetch_sub(usize::from(runner), AcqRel);
    if hr >= 0 && !out.is_null() && !runner {
        guarded("another's swap chain", || {
            let (name, mut others) = (callers::name_of(by), lock(&OTHERS));
            if !others.contains(&name) && others.len() < 8 {
                others.push(name.clone());
            }
            drop(others);
            // (What Streamline makes within the runner's call is its own affair.)
            if !OWN.load(Acquire) && MAKING.load(Acquire) == 0 {
                // SAFETY: what the call gave and got.
                unsafe { offered(queue, window, *out, by, inner) }.map_err(|e| crate::say!("menu: a swap chain made by {name} is left alone: {e}")).ok();
            }
            Some(())
        });
    } else if hr >= 0 && !out.is_null() {
        guarded("the swap chain", || {
            // SAFETY: what the call gave and got.
            unsafe { made(queue, window, *out) }.map_err(|e| crate::say!("ERROR menu: the swap chain: {e}: no menu")).ok()
        });
    }
    hr
}

/// Takes the methods of the swap chain at `at` over.
fn take_chain(at: usize) -> Result<bool, String> {
    let ours = [
        present as *const () as usize,
        present1 as *const () as usize,
        resize as *const () as usize,
        resize1 as *const () as usize,
        colour_space as *const () as usize,
    ];
    let slots: Vec<(usize, usize)> = SLOTS.into_iter().zip(ours).collect();
    take(&CHAINS, at, &slots)
}

/// Notes a swap chain the module at `by` made: it may turn out to be the game's.
///
/// # Safety
/// A queue and a swap chain, both alive.
unsafe fn offered(queue: usize, window: usize, chain: *mut c_void, by: usize, inner: bool) -> Result<(), String> {
    // (A helper's methods are the game's chain's too, if that was made before.)
    // SAFETY: by contract.
    if let Some(Ok(c)) = unsafe { IUnknown::from_raw_borrowed(&chain) }.map(|c| c.cast::<IDXGISwapChain3>())
        && memory::is_code(method_of(c.as_raw() as usize, SLOTS[0]))
    {
        take_chain(c.as_raw() as usize)?;
        ANY.store(true, Release);
    }
    if !is_ours(window) {
        return Err("its window is not one of the game's".into());
    }
    let (queue, own) = (queue as *mut c_void, |e: windows::core::Error| e.to_string());
    // SAFETY: by contract.
    let queue: ID3D12CommandQueue = unsafe { IUnknown::from_raw_borrowed(&queue) }.ok_or("no queue")?.cast().map_err(|_| "not of Direct3D 12")?;
    // SAFETY: a live queue.
    if unsafe { queue.GetDesc() }.Type != D3D12_COMMAND_LIST_TYPE_DIRECT {
        return Err("its queue does not draw".into());
    }
    // SAFETY: by contract.
    let chain: IDXGISwapChain3 = unsafe { IUnknown::from_raw_borrowed(&chain) }.ok_or("none")?.cast().map_err(own)?;
    let at = chain.as_raw() as usize;
    take_chain(at)?;
    let mut all = lock(&OFFERED);
    // (An address seen before: that chain is gone.)
    all.retain(|o| o.chain != at);
    if CHAIN.load(Acquire) == at {
        CHAIN.store(0, Release);
    }
    if all.len() == 8 {
        all.remove(0);
    }
    all.push(Other { chain: at, window, queue, by, inner, space: 0, pictures: 0, last: 0 });
    ANY.store(true, Release);
    Ok(())
}

/// What the table of `object` has in `slot`.
fn method_of(object: usize, slot: usize) -> usize {
    memory::read_pointer(object).and_then(|t| memory::read_pointer(t + 8 * slot)).unwrap_or(0)
}

/// A window of this process, and in no other.
fn is_ours(window: usize) -> bool {
    let (mut process, at) = (0, HWND(window as *mut c_void));
    // SAFETY: questions about a window.
    unsafe {
        GetWindowThreadProcessId(at, Some(&mut process));
        process == GetCurrentProcessId() && GetAncestor(at, GA_ROOT) == at
    }
}

/// A swap chain that presents and whose making was not seen. Its queue is the
/// one this thread drew the picture with. (DXGI does not tell. Where frames are
/// generated another queue may be at work there, and the wrong one would be a
/// fault on the card: such a chain is left alone.)
fn unseen_one(this: usize) -> Option<Other> {
    if crate::about::generates() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| crate::say!("WARN  menu: the game's swap chain was made before the mod looked, and frame generation is loaded: no menu in this run"));
        return None;
    }
    let raw = this as *mut c_void;
    // SAFETY: the swap chain being presented.
    let window = unsafe { IDXGISwapChain3::from_raw_borrowed(&raw)?.GetHwnd() }.ok()?.0 as usize;
    if !is_ours(window) {
        return None;
    }
    let queue = copies::last_queue() as *mut c_void;
    // SAFETY: this thread submitted to it for this picture; and a live queue.
    let queue: ID3D12CommandQueue = unsafe { ID3D12CommandQueue::from_raw_borrowed(&queue) }?.clone();
    let direct = unsafe { queue.GetDesc() }.Type == D3D12_COMMAND_LIST_TYPE_DIRECT;
    direct.then_some(Other { chain: this, window, queue, by: 0, inner: true, space: 0, pictures: 0, last: 0 })
}

/// Whether `window` can be the one the game is seen in: a visible one of some
/// size, which the module that made the swap chain did not make for itself, and
/// which is no picture laid over others.
fn is_games(window: usize, by: usize) -> bool {
    let at = HWND(window as *mut c_void);
    // SAFETY: questions about a window, into places of ours.
    unsafe {
        let mut r = RECT::default();
        let style = GetWindowLongPtrW(at, GWL_EXSTYLE) as u32;
        let through = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
        let owner = GetWindowLongPtrW(at, GWLP_HINSTANCE) as usize;
        IsWindowVisible(at).as_bool()
            && !IsIconic(at).as_bool()
            && GetClientRect(at, &mut r).is_ok()
            && r.right >= 320
            && r.bottom >= 180
            && style & through != through
            && (owner == 0 || owner != by)
    }
}

/// A picture of `this` is presented, which is not the game's chain. Whether it
/// is from now on.
fn chosen(this: usize) -> bool {
    const SILENT: u64 = 500;
    // (A present within another's: the wrapper around it counts.)
    if PRESENTING.get().0 > 1 {
        return false;
    }
    // SAFETY: no arguments.
    let now = unsafe { GetTickCount64() };
    let mut all = lock(&OFFERED);
    let i = match all.iter().position(|o| o.chain == this) {
        // (Another queue than before: it is not known which is the one.)
        Some(i) if all[i].by == 0 && all[i].queue.as_raw() as usize != copies::last_queue() => {
            all.remove(i);
            return false;
        }
        Some(i) => i,
        None => {
            let Some(o) = unseen_one(this).filter(|_| all.len() < 8) else { return false };
            all.push(o);
            all.len() - 1
        }
    };
    all[i].pictures = all[i].pictures.saturating_add(1);
    all[i].last = now;
    let o = &all[i];
    // The one there is still presents.
    if CHAIN.load(Acquire) != 0 && since() < SILENT {
        return false;
    }
    // A few pictures; the chain within a wrapper waits longer, for the wrapper.
    if o.pictures < if o.inner { 30 } else { 3 } || !is_games(o.window, o.by) {
        return false;
    }
    if o.inner && all.iter().any(|w| !w.inner && w.window == o.window && w.pictures > 0 && now - w.last < SILENT) {
        return false;
    }
    let raw = this as *mut c_void;
    // SAFETY: the swap chain being presented.
    let desc = unsafe { IDXGISwapChain3::from_raw_borrowed(&raw).and_then(|c| c.GetDesc1().ok()) };
    let Some(desc) = desc else { return false };
    let area = |w: usize| {
        let mut r = RECT::default();
        // SAFETY: a question about a window.
        let _ = unsafe { GetClientRect(HWND(w as *mut c_void), &mut r) };
        i64::from(r.right) * i64::from(r.bottom)
    };
    if all.iter().any(|w| w.window != o.window && now - w.last < SILENT && w.pictures > 0 && is_games(w.window, w.by) && area(w.window) > area(o.window)) {
        return false;
    }
    let by = if o.by == 0 { "somebody before we looked".into() } else { callers::name_of(o.by) };
    let window = o.window;
    *lock(&STATE) = State { queue: Some(o.queue.clone()), glass: None, space: o.space };
    drop(all);
    SIZE.store(u64::from(desc.Width) << 32 | u64::from(desc.Height), Release);
    WINDOW.store(window, Release);
    CHAIN.store(this, Release);
    crate::say!("menu: the game's pictures come by a swap chain made by {by}, {}x{}, format {} ({})", desc.Width, desc.Height, desc.Format.0, memory::place(was(&CHAINS, this, 0)));
    true
}

/// # Safety
/// A queue and a swap chain, both alive.
unsafe fn made(queue: usize, window: usize, chain: *mut c_void) -> Result<(), String> {
    let (queue, own) = (queue as *mut c_void, |e: windows::core::Error| e.to_string());
    // SAFETY: by contract.
    let queue: ID3D12CommandQueue = unsafe { IUnknown::from_raw_borrowed(&queue) }.ok_or("no queue")?.cast().map_err(own)?;
    let chain: IDXGISwapChain3 = unsafe { IUnknown::from_raw_borrowed(&chain) }.ok_or("none")?.cast().map_err(own)?;
    // SAFETY: a live swap chain.
    let desc = unsafe { chain.GetDesc1() }.map_err(own)?;
    let at = chain.as_raw() as usize;
    take_chain(at)?;
    OWN.store(true, Release);
    ANY.store(false, Release);
    lock(&OFFERED).clear();
    let place = memory::place(was(&CHAINS, at, 0));
    {
        let mut state = lock(&STATE);
        *state = State { queue: Some(queue), glass: None, space: 0 };
    }
    SIZE.store(u64::from(desc.Width) << 32 | u64::from(desc.Height), Release);
    WINDOW.store(window, Release);
    CHAIN.store(at, Release);
    crate::say!("menu: the swap chain is there, {}x{}, format {} ({place})", desc.Width, desc.Height, desc.Format.0);
    Ok(())
}

/// A present under way on this thread, until dropped.
struct Presenting((u32, bool));

impl Drop for Presenting {
    fn drop(&mut self) {
        PRESENTING.set(self.0);
    }
}

/// Before a picture is presented; to be held until it is.
fn before(this: usize, flags: u32) -> Presenting {
    let was = PRESENTING.get();
    PRESENTING.set((was.0 + 1, was.1));
    CALLED[1].tell();
    // (Within the present of the game's own chain the picture has the menu.)
    if flags & DXGI_PRESENT_TEST.0 == 0
        && !was.1
        && (this == CHAIN.load(Relaxed) || ANY.load(Relaxed) && guarded("the choice of the swap chain", || Some(chosen(this))) == Some(true))
    {
        PRESENTING.set((was.0 + 1, true));
        picture(this);
    }
    Presenting(was)
}

fn picture(this: usize) {
    watch::FRAMES.fetch_add(1, Relaxed);
    // SAFETY: no arguments.
    LAST.store(unsafe { GetTickCount64() }, Relaxed);
    if !VISIBLE.load(Acquire) || FAILED.load(Relaxed) {
        return;
    }
    let drawn = guarded("the menu's picture", || Some(copies::unseen(|| draw(this))));
    match drawn {
        Some(Ok(true)) => {
            DRAWN.fetch_add(1, Relaxed);
        }
        Some(Ok(false)) => {}
        Some(Err(e)) => {
            crate::say!("ERROR menu: {e}: no menu any more, the nylon and its key stay");
            FAILED.store(true, Release);
        }
        None => FAILED.store(true, Release),
    }
}

fn draw(this: usize) -> Result<bool, String> {
    let raw = this as *mut c_void;
    // SAFETY: the swap chain being presented.
    let chain = unsafe { IDXGISwapChain3::from_raw_borrowed(&raw) }.ok_or("no swap chain")?;
    // SAFETY: as above; the buffer is let go of before the present goes on.
    let back: ID3D12Resource = unsafe { chain.GetBuffer(chain.GetCurrentBackBufferIndex()) }.map_err(|e| format!("the window's buffer: {e}"))?;
    // SAFETY: a live texture.
    let format = unsafe { back.GetDesc() }.Format;
    let mut state = lock(&STATE);
    let State { queue, glass, space } = &mut *state;
    let light = light(format, *space);
    let glass = match glass {
        Some(g) => g,
        None => {
            let made = Glass::new(queue.as_ref().ok_or("no queue")?)?;
            crate::say!("menu: drawn as {light:?} into format {}", format.0);
            glass.insert(made)
        }
    };
    glass.show(&back, light, &mut lock(&PICTURE))
}

fn light(format: DXGI_FORMAT, space: i32) -> Light {
    let paper = f32::from_bits(PAPER.load(Relaxed) as u32);
    match format {
        DXGI_FORMAT_R16G16B16A16_FLOAT => Light::Linear(paper),
        DXGI_FORMAT_R10G10B10A2_UNORM if space == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020.0 => Light::Hdr10(paper),
        _ => Light::Srgb,
    }
}

/// Nits of SDR white, as the bits of an f32.
static PAPER: AtomicU64 = AtomicU64::new(150f32.to_bits() as u64);

pub fn set_paper(nits: f32) {
    PAPER.store(u64::from(nits.clamp(80.0, 500.0).to_bits()), Relaxed);
}

unsafe extern "system" fn present(this: usize, interval: u32, flags: u32) -> i32 {
    let _held = before(this, flags);
    // SAFETY: the method that was in the table, and the caller's arguments.
    unsafe {
        let real: unsafe extern "system" fn(usize, u32, u32) -> i32 = std::mem::transmute(was(&CHAINS, this, 0));
        real(this, interval, flags)
    }
}

unsafe extern "system" fn present1(this: usize, interval: u32, flags: u32, parameters: usize) -> i32 {
    let _held = before(this, flags);
    // SAFETY: as in `present`.
    unsafe {
        let real: unsafe extern "system" fn(usize, u32, u32, usize) -> i32 = std::mem::transmute(was(&CHAINS, this, 1));
        real(this, interval, flags, parameters)
    }
}

/// The card has to be done with the buffers.
fn let_go(this: usize) {
    if this == CHAIN.load(Relaxed) {
        guarded("a new size", || {
            if let Some(g) = &lock(&STATE).glass
                && !g.finish(2000)
            {
                crate::say!("WARN  menu: the card did not finish before a new size");
            }
            Some(())
        });
    }
}

fn sized(this: usize, hr: i32) {
    if hr < 0 || this != CHAIN.load(Relaxed) {
        return;
    }
    guarded("a new size", || {
        let raw = this as *mut c_void;
        // SAFETY: the swap chain just resized.
        let desc = unsafe { IDXGISwapChain3::from_raw_borrowed(&raw)?.GetDesc1() }.ok()?;
        SIZE.store(u64::from(desc.Width) << 32 | u64::from(desc.Height), Release);
        Some(())
    });
}

unsafe extern "system" fn resize(this: usize, count: u32, w: u32, h: u32, format: i32, flags: u32) -> i32 {
    let_go(this);
    // SAFETY: as in `present`.
    let hr = unsafe {
        let real: unsafe extern "system" fn(usize, u32, u32, u32, i32, u32) -> i32 = std::mem::transmute(was(&CHAINS, this, 2));
        real(this, count, w, h, format, flags)
    };
    sized(this, hr);
    hr
}

unsafe extern "system" fn resize1(this: usize, count: u32, w: u32, h: u32, format: i32, flags: u32, nodes: usize, queues: usize) -> i32 {
    let_go(this);
    // SAFETY: as in `present`.
    let hr = unsafe {
        let real: unsafe extern "system" fn(usize, u32, u32, u32, i32, u32, usize, usize) -> i32 = std::mem::transmute(was(&CHAINS, this, 3));
        real(this, count, w, h, format, flags, nodes, queues)
    };
    sized(this, hr);
    hr
}

unsafe extern "system" fn colour_space(this: usize, space: i32) -> i32 {
    // SAFETY: as in `present`.
    let hr = unsafe {
        let real: unsafe extern "system" fn(usize, i32) -> i32 = std::mem::transmute(was(&CHAINS, this, 4));
        real(this, space)
    };
    if hr >= 0 && this == CHAIN.load(Relaxed) {
        lock(&STATE).space = space;
    }
    if hr >= 0
        && ANY.load(Relaxed)
        && let Some(o) = lock(&OFFERED).iter_mut().find(|o| o.chain == this)
    {
        o.space = space;
    }
    hr
}

/// The window's size, if there is a swap chain.
pub fn size() -> Option<(u32, u32)> {
    let s = SIZE.load(Acquire);
    (s != 0).then_some(((s >> 32) as u32, s as u32))
}

/// How long ago a picture was presented, in ms.
pub fn since() -> u64 {
    // SAFETY: no arguments.
    unsafe { GetTickCount64() }.saturating_sub(LAST.load(Relaxed))
}

/// Why no picture comes by, in words: what was seen of swap chains.
pub fn seen() -> String {
    let others = lock(&OTHERS).join(", ");
    match (CHAIN.load(Acquire), &others[..]) {
        (0, "") => "no swap chain was made since the mod is there".into(),
        (0, by) => format!("swap chains were made by {by} only, and none of them presents to the game's window"),
        _ => format!("the game's swap chain is there, but its last picture was {} ms ago", since()),
    }
}

pub fn failed() -> bool {
    FAILED.load(Acquire)
}

pub fn show(on: bool) {
    VISIBLE.store(on, Release);
}

/// Gives the card's memory back once the menu has been closed for a while.
pub fn rest() {
    if VISIBLE.load(Acquire) {
        return;
    }
    let old = lock(&STATE).glass.take();
    if old.is_some() {
        copies::unseen(|| drop(old));
        // (All rows anew the next time.)
        *lock(&PICTURE) = Picture::default();
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::errors;
