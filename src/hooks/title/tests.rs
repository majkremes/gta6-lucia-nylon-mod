use super::*;

#[path = "image.rs"]
mod image;
use image::{SLOTS, file, found_by_name, image_of};

/// An image as the runner's loader leaves it: two DLLs imported, the directory
/// at the null descriptor behind them.
fn image(symbol: &str) -> Vec<u64> {
    image_of("d3d12_xs.dll", symbol)
}

#[test]
fn the_slot_is_found_behind_the_moved_directory() {
    let i = image("D3D12XboxCreateDevice");
    let base = i.as_ptr() as usize;
    let slot = Slot { at: base + SLOTS + 0x108, unbound: 0x1600 + 0x80 + 0x40 };
    assert_eq!(import(base, "D3D12_XS.dll", "D3D12XboxCreateDevice"), Ok(Some(slot)));
    // An image nobody prepared: the directory at the list's start.
    let mut whole = i.clone();
    let at = (0x80 + 24 + 120) / 8;
    let shift = 8 * ((0x80 + 24 + 120) % 8);
    whole[at] = whole[at] & !(0xFFFF_FFFF << shift) | 0x1000 << shift;
    let base = whole.as_ptr() as usize;
    assert_eq!(import(base, "d3d12_xs.dll", "D3D12XboxCreateDevice").unwrap().unwrap().at, base + SLOTS + 0x108);
}

#[test]
fn the_slot_is_found_under_each_name_of_the_dll() {
    use crate::runner::HALS;
    for dll in HALS {
        let i = image_of(dll, "D3D12XboxCreateDevice");
        let base = i.as_ptr() as usize;
        let slot = Slot { at: base + SLOTS + 0x108, unbound: 0x1600 + 0x80 + 0x40 };
        assert_eq!(import_of(base, &HALS, "D3D12XboxCreateDevice"), Ok(Some((dll, slot))));
        assert_eq!(import_of(base, &HALS, "D3D12SomethingElse"), Ok(None));
        // VODKA's name is not one of them, nor theirs VODKA's.
        assert_eq!(import(base, "d3d12_xs.dll", "D3D12XboxCreateDevice"), Ok(None));
    }
    let vodkas = image("D3D12XboxCreateDevice");
    assert_eq!(import_of(vodkas.as_ptr() as usize, &HALS, "D3D12XboxCreateDevice"), Ok(None));
    assert!(import_of(vec![0u64; 64].as_ptr() as usize, &HALS, "x").is_err());
}

#[test]
fn a_missing_or_wrong_import_is_refused() {
    let i = image("D3D12SomethingElse");
    let base = i.as_ptr() as usize;
    assert_eq!(import(base, "d3d12_xs.dll", "D3D12XboxCreateDevice"), Ok(None));
    assert_eq!(import(base, "d3d11_x.dll", "Other"), Ok(None));
    assert!(import(8, "d3d12_xs.dll", "D3D12XboxCreateDevice").is_err());
    assert!(import(vec![0u64; 64].as_ptr() as usize, "d3d12_xs.dll", "x").is_err());
    let mut odd = image("D3D12XboxCreateDevice");
    odd[(0x80 + 24 + 120) / 8] = u64::MAX;
    assert!(import(odd.as_ptr() as usize, "d3d12_xs.dll", "x").is_err());
    // No such image at all: an answer, no wait for ever.
    let e = wait("d3d12_xs.dll", "NoSuchFunction", Duration::from_millis(50)).unwrap_err();
    assert!(e.contains("NoSuchFunction"), "{e}");
}

/// Has Windows map a title of our own, as the runner does with the prepared copy.
struct Mapped(HMODULE, std::path::PathBuf);

impl Mapped {
    fn new(symbol: &str, base: u64) -> Mapped {
        use windows::Win32::System::LibraryLoader::LoadLibraryW;
        let path = std::env::temp_dir().join(format!("larp-image-{symbol}-{}.dll", std::process::id()));
        std::fs::write(&path, file("d3d12_xs.dll", symbol, base)).unwrap();
        Mapped(unsafe { LoadLibraryW(&windows::core::HSTRING::from(path.as_os_str())) }.expect("the image maps"), path)
    }

