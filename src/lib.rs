#![allow(non_snake_case)] // (the DLL is LuciaNylon.dll)
//! GTA 6 Lucia Nylon Mod: sheer nylon in place of GTA VI's fishnet tights and on its
//! lace-top thigh-highs, for the VODKA runner and Larp More Better, as a DLL in
//! their `mods` folder. The runner stays as it is.
//!
//! - [`nylon`]: the look, the textures made of it, our code in the programs;
//! - [`textures`]: which of the title's levels are which, and writing over them;
//! - [`programs`]: the patched containers;
//! - [`fit`]: the thigh-highs' length and band height; [`mesh`]: their mesh on
//!   the card that follows them;
//! - [`control`]: what each garment is to look like now; [`live`]: the textures
//!   on the card that follow it;
//! - [`menu`]: the menu's page, drawing and controls; [`screen`]: it in the game;
//! - [`hooks`]: where all this meets the game;
//! - [`runner`]: what runs us; [`lmb`]: what Larp More Better needs besides;
//! - [`about`]: what the log and the report say of this PC and this run;
//! - [`settings`], [`log`]: `LuciaNylon\LuciaNylon.ini` and `LuciaNylon.log`.

pub mod about;
pub mod control;
pub mod fit;
pub mod hooks;
pub mod hotkey;
pub mod ini;
pub mod laces;
pub mod live;
pub mod lmb;
pub mod log;
pub mod menu;
pub mod mesh;
pub mod nylon;
pub mod programs;
pub mod runner;
pub mod screen;
pub mod settings;
pub mod smoothing;
pub mod textures;

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use control::Control;
use settings::Fix;
use hooks::{copies, device, title};
use runner::Layout;
use textures::{Garment, KNOWN, Kind, Seen, Texture};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D12::ID3D12CommandQueue;

/// The mod's name, in the log.
pub const NAME: &str = "Lucia Nylon";
/// Its version: the one place the log, the menu, the report and the installer
/// have it from.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The keys the log named last.
static KEYS_SAID: Mutex<Option<[Option<hotkey::Hotkey>; 2]>> = Mutex::new(None);
/// The DLL's name before its first release.
const EARLIER: &str = "harisnya.dll";
/// Tells the installer which version a DLL is.
#[used]
static MARK: &[u8] = concat!("LUCIA-NYLON-VERSION:", env!("CARGO_PKG_VERSION"), ";").as_bytes();

const DLL: &str = "d3d12_xs.dll";
const CREATE_DEVICE: &str = "D3D12XboxCreateDevice";

/// The runner's name for the Status card, if it is not VODKA.
static UNDER: OnceLock<String> = OnceLock::new();
/// What the log says of this run at its start, for the report.
static FACTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static SEEN: OnceLock<Seen> = OnceLock::new();
/// The time spent on levels on their way, in µs.
static WRITING: AtomicU64 = AtomicU64::new(0);

#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    use windows::Win32::System::LibraryLoader::*;
    use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module; it stays loaded, as its hooks lead here.
        unsafe {
            let _ = DisableThreadLibraryCalls(module);
            let mut held = HMODULE::default();
            let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN;
            let _ = GetModuleHandleExW(how, windows::core::PCWSTR(module.0 as *const u16), &mut held);
        }
        hooks::guarded("the start", || start(module));
    }
    // (Always loaded: a mod that fails is one that does nothing.)
    1
}

