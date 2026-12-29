//! The title's image, and its import of `D3D12XboxCreateDevice`.
//!
//! The runner loads the mods, then maps the title with the system's loader
//! (`LoadLibraryExW` of a prepared copy), writes its import slots from a table
//! of its own, makes the host's device, places its hooks and only then runs the
//! title: seconds later. So the slot may be replaced from the moment it is
//! bound, and nothing runs through it before. The system tells of each image as
//! it is mapped ([`watch`]); a thread of ours then waits for the binding.
//!
//! Larp More Better does it the other way round in its old layout (before 0.9,
//! and still with 0.9's `larp.exe run`): it loads the mods last, with the title
//! mapped and bound but not started. So what is mapped already is looked at first
//! ([`mapped_now`]); what is found decides, no name and no version.
//!
//! In the prepared copy the import directory points at the null descriptor that
//! ends the title's list (the system is to bind nothing). The list itself is
//! still ahead of it, so it is walked backwards from there. No fixed address.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{PAGE_EXECUTE_READ, PAGE_PROTECTION_FLAGS, PAGE_READONLY};
use windows::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::core::{s, w};

use super::memory;

const DESCRIPTOR: usize = 20;

/// Images mapped since [`watch`]; the first of them are enough (mods, then
/// the title).
static MAPPED: [AtomicUsize; 1024] = [const { AtomicUsize::new(0) }; 1024];
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// `LDR_DLL_NOTIFICATION_DATA`, of a load.
#[repr(C)]
struct Loaded {
    flags: u32,
    full_name: *const c_void,
    base_name: *const c_void,
    base: usize,
    size: u32,
}

/// (Under the loader's lock: only takes the address down.)
unsafe extern "system" fn mapped(reason: u32, data: *const Loaded, _: *mut c_void) {
    const LOADED: u32 = 1;
    if reason == LOADED && !data.is_null() {
        // SAFETY: the loader's own, for the time of the call.
        let base = unsafe { (*data).base };
        if let Some(to) = MAPPED.get(COUNT.fetch_add(1, Ordering::AcqRel)) {
            to.store(base, Ordering::Release);
        }
    }
}

/// Has the system tell of every image mapped from now on.
pub fn watch() -> Result<(), String> {
    type Register = unsafe extern "system" fn(u32, unsafe extern "system" fn(u32, *const Loaded, *mut c_void), *mut c_void, *mut *mut c_void) -> i32;
    // SAFETY: ntdll is in every process, and the function has this signature.
    let status = unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).map_err(|e| e.to_string())?;
        let register = GetProcAddress(ntdll, s!("LdrRegisterDllNotification")).ok_or("no LdrRegisterDllNotification")?;
        let register: Register = std::mem::transmute(register);
        let mut cookie = std::ptr::null_mut();
        register(0, mapped, std::ptr::null_mut(), &mut cookie)
    };
    if status >= 0 { Ok(()) } else { Err(format!("LdrRegisterDllNotification: {status:#x}")) }
}

/// Where `name` is loaded, or will be: the runner loads every DLL of its mod
/// folders, by name and capitals first, so one that comes after us is only a file yet.
pub fn beside(module: HMODULE, name: &str) -> Option<String> {
    // SAFETY: a question by name.
    if let Ok(loaded) = unsafe { GetModuleHandleW(&windows::core::HSTRING::from(name)) } {
        return Some(memory::shown(&memory::module_path(loaded).unwrap_or_else(|| name.into())));
    }
    let ours = memory::module_path(module).and_then(|p| Some(p.parent()?.to_path_buf()));
    let runners = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("mods")));
    let further = std::env::var_os("LARP_MODS_DIR").filter(|d| !d.is_empty()).map(std::path::PathBuf::from);
    let file = [ours, runners, further].into_iter().flatten().map(|d| d.join(name)).find(|f| f.is_file())?;
    Some(memory::shown(&file))
}

/// An import slot, and what it holds until it is bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub at: usize,
    pub unbound: usize,
}

