//! Reads and writes of memory that is not ours, which fail instead of
//! crashing.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
    GetModuleHandleW, GetProcAddress,
};
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY,
    PAGE_PROTECTION_FLAGS, PAGE_READWRITE, PAGE_WRITECOPY, VirtualProtect, VirtualQuery,
};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::core::{PCWSTR, s, w};

/// `len` bytes at `at`, if all are readable.
pub fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    let mut to = vec![0u8; len];
    let mut done = 0;
    // SAFETY: the call checks the source; `to` holds `len` bytes.
    unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const c_void, to.as_mut_ptr().cast(), len, Some(&mut done)) }.ok()?;
    (done == len).then_some(to)
}

pub fn read_u32(at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(read(at, 4)?.try_into().ok()?))
}

pub fn read_pointer(at: usize) -> Option<usize> {
    Some(usize::from_le_bytes(read(at, 8)?.try_into().ok()?))
}

/// Whether code can run at `at`.
pub fn is_code(at: usize) -> bool {
    let code = PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    at != 0 && query(at).is_some_and(|m| m.Protect.0 & code.0 != 0)
}

/// A run of pages alike, as the system has it: from, to, protection. A check of
/// a whole section (Kerosene's, before it filters the controller) passes only
/// if the section lies in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub from: usize,
    pub to: usize,
    pub protection: PAGE_PROTECTION_FLAGS,
}

impl Region {
    fn writable(&self) -> bool {
        const OPEN: u32 = PAGE_READWRITE.0 | PAGE_WRITECOPY.0 | PAGE_EXECUTE_READWRITE.0 | PAGE_EXECUTE_WRITECOPY.0;
        self.protection.0 & OPEN != 0
    }
}

