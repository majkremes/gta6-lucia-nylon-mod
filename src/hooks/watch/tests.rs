//! With code of our own in executable memory as "another mod": it is in no
//! module, and so a stranger.

use std::sync::atomic::AtomicUsize;

use minhook::MinHook;
use windows::Win32::System::Memory::*;

use super::*;

/// Of the tests: one at a time, as they share the lists.
static ONE: Mutex<()> = Mutex::new(());
const NONE: (Duration, u64, u32) = (Duration::ZERO, 1, 1);

fn page(code: &[u8]) -> usize {
    unsafe {
        let at = VirtualAlloc(None, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
        assert!(!at.is_null());
        std::ptr::copy_nonoverlapping(code.as_ptr(), at, code.len());
        at as usize
    }
}

/// `mov rax, to; jmp rax`: a hook that passes on.
fn jump(to: usize) -> Vec<u8> {
    [&[0x48, 0xB8][..], &to.to_le_bytes(), &[0xFF, 0xE0]].concat()
}

/// `mov eax, 7; ret`: one that does not.
const OWN: [u8; 6] = [0xB8, 7, 0, 0, 0, 0xC3];

type Asked = extern "system" fn() -> u32;
fn call(at: usize) -> u32 {
    unsafe { std::mem::transmute::<usize, Asked>(at)() }
}

fn of(what: &str) -> Vec<bool> {
    lock(&FOUND).iter().filter(|f| f.1 == what).map(|f| f.2 == Effect::Takes).collect()
}

fn write(at: usize, bytes: &[u8]) {
    unsafe {
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(at as *const _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old).unwrap();
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    }
}

#[test]
fn a_jump_is_followed() {
    let end = page(&OWN);
    let far = page(&jump(end));
    let near = page(&[0xEB, 0x0E]);
    write(near + 0x10, &[&[0xFF, 0x25, 0, 0, 0, 0][..], &far.to_le_bytes()].concat());
    assert_eq!(leads_to(end), end);
    assert_eq!(leads_to(far), end);
    assert_eq!(leads_to(near), end);
    // In a circle, or into nothing: an answer all the same.
    let circle = page(&[0xEB, 0xFE]);
    assert_eq!(leads_to(circle), circle);
    assert_eq!(leads_to(8), 8);
    // (Exports of Windows' that lead on into Windows are nobody's.)
    let user = unsafe { windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::w!("user32.dll")) }.unwrap();
    for name in [windows::core::s!("GetForegroundWindow"), windows::core::s!("SetCursor")] {
        let at = unsafe { windows::Win32::System::LibraryLoader::GetProcAddress(user, name) }.unwrap() as usize;
        assert_eq!(stranger(leads_to(at)), None);
    }
}

static CALLS: AtomicUsize = AtomicUsize::new(0);
static BEHIND: AtomicUsize = AtomicUsize::new(0);
static FLAG: Called = Called::new();
extern "system" fn ours() -> u32 {
    FLAG.tell();
    CALLS.fetch_add(1, Relaxed);
    call(BEHIND.load(Relaxed)) + 100
}

/// Another's detour ahead of ours, and one that comes later.
#[test]
fn another_detour_before_and_after_ours() {
    let _one = lock(&ONE);
    const WHAT: &str = "a function of the test";
    // A function, in our way already: it leads to another mod's code.
    let theirs = page(&OWN);
    let target = page(&jump(theirs));
    before(WHAT, target);
    assert_eq!(of(WHAT), [false], "it is there, and no conflict");
    let original = unsafe { MinHook::create_hook(target as *mut _, ours as *mut _) }.unwrap() as usize;
    BEHIND.store(original, Relaxed);
    unsafe { MinHook::enable_hook(target as *mut _) }.unwrap();
    static TARGET: AtomicUsize = AtomicUsize::new(0);
    TARGET.store(target, Relaxed);
    code(WHAT, target, &FLAG, Proof::Try(|| _ = call(TARGET.load(Relaxed))));
    assert_eq!(call(target), 107, "ours, then theirs");

    // Later on one that passes on to us: all is well.
    let mut kept = memory::read(target, 16).unwrap();
    let relay = leads_to(target);
    let passes = page(&jump(relay));
    write(target, &jump(passes));
    assert_eq!(call(target), 107);
    check_all(NONE);
    check_all(NONE);
    assert_eq!(of(WHAT), [false]);
    // (It leads back to us, so nobody is in the way at all.)
    assert!(!all().iter().any(|l| l.contains("CONFLICT") && l.contains(WHAT)));

    // One that does not.
    let swallows = page(&OWN);
    write(target, &jump(swallows));
    let calls = CALLS.load(Relaxed);
    assert_eq!(call(target), 7);
    check_all(NONE);
    assert_eq!(of(WHAT), [false], "seen for the first time: nothing is measured yet");
    check_all(NONE);
    assert_eq!(of(WHAT), [true]);
    assert_eq!(CALLS.load(Relaxed), calls);
    assert!(worst().is_some_and(|w| w.starts_with("Conflict: ")));
    assert!(all().iter().any(|l| l.starts_with("CONFLICT") && l.contains(WHAT)));
    // It is not fought over.
    assert_eq!(leads_to(target), swallows);
    let said = crate::log::faults().iter().filter(|l| l.contains(WHAT)).count();
    for _ in 0..5 {
        check_all(NONE);
    }
    assert_eq!(crate::log::faults().iter().filter(|l| l.contains(WHAT)).count(), said, "said once");
    kept.truncate(12);
    write(target, &kept);
    unsafe { MinHook::disable_hook(target as *mut _) }.unwrap();
}

#[test]
fn a_slot_taken_from_us() {
    let _one = lock(&ONE);
    static PRESENTED: Called = Called::new();
    static SENT: Called = Called::new();
    extern "system" fn mine() -> u32 {
        PRESENTED.tell();
        1
    }
    const WHAT: &str = "a slot of the test";
    let at = Box::leak(Box::new(mine as *const () as usize)) as *mut usize;
    let sends = Box::leak(Box::new(mine as *const () as usize)) as *mut usize;
    slot("work of the test", sends as usize, mine as *const () as usize, &SENT, Proof::Frames);
    slot(WHAT, at as usize, mine as *const () as usize, &PRESENTED, Proof::Work(|| true));
    check_all(NONE);
    assert!(of(WHAT).is_empty());

    // It passes the calls on: said, and no conflict.
    // (sub rsp, 40; mov rax, mine; call rax; add rsp, 40; ret)
    let passes = page(&[&[0x48, 0x83, 0xEC, 40, 0x48, 0xB8][..], &(mine as *const () as usize).to_le_bytes(), &[0xFF, 0xD0, 0x48, 0x83, 0xC4, 40, 0xC3]].concat());
    unsafe { at.write_volatile(passes) };
    check_all(NONE);
    assert_eq!(call(unsafe { at.read_volatile() }), 1);
    check_all(NONE);
    assert_eq!(of(WHAT), [false]);

    // Another that does not. Without work on the card that means nothing.
    unsafe { at.write_volatile(mine as *const () as usize) };
    check_all(NONE);
    lock(&FOUND).retain(|f| f.1 != WHAT);
    unsafe { at.write_volatile(page(&OWN)) };
    for _ in 0..4 {
        check_all(NONE);
    }
    assert!(of(WHAT).is_empty());
    assert!(all().iter().any(|l| l.starts_with("in front of us") && l.contains(WHAT)));
    SENT.tell();
    check_all(NONE);
    assert_eq!(of(WHAT), [true]);
}