/// The import descriptor at `at`, with its DLL's name; none if there is none.
fn descriptor(base: usize, size: usize, at: usize) -> Option<(String, usize, usize)> {
    let d = memory::read(at, DESCRIPTOR)?;
    let field = |i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
    let (names, name, slots) = (field(0), field(12), field(16));
    if [names, name, slots].iter().any(|&rva| rva == 0 || rva >= size) {
        return None;
    }
    let name = text(base + name)?;
    let plausible = name.len() > 4 && name.bytes().all(|b| b.is_ascii_graphic()) && name.to_ascii_lowercase().ends_with(".dll");
    plausible.then_some((name, base + names, base + slots))
}

/// The text at `at`, up to its 0.
fn text(at: usize) -> Option<String> {
    // (Near the image's end less than the whole may be readable.)
    let bytes = [256, 64, 16].iter().find_map(|&n| memory::read(at, n))?;
    let end = bytes.iter().position(|&b| b == 0)?;
    String::from_utf8(bytes[..end].to_vec()).ok()
}

/// The slot of the import `dll`!`symbol` of the image at `base`. `Ok(None)`:
/// an image without it.
pub fn import(base: usize, dll: &str, symbol: &str) -> Result<Option<Slot>, &'static str> {
    if memory::read(base, 2).as_deref() != Some(b"MZ") {
        return Err("not an image");
    }
    let pe = base + memory::read_u32(base + 0x3C).ok_or("no header")? as usize;
    // (PE32+ for x64.)
    if memory::read_u32(pe) != Some(0x4550) || memory::read(pe + 24, 2).as_deref() != Some(&[0x0B, 0x02]) {
        return Err("not a 64-bit image");
    }
    let size = memory::read_u32(pe + 24 + 56).ok_or("no size")? as usize;
    let directory = memory::read_u32(pe + 24 + 112 + 8).ok_or("no directory")? as usize;
    if directory == 0 {
        return Ok(None);
    }
    if directory >= size {
        return Err("an import directory outside the image");
    }
    let start = base + directory;
    let ahead = (1..=512).map(|i| start.wrapping_sub(i * DESCRIPTOR)).take_while(|&at| at > base).map_while(|at| descriptor(base, size, at));
    let behind = (0..512).map(|i| start + i * DESCRIPTOR).map_while(|at| descriptor(base, size, at));
    for (_, names, slots) in ahead.chain(behind).filter(|(name, ..)| name.eq_ignore_ascii_case(dll)) {
        for i in 0..4096 {
            let unbound = memory::read_pointer(names + 8 * i).ok_or("the import's names are not readable")?;
            if unbound == 0 {
                break;
            }
            // (The upper bit: by number. A name has a hint of two bytes first.)
            if unbound >> 63 == 0 && unbound < size && text(base + unbound + 2).as_deref() == Some(symbol) {
                let at = slots + 8 * i;
                return if at + 8 <= base + size { Ok(Some(Slot { at, unbound })) } else { Err("a slot outside the image") };
            }
        }
    }
    Ok(None)
}

/// The section with `at`, by the image's own headers: name, from, to, flags.
fn section_of(base: usize, at: usize) -> Option<(Vec<u8>, usize, usize, u32)> {
    let pe = base + memory::read_u32(base + 0x3C)? as usize;
    let count = u16::from_le_bytes(memory::read(pe + 6, 2)?.try_into().ok()?) as usize;
    let first = pe + 24 + u16::from_le_bytes(memory::read(pe + 20, 2)?.try_into().ok()?) as usize;
    (0..count).find_map(|i| {
        let s = first + 40 * i;
        let from = base + memory::read_u32(s + 12)? as usize;
        let to = from + memory::read_u32(s + 8)? as usize;
        (from..to).contains(&at).then_some((memory::read(s, 8)?, from, to, memory::read_u32(s + 36)?))
    })
}

/// The protection a page of a section that is only read has. None: another kind.
pub fn read_only(base: usize, at: usize) -> Option<PAGE_PROTECTION_FLAGS> {
    match section_of(base, at)?.3 >> 29 {
        2 => Some(PAGE_READONLY),
        3 => Some(PAGE_EXECUTE_READ),
        _ => None,
    }
}

