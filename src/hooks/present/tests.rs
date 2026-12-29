//! With a window and a swap chain of our own, as the runner makes them.
//! `LUCIA_NYLON_DEBUG_LAYER=1`: D3D12's debug layer has to find nothing.

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;

use super::*;

/// What the debug layer found.
pub(crate) fn errors(device: &ID3D12Device) -> Vec<String> {
    let Ok(q) = device.cast::<ID3D12InfoQueue>() else { return Vec::new() };
    let mut all = Vec::new();
    unsafe {
        for i in 0..q.GetNumStoredMessages() {
            let mut len = 0;
            let _ = q.GetMessage(i, None, &mut len);
            let mut buffer = vec![0u64; len.div_ceil(8)];
            let m = buffer.as_mut_ptr().cast::<D3D12_MESSAGE>();
            if q.GetMessage(i, Some(m), &mut len).is_ok() && (*m).Severity.0 <= D3D12_MESSAGE_SEVERITY_WARNING.0 {
                all.push(std::ffi::CStr::from_ptr((*m).pDescription.cast()).to_string_lossy().into_owned());
            }
        }
    }
    all
}

#[test]
#[ignore = "needs a desktop and a D3D12 adapter"]
fn the_menu_goes_into_what_is_presented() {
    callers::AS_GAME.set(true);
    let checked = std::env::var("LUCIA_NYLON_DEBUG_LAYER").is_ok_and(|v| v == "1");
    unsafe {
        if checked {
            let mut debug: Option<ID3D12Debug> = None;
            D3D12GetDebugInterface(&mut debug).expect("the debug layer (Windows' Graphics Tools)");
            debug.unwrap().EnableDebugLayer();
        }
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).unwrap();
        let style = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(style, w!("STATIC"), w!("LuciaNylon test"), WS_POPUP, 0, 0, 1280, 720, None, None, None, None).unwrap();
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);

        install().unwrap();
        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        for (round, format) in [(0, DXGI_FORMAT_R8G8B8A8_UNORM), (1, DXGI_FORMAT_R10G10B10A2_UNORM)] {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: 1280,
                Height: 720,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&queue, window, &desc, None, None).unwrap().cast().unwrap();
            assert_eq!(size(), Some((1280, 720)));
            assert_eq!(WINDOW.load(Relaxed), window.0 as usize);
            if round == 1 {
                chain.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020).unwrap();
                assert_eq!(light(format, lock(&STATE).space), Light::Hdr10(150.0));
            }
            // Closed: nothing is drawn.
            let before = DRAWN.load(Relaxed);
            chain.Present(0, DXGI_PRESENT(0)).ok().unwrap();
            assert_eq!(DRAWN.load(Relaxed), before);
            assert!(since() < 1000);

            for (w, h) in [(1280, 720), (1920, 1080), (800, 600)] {
                // (As a game has to: the card is done before the buffers go.)
                wait(&queue);
                // (This fails if anybody still has a buffer.)
                chain.ResizeBuffers(3, w, h, format, DXGI_SWAP_CHAIN_FLAG(0)).unwrap();
                assert_eq!(size(), Some((w, h)));
                let s = crate::menu::scale(w, h);
                let (pw, ph) = ((640.0 * s) as usize, (1000.0 * s) as usize);
                *lock(&PICTURE) = Picture { width: pw, height: ph, at: (10, 10), scale: s, px: vec![[40, 50, 60, 200]; pw * ph], fresh: 0..ph };
                show(true);
                let before = DRAWN.load(Relaxed);
                for _ in 0..30 {
                    chain.Present(0, DXGI_PRESENT(0)).ok().unwrap();
                }
                // (A test of the window is no picture.)
                let _ = chain.Present(0, DXGI_PRESENT_TEST);
                assert_eq!(DRAWN.load(Relaxed) - before, 30);
                show(false);
                assert!(!failed());
            }
            rest();
            assert!(lock(&STATE).glass.is_none());
            // The chain is not held: the window can have another.
            drop(chain);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            while fence.GetCompletedValue() < 1 {
                std::thread::yield_now();
            }
        }
        let _ = DestroyWindow(window);
        let found = errors(&device);
        assert!(found.is_empty(), "{found:#?}");
        println!("debug layer: {}", if checked { "nothing found" } else { "off" });
    }
}

