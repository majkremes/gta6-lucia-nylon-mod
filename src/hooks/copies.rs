//! The runner's copies from upload memory into textures.
//!
//! `ID3D12GraphicsCommandList::CopyTextureRegion` is detoured in D3D12Core, at
//! the address in the table of a list made on a device of our own for a
//! moment. With `LARP_GPU_DETILE=0` ([`keep_on_cpu`]) the runner writes every
//! level in linear blocks into memory the CPU can write as well, and there it
//! is changed ahead of the copy.
//!
//! `CopyBufferRegion` is detoured in the same way, for the one mesh that is
//! changed ([`crate::mesh`]).
//!
//! To write to such a texture later on ([`super::writes`]) its state must be
//! known, and that the list that filled it was submitted. The runner brings a
//! texture back to its resting state in the list that copied into it. So two
//! more methods are watched, but only while such a list is under way
//! ([`watch`]): `ResourceBarrier` for that state, `ExecuteCommandLists` for the
//! submission and the queue.
//!
//! An overlay may keep the submissions from our detour for good: RivaTuner puts
//! the function's first bytes back as it found them, calls it, and puts its own
//! jump there again, each time. We do not write there again. Once it is measured
//! that our detour gets no calls ([`keep_submissions`]), the entry for
//! `ExecuteCommandLists` in the queues' table of methods leads to us, set once:
//! the runner calls us, we call what was there, the overlay with it. It is told
//! nothing else than by the detour: which list went to which queue, once it did.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};

use minhook::MinHook;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{Interface, s, w};

use super::{guarded, memory, watch};

const SWITCH: &str = "LARP_GPU_DETILE";

/// Has the runner detile on the CPU. It reads the switch at its first streamed
/// texture, after the mods. What the switch was.
pub fn keep_on_cpu() -> Option<String> {
    let was = std::env::var(SWITCH).ok();
    // SAFETY: on Windows the environment has a lock of its own.
    unsafe { std::env::set_var(SWITCH, "0") };
    was
}

/// A subresource of a texture on the card, and the list a copy of it is in.
pub struct Place<'a> {
    pub texture: &'a ID3D12Resource,
    pub sub: u32,
    pub list: usize,
}

/// A level about to be copied: its rows at `at`, `pitch` bytes apart.
pub struct Level<'a> {
    pub to: Place<'a>,
    pub at: *mut u8,
    pub pitch: usize,
    pub side: u32,
    pub format: i32,
}

/// Bytes about to be copied into a buffer.
pub struct Region<'a> {
    pub to: &'a ID3D12Resource,
    pub at: u64,
    pub len: u64,
    pub list: usize,
    /// Where they lie; none if the CPU cannot write there, or if nobody wants
    /// a copy of this length.
    pub from: Option<*mut u8>,
}

/// Whether a level of this side and format may be of interest; what is done
/// with it.
pub type Wants = fn(u32, i32) -> bool;
/// They were called lately ([`watch`]).
static CALLED: [watch::Called; 5] = [const { watch::Called::new() }; 5];
const WHAT: [&str; 5] = ["the copies into textures", "the copies into buffers", "the textures' barriers", "the submissions to the card", "the queues' own table"];

/// What is done with all this.
pub struct Calls {
    pub wants: Wants,
    pub level: fn(&Level),
    /// A level of this side and format lies where the CPU cannot write.
    pub unwritable: fn(u32, i32),
    /// A copy on the card, of a texture noted ([`note`]) into another: from
    /// the one of this address and subresource.
    pub moved: fn(usize, u32, &Place),
    /// In list `.0` the texture at `.1` was left in state `.2`.
    pub rests: fn(usize, usize, D3D12_RESOURCE_STATES),
    /// These lists were submitted to the queue.
    pub sent: fn(&[usize], &ID3D12CommandQueue),
    /// Submissions went by unseen until now: whatever waits for one is given
    /// up. Calls `.0` with nobody able to note a list meanwhile.
    pub lost: fn(&dyn Fn()),
    /// Whether a copy of so many bytes between buffers may be of interest.
    pub wants_region: fn(u64) -> bool,
    /// Such a copy, or one into a buffer noted ([`note_regions`]).
    pub region: fn(&Region),
}
static CALLS: OnceLock<Calls> = OnceLock::new();

