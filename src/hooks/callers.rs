//! Whose code called a function of ours that stands in for one of the
//! system's.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows::Win32::System::LibraryLoader::*;

#[cfg(test)]
thread_local! {
    /// This thread's calls are the runner's. (In a test all is one module.)
    pub static AS_GAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

use super::memory::module_of;

/// The module that called into this one; this one, if all in sight is ours.
pub fn caller() -> usize {
    #[cfg(test)]
    if AS_GAME.get() {
        return exe();
    }
    static OWN: AtomicUsize = AtomicUsize::new(0);
    if OWN.load(Relaxed) == 0 {
        OWN.store(module_of(caller as *const () as usize), Relaxed);
    }
    let mut frames = [std::ptr::null_mut(); 12];
    // SAFETY: room for as many as asked for.
    let n = unsafe { RtlCaptureStackBackTrace(0, &mut frames, None) };
    let own = OWN.load(Relaxed);
    frames[..n as usize].iter().map(|f| module_of(*f as usize)).find(|m| *m != own).unwrap_or(own)
}

fn exe() -> usize {
    // SAFETY: the process's own image.
    unsafe { GetModuleHandleW(None) }.map_or(0, |m| m.0 as usize)
}

/// A DLL that is the runner too: LMB's runtime. 0: there is none, as on VODKA.
static ALSO: AtomicUsize = AtomicUsize::new(0);

/// The module at `base` counts as the runner from now on.
pub fn also(base: usize) {
    ALSO.store(base, Relaxed);
}

pub fn is_runner(m: usize) -> bool {
    m != 0 && (m == exe() || m == ALSO.load(Relaxed))
}

/// The name of a module [`caller`] gave, for the log.
pub fn name_of(module: usize) -> String {
    super::memory::module_name(module).unwrap_or_else(|| "code of no module".into())
}

/// Whether the runner or the title did.
pub fn game() -> bool {
    static TITLE: AtomicUsize = AtomicUsize::new(0);
    let m = caller();
    if m == 0 {
        // (Code of no module: the title may be mapped by the runner itself.)
        return true;
    }
    if is_runner(m) || m == TITLE.load(Relaxed) {
        return true;
    }
    let title = super::memory::module_path(HMODULE(m as *mut _))
        .and_then(|p| Some(p.file_name()?.to_string_lossy().starts_with("larp-image")))
        .unwrap_or(false);
    if title {
        TITLE.store(m, Relaxed);
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Our own calls are ours however deep they come from.
    #[test]
    fn a_deep_call_of_our_own_is_not_the_games() {
        #[inline(never)]
        fn deep(n: u32) -> usize {
            if n == 0 { caller() } else { std::hint::black_box(deep(n - 1)) }
        }
        let own = module_of(deep as *const () as usize);
        assert_eq!(deep(40), own);
    }

    #[test]
    fn the_runner_is_the_exe_and_the_runtime_named() {
        assert!(is_runner(exe()));
        assert!(!is_runner(0), "no module, and none named");
        assert!(!is_runner(0x5000));
        also(0x5000);
        assert!(is_runner(0x5000) && is_runner(exe()) && !is_runner(0) && !is_runner(0x6000));
        also(0);
        assert!(!is_runner(0x5000));
    }
}
