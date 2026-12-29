//! A title in small, for tests and `examples/layout.rs`: headers, two DLLs
//! imported, and nothing else.

const DESCRIPTOR: usize = 20;
pub const SIZE: usize = 0x3000;
const NAMES: usize = 0x1800;
/// The import slots; that of `symbol` is at + 0x108.
pub const SLOTS: usize = 0x2000;

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

/// As it lies in memory, imports not bound; the directory is at the null
/// descriptor behind the list.
pub fn bytes(dll: &str, symbol: &str) -> Vec<u8> {
    let mut b = vec![0u8; SIZE];
    let mut put = |at: usize, v: &[u8]| put(&mut b, at, v);
    let n = |v: usize| (v as u32).to_le_bytes();
    put(0, b"MZ");
    put(0x3C, &n(0x80));
    put(0x80, b"PE\0\0");
    put(0x80 + 24, &[0x0B, 0x02]);
    put(0x80 + 24 + 56, &n(SIZE));
    put(0x80 + 24 + 120, &n(0x1000 + 2 * DESCRIPTOR));
    put(0x80 + 24 + 124, &n(DESCRIPTOR));
    for (i, name) in ["xmem.dll", dll].iter().enumerate() {
        let (at, text) = (0x1000 + i * DESCRIPTOR, 0x1400 + 0x40 * i);
        put(at, &n(NAMES + 0x100 * i));
        put(at + 12, &n(text));
        put(at + 16, &n(SLOTS + 0x100 * i));
        put(text, name.as_bytes());
        for (k, symbol) in ["Other", symbol].iter().enumerate() {
            let hint = 0x1600 + 0x80 * i + 0x40 * k;
            put(hint + 2, symbol.as_bytes());
            for table in [NAMES, SLOTS] {
                put(table + 0x100 * i + 8 * k, &(hint as u64).to_le_bytes());
            }
        }
    }
    b
}

#[allow(dead_code)] // (the example maps the file)
pub fn image_of(dll: &str, symbol: &str) -> Vec<u64> {
    bytes(dll, symbol).chunks_exact(8).map(|w| u64::from_le_bytes(w.try_into().unwrap())).collect()
}

/// As a file that Windows maps, at `base` if that is free.
pub fn file(dll: &str, symbol: &str, base: u64) -> Vec<u8> {
    let b = bytes(dll, symbol);
    let mut f = vec![0u8; 0x400];
    f.copy_from_slice(&b[..0x400]);
    let (coff, optional, section) = (0x84, 0x98, 0x98 + 0xF0);
    let n = |v: usize| (v as u32).to_le_bytes();
    put(&mut f, coff, &[0x64, 0x86, 1, 0]);
    // (240 bytes of optional header; a DLL that may lie anywhere.)
    put(&mut f, coff + 16, &[0xF0, 0, 0x22, 0x20]);
    put(&mut f, optional + 24, &base.to_le_bytes());
    put(&mut f, optional + 32, &n(0x1000));
    put(&mut f, optional + 36, &n(0x200));
    put(&mut f, optional + 40, &[6, 0]);
    put(&mut f, optional + 48, &[6, 0]);
    put(&mut f, optional + 60, &n(0x400));
    put(&mut f, optional + 68, &[3, 0]);
    for (i, v) in [0x10_0000u64, 0x1000, 0x10_0000, 0x1000].into_iter().enumerate() {
        put(&mut f, optional + 72 + 8 * i, &v.to_le_bytes());
    }
    put(&mut f, optional + 108, &n(16));
    put(&mut f, section, b".rdata");
    for (i, v) in [0x2000, 0x1000, 0x2000, 0x400].into_iter().enumerate() {
        put(&mut f, section + 8 + 4 * i, &n(v));
    }
    put(&mut f, section + 36, &n(0x4000_0040));
    f.extend(&b[0x1000..]);
    f
}

/// How the runner binds: each slot between two changes of its protection.
///
/// # Safety
/// A slot of an image mapped.
#[allow(dead_code)]
pub unsafe fn bind(slot: usize, to: usize) {
    use windows::Win32::System::Memory::*;
    let mut old = PAGE_PROTECTION_FLAGS::default();
    unsafe {
        VirtualProtect(slot as *const _, 8, PAGE_READWRITE, &mut old).unwrap();
        (slot as *mut usize).write_volatile(to);
        VirtualProtect(slot as *const _, 8, old, &mut old).unwrap();
    }
}

/// Another mod's search for an import by the DLL's name, which looks only into
/// sections of data that one question to the system finds readable as a whole:
/// whether it comes upon `name`.
///
/// # Safety
/// An image mapped.
#[allow(dead_code)]
pub unsafe fn found_by_name(base: usize, name: &str) -> bool {
    use windows::Win32::System::Memory::*;
    let word = |at: usize| unsafe { ((base + at) as *const u32).read_unaligned() } as usize;
    let pe = word(0x3C);
    let (count, first) = (word(pe + 6) & 0xFFFF, pe + 24 + (word(pe + 20) & 0xFFFF));
    let name: Vec<u8> = name.bytes().chain([0]).collect();
    (0..count).map(|i| first + 40 * i).any(|s| {
        let (len, at, flags) = (word(s + 8), base + word(s + 12), word(s + 36));
        if flags & 0x2000_0000 != 0 || flags & 0x4000_0000 == 0 {
            return false;
        }
        let mut m = MEMORY_BASIC_INFORMATION::default();
        let n = unsafe { VirtualQuery(Some(at as *const _), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
        if n == 0 || m.State != MEM_COMMIT || m.Protect.0 & (PAGE_NOACCESS.0 | PAGE_GUARD.0) != 0 || at + len > m.BaseAddress as usize + m.RegionSize {
            return false;
        }
        let all = unsafe { std::slice::from_raw_parts(at as *const u8, len) };
        all.windows(name.len()).any(|w| w == name)
    })
}