/// Under the loader's lock: only what has to be done ahead of the title.
#[cfg_attr(test, allow(dead_code))]
fn start(module: HMODULE) -> Option<()> {
    let dir = hooks::memory::module_path(module)?.parent()?.join("LuciaNylon");
    let _ = std::fs::create_dir_all(&dir);
    log::open(&dir);
    let runner = runner::Runner::read();
    let keys = settings::keys(&dir);
    say!("{NAME} {VERSION} in {runner}; keys: {}", hotkey::both(keys[0], keys[1]));
    KEYS_SAID.lock().unwrap_or_else(|e| e.into_inner()).replace(keys);
    fact(format!("runner: {} {}, layout: {}", about::exe(), runner.version, runner.layout));
    if let Some(mods) = dir.parent() {
        fact(format!("mods folder: {}", about::mods(mods)));
    }
    if runner.texmod {
        say!("this runner has texmod built in (texmod.ini): this mod does nothing, so that there are never two nylons");
        return None;
    }
    // (It is the earlier version of this mod. It knows nothing of this one, so
    // this one steps aside.)
    if let Some(at) = title::beside(module, EARLIER) {
        say!("{EARLIER} is there too ({at}): only one of the two may work, so {NAME} steps aside and does NOTHING in this run. Move {EARLIER} out of the mods folder to use {NAME}");
        return None;
    }
    if let Some(l) = &runner.lmb {
        let _ = UNDER.set(format!("Larp More Better {}", l.version));
        let ready = lmb::start(l, settings::parts(&dir));
        std::thread::Builder::new().name("LuciaNylon".into()).spawn(move || hooks::guarded("the mod's thread", || run(dir, Some(ready), None, false))).ok()?;
        return Some(());
    }
    if let Err(e) = title::watch() {
        say!("ERROR {e}: the mod is off");
        return None;
    }
    if runner.layout == Layout::LmbOld {
        let _ = UNDER.set(format!("Larp More Better {}", runner.version));
        lmb::start_old(runner.exe);
    }
    // VODKA maps the game after its mods, LMB in its old layout before them:
    // what is in memory now decides.
    let found = title::mapped_now(DLL, CREATE_DEVICE).and_then(|(base, slot, bound)| {
        let Some(real) = bound else {
            say!("title: mapped before the mods, but not bound yet");
            title::look_at(base);
            return None;
        };
        match device::install(slot.at, real, [programs::ours, programs::ours_mesh]) {
            Ok(opened) => {
                // (The runner loads the mods on this very thread: it is not
                // writing now.)
                let closed = opened.close();
                say!("title: mapped and bound before the mods; its import (slot +{:#x}, it held {}) leads to us", slot.at - base, hooks::memory::place(real));
                say_closed(base, slot, closed);
            }
            Err(e) => say!("ERROR {e}: the game stays as it is"),
        }
        Some(slot)
    });
    let vodka = runner.layout != Layout::LmbOld;
    match copies::keep_on_cpu() {
        Some(was) if was.trim() != "0" => say!("LARP_GPU_DETILE was {was:?}: 0 for this run, the textures must pass the CPU"),
        _ => say!("LARP_GPU_DETILE=0 for this run: the textures must pass the CPU"),
    }
    std::thread::Builder::new().name("LuciaNylon".into()).spawn(move || hooks::guarded("the mod's thread", || run(dir, None, found, vodka))).ok()?;
    Some(())
}

fn wants(side: u32, format: i32) -> bool {
    Kind::of(format).is_some_and(|kind| KNOWN.iter().any(|k| k.side == side && k.kind == kind))
}

/// Says something of this run, and keeps it for the report.
fn fact(text: String) {
    say!("{text}");
    FACTS.lock().unwrap_or_else(|e| e.into_inner()).push(text);
}

/// What can be told of a level that could not be read: whose size it has.
fn unwritable(side: u32, format: i32) {
    let Some(kind) = Kind::of(format) else { return };
    for k in KNOWN.iter().filter(|k| k.side == side && k.kind == kind) {
        live::note(k.texture, live::Why::NotWritable, side);
    }
}