/// Textures noted, and lists under way that copy into one.
static NOTED: AtomicUsize = AtomicUsize::new(0);
static WATCHED: AtomicUsize = AtomicUsize::new(0);

/// How many textures copies on the card are to be told of, and how many lists
/// are waited for.
pub fn note(textures: usize, lists: usize) {
    NOTED.store(textures, Release);
    WATCHED.store(lists, Release);
}

/// The buffers noted, by a bit each (another may have the same bit), and
/// whether a list that fills one is under way.
static BUFFERS: AtomicU64 = AtomicU64::new(0);
static FILLING: AtomicBool = AtomicBool::new(false);

fn bit(buffer: usize) -> u64 {
    1 << ((buffer as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58)
}

/// The buffers any copy into which is to be told of, and whether lists are
/// waited for.
pub fn note_regions(buffers: impl Iterator<Item = usize>, lists: bool) {
    BUFFERS.store(buffers.fold(0, |all, b| all | bit(b)), Release);
    FILLING.store(lists, Release);
}

thread_local! {
    static OURS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Calls D3D12 without the hooks' looking.
pub fn unseen<R>(f: impl FnOnce() -> R) -> R {
    OURS.set(true);
    let r = f();
    OURS.set(false);
    r
}

type Copy = unsafe extern "system" fn(
    *mut c_void,
    *const D3D12_TEXTURE_COPY_LOCATION,
    u32,
    u32,
    u32,
    *const D3D12_TEXTURE_COPY_LOCATION,
    *const D3D12_BOX,
);
static ORIGINAL: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Levels looked at; those whose memory the CPU cannot write.
pub static LOOKED: AtomicU64 = AtomicU64::new(0);
pub static UNREADABLE: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" fn copy<const N: usize>(
    list: *mut c_void,
    to: *const D3D12_TEXTURE_COPY_LOCATION,
    x: u32,
    y: u32,
    z: u32,
    from: *const D3D12_TEXTURE_COPY_LOCATION,
    part: *const D3D12_BOX,
) {
    CALLED[0].tell();
    RECORDS.tell();
    // SAFETY: the caller's locations, alive for the call.
    if !OURS.get() {
        guarded("a copy", || unsafe { look(list as usize, to.as_ref()?, from.as_ref()?, part.is_null() && (x, y, z) == (0, 0, 0)) });
    }
    // SAFETY: set before the detour was enabled; the caller's arguments.
    unsafe {
        let original: Copy = std::mem::transmute(ORIGINAL[N].load(Acquire));
        original(list, to, x, y, z, from, part);
    }
}

unsafe fn look(list: usize, to: &D3D12_TEXTURE_COPY_LOCATION, from: &D3D12_TEXTURE_COPY_LOCATION, whole: bool) -> Option<()> {
    if !whole || to.Type != D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX {
        return None;
    }
    let calls = CALLS.get()?;
    let place = || {
        // SAFETY: the caller's live texture; the type was checked.
        Some(Place { texture: to.pResource.as_ref()?, sub: unsafe { to.Anonymous.SubresourceIndex }, list })
    };
    if from.Type == D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX {
        if NOTED.load(Acquire) != 0 {
            // SAFETY: the type says which of the two it is.
            (calls.moved)(from.pResource.as_ref()?.as_raw() as usize, unsafe { from.Anonymous.SubresourceIndex }, &place()?);
        }
        return None;
    }
    if from.Type != D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT {
        return None;
    }
    // SAFETY: the type says which of the two it is.
    let placed = unsafe { from.Anonymous.PlacedFootprint };
    let f = placed.Footprint;
    if f.Width != f.Height || f.Depth != 1 || !(calls.wants)(f.Width, f.Format.0) {
        return None;
    }
    LOOKED.fetch_add(1, Relaxed);
    let buffer = from.pResource.as_ref()?;
    let (mut heap, mut flags) = (D3D12_HEAP_PROPERTIES::default(), D3D12_HEAP_FLAGS::default());
    let mut data: *mut c_void = std::ptr::null_mut();
    // SAFETY: a live buffer of the caller's.
    unsafe {
        buffer.GetHeapProperties(Some(&mut heap), Some(&mut flags)).ok()?;
        let writable = [D3D12_HEAP_TYPE_UPLOAD, D3D12_HEAP_TYPE_GPU_UPLOAD].contains(&heap.Type)
            || heap.Type == D3D12_HEAP_TYPE_CUSTOM
                && [D3D12_CPU_PAGE_PROPERTY_WRITE_COMBINE, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK].contains(&heap.CPUPageProperty);
        if !writable || buffer.Map(0, None, Some(&mut data)).is_err() || data.is_null() {
            if UNREADABLE.fetch_add(1, Relaxed) < 3 {
                crate::say!("WARN  a level of {} texels lies in memory the CPU cannot write (heap {})", f.Width, heap.Type.0);
            }
            (calls.unwritable)(f.Width, f.Format.0);
            return None;
        }
        // (Unmapped also if the change panics: a mapping only counts.)
        if let Some(to) = place() {
            let at = data.cast::<u8>().add(placed.Offset as usize);
            (calls.level)(&Level { to, at, pitch: f.RowPitch as usize, side: f.Width, format: f.Format.0 });
        }
        buffer.Unmap(0, None);
    }
    Some(())
}

type CopyBytes = unsafe extern "system" fn(*mut c_void, *mut c_void, u64, *mut c_void, u64, u64);
static ORIGINAL_BYTES: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

unsafe extern "system" fn copy_bytes<const N: usize>(list: *mut c_void, to: *mut c_void, at: u64, from: *mut c_void, offset: u64, len: u64) {
    CALLED[1].tell();
    RECORDS.tell();
    // (Thousands in a frame: nearly all end here.)
    let wanted = CALLS.get().is_some_and(|c| (c.wants_region)(len));
    if (wanted || BUFFERS.load(Acquire) & bit(to as usize) != 0) && !OURS.get() {
        // SAFETY: the caller's live buffers.
        guarded("a copy of bytes", || unsafe { look_at_bytes(list as usize, (&to, at), (&from, offset), len, wanted) });
    }
    // SAFETY: set before the detour was enabled; the caller's arguments.
    unsafe { std::mem::transmute::<usize, CopyBytes>(ORIGINAL_BYTES[N].load(Acquire))(list, to, at, from, offset, len) };
}

unsafe fn look_at_bytes(list: usize, (to, at): (&*mut c_void, u64), (from, offset): (&*mut c_void, u64), len: u64, wanted: bool) -> Option<()> {
    let calls = CALLS.get()?;
    // SAFETY: live buffers of the caller's; a mapping only counts.
    unsafe {
        let to = ID3D12Resource::from_raw_borrowed(to)?;
        let source = ID3D12Resource::from_raw_borrowed(from)?;
        let data = if wanted && writable(source) { mapped(source) } else { None };
        (calls.region)(&Region { to, at, len, list, from: data.map(|d| d.add(offset as usize)) });
        if data.is_some() {
            source.Unmap(0, None);
        }
    }
    Some(())
}

/// Whether the CPU can write to a buffer's memory.
unsafe fn writable(buffer: &ID3D12Resource) -> bool {
    let (mut heap, mut flags) = (D3D12_HEAP_PROPERTIES::default(), D3D12_HEAP_FLAGS::default());
    // SAFETY: a live buffer.
    (unsafe { buffer.GetHeapProperties(Some(&mut heap), Some(&mut flags)) }).is_ok()
        && ([D3D12_HEAP_TYPE_UPLOAD, D3D12_HEAP_TYPE_GPU_UPLOAD].contains(&heap.Type)
            || heap.Type == D3D12_HEAP_TYPE_CUSTOM
                && [D3D12_CPU_PAGE_PROPERTY_WRITE_COMBINE, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK].contains(&heap.CPUPageProperty))
}

unsafe fn mapped(buffer: &ID3D12Resource) -> Option<*mut u8> {
    let mut data: *mut c_void = std::ptr::null_mut();
    // SAFETY: a live buffer.
    unsafe { buffer.Map(0, None, Some(&mut data)) }.ok()?;
    Some(data.cast::<u8>()).filter(|d| !d.is_null())
}

type Barriers = unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RESOURCE_BARRIER);
type Execute = unsafe extern "system" fn(*mut c_void, u32, *const usize);
static ORIGINAL_BARRIERS: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_EXECUTE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn barriers(list: *mut c_void, count: u32, all: *const D3D12_RESOURCE_BARRIER) {
    CALLED[2].tell();
    RECORDS.tell();
    // SAFETY: set before the detour was enabled; the caller's arguments.
    unsafe { std::mem::transmute::<usize, Barriers>(ORIGINAL_BARRIERS.load(Acquire))(list, count, all) };
    if WATCHED.load(Acquire) == 0 || all.is_null() || OURS.get() {
        return;
    }
    guarded("a barrier", || {
        let calls = CALLS.get()?;
        // SAFETY: the caller's array, alive for the call.
        for b in unsafe { std::slice::from_raw_parts(all, count as usize) } {
            if b.Type != D3D12_RESOURCE_BARRIER_TYPE_TRANSITION {
                continue;
            }
            // SAFETY: the type says which of the three it is.
            let t = unsafe { &b.Anonymous.Transition };
            if let Some(texture) = t.pResource.as_ref() {
                (calls.rests)(list as usize, texture.as_raw() as usize, t.StateAfter);
            }
        }
        Some(())
    });
}

