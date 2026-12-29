//! Who else is at the places we hook: was there before us, or came after.
//!
//! Nothing is ever put back or fought over. Another's hook at the same place is
//! no fault as such: most call what they found, which is us. A conflict is said
//! only once it is measured: our hook is no longer in front, and does not get
//! the calls it must have had by then.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HMODULE;

use super::{callers, memory};

/// A flag that a hook was called; cheap where thousands of calls come a frame.
pub struct Called(AtomicBool);

impl Called {
    pub const fn new() -> Called {
        Called(AtomicBool::new(false))
    }

    pub fn tell(&self) {
        // (Read far more often than written: no fight for the cache line.)
        if !self.0.load(Relaxed) {
            self.0.store(true, Relaxed);
        }
    }

    pub fn take(&self) -> bool {
        self.0.load(Relaxed) && self.0.swap(false, Relaxed)
    }
}

/// How it can be told that a hook gets no calls any more.
#[derive(Clone, Copy)]
pub enum Proof {
    /// The runner makes such calls in every frame: frames without one.
    Frames,
    /// It does so whenever it sends work to the card, as long as this is true:
    /// work without one.
    Work(fn() -> bool),
    /// This makes such a call.
    Try(fn()),
    /// It cannot: such calls may just not be made.
    None,
}

/// What is at a place we hooked.
enum Spot {
    /// A pointer in a table.
    Slot { ours: usize },
    /// The first bytes of a function, as our detour left them.
    Code { ours: Vec<u8> },
}

/// Somebody in front of us, since then.
struct Front {
    by: String,
    since: Instant,
    frames: u64,
    /// Looks since then in which work was sent to the card.
    work: u32,
    told: bool,
}

struct Entry {
    what: &'static str,
    at: usize,
    spot: Spot,
    called: &'static Called,
    proof: Proof,
    front: Option<Front>,
}

static ALL: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
/// What somebody else at one of our places does to us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Both work.
    Shares,
    /// It keeps the calls from our hook, and we get them another way.
    Handled,
    /// It keeps them from us.
    Takes,
}

