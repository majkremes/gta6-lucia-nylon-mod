//! The graphics pipelines the title creates.
//!
//! As the runner's built-in ultrawide mod does for compute (`larp-ultrawide`,
//! `tiles.rs`): our function takes the title's import slot of
//! `D3D12XboxCreateDevice`, lets the one it held run, and takes over methods in
//! the table of the device the title gets. The numbers of the slots are the
//! console's, which the title is compiled for.
//!
//! The title has these ways to a graphics pipeline:
//! - `CreateGraphicsPipelineState` (slot 10) and `CreatePipelineState` with a
//!   stream (slot 86, with mesh shaders too): both are covered;
//! - slots 57 and 67, its own precompiled library: the runner answers both with
//!   `E_NOTIMPL`, and the title goes on with one of the two above.
//!
//! The ultrawide mod's hook calls what the import slot holds and then takes the
//! stream's slot over from us, so each calls the other's.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use std::time::Instant;

use super::{guarded, memory, watch};

const GRAPHICS: usize = 10;
const STREAM: usize = 86;

type CreateDevice = unsafe extern "system" fn(usize, usize, usize, *mut *const *const usize) -> i32;
type Create = unsafe extern "system" fn(usize, *const u64, usize, usize) -> i32;

/// What gives the container for one of the title's; none: the title's own.
pub type Change = fn(&[u8]) -> Option<std::sync::Arc<Vec<u8>>>;
/// For a pixel program, and for the mesh program beside one so changed.
static CHANGE: Mutex<Option<[Change; 2]>> = Mutex::new(None);

/// The function our own took the import slot from.
static REAL: AtomicUsize = AtomicUsize::new(0);
/// The table taken over, and the methods that were in it.
static TABLE: Mutex<usize> = Mutex::new(0);
static ORIGINAL: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Devices created; calls of the two methods; pipelines that got a container
/// of ours; the time of our own part, in ns over all threads.
pub static DEVICES: AtomicU64 = AtomicU64::new(0);
pub static CALLS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub static CHANGED: AtomicU64 = AtomicU64::new(0);
pub static SPENT: AtomicU64 = AtomicU64::new(0);

/// Those of them whose mesh program is ours too. (The draws themselves are the
/// runner's: the mod does not see them.)
pub static SHIFTED: AtomicU64 = AtomicU64::new(0);

/// The import's page, and whom to tell how it was left.
type Later = (memory::Opened, Box<dyn FnOnce(Result<memory::Region, String>) + Send>);
static LATER: Mutex<Option<Later>> = Mutex::new(None);

/// The page is closed as the title asks for its device: the runner has bound
/// all imports and placed its hooks by then, however long that took. Sooner
/// there is no telling whether it is about to write there, which would crash it.
pub fn close_later(opened: memory::Opened, tell: impl FnOnce(Result<memory::Region, String>) + Send + 'static) {
    *LATER.lock().unwrap_or_else(|e| e.into_inner()) = Some((opened, Box::new(tell)));
}

/// Puts our function in the import slot at `slot`, which holds `real`. The
/// page is to be closed: at once, if the runner is not at work on it.
pub fn install(slot: usize, real: usize, change: [Change; 2]) -> Result<memory::Opened, &'static str> {
    let ours = create_device as *const () as usize;
    // (Twice, and our function would call itself.)
    if real == ours || REAL.compare_exchange(0, real, AcqRel, Acquire).is_err() {
        return Err("the import is taken over already");
    }
    *CHANGE.lock().unwrap_or_else(|e| e.into_inner()) = Some(change);
    watch::before("the game's import of D3D12XboxCreateDevice", real);
    memory::open_pointer(slot, ours)
}

/// Whether the import slot still leads to us.
pub fn holds(slot: usize) -> bool {
    memory::read_pointer(slot) == Some(create_device as *const () as usize)
}

