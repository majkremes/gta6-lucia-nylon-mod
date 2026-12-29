//! What the log says of this run at its start, and the report for the
//! clipboard: names and numbers, no folders and no user's name.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::core::{HSTRING, Interface};

use crate::hooks::{memory, watch};

/// The DLLs and plugins in the folders the runner loads mods from: `ours`, the
/// one beside the runner, and the one named by the environment.
pub fn mods(ours: &Path) -> String {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("mods")));
    let named = std::env::var_os("LARP_MODS_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    names([Some(ours.to_path_buf()), beside, named].into_iter().flatten())
}

fn names(folders: impl Iterator<Item = PathBuf>) -> String {
    const MOST: usize = 40;
    let mut all: Vec<String> = folders
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| [".dll", ".asi"].iter().any(|e| n.to_ascii_lowercase().ends_with(e)))
        .collect();
    all.sort_by_key(|n| n.to_ascii_lowercase());
    all.dedup_by_key(|n| n.to_ascii_lowercase());
    let more = all.len().saturating_sub(MOST);
    all.truncate(MOST);
    match (all.is_empty(), more) {
        (true, _) => "none seen".into(),
        (_, 0) => all.join(", "),
        (_, n) => format!("{} and {n} more", all.join(", ")),
    }
}

/// A driver's version as its maker writes it, if it is NVIDIA's.
fn driver(version: i64, nvidia: bool) -> String {
    let part = |i: u32| (version >> (16 * i)) & 0xFFFF;
    let whole = format!("{}.{}.{}.{}", part(3), part(2), part(1), part(0));
    let n = (part(1) % 10) * 10000 + part(0);
    if nvidia { format!("{}.{:02} ({whole})", n / 100, n % 100) } else { whole }
}

/// The graphics cards and their drivers.
pub fn cards() -> String {
    // SAFETY: plain questions to DXGI.
    let all = unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return "not known".into() };
        (0..8)
            .map_while(|i| factory.EnumAdapters1(i).ok())
            .filter_map(|a| {
                let desc = a.GetDesc1().ok()?;
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    return None;
                }
                let name = String::from_utf16_lossy(&desc.Description);
                let version = a.CheckInterfaceSupport(&IDXGIDevice::IID).map_or("driver not known".into(), |v| format!("driver {}", driver(v, desc.VendorId == 0x10DE)));
                Some(format!("{} ({version}, {} GB)", name.trim_end_matches('\0').trim(), (desc.DedicatedVideoMemory as f64 / (1u64 << 30) as f64).round()))
            })
            .collect::<Vec<_>>()
    };
    if all.is_empty() { "not known".into() } else { all.join("; ") }
}

/// What makes frames or scales them, by the DLL that does.
const PARTS: [(&str, &str); 12] = [
    ("nvngx_dlssg.dll", "DLSS frame generation"),
    ("sl.dlss_g.dll", "Streamline's DLSS frame generation"),
    ("libxess_fg.dll", "XeSS frame generation"),
    ("amd_fidelityfx_framegeneration_dx12.dll", "FSR frame generation"),
    ("nvngx_dlss.dll", "DLSS"),
    ("nvngx_dlssd.dll", "DLSS Ray Reconstruction"),
    ("libxess.dll", "XeSS"),
    ("amd_fidelityfx_dx12.dll", "FSR"),
    ("amd_fidelityfx_upscaler_dx12.dll", "FSR"),
    ("sl.interposer.dll", "Streamline"),
    ("mfgunlocker.dll", "MFGUnlocker"),
    ("optiscaler.dll", "OptiScaler"),
];
/// Names of Windows' that a mod's DLL may have beside the runner.
const PROXIES: [&str; 8] = ["winmm.dll", "dxgi.dll", "d3d12.dll", "version.dll", "winhttp.dll", "dinput8.dll", "xinput1_4.dll", "nvngx.dll"];
const SWITCHES: [&str; 5] = ["LARP_FRAME_GENERATION", "LARP_FRAME_GENERATOR", "LARP_FG_BACKEND", "LARP_UPSCALER", "LARP_MFG_UNLOCKER"];

fn loaded(name: &str) -> Option<HMODULE> {
    // SAFETY: a question by name.
    unsafe { GetModuleHandleW(&HSTRING::from(name)) }.ok()
}

/// Whether something that generates frames is loaded.
pub fn generates() -> bool {
    PARTS.iter().any(|p| p.1.contains("frame generation") && loaded(p.0).is_some())
}

