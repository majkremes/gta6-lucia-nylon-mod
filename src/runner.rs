//! What runs us: VODKA by the strings of the exe's own image, Larp More Better
//! (LMB) by the DLLs it brings. An exe that is neither is treated as VODKA.

use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::hooks::memory;

/// LMB's names for its runtime, its older ones too.
const RUNTIMES: [&str; 4] = ["larp_runtime.dll", "larp_runtime_znver5.dll", "native_vi_runtime.dll", "native_vi_runtime_znver5.dll"];
/// And for the DLL the game has its system from.
pub const HALS: [&str; 2] = ["larp_hal.dll", "native_vi_hal.dll"];

/// Larp More Better, and what of it is loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lmb {
    pub version: String,
    /// The game's module is the exe.
    pub exe: usize,
    /// The runtime's name, and where it is.
    pub name: String,
    pub runtime: usize,
    pub hal: String,
}

/// How the runner has the game in memory. For the log: what the hooks do is
/// decided by what is found there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Vodka,
    /// `larp.exe` maps the game itself, and loads the mods after that.
    LmbOld,
    /// The game is the exe.
    LmbNative,
    Unknown,
}

impl std::fmt::Display for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Layout::Vodka => "VODKA",
            Layout::LmbOld => "LMB old (larp.exe maps the game)",
            Layout::LmbNative => "LMB native (the game is the exe)",
            Layout::Unknown => "unknown",
        })
    }
}

/// By the name of the exe, where its image does not say it.
fn layout(native: bool, build: bool, exe: &str) -> Layout {
    let exe = exe.to_ascii_lowercase();
    match () {
        () if native => Layout::LmbNative,
        () if build || exe.starts_with("vodka") => Layout::Vodka,
        () if exe.starts_with("larp") => Layout::LmbOld,
        () => Layout::Unknown,
    }
}

/// The version in the `version.json` beside LMB's older exe.
fn version_of(json: Option<String>) -> String {
    let word = |t: String| Some(t.split_once("\"version\"")?.1.split_once(':')?.1.trim_start().strip_prefix('"')?.split_once('"')?.0.to_string());
    version(json.and_then(word))
}

pub struct Runner {
    /// The exe's image.
    pub exe: usize,
    pub layout: Layout,
    /// LMB's version, or VODKA's build.
    pub version: String,
    path: String,
    /// Its build id (`VODKA-BUILD-ID:...;`), if it has one.
    build: Option<String>,
    /// Whether texmod is built into it.
    pub texmod: bool,
    /// None: VODKA, or an exe that is not known.
    pub lmb: Option<Lmb>,
}

impl std::fmt::Display for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(l) = &self.lmb {
            return write!(f, "{}: Larp More Better {}, runtime {}, HAL {}", self.path, l.version, l.name, l.hal);
        }
        if self.layout == Layout::LmbOld {
            return write!(f, "{}: Larp More Better {}", self.path, self.version);
        }
        write!(f, "{}, build {}", self.path, self.build.as_deref().unwrap_or("unknown"))
    }
}

/// What `bytes` say: the build id, and whether there is texmod.
fn read(bytes: &[u8]) -> (Option<String>, bool) {
    const ID: &[u8] = b"VODKA-BUILD-ID:";
    let id = memchr::memmem::find_iter(bytes, ID).find_map(|at| {
        let rest = &bytes[at + ID.len()..bytes.len().min(at + ID.len() + 100)];
        let id = &rest[..rest.iter().position(|&b| b == b';')?];
        (!id.is_empty() && id.iter().all(u8::is_ascii_graphic)).then(|| String::from_utf8_lossy(id).into_owned())
    });
    (id, memchr::memmem::find(bytes, b"texmod.ini").is_some())
}

/// The image's sections that hold data only: address and length.
fn data_sections(base: usize) -> Option<Vec<(usize, usize)>> {
    let pe = base + memory::read_u32(base + 0x3C)? as usize;
    let head = memory::read(pe, 24)?;
    let (count, optional) = (u16::from_le_bytes([head[6], head[7]]), u16::from_le_bytes([head[20], head[21]]));
    let section = |i: usize| {
        let s = memory::read(pe + 24 + optional as usize + 40 * i, 40)?;
        let field = |at: usize| u32::from_le_bytes([s[at], s[at + 1], s[at + 2], s[at + 3]]);
        // (Neither code nor writable: .rdata.)
        (field(36) & 0xA000_0000 == 0 && field(36) & 0x40 != 0).then(|| (base + field(12) as usize, field(8) as usize))
    };
    Some((0..count as usize).filter_map(section).collect())
}

/// What the image at `base` says.
fn image(base: usize) -> (Option<String>, bool) {
    let (mut build, mut texmod) = (None, false);
    for (at, len) in data_sections(base).unwrap_or_default() {
        let Some(bytes) = memory::read(at, len) else { continue };
        let (id, has) = read(&bytes);
        build = build.or(id);
        texmod |= has;
    }
    (build, texmod)
}