unsafe extern "system" fn create_device(adapter: usize, parameters: usize, iid: usize, out: *mut *const *const usize) -> i32 {
    guarded("the import's page", || {
        let (opened, tell) = LATER.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        tell(opened.close());
        Some(())
    });
    // SAFETY: set before the slot led here; the title's own arguments.
    let hr = unsafe {
        let real: CreateDevice = std::mem::transmute(REAL.load(Acquire));
        real(adapter, parameters, iid, out)
    };
    guarded("the title's device", || {
        DEVICES.fetch_add(1, Relaxed);
        if hr < 0 || out.is_null() {
            crate::say!("WARN  the title's device: the call gave {hr:#x}");
            return None;
        }
        // SAFETY: the title's out pointer, written by the call.
        match take_over(unsafe { out.read() } as usize) {
            Ok(text) => crate::say!("title: its device is there; {text}"),
            Err(e) => crate::say!("ERROR the title's device: {e}: its programs stay as they are"),
        }
        Some(())
    });
    hr
}

/// Takes over the two methods in the table of the device at `object`.
fn take_over(object: usize) -> Result<String, String> {
    let table = memory::read_pointer(object).ok_or("no object")?;
    let mut taken = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if *taken == table {
        // (All devices share the table. It may lead to us by way of another
        // mod's hook by now: a second time would make a circle.)
        return Ok("the same methods as before".into());
    }
    if *taken != 0 {
        return Err("a second kind of device".into());
    }
    let mine = [graphics as *const () as usize, stream as *const () as usize];
    let slots = [GRAPHICS, STREAM].map(|s| table + 8 * s);
    let mut text = String::from("taken over:");
    for (slot, original) in slots.iter().zip(&ORIGINAL) {
        let f = memory::read_pointer(*slot).filter(|&f| memory::is_code(f)).ok_or("its table is not of the form known")?;
        original.store(f, Release);
        text.push_str(&format!(" slot {} ({})", (slot - table) / 8, memory::place(f)));
    }
    *taken = table;
    for (i, (slot, mine)) in slots.into_iter().zip(mine).enumerate() {
        let what = ["the game's pipelines (by description)", "the game's pipelines (by stream)"][i];
        watch::before(what, ORIGINAL[i].load(Acquire));
        memory::put_pointer(slot, mine)?;
        watch::slot(what, slot, mine, &CALLED[i], watch::Proof::None);
    }
    Ok(text)
}

/// The container for the pixel (`which` 0) or mesh program (1) at `code`,
/// `len` bytes long, that the title hands over.
///
/// # Safety
/// As the title's call has it: `len` bytes at `code`, or a null pointer.
unsafe fn changed(which: usize, code: u64, len: u64) -> Option<std::sync::Arc<Vec<u8>>> {
    if code == 0 || len == 0 {
        return None;
    }
    let change = (*CHANGE.lock().unwrap_or_else(|e| e.into_inner()))?[which];
    // SAFETY: by contract; the runner reads the same bytes in the call.
    let new = change(unsafe { std::slice::from_raw_parts(code as *const u8, len as usize) })?;
    [&CHANGED, &SHIFTED][which].fetch_add(1, Relaxed);
    Some(new)
}

/// They were called lately ([`watch`]).
static CALLED: [watch::Called; 2] = [const { watch::Called::new() }; 2];

fn timed<R>(which: usize, f: impl FnOnce() -> Option<R>) -> Option<R> {
    CALLED[which].tell();
    CALLS[which].fetch_add(1, Relaxed);
    let began = Instant::now();
    let r = guarded("a pipeline", f);
    SPENT.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    r
}

/// `D3D12_GRAPHICS_PIPELINE_STATE_DESC` in words: the root signature, then
/// pointer and length of the vertex and of the pixel program, and so on.
const DESC: usize = 656;
const PIXEL: usize = 3;