thread_local! {
    /// The queue this thread last submitted lists to; for the address alone.
    static LAST: Cell<usize> = const { Cell::new(0) };
}

/// The queue this thread last submitted lists to, or 0. It is alive while the
/// thread is still at the picture those lists drew.
pub fn last_queue() -> usize {
    LAST.get()
}

#[cfg(test)]
pub fn last_queue_is(queue: usize) {
    LAST.set(queue);
}

unsafe extern "system" fn execute(queue: *mut c_void, count: u32, lists: *const usize) {
    CALLED[3].tell();
    DETOURED.tell();
    // SAFETY: as above.
    unsafe { submit(ORIGINAL_EXECUTE.load(Acquire), queue, count, lists) };
}

/// Calls `original` and tells of what it submitted. (By way of the table and
/// the detour both, the second finds nothing left to tell.)
unsafe fn submit(original: usize, queue: *mut c_void, count: u32, lists: *const usize) {
    if !OURS.get() {
        LAST.set(queue as usize);
    }
    // SAFETY: the function the runner meant, and its arguments.
    unsafe { std::mem::transmute::<usize, Execute>(original)(queue, count, lists) };
    if (WATCHED.load(Acquire) == 0 && !FILLING.load(Acquire)) || lists.is_null() || OURS.get() || HUSH.load(Acquire) {
        return;
    }
    guarded("a submission", || {
        // SAFETY: the caller's array and queue, alive for the call.
        unsafe { (CALLS.get()?.sent)(std::slice::from_raw_parts(lists, count as usize), ID3D12CommandQueue::from_raw_borrowed(&queue)?) };
        Some(())
    });
}