/// LMB by the modules `loaded` knows, unless the exe says it is VODKA: the
/// runtime and the HAL, each by the first of its names.
fn lmb(vodka: bool, loaded: impl Fn(&str) -> Option<usize>) -> Option<(&'static str, usize, &'static str)> {
    let runtime = RUNTIMES.into_iter().find_map(|n| Some((n, loaded(n)?)))?;
    let hal = HALS.into_iter().find(|n| loaded(n).is_some())?;
    (!vodka).then_some((runtime.0, runtime.1, hal))
}

/// The version in LMB's `installed-version.txt`.
fn version(text: Option<String>) -> String {
    let text = text.unwrap_or_default();
    let v = text.trim_start_matches('\u{feff}').trim();
    let plausible = (1..=40).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_graphic());
    if plausible { v.into() } else { "of unknown version".into() }
}

impl Runner {
    pub fn read() -> Runner {
        // SAFETY: the process's own image, never unloaded.
        let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let (build, texmod) = image(module.0 as usize);
        let loaded = |name: &str| {
            // SAFETY: a question by name.
            unsafe { GetModuleHandleW(&windows::core::HSTRING::from(name)) }.ok().map(|m| m.0 as usize)
        };
        let lmb = lmb(build.is_some(), loaded).map(|(name, runtime, hal)| {
            let file = memory::module_path(module).and_then(|p| std::fs::read_to_string(p.with_file_name("installed-version.txt")).ok());
            Lmb { version: version(file), exe: module.0 as usize, name: name.into(), runtime, hal: hal.into() }
        });
        let path = memory::module_path(module);
        let name = path.as_ref().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
        let layout = layout(lmb.is_some(), build.is_some(), &name);
        let version = match (&lmb, layout) {
            (Some(l), _) => l.version.clone(),
            (_, Layout::LmbOld) => version_of(path.as_ref().and_then(|p| std::fs::read_to_string(p.with_file_name("version.json")).ok())),
            _ => build.clone().unwrap_or_else(|| "of unknown version".into()),
        };
        Runner { exe: module.0 as usize, layout, version, path: path.map_or("?".into(), |p| memory::shown(&p)), build, texmod, lmb }
    }
}

#[cfg(test)]
mod tests {
    use super::{lmb, version};

    #[test]
    fn lmb_is_known_by_its_dlls() {
        let with = |vodka, names: &[&str]| lmb(vodka, |n| names.iter().position(|x| *x == n).map(|i| i + 1));
        assert_eq!(with(false, &["larp_runtime.dll", "larp_hal.dll"]), Some(("larp_runtime.dll", 1, "larp_hal.dll")));
        assert_eq!(with(false, &["larp_hal.dll", "larp_runtime_znver5.dll"]), Some(("larp_runtime_znver5.dll", 2, "larp_hal.dll")));
        assert_eq!(with(false, &["native_vi_runtime.dll", "native_vi_hal.dll"]), Some(("native_vi_runtime.dll", 1, "native_vi_hal.dll")));
        // VODKA, an exe not known, and half of an LMB.
        assert_eq!(with(true, &[]), None);
        assert_eq!(with(true, &["larp_runtime.dll", "larp_hal.dll"]), None);
        assert_eq!(with(false, &[]), None);
        assert_eq!(with(false, &["d3d12_xs.dll"]), None);
        assert_eq!(with(false, &["larp_runtime.dll"]), None);
        assert_eq!(with(false, &["larp_hal.dll"]), None);
        // This test's own process has none of it.
        assert_eq!(super::Runner::read().lmb, None);
    }

    #[test]
    fn the_version_is_a_word_or_unknown() {
        assert_eq!(version(Some("\u{feff}0.9.1\r\n".into())), "0.9.1");
        for no in [None, Some(String::new()), Some("two words".into()), Some("x".repeat(41))] {
            assert_eq!(version(no), "of unknown version");
        }
    }

    #[test]
    fn the_layout_is_told_apart() {
        use super::{Layout::*, layout, version_of};
        assert_eq!(layout(true, false, "larp.exe"), LmbNative);
        assert_eq!(layout(false, true, "anything.exe"), Vodka);
        assert_eq!(layout(false, false, "VODKA.exe"), Vodka);
        for exe in ["larp.exe", "larp-znver5.exe", "Larp-alderlake.exe"] {
            assert_eq!(layout(false, false, exe), LmbOld);
        }
        assert_eq!(layout(false, false, "game.exe"), Unknown);
        assert_eq!(version_of(Some("{\n \"version\" : \"0.8.1\", \"min_launcher\": \"0.8.0\"}".into())), "0.8.1");
        for no in [None, Some("{}".into()), Some("{\"version\": 8}".into())] {
            assert_eq!(version_of(no), "of unknown version");
        }
    }

    #[test]
    fn a_runner_says_what_it_is() {
        assert_eq!(super::read(b"xxVODKA-BUILD-ID:VODKA-BUILD-ID:abc-1;yy"), (Some("VODKA-BUILD-ID:abc-1".into()), false));
        assert_eq!(super::read(b"\0VODKA-BUILD-ID:\0..textures_override\0texmod.ini"), (None, true));
    }
}