/// A level on its way to the card.
fn look(level: &copies::Level) {
    let (Some(seen), Some(kind)) = (SEEN.get(), Kind::of(level.format)) else { return };
    let began = Instant::now();
    // SAFETY: the footprint of a copy the runner records: its rows are there.
    let (i, own) = match unsafe { textures::search(KNOWN, level.at, level.pitch, level.side, kind) } {
        Ok(found) => found,
        Err(near) => {
            // (A small one may begin like many.)
            match near.map(|i| &KNOWN[i]).filter(|k| k.side > 16) {
                Some(k) => live::note(k.texture, live::Why::Altered, k.side),
                None => live::strange(&level.to, level.side),
            }
            return;
        }
    };
    let k = &KNOWN[i];
    let refused = &live::COUNTS[k.texture as usize].refused;
    let to = windows::core::Interface::as_raw(level.to.texture) as usize;
    if !seen.admits(to, k) {
        live::COUNTS[k.texture as usize].alike.fetch_add(1, Relaxed);
        return;
    }
    // Without our code in the programs these maps would show as a solid leg.
    if programs::PATCHED.load(Relaxed) == 0 {
        live::note(k.texture, live::Why::NoProgram, k.side);
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            say!("WARN  {:?} came, but no program has our code: the game's own textures stay", k.texture);
        }
        return;
    }
    let Some(textures) = live::now(k.texture.garment()) else { return };
    // SAFETY: as above, and the memory is mapped for writing.
    if unsafe { textures.write(i, &own, level.at, level.pitch) } {
        textures::keep(i, own);
        live::arrived(&level.to, i, textures.key(k.texture));
    } else {
        refused.fetch_add(1, Relaxed);
        live::note(k.texture, live::Why::NotMade, k.side);
    }
    WRITING.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
}

fn sent(lists: &[usize], queue: &ID3D12CommandQueue) {
    live::sent(lists, queue);
    mesh::sent(lists, queue);
}

fn lost(then: &dyn Fn()) {
    mesh::lost(&|| live::lost(then));
}

/// The title's import: its image and slot.
static IMPORT: OnceLock<(usize, title::Slot)> = OnceLock::new();

/// Says how the page of the title's import was left.
fn say_closed(base: usize, slot: title::Slot, closed: Result<hooks::memory::Region, String>) {
    let _ = IMPORT.set((base, slot));
    if let Err(e) = closed {
        say!("WARN  title: the import slot: {e}");
    }
    match title::section(base, slot.at) {
        Some((true, text)) => say!("title: its imports' section is {text}, as other mods expect it"),
        Some((false, text)) => say!("WARN  title: its imports' section is {text}: a mod that filters the controller may not find its way"),
        None => say!("WARN  title: its imports' section is not known"),
    }
}

