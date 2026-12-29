//! An overlay in small, for the tests of `src/hooks/copies.rs`: it takes over a
//! queue's `ExecuteCommandLists` the way frame counters do. Written from
//! nothing but that behaviour: with each call it puts the function's first bytes
//! back as it found them, calls it, and puts its own jump there again. What
//! somebody else wrote there meanwhile is gone after that.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

use windows::Win32::System::Memory::*;

const LEN: usize = 5;
static AT: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicU32 = AtomicU32::new(0);
/// The bytes found there, and ours.
static BYTES: Mutex<[[u8; LEN]; 2]> = Mutex::new([[0; LEN]; 2]);

unsafe fn put(at: usize, bytes: &[u8; LEN]) {
    unsafe {
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(at as *const c_void, LEN, PAGE_EXECUTE_READWRITE, &mut old).unwrap();
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, LEN);
        VirtualProtect(at as *const c_void, LEN, old, &mut old).unwrap();
    }
}

unsafe extern "system" fn execute(queue: *mut c_void, count: u32, lists: *const usize) {
    CALLS.fetch_add(1, Relaxed);
    let at = AT.load(Acquire);
    let bytes = BYTES.lock().unwrap();
    unsafe {
        put(at, &bytes[0]);
        std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void, u32, *const usize)>(at)(queue, count, lists);
        put(at, &bytes[1]);
    }
}

/// Takes over the function at `at`.
#[unsafe(no_mangle)]
unsafe extern "C" fn overlay_hook(at: usize) {
    unsafe {
        // A far jump to us, within reach of a near one.
        let near = (1..0x7000usize)
            .map(|i| (at & !0xFFFF) - i * 0x1_0000)
            .map(|a| VirtualAlloc(Some(a as *const c_void), 64, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize)
            .find(|a| *a != 0)
            .expect("room for the jump");
        let far = [&[0xFF, 0x25, 0, 0, 0, 0][..], &(execute as *const () as usize).to_le_bytes()].concat();
        std::ptr::copy_nonoverlapping(far.as_ptr(), near as *mut u8, far.len());
        let mut found = [0; LEN];
        std::ptr::copy_nonoverlapping(at as *const u8, found.as_mut_ptr(), LEN);
        let mut ours = [0xE9, 0, 0, 0, 0];
        ours[1..].copy_from_slice(&((near as i64 - at as i64 - LEN as i64) as i32).to_le_bytes());
        *BYTES.lock().unwrap() = [found, ours];
        AT.store(at, Release);
        put(at, &ours);
    }
}

static BEHIND: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn by_table(queue: *mut c_void, count: u32, lists: *const usize) {
    CALLS.fetch_add(1, Relaxed);
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void, u32, *const usize)>(BEHIND.load(Acquire))(queue, count, lists) };
}

/// Another mod's way: the entry at `entry` of the queues' table leads to it,
/// and it calls what was there.
#[unsafe(no_mangle)]
unsafe extern "C" fn overlay_table(entry: *mut usize) {
    unsafe {
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(entry.cast(), 8, PAGE_READWRITE, &mut old).unwrap();
        BEHIND.store(entry.read_volatile(), Release);
        entry.write_volatile(by_table as *const () as usize);
    }
}

#[unsafe(no_mangle)]
extern "C" fn overlay_calls() -> u32 {
    CALLS.load(Relaxed)
}