/// Whether the runner records anything, and whether the detour of the
/// submissions is called: for [`keep_submissions`] alone.
static RECORDS: watch::Called = watch::Called::new();
static DETOURED: watch::Called = watch::Called::new();
/// The table's way was called.
static BY_TABLE: watch::Called = watch::Called::new();
/// The entries for `ExecuteCommandLists` in the tables of a graphics, a compute
/// and a copy queue; 0: the same as one before.
static ENTRIES: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
static IN_ENTRIES: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
/// Between the tables' leading here and [`Calls::lost`] nothing is told of: a
/// list's address is used again, and would stand for one that went by unseen.
static HUSH: AtomicBool = AtomicBool::new(false);
static WAY: Mutex<Way> = Mutex::new(Way::Detour { missed: 0 });

/// How the submissions come to us.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// By the detour; looks in a row in which it got none.
    Detour { missed: u32 },
    /// The tables lead to us too; looks without a call by them.
    Table { quiet: u32 },
    /// They were seen to.
    Works,
    Failed,
}

unsafe extern "system" fn by_table<const N: usize>(queue: *mut c_void, count: u32, lists: *const usize) {
    CALLED[4].tell();
    BY_TABLE.tell();
    // SAFETY: set before the entry led here.
    unsafe { submit(IN_ENTRIES[N].load(Acquire), queue, count, lists) };
}

