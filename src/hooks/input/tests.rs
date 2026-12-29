//! With a window of our own that notes what it gets.

use std::sync::mpsc;
use std::time::Instant;

use super::*;

static GOT: Mutex<Vec<u32>> = Mutex::new(Vec::new());

extern "system" fn game(at: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if (WM_KEYFIRST..=WM_KEYLAST).contains(&m) || (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) {
        lock(&GOT).push(m);
    }
    unsafe { DefWindowProcW(at, m, w, l) }
}

fn post(at: usize, m: u32, w: usize, l: isize) {
    unsafe { PostMessageW(Some(HWND(at as *mut c_void)), m, WPARAM(w), LPARAM(l)) }.unwrap();
}

/// What the menu got until `n` things came or a second passed.
fn come(n: usize) -> Vec<Input> {
    let (began, mut all) = (Instant::now(), Vec::new());
    while all.len() < n && began.elapsed() < Duration::from_secs(1) {
        all.extend(wait(Duration::from_millis(20)));
    }
    all
}

#[test]
#[ignore = "needs a desktop"]
fn the_menu_has_the_input_and_gives_it_back() {
    // Closed, nothing of ours is in the way: not before the first time either.
    let heads = || {
        let user = unsafe { GetModuleHandleW(w!("user32.dll")) }.unwrap().0 as usize;
        ["GetForegroundWindow", "SetCursor", "GetAsyncKeyState", "GetRawInputData", "PeekMessageW", "GetMessageW", "DispatchMessageW", "SetWindowLongPtrW", "ClipCursor", "SetCapture"]
            .map(|f| memory::read(memory::export(user, f).unwrap(), HEAD).unwrap())
    };
    let untouched = heads();
    let procedure = |at: usize| unsafe { GetWindowLongPtrW(HWND(at as *mut c_void), GWLP_WNDPROC) };
    assert!(state().contains("closed") && state().contains("hooks set now: none"), "{}", state());
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::spawn(move || unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(game), lpszClassName: w!("LuciaNylon input test"), ..Default::default() };
        RegisterClassW(&class);
        let at = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.lpszClassName, w!(""), WS_POPUP, -3000, -3000, 200, 100, None, None, None, None).unwrap();
        tx.send(at.0 as usize).unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });
    let at = rx.recv().unwrap();
    let settle = || std::thread::sleep(Duration::from_millis(80));

    post(at, WM_KEYDOWN, 'W' as usize, 0x0011_0001);
    settle();
    assert!(lock(&GOT).contains(&WM_KEYDOWN), "closed: the game has its keys");

    let its = procedure(at);
    assert_eq!(heads(), untouched);
    open(at).unwrap();
    settle();
    // Open: those two and no other function.
    let changed: Vec<usize> = heads().iter().zip(&untouched).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
    assert_eq!((changed, procedure(at)), (vec![0, 1], its));
    assert!(state().contains("GetForegroundWindow and SetCursor") && state().contains("held back"));
    lock(&GOT).clear();
    lock(&BEFORE)['W' as usize] = true;
    post(at, WM_MOUSEMOVE, 0, 50 << 16 | 100);
    post(at, WM_LBUTTONDOWN, 1, 50 << 16 | 100);
    post(at, WM_LBUTTONUP, 0, 50 << 16 | 100);
    post(at, WM_RBUTTONDOWN, 2, 0);
    post(at, WM_RBUTTONUP, 0, 0);
    post(at, WM_MOUSEWHEEL, (-240i32 << 16) as u32 as usize, 0);
    post(at, WM_KEYDOWN, 'A' as usize, 0x001E_0001);
    post(at, WM_KEYUP, 'A' as usize, 0xC01E_0001);
    let came: Vec<Input> = come(6).into_iter().filter(|i| !matches!(i, Input::Move(..))).collect();
    assert!(matches!(came[0], Input::Down(x, y) if (x - 0.5025).abs() < 0.001 && (y - 0.505).abs() < 0.001), "{came:?}");
    assert_eq!(came[1..4], [Input::Up, Input::Wheel(-2.0), Input::Key('A' as i32, Mods::default())]);
    assert!(matches!(came[4], Input::Letter('a' | 'A')), "{came:?}");
    settle();
    assert_eq!(*lock(&GOT), [], "open: the game has nothing");
    // The key it saw go down comes up for it, once.
    post(at, WM_KEYUP, 'W' as usize, 0xC011_0001);
    post(at, WM_KEYUP, 'W' as usize, 0xC011_0001);
    settle();
    assert_eq!(*lock(&GOT), [WM_KEYUP]);

    // The focus: hidden from the game only, and only of its own window.
    let real = real_foreground();
    WINDOW.store(real, Relaxed);
    assert_eq!(unsafe { GetForegroundWindow() }.0 as usize, real, "others are told the truth");
    callers::AS_GAME.set(true);
    assert_eq!(unsafe { GetForegroundWindow() }.0 as usize, 0);
    WINDOW.store(at, Relaxed);
    assert_eq!(unsafe { GetForegroundWindow() }.0 as usize, real, "another window has the focus");

    close();
    post(at, WM_KEYDOWN, 'S' as usize, 0x001F_0001);
    settle();
    assert_eq!(lock(&GOT).len(), 1, "still held back");
    assert!(come(1).is_empty(), "and nobody's");
    assert!(drained(true) && closed());
    assert_eq!((heads(), procedure(at)), (untouched.clone(), its), "closed: all is as it was");
    assert!(state().contains("hooks set now: none") && state().contains("untouched") && HOOK.load(Relaxed) == 0);
    post(at, WM_KEYDOWN, 'S' as usize, 0x001F_0001);
    settle();
    assert_eq!(lock(&GOT)[1..], [WM_KEYDOWN, WM_CHAR], "closed: the game has its keys");
    // (Open and closed again, many times.)
    for _ in 0..20 {
        open(at).unwrap();
        close();
        assert!(drained(true));
    }
    assert_eq!(heads(), untouched);
    post(at, WM_QUIT, 0, 0);
    thread.join().unwrap();
}