/// `ready`: under LMB, what is set up already. `found`: the title's import, if
/// it was there before us.
fn run(dir: PathBuf, ready: Option<lmb::Ready>, found: Option<title::Slot>, vodka: bool) -> Option<()> {
    let began = Instant::now();
    let parts = ready.map_or(lmb::Parts::default(), |r| r.parts);
    // The pipelines first: the slot is there before the title runs. (The
    // copies' detour needs a device of its own, which takes a while.)
    let wait = || std::thread::Builder::new().name("LuciaNylon title".into()).spawn(move || {
        hooks::guarded("the title's import", || {
            // (Thousands of pipelines may be prepared before the title is mapped.)
            let found = title::wait(DLL, CREATE_DEVICE, Duration::from_secs(1800));
            let set = found.and_then(|(base, slot, real)| {
                say!("title: bound to {}", hooks::memory::place(real));
                device::install(slot.at, real, [programs::ours, programs::ours_mesh]).map(|opened| (base, slot, opened)).map_err(String::from)
            });
            match set {
                Ok((base, slot, opened)) => {
                    device::close_later(opened.or(title::read_only(base, slot.at)), move |closed| say_closed(base, slot, closed));
                    say!("title: its import leads to us, {} ms after the mods", began.elapsed().as_millis());
                    Some(slot)
                }
                Err(e) => {
                    say!("ERROR {e}: the game stays as it is");
                    None
                }
            }
        })
    });
    let slot = if ready.is_none() && found.is_none() { Some(wait().ok()) } else { None };
    let mut file = settings::File::new(&dir);
    let mut control = Control::new(file.load(), laces::Laces::new(&dir));
    let names: Vec<&str> = control.settings.profiles.iter().map(|(n, _)| n.as_str()).collect();
    say!("profiles: {}", names.join(", "));
    let _ = SEEN.set(Seen::default());
    let mut shown = Garment::ALL.map(|g| control.shown(g));
    for g in Garment::ALL {
        live::show(g, shown[g as usize].clone());
        say_look(&mut control, g, "starts with");
    }
    let mut fit = control.shape();
    mesh::show(fit);
    let calls = copies::Calls { wants, level: look, unwritable, moved: live::moved, rests: live::rests, sent, lost, wants_region: mesh::wants, region: mesh::region };
    // (Under LMB the window comes a second after the mods, and the copies' detour
    // may take longer than that.)
    let early = (ready.is_some() || found.is_some() || !vodka).then(|| screen::Screen::new(parts.menu));
    match parts.textures.then(|| copies::install(calls)) {
        None => {}
        Some(Ok((at, more))) => {
            say!("copies: detour set at {at}, {} ms after the mods", began.elapsed().as_millis());
            if let Err(e) = more {
                say!("WARN  copies: {e}: a change in game shows only on textures that are loaded after it");
            }
        }
        Some(Err(e)) => say!("ERROR copies: {e}: no texture will be changed, the nylon will not show"),
    }
    let mut screen = early.unwrap_or_else(|| screen::Screen::new(true));
    if let Some(nits) = paper_white(vodka) {
        hooks::present::set_paper(nits);
    }
    let _ = std::thread::Builder::new().name("LuciaNylon textures".into()).spawn(textures_thread);
    // (The slot comes later; the menu's and the key's turn does not wait for it.)
    let mut slot = match slot {
        Some(waits) => Some(waits?),
        None => None,
    };
    let mut report = ready.map(|r| Report::new(r.slot)).or_else(|| found.map(|slot| Report::new(Some(slot))));
    fact(format!("graphics card: {}", about::cards()));
    let mut key = hooks::keys::Key::default();
    let mut said = (shown.clone(), fit);
    let mut smoothed = String::new();
    let (mut looked, mut kept) = (Instant::now(), Instant::now());
    for tick in 0u64.. {
        screen.turn(&mut control, &mut file, health);
        if looked.elapsed() > Duration::from_secs(2) {
            looked = Instant::now();
            hooks::watch::check();
        }
        if kept.elapsed() > Duration::from_secs(1) {
            kept = Instant::now();
            copies::keep_submissions();
        }
        let keys = [control.settings.menu, control.settings.key];
        if KEYS_SAID.lock().unwrap_or_else(|e| e.into_inner()).replace(keys) != Some(keys) {
            say!("keys: {}", hotkey::both(keys[0], keys[1]));
        }
        if slot.as_ref().is_some_and(|s| s.is_finished())
            && let Some(Ok(Some(found))) = slot.take().map(|s| s.join())
        {
            report = Some(Report::new(Some(found)));
        }
        let mut why = None;
        // (Its state is followed with the menu open too, but it does nothing.)
        if key.pressed(control.settings.key, control.settings.menu) && !screen.has_keys() {
            let on = live::sweep();
            control.next(control::meant(on));
            why = Some(match on {
                [true, false] => "key, only the combfix is on the card",
                [false, true] => "key, only the fishnet is on the card",
                [true, true] => "key, both garments are on the card",
                [false, false] => "key, neither garment is on the card yet",
            });
        } else if tick % 32 == 0
            && let Some(settings) = file.again()
        {
            control.reload(settings);
            why = Some("LuciaNylon.ini saved");
        }
        if control.auto.see(hooks::present::size(), Instant::now()) && control.smoothing() == smoothing::Smoothing::Auto {
            why = why.or(Some("size of the picture"));
        }
        let smooth = smoothing_line(&control);
        if smooth != smoothed && !screen.dragging() {
            say!("{smooth}");
            smoothed = smooth;
        }
        if why.is_some() || screen.has_keys() {
            for g in Garment::ALL {
                let new = control.shown(g);
                if new != shown[g as usize] {
                    shown[g as usize] = new.clone();
                    PENDING.lock().unwrap_or_else(|e| e.into_inner())[g as usize] = Some(new);
                }
            }
            let shape = control.shape();
            if shape != fit {
                fit = shape;
                mesh::show(fit);
            }
            if why.is_some() {
                screen.changed();
            }
        }
        // (While a slider moves nothing is said.)
        if !screen.dragging() {
            for g in Garment::ALL {
                let refitted = g == Garment::Combfix && said.1 != fit;
                if said.0[g as usize] != shown[g as usize] || refitted {
                    said.0[g as usize] = shown[g as usize].clone();
                    if refitted {
                        said.1 = fit;
                    }
                    say_look(&mut control, g, &format!("({}) now has", why.unwrap_or("menu")));
                }
            }
        }
        if let Some(report) = &mut report {
            report.tick();
        }
    }
    None
}