/// Sees to it that the submissions reach us; to be called about every second.
/// Does nothing as long as the detour gets them.
pub fn keep_submissions() {
    let (records, detoured, by_table) = (RECORDS.take(), DETOURED.take(), BY_TABLE.take());
    let mut way = WAY.lock().unwrap_or_else(|e| e.into_inner());
    *way = match *way {
        // (No work, no calls: that says nothing.)
        Way::Detour { missed } if !detoured && !records => Way::Detour { missed },
        Way::Detour { missed } if !detoured && watch::in_front(WHAT[3]).is_some() => match missed {
            0 | 1 => Way::Detour { missed: missed + 1 },
            _ => lead_tables_here(),
        },
        Way::Detour { .. } => Way::Detour { missed: 0 },
        Way::Table { .. } if by_table => {
            watch::covered(WHAT[3]);
            Way::Works
        }
        Way::Table { quiet: 10 } => {
            crate::say!("WARN  copies: the queues' own table gets no calls either: a change in game shows only on textures that are loaded after it");
            Way::Failed
        }
        Way::Table { quiet } => Way::Table { quiet: quiet + u32::from(records) },
        done => done,
    };
}

fn lead_tables_here() -> Way {
    let ours = [by_table::<0> as *const () as usize, by_table::<1> as *const () as usize, by_table::<2> as *const () as usize];
    let mut set = 0;
    HUSH.store(true, Release);
    for ((entry, ours), before) in ENTRIES.iter().zip(ours).zip(&IN_ENTRIES) {
        let at = entry.load(Acquire);
        let Some(now) = memory::read_pointer(at).filter(|f| at != 0 && memory::is_code(*f)) else { continue };
        before.store(now, Release);
        match memory::put_pointer(at, ours) {
            Ok(()) => {
                watch::slot(WHAT[4], at, ours, &CALLED[4], watch::Proof::Frames);
                set += 1;
            }
            Err(e) => crate::say!("WARN  copies: the queues' own table: {e}"),
        }
    }
    let open = || HUSH.store(false, Release);
    match CALLS.get() {
        Some(calls) if set > 0 => (calls.lost)(&open),
        _ => open(),
    }
    if set == 0 { Way::Failed } else { Way::Table { quiet: 0 } }
}