/// Whose module was at which place, and what that does.
static FOUND: Mutex<Vec<(String, &'static str, Effect)>> = Mutex::new(Vec::new());
/// The places whose calls we get another way ([`covered`]).
static COVERED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
/// Pictures the runner presented.
pub static FRAMES: AtomicU64 = AtomicU64::new(0);

const HEAD: usize = 16;
/// What has to pass without a call: time, pictures, and looks with work sent.
const ENOUGH: (Duration, u64, u32) = (Duration::from_secs(10), 600, 5);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the code at `at` jumps to at once, over jumps on the way; `at` if it
/// is no jump.
fn leads_to(mut at: usize) -> usize {
    for _ in 0..8 {
        // (At the end of a page less may be readable.)
        let Some(b) = memory::read(at, HEAD).or_else(|| memory::read(at, 6)) else { return at };
        let rel = |i: usize, next: usize| i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as isize + (at + next) as isize;
        let word = |i: usize| b.get(i..i + 8).map(|w| u64::from_le_bytes(w.try_into().unwrap()) as usize);
        let to = match b[..] {
            [0xE9, ..] => Some(rel(1, 5) as usize),
            [0xEB, by, ..] => Some((at + 2).wrapping_add_signed(by as i8 as isize)),
            [0xFF, 0x25, ..] => memory::read_pointer(rel(2, 6) as usize),
            [0x48, 0xFF, 0x25, ..] if b.len() > 6 => memory::read_pointer(rel(3, 7) as usize),
            // mov rax, ...; jmp rax
            [0x48, 0xB8, ..] if b.get(10..12) == Some(&[0xFF, 0xE0]) => word(2),
            // mov r11, ...; jmp r11
            [0x49, 0xBB, ..] if b.get(10..13) == Some(&[0x41, 0xFF, 0xE3]) => word(2),
            _ => None,
        };
        match to {
            Some(to) if memory::is_code(to) => at = to,
            _ => return at,
        }
    }
    at
}

fn us() -> usize {
    memory::module_of(us as *const () as usize)
}

/// Whether the module at `base` is one of Windows' own.
pub fn is_windows(base: usize) -> bool {
    let path = memory::module_path(HMODULE(base as *mut _)).unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let root = std::env::var("SystemRoot").unwrap_or_default().to_ascii_lowercase();
    !root.is_empty() && path.starts_with(&format!("{root}\\"))
}

/// The name of the module `at` is in, if that is neither the runner's, the
/// game's, Windows' nor our own.
fn stranger(at: usize) -> Option<String> {
    let module = memory::module_of(at);
    if module == 0 {
        return Some("code of no module".into());
    }
    if module == us() || callers::is_runner(module) || is_windows(module) {
        return None;
    }
    let name = memory::module_name(module)?;
    let low = name.to_ascii_lowercase();
    // (The runner's own: its DLLs, the title's image, D3D12 and Streamline as it brings them.)
    let own = crate::runner::HALS.contains(&low.as_str()) || low.starts_with("larp-image") || ["d3d12core.dll", "sl.interposer.dll"].contains(&low.as_str());
    (!own).then_some(name)
}

/// Whose code the function at `f` leads to, if that is another mod's.
pub fn hooked_by(f: usize) -> Option<String> {
    stranger(leads_to(f))
}

/// Keeps a module's name with a place; whether that is new.
fn found(by: &str, what: &'static str, effect: Effect) -> bool {
    let mut found = lock(&FOUND);
    if let Some(f) = found.iter_mut().find(|f| f.0 == by && f.1 == what) {
        return effect != Effect::Shares && std::mem::replace(&mut f.2, effect) != effect;
    }
    found.push((by.into(), what, effect));
    true
}

/// A module by the name people know it by.
fn known(by: &str) -> &str {
    if by.to_ascii_lowercase().starts_with("rtsshooks") { "RivaTuner (RTSS)" } else { by }
}

/// Who has his own code first at `what` now; none: nobody.
pub fn in_front(what: &str) -> Option<String> {
    lock(&ALL).iter().find(|e| e.what == what).and_then(Entry::who)
}

/// The calls at `what` reach us another way from now on, whoever is there.
pub fn covered(what: &'static str) {
    lock(&COVERED).push(what);
    if let Some(by) = in_front(what) {
        handled(&by, what);
    }
}

fn handled(by: &str, what: &'static str) {
    if found(by, what, Effect::Handled) {
        crate::say!("hooks: {} is there too ({by}): it took over {what}. Handled: we get those calls another way", known(by));
    }
}

/// Before a pointer to `f` is replaced: says if it is another mod's.
pub fn before(what: &'static str, f: usize) {
    if let Some(by) = stranger(leads_to(f)) {
        if found(&by, what, Effect::Shares) {
            crate::say!("hooks: {by} was at {what} first; our hook calls it, so both work");
        }
    }
}

/// `at` holds `ours` from now on.
pub fn slot(what: &'static str, at: usize, ours: usize, called: &'static Called, proof: Proof) {
    lock(&ALL).push(Entry { what, at, spot: Spot::Slot { ours }, called, proof, front: None });
}

/// The function at `at` has our detour from now on.
pub fn code(what: &'static str, at: usize, called: &'static Called, proof: Proof) {
    if let Some(ours) = memory::read(at, HEAD) {
        lock(&ALL).push(Entry { what, at, spot: Spot::Code { ours }, called, proof, front: None });
    }
}

/// Ours is no longer at `at`, by our own doing.
pub fn gone(at: usize) {
    lock(&ALL).retain(|e| e.at != at);
}

/// Interference that was measured some other way.
pub fn conflict(by: &str, what: &'static str, so: &str) {
    if found(by, what, Effect::Takes) {
        crate::say!("CONFLICT {by}: it took over {what}, and our hook gets no calls any more: {so}");
    }
}

impl Entry {
    /// Who is in front of us.
    fn who(&self) -> Option<String> {
        let to = match &self.spot {
            Spot::Slot { ours } => memory::read_pointer(self.at).filter(|f| f != ours)?,
            Spot::Code { ours } => {
                let now = memory::read(self.at, HEAD)?;
                if now == *ours {
                    return None;
                }
                self.at
            }
        };
        let to = leads_to(to);
        let module = memory::module_of(to);
        if module != 0 && (module == us() || callers::is_runner(module)) {
            return None; // (another way to us, or the runner's own mods, which call us)
        }
        // (Windows' own code is there again: somebody took our hook out.)
        let gone = module != 0 && (is_windows(module) || module == memory::module_of(self.at));
        Some(if gone { "an unknown module".into() } else { memory::module_name(module).unwrap_or_else(|| "code of no module".into()) })
    }

    fn check(&mut self, mut called: bool, working: bool, enough: (Duration, u64, u32)) {
        let Some(by) = self.who() else {
            self.front = None;
            return;
        };
        let frames = FRAMES.load(Relaxed);
        if self.front.as_ref().is_none_or(|f| f.by != by) {
            // (The calls until now may have come before it did.)
            self.front = Some(Front { by, since: Instant::now(), frames, work: 0, told: false });
            return;
        }
        let Some(front) = self.front.as_mut().filter(|f| !f.told) else { return };
        front.work += u32::from(working && !matches!(self.proof, Proof::Work(going) if !going()));
        if let Proof::Try(call) = self.proof
            && !called
        {
            call();
            called = self.called.take();
        }
        if called {
            front.told = true;
            if found(&front.by, self.what, Effect::Shares) {
                crate::say!("hooks: {} came to {} after us and passes the calls on: no conflict", front.by, self.what);
            }
            return;
        }
        let proven = match self.proof {
            Proof::Frames => front.since.elapsed() >= enough.0 && frames - front.frames >= enough.1,
            Proof::Work(_) => front.since.elapsed() >= enough.0 && front.work >= enough.2,
            Proof::Try(_) => true,
            Proof::None => false,
        };
        if proven {
            front.told = true;
            if lock(&COVERED).contains(&self.what) {
                return handled(&front.by, self.what);
            }
            conflict(&front.by, self.what, "what the mod does there does not work in this run");
        }
    }
}

/// Looks at all of them; to be called every second or two.
pub fn check() {
    check_all(ENOUGH);
}

fn check_all(enough: (Duration, u64, u32)) {
    let mut all = lock(&ALL);
    // (Several may share a flag.)
    let mut called: Vec<bool> = all.iter().map(|e| e.called.0.load(Relaxed)).collect();
    for (e, called) in all.iter().zip(&mut called) {
        *called |= e.called.take();
    }
    let working = all.iter().zip(&called).any(|(e, c)| *c && matches!(e.proof, Proof::Frames));
    for (e, called) in all.iter_mut().zip(called) {
        e.check(called, working, enough);
    }
}

/// The conflict to show first, in few words.
pub fn worst() -> Option<String> {
    lock(&FOUND).iter().find(|f| f.2 == Effect::Takes).map(|(by, what, _)| format!("Conflict: {by} took over {what}"))
}

/// Who is there and handled, for the Status.
pub fn lives_with() -> Option<String> {
    lock(&FOUND).iter().find(|f| f.2 == Effect::Handled).map(|f| known(&f.0).to_string())
}

/// For the report: a line for each module at one of our places.
pub fn all() -> Vec<String> {
    let mut lines: Vec<String> = lock(&FOUND)
        .iter()
        .map(|(by, what, effect)| {
            let how = match effect {
                Effect::Shares => "shared, works",
                Effect::Handled => "took it over, handled",
                Effect::Takes => "CONFLICT",
            };
            format!("{how}: {by} at {what}")
        })
        .collect();
    // Those in front of us of whom nothing is known.
    for e in lock(&ALL).iter() {
        if let Some(f) = e.front.as_ref().filter(|f| !f.told) {
            lines.push(format!("in front of us, effect not known: {} at {}", f.by, e.what));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