/// What each garment is to be shown with next.
static PENDING: Mutex<[Option<textures::Shown>; 2]> = Mutex::new([None, None]);

/// Brings the textures on the card to what is wanted: the latest only, and
/// with a pause between two, so that dragging a slider stays smooth.
fn textures_thread() {
    const PAUSE: Duration = Duration::from_millis(50);
    let (mut work, mut last) = (live::Work::default(), None::<Instant>);
    let mut meshes = Vec::new();
    for tick in 0u64.. {
        std::thread::sleep(Duration::from_millis(15));
        hooks::guarded("the textures on the card", || {
            if last.is_none_or(|t| t.elapsed() >= PAUSE) {
                let new = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()));
                for (g, shown) in Garment::ALL.into_iter().zip(new) {
                    if let Some(shown) = shown {
                        live::show(g, shown);
                        last = Some(Instant::now());
                    }
                }
            }
            if tick % 16 == 0 {
                live::sweep();
            }
            live::turn(&mut work);
            Some(())
        });
        hooks::guarded("the mesh on the card", || {
            if tick % 16 == 0 {
                mesh::sweep();
            }
            // (A slider moves it many times a second.)
            if tick % 3 == 0 {
                mesh::turn(&mut meshes);
            }
            Some(())
        });
    }
}

/// The runner's `hdr_paper_white`: how bright its own menus are with HDR.
fn paper_white(vodka: bool) -> Option<f32> {
    let nits = |s: &str| s.trim().parse::<f32>().ok().filter(|n| n.is_finite());
    if let Some(n) = std::env::var("LARP_HDR_PAPER_WHITE").ok().as_deref().and_then(nits) {
        return Some(n);
    }
    if !vodka {
        return None;
    }
    let dirs = std::fs::read_dir(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Vodka").join("data")).ok()?;
    let texts = dirs.flatten().filter_map(|d| std::fs::read_to_string(d.path().join("settings.ini")).ok());
    let line = |t: String| t.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == "hdr_paper_white").and_then(|(_, v)| nits(v)));
    texts.filter_map(line).next()
}

/// The picture's size and what smoothing does.
fn smoothing_line(control: &Control) -> String {
    let size = control.auto.size().map_or(String::new(), |(w, h)| format!("Picture {w}x{h}. "));
    format!("{size}{}", control.smoothing_line())
}

