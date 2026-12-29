//! A mod in small that wraps the swap chain, for `host.rs`: written from
//! nothing but DXGI's interfaces.
//!
//! `slUpgradeInterface` puts a factory of ours in the place of another; the swap
//! chains it makes are ours too, and pass every call on to the real one.
//!
//! `probe` does it the other way: a helper swap chain shows it the table that
//! all of DXGI's share, and its own `Present` goes in there.
#![allow(non_snake_case)]

use std::arch::naked_asm;
use std::ffi::c_void;

use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, IUnknown, Interface, w};

/// An object that stands for `inner`.
#[repr(C)]
struct Stand {
    table: *const [usize; 48],
    inner: *mut c_void,
    /// The interfaces it answers for.
    ids: &'static [GUID],
}

/// Calls the same method of the inner object, whatever its arguments.
#[unsafe(naked)]
unsafe extern "system" fn pass<const AT: usize>() {
    naked_asm!("mov rcx, [rcx + 8]", "mov rax, [rcx]", "jmp qword ptr [rax + {at}]", at = const AT)
}

macro_rules! passes {
    ($($n:literal)*) => { [$(pass::<{ $n * 8 }> as *const () as usize),*] };
}

fn table() -> [usize; 48] {
    passes!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47)
}

type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
type Create = unsafe extern "system" fn(*mut c_void, usize, usize, usize, usize, usize, *mut *mut c_void) -> i32;

unsafe fn method(object: *mut c_void, i: usize) -> usize {
    unsafe { *(*(object as *const *const usize)).add(i) }
}

unsafe extern "system" fn query(this: *mut Stand, id: *const GUID, out: *mut *mut c_void) -> i32 {
    unsafe {
        let real: Query = std::mem::transmute(method((*this).inner, 0));
        let hr = real((*this).inner, id, out);
        if hr >= 0 && (*this).ids.contains(&*id) {
            *out = this.cast();
        }
        hr
    }
}

fn stand(inner: *mut c_void, ids: &'static [GUID], own: &[(usize, usize)]) -> *mut c_void {
    let mut t = table();
    t[0] = query as *const () as usize;
    for (i, f) in own {
        t[*i] = *f;
    }
    // (For good: this is for a few seconds of a test.)
    Box::into_raw(Box::new(Stand { table: Box::leak(Box::new(t)), inner, ids })).cast()
}

const CHAINS: &[GUID] = &[IDXGISwapChain::IID, IDXGISwapChain1::IID, IDXGISwapChain2::IID, IDXGISwapChain3::IID];
const FACTORIES: &[GUID] = &[IDXGIFactory::IID, IDXGIFactory1::IID, IDXGIFactory2::IID];

unsafe extern "system" fn create(this: *mut Stand, queue: usize, window: usize, desc: usize, full: usize, output: usize, out: *mut *mut c_void) -> i32 {
    unsafe {
        let real: Create = std::mem::transmute(method((*this).inner, 15));
        let hr = real((*this).inner, queue, window, desc, full, output, out);
        if hr >= 0 {
            *out = stand(*out, CHAINS, &[]);
        }
        // (No tail call: a caller of the real one is to be seen as this module.)
        std::hint::black_box(hr)
    }
}

/// Streamline's name for it, so that the DLL can stand for that too.
#[unsafe(no_mangle)]
unsafe extern "C" fn slUpgradeInterface(object: *mut *mut c_void) -> i32 {
    unsafe { *object = stand(*object, FACTORIES, &[(15, create as *const () as usize)]) };
    0
}

static mut PRESENT: usize = 0;
static mut PRESENTS: u32 = 0;

unsafe extern "system" fn present(this: *mut c_void, interval: u32, flags: u32) -> i32 {
    unsafe {
        PRESENTS += 1;
        std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void, u32, u32) -> i32>(PRESENT)(this, interval, flags)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn probe(factory: *mut c_void, queue: *mut c_void) -> *const u32 {
    unsafe {
        let window = CreateWindowExW(Default::default(), w!("STATIC"), w!("probe"), WS_POPUP, 0, 0, 64, 64, None, None, None, None).unwrap();
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: 64,
            Height: 64,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        let factory = IDXGIFactory2::from_raw_borrowed(&factory).unwrap();
        let chain = factory.CreateSwapChainForHwnd(IUnknown::from_raw_borrowed(&queue).unwrap(), window, &desc, None, None).unwrap();
        let slot = (*(chain.as_raw() as *const *mut usize)).add(8);
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut old).unwrap();
        PRESENT = slot.read_volatile();
        slot.write_volatile(present as *const () as usize);
        VirtualProtect(slot.cast(), 8, old, &mut old).unwrap();
        drop(chain);
        let _ = DestroyWindow(window);
        &raw const PRESENTS
    }
}
