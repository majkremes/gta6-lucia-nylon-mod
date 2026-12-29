//! What is different under Larp More Better (LMB). On VODKA nothing here runs
//! but the question whether this is LMB ([`crate::runner`]).
//!
//! - The game is the exe itself, already in memory when the mods come, and
//!   bound to `larp_hal.dll`: its import is taken over at once.
//! - The game's textures come out of LMB's own packs, straight to the card. The
//!   packs of the three archives with ours in them are not found
//!   ([`packs`]): LMB then reads those archives as VODKA does. All other
//!   textures keep the packs.
//! - The window's pictures come from the runtime's DLL, not from the exe.
//!
//! That is LMB's native layout, from 0.9 on. Its old one is as VODKA's but for
//! [`start_old`].

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::hooks::title::{self, Slot};
use crate::hooks::{callers, device, files, memory};
use crate::runner::Lmb;
use crate::{CREATE_DEVICE, programs, say};

/// The archives our seven textures are in.
const PACKS: [&str; 3] = ["ttdb_peds_0_3.txp", "ttdb_peds_1_3.txp", "ttdb_peds_2_3.txp"];

/// The packs are asked for by way of us.
pub static WATCHED: AtomicBool = AtomicBool::new(false);

/// `lmb_shader`, `lmb_textures`, `lmb_menu` in `[general]`: each part by
/// itself, to look for a fault. All are on unless the ini says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub shader: bool,
    pub textures: bool,
    pub menu: bool,
}

impl Default for Parts {
    fn default() -> Parts {
        Parts { shader: true, textures: true, menu: true }
    }
}

/// What is set up when the mod's thread begins.
#[derive(Debug, Clone, Copy)]
pub struct Ready {
    pub slot: Option<Slot>,
    pub parts: Parts,
}

/// A switch of LMB's, as LMB reads it.
fn on(name: &str) -> Option<bool> {
    let v = std::env::var(name).ok()?;
    Some(matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes"))
}

fn ours(path: &Path) -> bool {
    // (By hand: in a path with `\\\\?\\` a `/` separates nothing for std.)
    let path = path.to_string_lossy();
    let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
    PACKS.iter().any(|p| name.eq_ignore_ascii_case(p))
}

fn shader(lmb: &Lmb) -> Result<Slot, String> {
    if on("LARP_SHADER_PACK_ONLY") == Some(true) {
        return Err("LARP_SHADER_PACK_ONLY is on: LMB takes only programs it has ready, so the game's are not changed and there is no nylon. Switch it off in LMB".into());
    }
    let dll = lmb.hal.as_str();
    let (dll, slot) = title::import_of(lmb.exe, &[dll], CREATE_DEVICE)?.ok_or_else(|| format!("the game does not import {dll}!{CREATE_DEVICE}"))?;
    let real = memory::read_pointer(slot.at).filter(|&f| f != slot.unbound && memory::is_code(f)).ok_or("the game's import is not bound yet")?;
    // (Ahead of the game's first instruction, on the thread that loads the mods.)
    let closed = device::install(slot.at, real, [programs::ours, programs::ours_mesh])?.close();
    say!("LMB shader: on. {dll}!{CREATE_DEVICE} found at +{:#x}, it held {}", slot.at - lmb.exe, memory::place(real));
    crate::say_closed(lmb.exe, slot, closed);
    Ok(slot)
}

fn packs(lmb: &Lmb) -> Result<(), String> {
    if let Ok(how) = std::env::var("LARP_GPU_UNTILE_SW4KB")
        && !matches!(how.trim().to_ascii_lowercase().as_str(), "" | "0" | "off" | "false" | "no")
    {
        say!("WARN  LMB textures: LARP_GPU_UNTILE_SW4KB is {how:?}: the card may unpack the textures out of the mod's reach");
    }
    let at = files::hide(lmb.runtime, ours)?;
    WATCHED.store(true, Relaxed);
    say!("LMB textures: on. {}!CreateFileW found at {at}; the packs {} will not be opened", lmb.name, PACKS.join(", "));
    Ok(())
}

/// LMB's old layout, where `larp.exe` maps the game as VODKA does: what it has
/// of its own that would keep the textures from us. (0.8 has none of it but the
/// first.)
pub fn start_old(exe: usize) {
    const UNPACK: &str = "LARP_GPU_UNTILE_SW4KB";
    if let Ok(how) = std::env::var(UNPACK)
        && !matches!(how.trim().to_ascii_lowercase().as_str(), "" | "0" | "off" | "false" | "no")
    {
        // SAFETY: on Windows the environment has a lock of its own.
        unsafe { std::env::set_var(UNPACK, "0") };
        say!("WARN  LMB textures: {UNPACK} was {how:?}: 0 for this run, as the card would unpack the textures out of the mod's reach. If LMB read it already, set it to 0 yourself");
    }
    if on("LARP_SHADER_PACK_ONLY") == Some(true) {
        say!("ERROR LMB shader: LARP_SHADER_PACK_ONLY is on: LMB takes only programs it has ready, so there is no nylon. Switch it off in LMB");
    }
    if std::env::var_os("LARP_TTPF_PACKS").is_some_and(|p| !p.is_empty()) {
        match files::hide(exe, ours) {
            Ok(at) => {
                WATCHED.store(true, Relaxed);
                say!("LMB textures: CreateFileW found at {at}; the packs {} will not be opened", PACKS.join(", "));
            }
            Err(e) => say!("ERROR LMB textures: not found: {e}: the game's own textures stay"),
        }
    }
}

/// Under the loader's lock, ahead of the game's first instruction.
pub fn start(lmb: &Lmb, parts: Parts) -> Ready {
    let off = |part: &str| say!("LMB {part}: off, LuciaNylon.ini says lmb_{part} = false");
    let mut slot = None;
    let mut fits = true;
    if parts.shader {
        match shader(lmb) {
            Ok(s) => slot = Some(s),
            Err(e) => {
                fits = false;
                say!("ERROR LMB shader: not found: {e}");
            }
        }
    } else {
        off("shader");
    }
    if !parts.textures {
        off("textures");
    } else if !fits {
        say!("LMB textures: left alone, without the programs they would do nothing");
    } else if let Err(e) = packs(lmb) {
        say!("ERROR LMB textures: not found: {e}: the game's own textures stay");
    }
    if parts.menu {
        callers::also(lmb.runtime);
        say!("LMB menu: on, for the pictures of {}", lmb.name);
    } else {
        off("menu");
    }
    Ready { slot, parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_packs_with_our_textures_are_kept_back() {
        let at = |p: &str| ours(Path::new(p));
        assert!(at(r"C:\x\packs\data\ttdb\peds\ttdb_peds_0_3.txp"));
        assert!(at(r"\\?\C:\x\packs/data/ttdb/peds/TTDB_PEDS_2_3.TXP"));
        for other in ["ttdb_peds_3_3.txp", "ttdb_peds_0_3.ttpf", "ttdb_peds_0_3.txp.part", "xttdb_peds_0_3.txp", "decorations_0.txp", "larp.log"] {
            assert!(!at(&format!(r"C:\x\packs\data\ttdb\peds\{other}")), "{other}");
        }
        assert!(!at(r"C:\ttdb_peds_0_3.txp\other.txp"));
        assert!(!at(""));
    }
}