/// The Status card's lines.
fn health(control: &Control) -> menu::Health {
    let patched = programs::PATCHED.load(Relaxed);
    let worn: Vec<Garment> = Garment::ALL
        .into_iter()
        .filter(|g| Texture::ALL.into_iter().any(|t| t.garment() == *g && live::on_card(t).0 > 0))
        .collect();
    let original: Vec<Garment> = worn.iter().copied().filter(|g| control.look(*g).is_none()).collect();
    let on: Vec<&str> = worn.iter().map(|g| if *g == Garment::Combfix { "thigh-highs" } else { "tights" }).collect();
    let bad = live::COUNTS.iter().any(|c| c.refused.load(Relaxed) > 0)
        || Texture::ALL.into_iter().any(|t| live::on_card(t).1 > 0);
    let hooks = match patched {
        0 => (false, "Game hooks: no program of the game has the nylon".into()),
        n => (true, format!("Game hooks: fine, {n} programs patched")),
    };
    let mesh = mesh::on_card();
    let why = live::worst().map_or(String::new(), |w| format!(" ({w})"));
    let last = match hooks::watch::worst() {
        Some(conflict) => (false, conflict),
        None => (true, menu_line(control.settings.menu, hooks::watch::lives_with())),
    };
    let textures = match (bad, &on[..]) {
        (false, on) if on.contains(&"thigh-highs") && (mesh::CAME.load(Relaxed) == 0 || mesh.1 > 0) => {
            (false, "Length and top edge fit: mesh not recognised, see LuciaNylon.log".into())
        }
        (true, _) => (false, format!("Textures: some were not changed{why}, see LuciaNylon.log")),
        _ if !original.is_empty() => (true, is_original(&original)),
        (_, []) => (true, "Textures: fine, neither garment is on now".into()),
        (_, on) => (true, format!("Textures: fine, {} on the card", on.join(" and "))),
    };
    menu::Health {
        lines: vec![
            (true, format!("Version {VERSION}{}", UNDER.get().map_or(String::new(), |r| format!(" on {r}")))),
            hooks,
            textures,
            (true, smoothing_line(control)),
            last,
        ],
    }
}

/// Its last line when nothing is wrong. `with`: another overlay that took a
/// place of ours and is handled.
fn menu_line(key: Option<hotkey::Hotkey>, with: Option<String>) -> String {
    let opens = key.map_or(String::new(), |k| format!(", {k} opens it"));
    match with {
        Some(by) => format!("Menu: fine{opens}. {by} is there too, and handled."),
        None => format!("Menu: fine{opens}. A controller still reaches the game."),
    }
}

/// What the Status says if what is worn has the preset *Original*: no nylon is
/// to be seen, and that is as chosen.
fn is_original(worn: &[Garment]) -> String {
    let which = match worn {
        [Garment::Combfix] => "Thigh-highs",
        [Garment::Fishnet] => "Tights",
        _ => "Both garments",
    };
    format!("{which}: Original is the game's own look. For nylon, choose another preset.")
}

fn programs_line() -> String {
    let n = |a: &AtomicU64| a.load(Relaxed);
    format!(
        "programs: {} ours, {} left; mesh programs: {} ours, {} left; pipelines {} by description, {} by stream, {} of them ours, {} of those with a mesh program that shifts ankle and band",
        programs::PATCHED.load(Relaxed),
        programs::REFUSED.load(Relaxed),
        programs::MESHES[0].load(Relaxed),
        programs::MESHES[1].load(Relaxed),
        n(&device::CALLS[0]),
        n(&device::CALLS[1]),
        n(&device::CHANGED),
        n(&device::SHIFTED),
    )
}

/// What *Copy report* puts on the clipboard: no folders, no user's name.
pub fn report(health: &menu::Health) -> String {
    let mut all = vec![format!("{NAME} {VERSION}")];
    all.extend(FACTS.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned());
    all.push(format!("frames: {}", about::frames()));
    all.push(format!("input, ours: {}", hooks::input::state()));
    all.push(format!("input, others: {}", about::input()));
    if let Some((_, text)) = IMPORT.get().and_then(|(base, slot)| title::section(*base, slot.at)) {
        all.push(format!("the game's imports: {text}"));
    }
    if let Some([menu, next]) = *KEYS_SAID.lock().unwrap_or_else(|e| e.into_inner()) {
        all.push(format!("keys: {}", hotkey::both(menu, next)));
    }
    all.push(String::new());
    all.extend(health.lines.iter().skip(1).map(|(fine, text)| format!("[{}] {text}", if *fine { "ok" } else { "!" })));
    all.push(String::new());
    all.push(programs_line());
    all.extend(Garment::ALL.map(garment));
    all.push(format!("not changed: {}", live::unchanged().unwrap_or_else(|| "nothing".into())));
    let hooks = hooks::watch::all();
    all.push(format!("other mods at our hooks: {}", if hooks.is_empty() { "none seen".into() } else { hooks.join("; ") }));
    let faults = log::faults();
    if !faults.is_empty() {
        all.push(String::new());
        all.push("last warnings:".into());
        all.extend(faults);
    }
    about::clean(&all.join("\n"))
}

