//! A runner in small, to try the built DLL as a whole without the game: a
//! window, a swap chain, and the DLL as a mod.
//!
//! `host <LuciaNylon.dll> <folder for the pictures>`, with `menu_key = F24` in
//! `[general]` of the ini beside the DLL. It presses F24, clicks, presses it again, and says what
//! the runner would have seen of that.
//!
//! More words after these:
//! - `old`: a title in small is mapped and bound ahead of the DLL, as Larp More
//!   Better 0.8 does; `new`: after it, as VODKA does. Says who has its import;
//! - `wrapped`: the swap chain is made by way of `MFGUnlocker.dll` beside the
//!   DLL's folder (`wrapper.rs` under that name);
//! - `probed`: another mod makes a helper swap chain once the game's is there,
//!   and puts its own `Present` into the table all share, as VISE does;
//! - `late`: the DLL is loaded only once the game's swap chain is there;
//! - `rivatuner`: `RTSSHooks64.dll` beside the DLL's folder (`overlay.rs` under that name) takes over the
//!   submissions ahead of the DLL;
//! - `twice`: that one again within the factory of `sl.interposer.dll` (`wrapper.rs` too).

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, w};

#[path = "../src/hooks/title/image.rs"]
mod image;

/// The runner's device for the title: a table of methods.
static mut TABLE: [usize; 160] = [0; 160];
static mut DEVICE: usize = 0;

extern "system" fn method() -> i32 {
    0
}

unsafe extern "system" fn create_device(_: usize, _: usize, _: usize, out: *mut usize) -> i32 {
    unsafe {
        TABLE = [method as *const () as usize; 160];
        DEVICE = &raw const TABLE as usize;
        out.write(&raw const DEVICE as usize);
    }
    0
}

/// Maps the title and binds it, as a runner does.
fn title(folder: &std::path::Path) -> *mut usize {
    let file = folder.join("larp-image-0123456789abcdef.dll");
    std::fs::write(&file, image::file("d3d12_xs.dll", "D3D12XboxCreateDevice", 0x5_4000_0000)).unwrap();
    unsafe {
        let base = LoadLibraryW(&HSTRING::from(file.as_os_str())).expect("the title").0 as usize;
        let slot = (base + image::SLOTS + 0x108) as *mut usize;
        image::bind(slot as usize, create_device as *const () as usize);
        slot
    }
}

/// Whether another mod's search for an import of the title's comes through.
fn searched() {
    let base = unsafe { GetModuleHandleW(windows::core::w!("larp-image-0123456789abcdef.dll")) };
    if let Ok(base) = base {
        println!("title: an import searched for in the whole section is {}", if unsafe { image::found_by_name(base.0 as usize, "xmem.dll") } { "found" } else { "NOT FOUND" });
    }
}

fn whose(at: usize) -> String {
    let mut m = HMODULE::default();
    let mut name = [0u16; 512];
    unsafe {
        let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        let _ = GetModuleHandleExW(how, windows::core::PCWSTR(at as *const u16), &mut m);
        let n = GetModuleFileNameW(Some(m), &mut name) as usize;
        String::from_utf16_lossy(&name[..n]).rsplit('\\').next().unwrap_or_default().to_string()
    }
}

/// A factory by way of the DLL at `path`.
unsafe fn wrapped(path: &std::path::Path, factory: IDXGIFactory2) -> IDXGIFactory2 {
    type Upgrade = unsafe extern "C" fn(*mut *mut c_void) -> i32;
    unsafe {
        let dll = LoadLibraryW(&HSTRING::from(path.as_os_str())).expect("the wrapper");
        // (LuciaNylon looks for Streamline every few ms.)
        std::thread::sleep(Duration::from_millis(100));
        let upgrade: Upgrade = std::mem::transmute(GetProcAddress(dll, windows::core::s!("slUpgradeInterface")).unwrap());
        let mut raw = factory.into_raw();
        assert_eq!(upgrade(&mut raw), 0);
        IDXGIFactory2::from_raw(raw)
    }
}

type Probe = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const u32;
static mut PROBED: *const u32 = std::ptr::null();

/// Which of user32's functions a mod could hold input back with are not as Windows has them.
fn hooked(plain: &[[u8; 16]; 8]) -> String {
    let now = heads();
    let on: Vec<&str> = FUNCTIONS.iter().zip(now.iter().zip(plain)).filter(|(_, (a, b))| a != b).map(|(n, _)| *n).collect();
    if on.is_empty() { "no input function is hooked".into() } else { format!("hooked: {}", on.join(", ")) }
}