type Asked = extern "system" fn() -> u32;

/// Another mod hooks the same function: while the menu is open, and while it
/// is closed. Its hook stays, whatever our menu does.
#[test]
fn anothers_hook_outlives_our_menu() {
    use windows::Win32::System::Memory::*;
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static CALLED: watch::Called = watch::Called::new();
    extern "system" fn ours() -> u32 {
        CALLED.tell();
        unsafe { std::mem::transmute::<usize, Asked>(ORIGINAL.load(Relaxed))() + 100 }
    }
    let page = |code: &[u8]| unsafe {
        let at = VirtualAlloc(None, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
        std::ptr::copy_nonoverlapping(code.as_ptr(), at, code.len());
        at as usize
    };
    let write = |at: usize, code: &[u8]| unsafe {
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(at as *const c_void, code.len(), PAGE_EXECUTE_READWRITE, &mut old).unwrap();
        std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
    };
    let jump = |to: usize| [&[0x48, 0xB8][..], &to.to_le_bytes(), &[0xFF, 0xE0]].concat();
    // mov eax, 7; ret, and room for the jumps.
    let target = page(&[&[0xB8, 7, 0, 0, 0, 0xC3][..], &[0xCC; 26]].concat());
    // (As hooks do: five bytes there, and the far jump elsewhere.)
    let hook = |to: usize| {
        write(target + 0x30, &jump(to));
        write(target, &[0xE9, 0x2B, 0, 0, 0]);
    };
    let call = || unsafe { std::mem::transmute::<usize, Asked>(target)() };
    let plain = memory::read(target, HEAD).unwrap();
    let mut d = Detour { at: target, ours: ours as *const () as usize, original: &ORIGINAL, called: &CALLED, plain: Vec::new(), with: Vec::new(), on: false };
    const WHAT: &str = "a function of the input's test";
    for _ in 0..3 {
        d.set(WHAT, watch::Proof::None).unwrap();
        assert_eq!(call(), 107);
        d.unset(WHAT);
        assert_eq!((call(), memory::read(target, HEAD).unwrap(), watch::in_front(WHAT)), (7, plain.clone(), None));
    }

    // It came while ours was in: it calls ours, so ours has to stay.
    d.set(WHAT, watch::Proof::None).unwrap();
    let with = memory::read(target, HEAD).unwrap();
    let behind = page(&jump(target + 0x18)); // (stands for what it keeps of ours)
    write(target + 0x18, &with[..5]);
    let far = i32::from_le_bytes(with[1..5].try_into().unwrap()) - 0x18;
    write(target + 0x19, &far.to_le_bytes());
    // sub rsp, 40; mov rax, behind; call rax; add rsp, 40; add eax, 1000; ret
    let theirs = page(&[&[0x48, 0x83, 0xEC, 40, 0x48, 0xB8][..], &behind.to_le_bytes(), &[0xFF, 0xD0, 0x48, 0x83, 0xC4, 40, 0x05, 0xE8, 3, 0, 0, 0xC3]].concat());
    hook(theirs);
    assert_eq!(call(), 1107);
    d.unset(WHAT);
    assert!(d.on && call() == 1107, "theirs is there still, and works");
    d.set(WHAT, watch::Proof::None).unwrap();
    assert_eq!(call(), 1107);
    write(target, &with);
    d.unset(WHAT);
    assert!(!d.on && call() == 7);

    // It comes while ours is out: ours goes over it, calls it, and leaves it.
    let own = page(&[0xB8, 9, 0, 0, 0, 0xC3]);
    hook(own);
    assert_eq!(call(), 9);
    for _ in 0..2 {
        d.set(WHAT, watch::Proof::None).unwrap();
        assert_eq!(call(), 109);
        d.unset(WHAT);
        assert_eq!(call(), 9);
    }
}