    /// As the runner binds it.
    fn bind(&self) -> (usize, usize) {
        let at = self.0.0 as usize + SLOTS + 0x108;
        let to = unsafe { GetProcAddress(GetModuleHandleW(w!("kernel32.dll")).unwrap(), s!("Sleep")) }.unwrap() as usize;
        unsafe { image::bind(at, to) };
        (at, to)
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::FreeLibrary(self.0) };
        let _ = std::fs::remove_file(&self.1);
    }
}

/// LMB's old layout: the title is there, and bound, when the mods come.
#[test]
fn a_title_mapped_before_us_is_found_at_once() {
    const NAME: &str = "LuciaTestBefore";
    assert_eq!(mapped_now("d3d12_xs.dll", NAME), None);
    let title = Mapped::new(NAME, 0x5_1000_0000);
    let base = title.0.0 as usize;
    // Mapped, but not bound: it is waited for.
    let (at, slot, bound) = mapped_now("d3d12_xs.dll", NAME).unwrap();
    assert_eq!((at, slot.at, bound), (base, base + SLOTS + 0x108, None));
    look_at(base);
    let waits = std::thread::spawn(|| wait("d3d12_xs.dll", NAME, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!waits.is_finished());
    let (at, to) = title.bind();
    let (found, slot, real) = waits.join().unwrap().unwrap();
    assert_eq!((found, slot.at, real), (base, at, to));
    // Bound already.
    assert_eq!(mapped_now("d3d12_xs.dll", NAME), Some((base, slot, Some(to))));
    // Under the HAL's name it is another layout's.
    assert_eq!(mapped_now("larp_hal.dll", NAME), None);
}

/// VODKA's: nothing is there yet, the system tells of it.
#[test]
fn a_title_mapped_after_us_is_waited_for() {
    const NAME: &str = "LuciaTestAfter";
    watch().unwrap();
    assert_eq!(mapped_now("d3d12_xs.dll", NAME), None);
    let waits = std::thread::spawn(|| wait("d3d12_xs.dll", NAME, Duration::from_secs(5)));
    let title = Mapped::new(NAME, 0x5_2000_0000);
    let (at, to) = title.bind();
    let (base, slot, real) = waits.join().unwrap().unwrap();
    assert_eq!((base, slot.at, real), (title.0.0 as usize, at, to));
}

/// Another mod looks for an import of the title's in the section our slot is
/// in, and gives up if that is not in one piece: our write has to leave no mark.
#[test]
fn the_section_is_in_one_piece_behind_our_write() {
    let title = Mapped::new("LuciaTestPage", 0x5_3000_0000);
    let (at, to) = title.bind();
    let base = title.0.0 as usize;
    assert!(unsafe { found_by_name(base, "xmem.dll") }, "it is found before us");
    memory::put_pointer(at, to + 1).unwrap();
    assert_eq!(memory::read_pointer(at), Some(to + 1));
    assert!(unsafe { found_by_name(base, "xmem.dll") }, "and behind our write");
}

#[test]
fn the_page_gets_its_protection_back() {
    let title = Mapped::new("LuciaTestBack", 0x5_4000_0000);
    let (at, to) = title.bind();
    let base = title.0.0 as usize;
    let was = memory::region(at).unwrap();
    let opened = memory::open_pointer(at, to + 1).unwrap();
    // This is how 1.4.1 left it.
    assert!(!unsafe { found_by_name(base, "xmem.dll") });
    let (whole, text) = section(base, at).unwrap();
    assert!(!whole && text.contains(".rdata NOT in one piece"), "{text}");
    assert_eq!(opened.close(), Ok(was));
    assert!(unsafe { found_by_name(base, "xmem.dll") });
    assert_eq!(section(base, at).unwrap(), (true, ".rdata in one piece, protection 0x2".into()));

    // A neighbour somebody else left open: it is told, and not touched.
    let opened = memory::open_pointer(at, to).unwrap();
    let mut old = Default::default();
    unsafe { windows::Win32::System::Memory::VirtualProtect((at - 0x1000) as *const _, 8, windows::Win32::System::Memory::PAGE_READWRITE, &mut old) }.unwrap();
    assert!(opened.close().unwrap_err().contains("not in one piece"));
    assert!(!section(base, at).unwrap().0);
    // One that was writable before us stays so.
    let there = at - 0x1000;
    memory::put_pointer(there & !7, 0).unwrap();
    assert_eq!(memory::region(there).unwrap().protection, windows::Win32::System::Memory::PAGE_READWRITE);
}

/// VODKA binds the other imports of the same page while we write ours, however
/// slowly: nobody crashes, and every value stays. The page is closed as the
/// title calls, behind all that.
#[test]
fn the_runner_binds_on_while_we_write() {
    let title = Mapped::new("LuciaTestBusy", 0x5_5000_0000);
    let (at, to) = title.bind();
    let base = title.0.0 as usize;
    for round in 0..5usize {
        let binds = std::thread::spawn(move || {
            for n in 0..20_000usize {
                // (Behind the names and slots the image has.)
                unsafe { image::bind(base + SLOTS + 0x400 + 8 * (n % 256), n) };
            }
        });
        std::thread::sleep(Duration::from_millis(1));
        let opened = memory::open_pointer(at, to + round).unwrap();
        binds.join().unwrap();
        assert_eq!(memory::read_pointer(at), Some(to + round));
        opened.or(read_only(base, at)).close().unwrap();
        assert!(unsafe { found_by_name(base, "xmem.dll") });
        for k in 0..256 {
            assert_eq!(memory::read_pointer(base + SLOTS + 0x400 + 8 * k).map(|n| n % 256), Some(k));
        }
    }
}

/// The runner stands still in the middle of its write as ours comes.
#[test]
fn a_page_open_for_the_runners_write_is_closed_too() {
    use windows::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    let title = Mapped::new("LuciaTestStill", 0x5_6000_0000);
    let (at, to) = title.bind();
    let base = title.0.0 as usize;
    let (mut old, mut ignored) = Default::default();
    unsafe { VirtualProtect(at as *const _, 8, PAGE_READWRITE, &mut old) }.unwrap();
    let opened = memory::open_pointer(at, to).unwrap();
    unsafe { ((at + 0x100) as *mut usize).write_volatile(7) };
    unsafe { VirtualProtect(at as *const _, 8, old, &mut ignored) }.unwrap();
    opened.or(read_only(base, at)).close().unwrap();
    assert!(unsafe { found_by_name(base, "xmem.dll") });
    // It came behind us, and left it as it found it.
    unsafe { VirtualProtect(at as *const _, 8, PAGE_READWRITE, &mut old) }.unwrap();
    opened.or(read_only(base, at)).close().unwrap();
    assert!(unsafe { found_by_name(base, "xmem.dll") });
}

/// The title's own image as the runner prepared it; mapped only, nothing of it runs.
#[test]
#[ignore = "needs LUCIA_NYLON_TITLE: the runner's prepared copy of the game"]
fn the_titles_own_section() {
    use windows::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};
    let path = std::env::var_os("LUCIA_NYLON_TITLE").unwrap();
    let base = unsafe { LoadLibraryExW(&windows::core::HSTRING::from(path), None, DONT_RESOLVE_DLL_REFERENCES) }.unwrap().0 as usize;
    let slot = import(base, "d3d12_xs.dll", "D3D12XboxCreateDevice").unwrap().unwrap();
    println!("slot +{:#x}; {:?}", slot.at - base, memory::region(slot.at));
    unsafe { image::bind(slot.at, 0x1234) };
    println!("before us: {:?}", section(base, slot.at));
    assert!(unsafe { found_by_name(base, "GameInput.dll") }, "found before us");
    let opened = memory::open_pointer(slot.at, 0x5678).unwrap();
    println!("left open: {:?}", section(base, slot.at));
    assert!(!unsafe { found_by_name(base, "GameInput.dll") }, "not found as 1.4.1 left it");
    opened.close().unwrap();
    println!("closed: {:?}", section(base, slot.at));
    assert!(unsafe { found_by_name(base, "GameInput.dll") });
}