/// Frame generation and upscaler: what the runner was told, and what is loaded
/// by now. (Loaded is not switched on.)
pub fn frames() -> String {
    let word = |v: &String| (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let told = SWITCHES.iter().filter_map(|n| Some(format!("{n}={}", std::env::var(n).ok().filter(word)?)));
    let there = PARTS.iter().filter(|p| loaded(p.0).is_some()).map(|p| p.1.to_string());
    let proxies = PROXIES.iter().filter(|p| loaded(p).is_some_and(|m| !watch::is_windows(m.0 as usize))).map(|p| format!("{p} (not Windows' own)"));
    let mut told: Vec<String> = told.collect();
    let mut there: Vec<String> = there.chain(proxies).collect();
    there.dedup();
    if told.is_empty() {
        told.push("nothing set".into());
    }
    if there.is_empty() {
        there.push("nothing known".into());
    }
    format!("set: {}; loaded: {}", told.join(", "), there.join(", "))
}

/// What has to do with input, by a part of the file's name.
const INPUT: [&str; 14] =
    ["xinput", "dinput", "gameinput", "sdl2", "sdl3", "vicehook", "vise", "kerosene", "scripthook", "steaminput", "gameoverlayrenderer", "rtsshooks", "hidhide", "ds4windows"];

fn for_input(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    INPUT.iter().any(|p| name.contains(p))
}

/// The loaded modules that have to do with input, in the order they were loaded
/// in, with ours among them, and whose code is at the functions a mod would
/// hook to hold a controller back. (Only looked at.)
pub fn input() -> String {
    let own = memory::module_of(input as *const () as usize);
    let mut all = Vec::new();
    for base in crate::hooks::title::images() {
        let Some(name) = memory::module_name(base) else { continue };
        if base == own {
            all.push(format!("[{name}, this mod]"));
        } else if for_input(&name) {
            all.push(format!("{name}{}", if watch::is_windows(base) { " (Windows' own)" } else { "" }));
        }
        for f in ["XInputGetState", "GetForegroundWindow"] {
            let at = if for_input(&name) && f.starts_with('X') || name.eq_ignore_ascii_case("user32.dll") && f.starts_with('G') { memory::export(base, f) } else { None };
            if let Some(by) = at.and_then(watch::hooked_by) {
                all.push(format!("{by} is at {f} of {name}"));
            }
        }
    }
    all.join(", ")
}

/// `text` with file names in place of paths, and without the user's and the
/// PC's name.
pub fn clean(text: &str) -> String {
    let private: Vec<String> = ["USERNAME", "COMPUTERNAME", "USERDOMAIN"].iter().filter_map(|n| std::env::var(n).ok()).filter(|v| v.len() > 2).collect();
    clean_of(text, &private)
}

fn clean_of(text: &str, private: &[String]) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        let slash = |i: usize| matches!(c.get(i), Some('\\' | '/'));
        let word = i > 0 && c[i - 1].is_alphanumeric();
        let drive = !word && c[i].is_ascii_alphabetic() && c.get(i + 1) == Some(&':') && slash(i + 2);
        let share = !word && c[i] == '\\' && c.get(i + 1) == Some(&'\\');
        let variable = c[i] == '%' && c[i + 1..].iter().position(|x| *x == '%').is_some_and(|n| n > 0 && c[i + 1..i + 1 + n].iter().all(|x| x.is_ascii_alphanumeric() || *x == '_') && slash(i + n + 2));
        if !(drive || share || variable) {
            out.push(c[i]);
            i += 1;
            continue;
        }
        // (A path may have spaces: it ends where none can go on.)
        let from = if drive { i + 2 } else { i };
        let end = (from..c.len()).find(|&k| matches!(c[k], '"' | '\n' | '\r' | ':' | '|' | '<' | '>' | '*' | '?' | ';' | ',' | '(' | ')')).unwrap_or(c.len());
        let path: String = c[i..end].iter().collect();
        out.push_str(path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or_default());
        i = end;
    }
    for p in private {
        while let Some(at) = out.to_lowercase().find(&p.to_lowercase()).filter(|_| out.to_lowercase().len() == out.len()) {
            let end = at + p.to_lowercase().len();
            if !out.is_char_boundary(at) || !out.is_char_boundary(end) {
                break;
            }
            out.replace_range(at..end, "***");
        }
    }
    out
}

