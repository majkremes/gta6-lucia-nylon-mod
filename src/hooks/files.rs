//! Files the runner is not to find, by its own import of `CreateFileW`.
//!
//! Only the one module's calls are seen: the slot is that module's own, and
//! the system's function stays as it is for all others.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, SetLastError};

use super::{guarded, memory, title};

/// The DLLs the function may be imported from.
const FROM: [&str; 3] = ["kernel32.dll", "kernelbase.dll", "api-ms-win-core-file-l1-1-0.dll"];
const INVALID: isize = -1;

type Create = unsafe extern "system" fn(*const u16, u32, u32, usize, u32, u32, isize) -> isize;

static REAL: AtomicUsize = AtomicUsize::new(0);
static HIDDEN: OnceLock<fn(&Path) -> bool> = OnceLock::new();
/// How often a file was not found because of us.
pub static REFUSED: AtomicU64 = AtomicU64::new(0);

/// From now on the module at `base` does not find the files `hidden` names.
pub fn hide(base: usize, hidden: fn(&Path) -> bool) -> Result<String, String> {
    let (_, slot) = title::import_of(base, &FROM, "CreateFileW")?.ok_or("it does not import CreateFileW")?;
    let real = memory::read_pointer(slot.at).filter(|&f| memory::is_code(f)).ok_or("its import of CreateFileW is not bound")?;
    if REAL.compare_exchange(0, real, AcqRel, Acquire).is_err() {
        return Err("set already".into());
    }
    let _ = HIDDEN.set(hidden);
    memory::put_pointer(slot.at, create as *const () as usize)?;
    Ok(format!("slot +{:#x}, it held {}", slot.at - base, memory::place(real)))
}

/// # Safety
/// A text with a 0 at its end, or null.
unsafe fn path(name: *const u16) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    if name.is_null() {
        return None;
    }
    // SAFETY: by contract.
    unsafe {
        let name = windows::core::PCWSTR(name);
        Some(std::ffi::OsString::from_wide(name.as_wide()).into())
    }
}

unsafe extern "system" fn create(name: *const u16, access: u32, share: u32, security: usize, how: u32, flags: u32, template: isize) -> isize {
    let refused = guarded("a file", || {
        // SAFETY: the caller's argument.
        let path = unsafe { path(name) }?;
        if !HIDDEN.get().is_some_and(|hidden| hidden(&path)) {
            return None;
        }
        if REFUSED.fetch_add(1, Relaxed) < 12 {
            crate::say!("textures: {} is not opened, so the runner takes the game's own archive", path.file_name().unwrap_or_default().to_string_lossy());
        }
        Some(())
    });
    if refused.is_some() {
        // SAFETY: the thread's own value.
        unsafe { SetLastError(ERROR_FILE_NOT_FOUND) };
        return INVALID;
    }
    // SAFETY: set before the slot led here; the caller's arguments.
    unsafe {
        let real: Create = std::mem::transmute(REAL.load(Acquire));
        real(name, access, share, security, how, flags, template)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test's own exe in the runner's place: its files are std's, as there.
    #[test]
    fn only_the_files_named_are_missing() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (gone, other) = (dir.join("lucia_hidden.txp"), dir.join("lucia_other.txp"));
        for f in [&gone, &other] {
            std::fs::write(f, b"pack").unwrap();
        }
        // SAFETY: the process's own image.
        let base = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }.unwrap().0 as usize;
        hide(base, |p| p.file_name().is_some_and(|n| n == "lucia_hidden.txp")).unwrap();
        assert_eq!(std::fs::File::open(&gone).unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert_eq!(std::fs::read(&other).unwrap(), b"pack");
        assert_eq!(REFUSED.load(Relaxed), 1);
        assert_eq!(std::fs::File::open(dir.join("nowhere")).unwrap_err().raw_os_error(), Some(2));
        assert!(hide(base, |_| true).is_err(), "never twice: it would call itself");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