/// How the section with the import slot at `at` lies in memory, for the log and
/// the report: in one piece, as a check of the whole section wants it, or not.
pub fn section(base: usize, at: usize) -> Option<(bool, String)> {
    let (name, from, to, _) = section_of(base, at)?;
    let name = String::from_utf8_lossy(&name).trim_end_matches('\0').to_string();
    let (start, slot) = (memory::region(from)?, memory::region(at)?);
    let whole = start.to >= to;
    let text = if whole {
        format!("{name} in one piece, protection {:#x}", start.protection.0)
    } else {
        format!("{name} NOT in one piece: the first ends at +{:#x} of +{:#x}; the page of our slot has protection {:#x}", start.to - base, to - base, slot.protection.0)
    };
    Some((whole, text))
}

/// As [`import`], from the first of `dlls` that the image has it from: that
/// DLL's name too. For an image in memory already.
pub fn import_of<'a>(base: usize, dlls: &[&'a str], symbol: &str) -> Result<Option<(&'a str, Slot)>, &'static str> {
    for dll in dlls {
        if let Some(slot) = import(base, dll, symbol)? {
            return Ok(Some((dll, slot)));
        }
    }
    Ok(None)
}

/// The images in this process, in the order they were loaded in.
pub fn images() -> Vec<usize> {
    let mut all = vec![HMODULE::default(); 2048];
    let mut bytes = 0;
    let room = (all.len() * size_of::<HMODULE>()) as u32;
    // SAFETY: our own process; the room goes with the list.
    let asked = unsafe { K32EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), room, &mut bytes) };
    all.truncate(if asked.as_bool() { bytes as usize / size_of::<HMODULE>() } else { 0 });
    all.into_iter().map(|m| m.0 as usize).collect()
}

/// An image mapped already that has the import `dll`!`symbol`, its slot, and
/// the function in it; none: not bound yet.
pub fn mapped_now(dll: &str, symbol: &str) -> Option<(usize, Slot, Option<usize>)> {
    let (base, slot) = images().into_iter().find_map(|base| Some((base, import(base, dll, symbol).ok()??)))?;
    let bound = memory::read_pointer(slot.at).filter(|&f| f != slot.unbound && memory::is_code(f));
    Some((base, slot, bound))
}

/// Has [`wait`] look at the image at `base` too, which was there before [`watch`].
pub fn look_at(base: usize) {
    if let Some(to) = MAPPED.get(COUNT.fetch_add(1, Ordering::AcqRel)) {
        to.store(base, Ordering::Release);
    }
}

/// Waits for an image with the import `dll`!`symbol` and for its binding: the
/// image, the slot, and the function in it.
pub fn wait(dll: &str, symbol: &str, most: Duration) -> Result<(usize, Slot, usize), String> {
    let began = Instant::now();
    let mut next = 0;
    let (base, slot) = 'found: loop {
        while next < COUNT.load(Ordering::Acquire).min(MAPPED.len()) {
            let base = MAPPED[next].load(Ordering::Acquire);
            if base == 0 {
                break; // (being taken down)
            }
            next += 1;
            // (Gone again, or no image of the title's kind: not the one.)
            if let Ok(Some(slot)) = import(base, dll, symbol) {
                break 'found (base, slot);
            }
        }
        if began.elapsed() > most {
            return Err(format!("no image with the import {dll}!{symbol} in {} s", most.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    crate::say!("title: mapped at {base:#x}; {dll}!{symbol} is the slot +{:#x}", slot.at - base);
    let bound = Instant::now();
    loop {
        match memory::read_pointer(slot.at) {
            None => return Err("the import slot is not readable".into()),
            Some(f) if f != slot.unbound && f != 0 => {
                return if memory::is_code(f) { Ok((base, slot, f)) } else { Err(format!("the import slot holds {f:#x}, which is no code")) };
            }
            _ if bound.elapsed() > Duration::from_secs(120) => return Err("the import slot was not bound in 120 s".into()),
            _ => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

#[cfg(test)]
mod tests;