/// Sets the detours. What it says is for the log. The first is needed; without
/// the other two textures are changed on their way to the card alone.
pub fn install(calls: Calls) -> Result<(String, Result<(), String>), String> {
    let _ = CALLS.set(calls);
    // SAFETY: plain calls of D3D12 on objects of our own; the detour has the
    // method's signature.
    unsafe {
        let d3d = LoadLibraryW(w!("d3d12.dll")).map_err(|e| format!("d3d12.dll: {e}"))?;
        let create = GetProcAddress(d3d, s!("D3D12CreateDevice")).ok_or("no D3D12CreateDevice")?;
        let create: PFN_D3D12_CREATE_DEVICE = Some(std::mem::transmute(create));
        let mut device: *mut c_void = std::ptr::null_mut();
        create.ok_or("no D3D12CreateDevice")?(std::mem::transmute_copy(&0usize), D3D_FEATURE_LEVEL_11_0, &ID3D12Device::IID, &mut device)
            .ok()
            .map_err(|e| format!("no device: {e}"))?;
        let device = ID3D12Device::from_raw(device);
        let hooks = [copy::<0> as *const () as *mut c_void, copy::<1> as *const () as *mut c_void, copy::<2> as *const () as *mut c_void];
        let bytes = [copy_bytes::<0> as *const () as *mut c_void, copy_bytes::<1> as *const () as *mut c_void, copy_bytes::<2> as *const () as *mut c_void];
        let mut seen: Vec<usize> = Vec::new();
        let mut seen_bytes: Vec<usize> = Vec::new();
        let mut barriers_at = 0;
        for kind in [D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_COMMAND_LIST_TYPE_COPY] {
            let made = || -> windows::core::Result<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)> {
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind)?;
                let list = device.CreateCommandList(0, kind, &allocator, None)?;
                Ok((allocator, list))
            };
            let (_allocator, list) = made().map_err(|e| format!("no command list: {e}"))?;
            let at = list.vtable().CopyTextureRegion as usize;
            if kind == D3D12_COMMAND_LIST_TYPE_DIRECT {
                barriers_at = list.vtable().ResourceBarrier as usize;
            }
            let bytes_at = list.vtable().CopyBufferRegion as usize;
            let _ = list.Close();
            if !seen_bytes.contains(&bytes_at) {
                let n = seen_bytes.len();
                let hook = || {
                    watch::before(WHAT[1], bytes_at);
                    ORIGINAL_BYTES[n].store(MinHook::create_hook(bytes_at as *mut c_void, bytes[n])? as usize, Release);
                    MinHook::enable_hook(bytes_at as *mut c_void)?;
                    watch::code(WHAT[1], bytes_at, &CALLED[1], watch::Proof::None);
                    Ok::<_, minhook::MH_STATUS>(())
                };
                // (Without it only the length and the band stay as they are.)
                if let Err(e) = hook() {
                    crate::say!("WARN  copies: the detour of {}: {e:?}: length_cm and lace_height_cm do nothing", memory::place(bytes_at));
                }
                seen_bytes.push(bytes_at);
            }
            if seen.contains(&at) {
                continue;
            }
            let hook = |at: *mut c_void| {
                watch::before(WHAT[0], at as usize);
                let original = MinHook::create_hook(at, hooks[seen.len()])?;
                ORIGINAL[seen.len()].store(original as usize, Release);
                MinHook::enable_hook(at)?;
                watch::code(WHAT[0], at as usize, &CALLED[0], watch::Proof::None);
                Ok::<_, minhook::MH_STATUS>(())
            };
            hook(at as *mut c_void).map_err(|e| format!("the detour of {}: {e:?}", memory::place(at)))?;
            seen.push(at);
        }
        let more = || -> Result<(), String> {
            let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).map_err(|e| format!("no queue: {e}"))?;
            let execute_at = queue.vtable().ExecuteCommandLists as usize;
            // (Where the tables are, should they be needed: they are only read here.)
            for (i, kind) in [D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_COMMAND_LIST_TYPE_COPY].into_iter().enumerate() {
                let Ok(q) = device.CreateCommandQueue::<ID3D12CommandQueue>(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }) else { continue };
                let entry = &raw const q.vtable().ExecuteCommandLists as usize;
                if ENTRIES.iter().all(|e| e.load(Relaxed) != entry) {
                    ENTRIES[i].store(entry, Release);
                }
            }
            let two = [
                (barriers_at, barriers as *const () as *mut c_void, &ORIGINAL_BARRIERS),
                (execute_at, execute as *const () as *mut c_void, &ORIGINAL_EXECUTE),
            ];
            for (i, (at, ours, original)) in two.into_iter().enumerate() {
                // (Every frame submits lists: frames without a call tell of a fault.)
                let proof = [watch::Proof::None, watch::Proof::Frames][i];
                let hook = || {
                    watch::before(WHAT[2 + i], at);
                    original.store(MinHook::create_hook(at as *mut c_void, ours)? as usize, Release);
                    MinHook::enable_hook(at as *mut c_void)?;
                    watch::code(WHAT[2 + i], at, &CALLED[2 + i], proof);
                    Ok::<_, minhook::MH_STATUS>(())
                };
                hook().map_err(|e| format!("the detour of {}: {e:?}", memory::place(at)))?;
            }
            Ok(())
        };
        let more = more();
        Ok((seen.iter().map(|&at| memory::place(at)).collect::<Vec<_>>().join(", "), more))
    }
}

#[cfg(test)]
mod tests;