unsafe extern "system" fn graphics(this: usize, desc: *const u64, iid: usize, out: usize) -> i32 {
    // SAFETY: set before the table led here.
    let real: Create = unsafe { std::mem::transmute(ORIGINAL[0].load(Acquire)) };
    let new = timed(0, || {
        if desc.is_null() {
            return None;
        }
        // SAFETY: the title's description, whose head the runner reads too.
        let code = unsafe { changed(0, desc.add(PIXEL).read_unaligned(), desc.add(PIXEL + 1).read_unaligned()) }?;
        let bytes = memory::read(desc as usize, DESC)?;
        let mut copy = words(&bytes);
        (copy[PIXEL], copy[PIXEL + 1]) = (code.as_ptr() as u64, code.len() as u64);
        Some((copy, code))
    });
    // SAFETY: the title's call; the copy and the container live through it.
    unsafe { real(this, new.as_ref().map_or(desc, |(copy, _)| copy.as_ptr()), iid, out) }
}

fn words(bytes: &[u8]) -> Vec<u64> {
    let word = |b: &[u8]| {
        let mut w = [0; 8];
        w[..b.len()].copy_from_slice(b);
        u64::from_le_bytes(w)
    };
    bytes.chunks(8).map(word).collect()
}

/// The bytes a subobject of a stream takes, its type included, as the runner
/// has them (`larp-gpu`, `pipeline.rs`, `subobject`).
fn subobject(kind: u32) -> Option<usize> {
    match kind {
        1..=6 | 12 | 19 | 23 | 24 => Some(24),
        0 | 17 => Some(16),
        7 | 15 => Some(40),
        8 => Some(336),
        10 => Some(48),
        11 => Some(56),
        21 => Some(64),
        22 => Some(32),
        9 | 13 | 14 | 16 | 18 | 20 => Some(8),
        _ => None,
    }
}

/// The types of a stream's subobjects with the pixel and the mesh program.
const PROGRAMS: [u32; 2] = [2, 24];

/// Where in a stream the pointer of a program is.
fn program(stream: &[u8], which: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(kind) = stream.get(at..at + 4) {
        let kind = u32::from_le_bytes(kind.try_into().ok()?);
        if kind == PROGRAMS[which] {
            return (at + 24 <= stream.len()).then_some(at + 8);
        }
        at += subobject(kind)?;
    }
    None
}

/// `D3D12_PIPELINE_STATE_STREAM_DESC`: the size and the subobjects.
unsafe extern "system" fn stream(this: usize, desc: *const u64, iid: usize, out: usize) -> i32 {
    // SAFETY: set before the table led here.
    let real: Create = unsafe { std::mem::transmute(ORIGINAL[1].load(Acquire)) };
    let new = timed(1, || {
        if desc.is_null() {
            return None;
        }
        // SAFETY: the title's description and the stream it names, which the
        // runner reads from end to end in the call.
        let bytes = unsafe {
            let (size, data) = (desc.read_unaligned() as usize, desc.add(1).read_unaligned() as *const u8);
            if data.is_null() || size > 1 << 16 {
                return None;
            }
            std::slice::from_raw_parts(data, size)
        };
        let at = program(bytes, 0)?;
        let word = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        // SAFETY: the title's pixel program.
        let code = unsafe { changed(0, word(at), word(at + 8)) }?;
        // The mesh program beside it. (A panic there must not lose the pixel program.)
        // SAFETY: the title's too.
        let mesh = program(bytes, 1).and_then(|at| Some((at, guarded("a mesh program", || unsafe { changed(1, word(at), word(at + 8)) })?)));
        // (Whole words, so that the copy is aligned as the title's is.)
        let mut copy = words(bytes);
        (copy[at / 8], copy[at / 8 + 1]) = (code.as_ptr() as u64, code.len() as u64);
        if let Some((at, code)) = &mesh {
            (copy[at / 8], copy[at / 8 + 1]) = (code.as_ptr() as u64, code.len() as u64);
        }
        let desc = [bytes.len() as u64, copy.as_ptr() as u64];
        Some((desc, copy, code, mesh))
    });
    // SAFETY: the title's call; the copies and the container live through it.
    unsafe { real(this, new.as_ref().map_or(desc, |(desc, ..)| desc.as_ptr()), iid, out) }
}

#[cfg(test)]
mod tests;