fn say_look(control: &mut Control, g: Garment, how: &str) {
    let shown = control.shown(g);
    let look = shown.look.map_or("the game's own".into(), |l| l.to_string());
    let follow = if shown.follow { ", the leg follows the lace's colour" } else { "" };
    let mut lace = String::new();
    if g == Garment::Combfix {
        let name = control.band().lace.pattern;
        let relief = match &shown.pattern {
            Some(p) if p.heights.is_some() => format!(", relief {}", shown.relief),
            Some(_) => ", flat".into(),
            None => String::new(),
        };
        let top = match (shown.pattern.as_ref().and_then(|p| p.edge), shown.cut) {
            (Some(at), _) => format!("the pattern's own top edge at {at}"),
            (_, None) => "the game's own top edge".into(),
            (_, Some(c)) => format!("cut {} at {}", if c.arches { "in arches" } else { "straight" }, c.top),
        };
        let fit::Fit { length, height } = control.fit();
        let debug = if control.settings.debug > 0.0 { format!(", debug_shift_mm = {}", control.settings.debug) } else { String::new() };
        lace = format!("; lace {name}{relief}, {top}, drawn in {} mm, let out behind {} mm; ankle fix {} mm, leg fix {} mm, top edge fix {} mm, behind {} mm{debug}: the band is drawn up to {:.1} mm nearer; length {length} cm, band {:.1} cm tall",
            control.fix(Fix::Edge), control.settings.back[1], control.fix(Fix::Ankle), control.fix(Fix::Leg), control.fix(Fix::Top), control.settings.back[0], shown.shifts.band_most(), fit::TALL + height);
    }
    say!("{} {how} {}: {look}{follow}{lace}", g.name(), control.profile(g));
}

/// A garment's part of the log: by texture how many are on the card, how
/// often one was filled, and the finest level that came.
fn garment(g: Garment) -> String {
    let mut parts = Vec::new();
    for t in Texture::ALL.into_iter().filter(|t| t.garment() == g) {
        let c = &live::COUNTS[t as usize];
        let (on, left) = live::on_card(t);
        let mut part = format!(
            "{t:?} {on} on the card, {} filled ({} levels, finest {})",
            c.filled.load(Relaxed),
            c.levels.load(Relaxed),
            c.finest.load(Relaxed)
        );
        let alike = c.alike.load(Relaxed) as usize;
        for (n, what) in [
            (c.refused.load(Relaxed) as usize, "levels could not be made"),
            (alike, "small levels of other textures that look the same, left alone"),
            (left, "cannot be changed in place"),
        ] {
            if n > 0 {
                part.push_str(&format!(", {n} {what}"));
            }
        }
        parts.push(part);
    }
    format!(
        "{}: {}; changed in place {} (the last time in {:.1} ms)",
        g.name(),
        parts.join("; "),
        live::AGAIN[g as usize].load(Relaxed),
        live::AGAIN_TIME[g as usize].load(Relaxed) as f64 / 1000.0
    )
}

/// Says now and then what happened, less and less often.
struct Report {
    /// None: the shader part is off, or was not found.
    slot: Option<title::Slot>,
    began: Instant,
    next: Instant,
    pause: Duration,
    last: [String; 6],
    warned: bool,
    /// The same of LMB's packs.
    warned_packs: bool,
}

impl Report {
    fn new(slot: Option<title::Slot>) -> Report {
        let (began, pause) = (Instant::now(), Duration::from_secs(10));
        Report { slot, began, next: began + pause, pause, last: Default::default(), warned: false, warned_packs: false }
    }

