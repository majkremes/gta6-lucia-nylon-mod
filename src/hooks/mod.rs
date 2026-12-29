//! Where the DLL reaches into the running game. The parts know nothing of
//! nylons: [`title`] finds the title's import slot, [`device`] the pipelines it
//! creates, [`copies`] the textures the runner uploads, [`writes`] writes to
//! those on the card, [`keys`] reads a key, [`present`] puts the menu into the
//! picture, [`input`] gives it the mouse and the keyboard, [`files`] hides files
//! from the runner (under LMB alone), [`watch`] tells who else is at our hooks.

pub mod callers;
pub mod copies;
pub mod device;
pub mod files;
pub mod input;
pub mod keys;
pub mod memory;
pub mod present;
pub mod title;
pub mod watch;
pub mod writes;

/// Runs `f`; a panic in it is logged (a few times) and goes no further: the
/// game's call it stands in goes on as if we were not there.
pub fn guarded<R>(what: &str, f: impl FnOnce() -> Option<R>) -> Option<R> {
    static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| {
        if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 10 {
            let text = e.downcast_ref::<String>().map(String::as_str).or_else(|| e.downcast_ref::<&str>().copied());
            crate::say!("ERROR {what}: {}", text.unwrap_or("a panic"));
        }
        None
    })
}