/// Puts `text` on the clipboard, by way of the game's window.
pub fn copy(text: &str, window: usize) -> Result<(), String> {
    const UNICODE: u32 = 13;
    let wide: Vec<u16> = text.replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    let said = |e: windows::core::Error| e.message();
    // SAFETY: the memory has room for the text, and is the system's once the
    // clipboard took it.
    unsafe {
        // (Another program may have it open for a moment.)
        let window = Some(HWND(window as *mut _));
        let mut tries = 0;
        while let Err(e) = OpenClipboard(window) {
            tries += 1;
            if tries == 20 {
                return Err(said(e));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let put = || -> windows::core::Result<()> {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, 2 * wide.len())?;
            let to = GlobalLock(memory).cast::<u16>();
            if to.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
            let _ = GlobalUnlock(memory);
            SetClipboardData(UNICODE, Some(HANDLE(memory.0)))?;
            Ok(())
        };
        let done = put();
        let _ = CloseClipboard();
        done.map_err(said)
    }
}

/// The name of the runner's exe, for the report.
pub fn exe() -> String {
    // SAFETY: the process's own image.
    unsafe { GetModuleHandleW(None) }.ok().and_then(|m| memory::module_name(m.0 as usize)).unwrap_or_else(|| "?".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_has_no_folders_and_no_names() {
        let me = ["Jane Doe".to_string(), "DESKTOP-7".into()];
        let of = |t: &str| clean_of(t, &me);
        assert_eq!(of(r"in %USERPROFILE%\AppData\Local\larp\bin\larp.exe: LMB 0.8.1"), "in larp.exe: LMB 0.8.1");
        assert_eq!(of(r"in C:\Program Files\My Games\vodka.exe, build x"), "in vodka.exe, build x");
        assert_eq!(of("a \"D:/one/two/\" b"), "a \"two\" b");
        assert_eq!(of(r"\\server\share\f.dll (x)"), "f.dll (x)");
        assert_eq!(of("by jane doe on Desktop-7"), "by *** on ***");
        for same in ["ratio 1:2, 50% of 3/4", "slot +0x10 (a.dll+0x20): fine", "", "ő: 100% ű%"] {
            assert_eq!(of(same), same);
        }
    }

    #[test]
    fn what_is_there_for_input_is_listed() {
        assert!(["XINPUT1_4.dll", "SDL3.dll", "Kerosene.asi", "ViceHook.dll", "vise_core.dll", "RTSSHooks64.dll"].iter().all(|n| for_input(n)));
        assert!(!["LuciaNylon.dll", "d3d12.dll", "user32.dll"].iter().any(|n| for_input(n)));
        let dll = unsafe { windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::w!("xinput1_4.dll")) }.unwrap();
        let said = input();
        assert!(said.to_lowercase().contains("xinput1_4.dll (windows' own)") && said.contains("this mod]"), "{said}");
        assert!(!said.contains(" is at "), "nobody hooks here: {said}");
        assert!(memory::export(dll.0 as usize, "XInputGetState").is_some() && memory::export(dll.0 as usize, "Nothing").is_none());
    }

    #[test]
    fn a_driver_is_named_as_its_maker_does() {
        let v = 32i64 << 48 | 15 << 16 | 9186;
        assert_eq!(driver(v, true), "591.86 (32.0.15.9186)");
        assert_eq!(driver(v, false), "32.0.15.9186");
    }

    #[test]
    fn mods_are_listed_by_name_alone() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-mods-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("LuciaNylon")).unwrap();
        for f in ["b.ASI", "A.dll", "notes.txt"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        // (The same folder twice, and one that is not there.)
        assert_eq!(names([dir.clone(), dir.clone(), dir.join("none")].into_iter()), "A.dll, b.ASI");
        assert_eq!(names([dir.join("none")].into_iter()), "none seen");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// On a window station of its own, which has its own clipboard: the user's
    /// is not touched.
    #[test]
    #[ignore = "needs a process of its own"]
    fn the_report_gets_to_the_clipboard() {
        use windows::Win32::System::StationsAndDesktops::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;
        unsafe {
            let station = CreateWindowStationW(None, 0, 0x37F, None).unwrap();
            SetProcessWindowStation(station).unwrap();
            let desktop = CreateDesktopW(w!("test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1FF, None).unwrap();
            SetThreadDesktop(desktop).unwrap();
            let window = CreateWindowExW(Default::default(), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            copy("one\ntwo \u{151}", window.0 as usize).unwrap();
            OpenClipboard(Some(window)).unwrap();
            let data = GetClipboardData(13).unwrap();
            let at = GlobalLock(windows::Win32::Foundation::HGLOBAL(data.0)).cast::<u16>();
            assert_eq!(windows::core::PCWSTR(at).to_string().unwrap(), "one\r\ntwo \u{151}");
            CloseClipboard().unwrap();
        }
    }
}