fn query(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut m = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: a question about an address, whatever is there.
    let n = unsafe { VirtualQuery(Some(at as *const c_void), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
    (n != 0 && m.State == MEM_COMMIT).then_some(m)
}

/// The region `at` is in. (The system counts from the page asked for, so the
/// way there is walked from the start of the allocation.)
pub fn region(at: usize) -> Option<Region> {
    let mut from = query(at)?.AllocationBase as usize;
    loop {
        let mut m = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: as in `query`.
        if unsafe { VirtualQuery(Some(from as *const c_void), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            return None;
        }
        let to = m.BaseAddress as usize + m.RegionSize;
        if at < to {
            return Some(Region { from, to, protection: m.Protect });
        }
        from = to;
    }
}

/// What is to be put right behind a write: the slot, and its region as it was.
#[derive(Debug, Clone, Copy)]
pub struct Opened {
    at: usize,
    was: Region,
}

/// Puts `value` in the slot at `at`, a pointer in a table of another module,
/// and leaves the page as it was.
///
/// Not where the runner is at work on the same page: [`open_pointer`].
pub fn put_pointer(at: usize, value: usize) -> Result<(), &'static str> {
    let opened = open_pointer(at, value)?;
    if let Err(e) = opened.close() {
        crate::say!("WARN  memory: {}: {e}", place(at));
    }
    Ok(())
}

/// As [`put_pointer`], but the page stays writable until [`Opened::close`].
///
/// The runner writes slots of the title's same page at the start, each between
/// two changes of its protection, and one taken back by us in between would
/// crash it. For the same reason the write is the system's, which fails where
/// the page is read-only again, and is then tried anew.
pub fn open_pointer(at: usize, value: usize) -> Result<Opened, &'static str> {
    type Write = unsafe extern "system" fn(isize, usize, *const usize, usize, *mut usize) -> i32;
    if !at.is_multiple_of(8) {
        return Err("the slot is not aligned");
    }
    // SAFETY: ntdll is in every process, and the function has this signature.
    let write: Write = unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).map_err(|_| "no ntdll")?;
        std::mem::transmute(GetProcAddress(ntdll, s!("NtWriteVirtualMemory")).ok_or("no NtWriteVirtualMemory")?)
    };
    // (Writable: perhaps only for the moment, by one who writes there now.)
    let began = Instant::now();
    let mut was = region(at).ok_or("no memory at the slot")?;
    while was.writable() && began.elapsed() < Duration::from_millis(5) {
        std::thread::yield_now();
        was = region(at).ok_or("no memory at the slot")?;
    }
    for _ in 0..50 {
        let now = query(at).ok_or("no memory at the slot")?;
        if !(Region { from: at, to: at, protection: now.Protect }).writable() {
            let to = if is_code(at) { PAGE_EXECUTE_READWRITE } else { PAGE_READWRITE };
            let mut old = PAGE_PROTECTION_FLAGS::default();
            // SAFETY: more access to 8 bytes of a committed page takes nothing
            // from anybody.
            unsafe { VirtualProtect(at as *const c_void, 8, to, &mut old) }.map_err(|_| "the slot cannot be made writable")?;
        }
        let mut done = 0;
        // SAFETY: our own process (-1); the call checks the destination.
        unsafe { write(-1, at, &value, 8, &mut done) };
        if read_pointer(at) == Some(value) {
            return Ok(Opened { at, was });
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("the slot does not keep what is written")
}

impl Opened {
    /// Where the runner was at the same page as we came: it may have been open
    /// for its write only, and is to be closed as its section says, `protection`.
    pub fn or(mut self, protection: Option<PAGE_PROTECTION_FLAGS>) -> Opened {
        if let Some(p) = protection.filter(|_| self.was.writable()) {
            self.was.protection = p;
        }
        self
    }

    /// Gives the page its protection back, and looks whether the region is as
    /// large as it was. One that was writable all along stays so.
    pub fn close(&self) -> Result<Region, String> {
        if !self.was.writable() {
            let mut old = PAGE_PROTECTION_FLAGS::default();
            // SAFETY: the protection these 8 bytes' page had.
            unsafe { VirtualProtect(self.at as *const c_void, 8, self.was.protection, &mut old) }
                .map_err(|e| format!("its page stays writable: {e}"))?;
        }
        let is = region(self.at).ok_or("its page is gone")?;
        // (Larger is well: another's page beside it was open for a moment.)
        if self.was.writable() || is.protection == self.was.protection && is.from <= self.was.from && is.to >= self.was.to {
            return Ok(is);
        }
        let say = |r: &Region| format!("{:#x} bytes, protection {:#x}", r.to - r.from, r.protection.0);
        Err(format!("the pages around it are not in one piece as before: they were {}, and are {}", say(&self.was), say(&is)))
    }
}

/// `module.dll+0x1234` for an address.
pub fn place(at: usize) -> String {
    let mut module = HMODULE::default();
    let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: the address is a key here, not read.
    if unsafe { GetModuleHandleExW(how, PCWSTR(at as *const u16), &mut module) }.is_err() {
        return format!("{at:#x}");
    }
    let name = module_path(module).and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    format!("{name}+{:#x}", at - module.0 as usize)
}

/// The module `at` lies in; 0: none.
pub fn module_of(at: usize) -> usize {
    let mut module = HMODULE::default();
    let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: the address is a key here, not read.
    let _ = unsafe { GetModuleHandleExW(how, PCWSTR(at as *const u16), &mut module) };
    module.0 as usize
}

/// A function the module at `base` exports.
pub fn export(base: usize, name: &str) -> Option<usize> {
    let name = std::ffi::CString::new(name).ok()?;
    // SAFETY: a loaded module and a name that ends.
    unsafe { GetProcAddress(HMODULE(base as *mut c_void), windows::core::PCSTR(name.as_ptr().cast())) }.map(|f| f as usize)
}

/// The file name of the module at `base`.
pub fn module_name(base: usize) -> Option<String> {
    let path = module_path(HMODULE(base as *mut c_void)).filter(|_| base != 0)?;
    Some(path.file_name()?.to_string_lossy().into_owned())
}

/// A path for the log, without the user's name: logs are sent to others.
pub fn shown(path: &std::path::Path) -> String {
    match std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()).and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => format!("%USERPROFILE%\\{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub fn module_path(module: HMODULE) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buffer = vec![0u16; 32768];
    // SAFETY: the buffer's length goes with it.
    let n = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
    (n > 0 && n < buffer.len()).then(|| std::ffi::OsString::from_wide(&buffer[..n]).into())
}