fn wait(queue: &ID3D12CommandQueue) {
    unsafe {
        let mut device: Option<ID3D12Device> = None;
        queue.GetDevice(&mut device).unwrap();
        let fence: ID3D12Fence = device.unwrap().CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        queue.Signal(&fence, 1).unwrap();
        while fence.GetCompletedValue() < 1 {
            std::thread::yield_now();
        }
    }
}

/// No call here is the runner's: as with a mod between it and DXGI. (To be run
/// by itself: another test's swap chain is the runner's.)
#[test]
#[ignore = "needs a desktop and a D3D12 adapter, and a process of its own"]
fn anothers_chain_is_the_games_by_its_window_and_pictures() {
    unsafe {
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).unwrap();
        let window = |style, w, h, seen: bool| {
            let at = CreateWindowExW(style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!("LuciaNylon test"), WS_POPUP, 0, 0, w, h, None, None, None, None).unwrap();
            if seen {
                let _ = ShowWindow(at, SW_SHOWNOACTIVATE);
            }
            at
        };
        install().unwrap();
        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let chain = |at: HWND| -> IDXGISwapChain3 {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: 640,
                Height: 360,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            factory.CreateSwapChainForHwnd(&queue, at, &desc, None, None).unwrap().cast().unwrap()
        };
        let present = |c: &IDXGISwapChain3, n: u32| (0..n).for_each(|_| c.Present(0, DXGI_PRESENT(0)).ok().unwrap());
        let game = || WINDOW.load(Relaxed);

        // Helpers: one never shown, a tiny one, a picture laid over others.
        for (style, w, h, seen) in [(Default::default(), 640, 360, false), (Default::default(), 100, 100, true), (WS_EX_LAYERED | WS_EX_TRANSPARENT, 640, 360, true)] {
            let at = window(style, w, h, seen);
            let c = chain(at);
            present(&c, 50);
            assert_eq!((game(), size()), (0, None));
            wait(&queue);
            drop(c);
            let _ = DestroyWindow(at);
        }
        assert!(seen().contains("none of them presents"), "{}", seen());

        // The chain within a wrapper gives way to the wrapper: by itself it is
        // taken after a while.
        let at = window(Default::default(), 640, 360, true);
        WITHIN.set(1);
        let c = chain(at);
        WITHIN.set(0);
        present(&c, 29);
        assert_eq!(game(), 0);
        present(&c, 1);
        assert_eq!(game(), at.0 as usize);
        wait(&queue);
        drop(c);

        // One whose making was not seen: known by its pictures, and drawn with
        // the queue that this thread submits to.
        std::thread::sleep(Duration::from_millis(600));
        let c = chain(at);
        lock(&OFFERED).clear();
        CHAIN.store(0, Relaxed);
        WINDOW.store(0, Relaxed);
        present(&c, 40);
        assert_eq!(game(), 0, "no queue is known");
        copies::last_queue_is(queue.as_raw() as usize);
        present(&c, 29);
        assert_eq!(game(), 0);
        present(&c, 1);
        assert_eq!(game(), at.0 as usize);
        wait(&queue);
        drop(c);

        // The next one, once the first is silent; resized with the menu open.
        let c = chain(at);
        std::thread::sleep(Duration::from_millis(600));
        c.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709).unwrap();
        *lock(&PICTURE) = Picture { width: 64, height: 100, at: (10, 10), scale: 0.1, px: vec![[40, 50, 60, 200]; 6400], fresh: 0..100 };
        show(true);
        let before = DRAWN.load(Relaxed);
        present(&c, 2);
        assert_eq!(DRAWN.load(Relaxed), before);
        present(&c, 20);
        assert_eq!(DRAWN.load(Relaxed) - before, 20, "from its third picture on, once in each");
        assert_eq!((game(), size()), (at.0 as usize, Some((640, 360))));
        c.ResizeBuffers(3, 800, 450, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0)).unwrap();
        assert_eq!(size(), Some((800, 450)));
        present(&c, 5);
        // Within the game's own present nothing is drawn again.
        let before = DRAWN.load(Relaxed);
        PRESENTING.set((1, true));
        present(&c, 5);
        PRESENTING.set((0, false));
        assert_eq!(DRAWN.load(Relaxed), before);
        show(false);
        assert!(!failed());
        rest();
        wait(&queue);
        drop(c);
        let _ = DestroyWindow(at);
    }
}