const FUNCTIONS: [&str; 8] = ["GetForegroundWindow", "SetCursor", "GetAsyncKeyState", "GetRawInputData", "PeekMessageW", "DispatchMessageW", "ClipCursor", "SetCapture"];

fn heads() -> [[u8; 16]; 8] {
    unsafe {
        let user = GetModuleHandleW(w!("user32.dll")).unwrap();
        FUNCTIONS.map(|n| {
            let name = std::ffi::CString::new(n).unwrap();
            let at = GetProcAddress(user, windows::core::PCSTR(name.as_ptr().cast())).unwrap();
            (at as usize as *const [u8; 16]).read()
        })
    }
}

static KEYS: AtomicU32 = AtomicU32::new(0);
static BUTTONS: AtomicU32 = AtomicU32::new(0);
const F24: u16 = 0x87;

extern "system" fn proc(at: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_KEYDOWN => _ = KEYS.fetch_add(1, Relaxed),
        WM_LBUTTONDOWN | WM_LBUTTONUP => _ = BUTTONS.fetch_add(1, Relaxed),
        _ => {}
    }
    unsafe { DefWindowProcW(at, m, w, l) }
}

fn key(up: bool) {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(F24), dwFlags: flags, ..Default::default() };
    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
    unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    unsafe {
        let _ = SetProcessDPIAware();
        let has = |w: &str| args[3..].iter().any(|a| a == w);
        let folder = std::path::Path::new(&args[1]).parent().unwrap().parent().unwrap().to_path_buf();
        let plain = heads();
        if has("rivatuner") {
            let overlay = LoadLibraryW(&HSTRING::from(folder.join("RTSSHooks64.dll").as_os_str())).expect("the overlay");
            let hook: unsafe extern "C" fn(usize) = std::mem::transmute(GetProcAddress(overlay, windows::core::s!("overlay_hook")).unwrap());
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let queue: ID3D12CommandQueue = device.unwrap().CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).unwrap();
            hook(queue.vtable().ExecuteCommandLists as usize);
        }
        let before = has("old").then(|| title(&folder));
        if !has("late") {
            LoadLibraryW(&HSTRING::from(&args[1])).expect("the DLL");
        }
        if let Some(slot) = before {
            println!("title: right after the mods its import leads to {}", whose(slot.read_volatile()));
        }
        let after = has("new").then(|| title(&folder));
        std::thread::sleep(Duration::from_millis(1500));
        if let Some(slot) = before.or(after) {
            println!("title: its import leads to {}", whose(slot.read_volatile()));
            let create: unsafe extern "system" fn(usize, usize, usize, *mut usize) -> i32 = std::mem::transmute(slot.read_volatile());
            let mut device = 0;
            assert_eq!(create(0, 0, 0, &mut device), 0);
            let table = *(device as *const *const usize);
            for i in [10, 11, 57, 62, 67, 86] {
                println!("title: device method {:#x} leads to {}", i * 8, whose(table.add(i).read_volatile()));
            }
        }
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("LuciaNylon host"), ..Default::default() };
        RegisterClassW(&class);
        let (w, h) = (1920u32, 1080u32);
        let window = CreateWindowExW(WS_EX_TOOLWINDOW, class.lpszClassName, w!("LuciaNylon host"), WS_POPUP | WS_VISIBLE, 0, 0, w as i32, h as i32, None, None, None, None).unwrap();
        let _ = SetForegroundWindow(window);

        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).unwrap();
        let mut factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        if has("twice") {
            factory = wrapped(&folder.join("sl.interposer.dll"), factory);
        }
        if has("wrapped") || has("twice") {
            factory = wrapped(&folder.join("MFGUnlocker.dll"), factory);
        }
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            // (What was presented can be read after.)
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            ..Default::default()
        };
        let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&queue, window, &desc, None, None).unwrap().cast().unwrap();
        if has("late") {
            LoadLibraryW(&HSTRING::from(&args[1])).expect("the DLL");
            std::thread::sleep(Duration::from_millis(4000));
        }
        if has("probed") {
            let probe: Probe = std::mem::transmute(GetProcAddress(
                LoadLibraryW(&HSTRING::from(folder.join("vise_core.dll").as_os_str())).expect("the prober"),
                windows::core::s!("probe"),
            ));
            PROBED = probe(factory.as_raw(), queue.as_raw());
        }
        let _ = SetForegroundWindow(window);
        let heap: ID3D12DescriptorHeap =
            device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() }).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let mut value = 0;
        let mut run = |record: &dyn Fn(&ID3D12GraphicsCommandList)| {
            let a: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &a, None).unwrap();
            record(&list);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            value += 1;
            queue.Signal(&fence, value).unwrap();
            while fence.GetCompletedValue() < value {
                std::thread::yield_now();
            }
        };
        let change = |t: &ID3D12Resource, from, to| D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: std::mem::transmute_copy(t),
                    Subresource: 0,
                    StateBefore: from,
                    StateAfter: to,
                }),
            },
            ..Default::default()
        };
        let pitch = (w * 4).next_multiple_of(256);
        let buffer = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: u64::from(pitch * h),
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut back: Option<ID3D12Resource> = None;
        let kind = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        device.CreateCommittedResource(&kind, D3D12_HEAP_FLAG_NONE, &buffer, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back).unwrap();
        let back = back.unwrap();

        // What happens when, in ms.
        type Step = (u64, &'static str);
        let mut steps: Vec<Step> = vec![
            (500, "closed"), (600, "press"), (700, "release"), (1300, "open"), (1400, "click tights"), (1800, "tights"), (1900, "click preset"),
            (2300, "preset"), (2400, "press"), (2500, "release"), (2900, "shut"), (3000, "key"), (5000, "later"), (5200, "end"),
        ];
        if has("rivatuner") {
            // (The DLL measures for some seconds first.)
            steps.insert(steps.len() - 1, (8000, "much later"));
            steps.last_mut().unwrap().0 = 8200;
        }
        steps.reverse();
        let began = Instant::now();
        let (mut frames, mut times) = (0u32, Vec::new());
        let click = |x: i32, y: i32| {
            let l = LPARAM((y << 16 | x) as isize);
            for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] {
                PostMessageW(Some(window), m, WPARAM(1), l).unwrap();
            }
        };
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let i = chain.GetCurrentBackBufferIndex();
            let target: ID3D12Resource = chain.GetBuffer(i).unwrap();
            let view = heap.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(&target, None, view);
            run(&|list| {
                list.ResourceBarrier(&[change(&target, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
                list.ClearRenderTargetView(view, &[0.55, 0.6, 0.62, 1.0], None);
                for k in 0..12 {
                    let r = RECT { left: k * 160, top: 200 + 40 * (k % 4), right: k * 160 + 90, bottom: 900 };
                    list.ClearRenderTargetView(view, &[k as f32 / 12.0, 0.35, 0.3, 1.0], Some(&[r]));
                }
                list.ResourceBarrier(&[change(&target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT)]);
            });
            let t = Instant::now();
            chain.Present(0, DXGI_PRESENT(0)).ok().unwrap();
            times.push(t.elapsed().as_secs_f32() * 1000.0);
            frames += 1;
            let Some(&(at, what)) = steps.last() else { break };
            if began.elapsed().as_millis() < u128::from(at) {
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            steps.pop();
            match what {
                "press" => key(false),
                "release" => key(true),
                "click tights" => click(499, 120),
                "click preset" => click(420, 226),
                "key" => PostMessageW(Some(window), WM_KEYDOWN, WPARAM(0x57), LPARAM(0x0011_0001)).unwrap(),
                "end" => {}
                name => {
                    times.sort_by(f32::total_cmp);
                    println!(
                        "{name}: {frames} frames, a present {:.3} ms, the foreground is {}, keys seen {}, buttons {}, {}",
                        times[times.len() / 2],
                        if GetForegroundWindow() == window { "ours" } else if GetForegroundWindow().0.is_null() { "none" } else { "another" },
                        KEYS.load(Relaxed),
                        BUTTONS.load(Relaxed),
                        hooked(&plain)
                    );
                    times.clear();
                    let from = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::transmute_copy(&target),
                        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                    };
                    let to = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::transmute_copy(&back),
                        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                Offset: 0,
                                Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: w, Height: h, Depth: 1, RowPitch: pitch },
                            },
                        },
                    };
                    run(&|list| {
                        list.ResourceBarrier(&[change(&target, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                        list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                        list.ResourceBarrier(&[change(&target, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT)]);
                    });
                    let mut data: *mut c_void = std::ptr::null_mut();
                    back.Map(0, None, Some(&mut data)).unwrap();
                    let bytes = std::slice::from_raw_parts(data.cast::<u8>(), (pitch * h) as usize);
                    std::fs::write(format!("{}/{name}-{w}x{h}.rgba", args[2]), bytes).unwrap();
                    back.Unmap(0, None);
                }
            }
        }
        if !PROBED.is_null() {
            println!("the other mod's Present was called {} times, for {frames} frames", *PROBED);
        }
        searched();
        println!("at the end: keys seen {}, buttons {}", KEYS.load(Relaxed), BUTTONS.load(Relaxed));
    }
}