    fn tick(&mut self) {
        if Instant::now() < self.next {
            return;
        }
        self.pause = (self.pause * 5 / 4).min(Duration::from_secs(180));
        self.next = Instant::now() + self.pause;
        let n = |a: &AtomicU64| a.load(Relaxed);
        if let Some(slot) = self.slot.filter(|_| n(&device::DEVICES) == 0) {
            if !device::holds(slot.at) {
                let by = hooks::memory::read_pointer(slot.at).map_or("?".into(), hooks::memory::place);
                say!("WARN  title: the import slot was taken by {by}");
                // (The game shows pictures: it has its device, and not by us.)
                if hooks::watch::FRAMES.load(Relaxed) > 600 {
                    let by = by.split('+').next().unwrap_or_default();
                    hooks::watch::conflict(by, "the game's graphics device", "there is no nylon in this run");
                }
            }
            if self.began.elapsed() > Duration::from_secs(120) && !std::mem::replace(&mut self.warned, true) {
                say!("WARN  title: no device was asked for through the import in 2 minutes: too late, or another way");
            }
        }
        let late = self.began.elapsed() > Duration::from_secs(120);
        if late && lmb::WATCHED.load(Relaxed) && n(&hooks::files::REFUSED) == 0 && !std::mem::replace(&mut self.warned_packs, true) {
            say!("WARN  LMB textures: none of the three packs was asked for in 2 minutes: LMB has them another way, or uses no packs");
        }
        let lines = [programs_line(), garment(Garment::Combfix), garment(Garment::Fishnet), {
            let (on, left) = mesh::on_card();
            format!(
                "mesh of the thigh-highs: {on} on the card, {} came, {left} cannot be changed; changed in place {} (the last time in {:.1} ms)",
                mesh::CAME.load(Relaxed),
                mesh::AGAIN.load(Relaxed),
                mesh::AGAIN_TIME.load(Relaxed) as f64 / 1000.0
            )
        }, live::unchanged().map_or(String::new(), |u| format!("not changed: {u}")), format!("frames: {}", about::frames())];
        for (i, (line, last)) in lines.into_iter().zip(&mut self.last).enumerate() {
            if line == *last || line.is_empty() {
                continue;
            }
            if i == 0 {
                let (looked, unreadable) = (n(&copies::LOOKED), n(&copies::UNREADABLE));
                let ms = [n(&device::SPENT) / 1_000_000, n(&WRITING) / 1000];
                say!("{line} ({} ms over all threads); {looked} levels looked at, {unreadable} not readable, {} ms spent on ours", ms[0], ms[1]);
            } else {
                say!("{line}");
            }
            *last = line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Status, the report, the log's first line and the mark for the
    /// installer have the version from one place.
    #[test]
    fn there_is_one_version() {
        let room = menu::tests::Room::new("version");
        let h = health(&room.control);
        assert_eq!(h.lines[0], (true, format!("Version {VERSION}")));
        let report = report(&h);
        assert!(report.starts_with(&format!("{NAME} {VERSION}\n")), "{report}");
        assert_eq!(MARK, format!("LUCIA-NYLON-VERSION:{VERSION};").as_bytes());
        assert!(report.contains("input, ours: menu closed") && report.contains("input, others: ") && report.contains("this mod]"));
        let own = include_str!("lib.rs").matches(concat!("CARGO_PKG", "_VERSION")).count();
        assert_eq!(own, 2, "the constant and the mark");
    }

    #[test]
    fn the_status_names_the_key_that_is_set() {
        assert_eq!(menu_line(Some(hotkey::MENU), None), "Menu: fine, F1 opens it. A controller still reaches the game.");
        let k = hotkey::Hotkey::parse("Ctrl+F9").unwrap();
        assert_eq!(menu_line(k, Some("RivaTuner (RTSS)".into())), "Menu: fine, Ctrl+F9 opens it. RivaTuner (RTSS) is there too, and handled.");
        assert_eq!(menu_line(None, None), "Menu: fine. A controller still reaches the game.");
    }
}
