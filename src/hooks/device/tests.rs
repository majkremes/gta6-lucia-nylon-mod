use std::sync::Arc;

use super::*;

static GOT: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());
const OURS: &[u8] = b"a container of ours";

const MESH: &[u8] = b"a mesh program of ours";
fn change_mesh(c: &[u8]) -> Option<Arc<Vec<u8>>> {
    assert_ne!(c, b"mesh boom", "a panic in our part");
    (c == b"mesh").then(|| Arc::new(MESH.to_vec()))
}

fn change(c: &[u8]) -> Option<Arc<Vec<u8>>> {
    assert_ne!(c, b"boom", "a panic in our part");
    (c == b"cloth").then(|| Arc::new(OURS.to_vec()))
}

unsafe fn bytes(at: *const u64) -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(at.read() as *const u8, at.add(1).read() as usize) }.to_vec()
}

/// The runner's methods: they read as it does.
unsafe extern "system" fn runner_graphics(_: usize, desc: *const u64, _: usize, _: usize) -> i32 {
    unsafe { GOT.lock().unwrap().push((GRAPHICS, bytes(desc.add(3)))) };
    7
}
unsafe extern "system" fn runner_stream(_: usize, desc: *const u64, _: usize, _: usize) -> i32 {
    unsafe {
        let (size, data) = (desc.read() as usize, desc.add(1).read() as *const u8);
        let stream = std::slice::from_raw_parts(data, size);
        for which in [0, 1] {
            if let Some(at) = program(stream, which) {
                GOT.lock().unwrap().push((STREAM, bytes(data.add(at).cast())));
            }
        }
    }
    9
}
/// The ultrawide mod's: in the way of ours, and it calls what was there.
static BEHIND: AtomicUsize = AtomicUsize::new(0);
static PASSED: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn ultrawide_stream(this: usize, desc: *const u64, iid: usize, out: usize) -> i32 {
    PASSED.fetch_add(1, Relaxed);
    let f: Create = unsafe { std::mem::transmute(BEHIND.load(Relaxed)) };
    unsafe { f(this, desc, iid, out) }
}

static DEVICE: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn runner_create(_: usize, _: usize, _: usize, out: *mut *const *const usize) -> i32 {
    unsafe { out.write(DEVICE.load(Relaxed) as *const *const usize) };
    0
}

fn stream_of(pixel: &[u8]) -> Vec<u64> {
    // sample mask; topology; pixel program; rasterizer
    let mut s = vec![9 | 0xFFFF_FFFFu64 << 32, 14, 2, pixel.as_ptr() as u64, pixel.len() as u64, 10];
    s.extend([0; 5]);
    s
}

#[test]
fn the_titles_pipelines_get_our_container() {
    let mut table = [runner_create as *const () as usize; 160];
    table[GRAPHICS] = runner_graphics as *const () as usize;
    table[STREAM] = runner_stream as *const () as usize;
    let table = Box::leak(Box::new(table));
    let object = Box::leak(Box::new([table.as_ptr() as usize]));
    DEVICE.store(object.as_ptr() as usize, Relaxed);

    // A slot bound to the runner's function, taken over, then called by the title.
    let slot = Box::leak(Box::new(runner_create as *const () as usize));
    let opened = install(slot as *const usize as usize, *slot, [change, change_mesh]).unwrap();
    static CLOSED: AtomicUsize = AtomicUsize::new(0);
    close_later(opened, |closed| CLOSED.store(1 + closed.is_ok() as usize, Relaxed));
    assert!(holds(slot as *const usize as usize));
    // Never twice, whatever the slot holds now.
    for real in [*slot, runner_create as *const () as usize] {
        assert!(install(slot as *const usize as usize, real, [change, change_mesh]).is_err());
    }
    let device = || {
        let mut out: *const *const usize = std::ptr::null();
        let f: CreateDevice = unsafe { std::mem::transmute((slot as *const usize).read_volatile()) };
        assert_eq!(unsafe { f(0, 0, 0, &mut out) }, 0);
        out
    };
    assert_eq!(CLOSED.load(Relaxed), 0, "the runner may be at work still");
    let d = device();
    assert_eq!(CLOSED.swap(0, Relaxed), 2, "the title runs");
    let method = |i: usize| -> Create { unsafe { std::mem::transmute((*d).add(i).read_volatile()) } };
    let take = || std::mem::take(&mut *GOT.lock().unwrap());

    let call = |code: &[u8]| {
        let (s, mut desc) = (stream_of(code), [0u64; DESC / 8]);
        (desc[3], desc[4]) = (code.as_ptr() as u64, code.len() as u64);
        let (before, stream) = (s.clone(), [8 * s.len() as u64, s.as_ptr() as u64]);
        assert_eq!(unsafe { method(GRAPHICS)(1, desc.as_ptr(), 2, 3) }, 7);
        assert_eq!(unsafe { method(STREAM)(1, stream.as_ptr(), 2, 3) }, 9);
        assert_eq!(s, before, "the title's own stream is not written");
        assert_eq!(desc[3], code.as_ptr() as u64);
        take()
    };
    assert_eq!(call(b"cloth"), [(GRAPHICS, OURS.to_vec()), (STREAM, OURS.to_vec())]);
    assert_eq!(call(b"skin"), [(GRAPHICS, b"skin".to_vec()), (STREAM, b"skin".to_vec())]);
    // A panic in our part: the title's own goes on.
    assert_eq!(call(b"boom"), [(GRAPHICS, b"boom".to_vec()), (STREAM, b"boom".to_vec())]);

    // The mesh program goes with a pixel program of ours, and only then.
    let both = |code: &[u8], mesh: &[u8]| {
        let mut s = stream_of(code);
        s.extend([24, mesh.as_ptr() as u64, mesh.len() as u64]);
        let (before, stream) = (s.clone(), [8 * s.len() as u64, s.as_ptr() as u64]);
        assert_eq!(unsafe { method(STREAM)(1, stream.as_ptr(), 2, 3) }, 9);
        assert_eq!(s, before);
        take().into_iter().map(|g| g.1).collect::<Vec<_>>()
    };
    assert_eq!(both(b"cloth", b"mesh"), [OURS, MESH]);
    assert_eq!(both(b"skin", b"mesh"), [&b"skin"[..], b"mesh"]);
    assert_eq!(both(b"cloth", b"other"), [OURS, b"other"]);
    assert_eq!(both(b"cloth", b"mesh boom"), [OURS, b"mesh boom"]);

    // The ultrawide mod takes the stream's slot over from us; a second device
    // must not make a circle of the two.
    let at = unsafe { (*d).add(STREAM) } as usize;
    BEHIND.store(memory::read_pointer(at).unwrap(), Relaxed);
    memory::put_pointer(at, ultrawide_stream as *const () as usize).unwrap();
    device();
    assert_eq!(call(b"cloth"), [(GRAPHICS, OURS.to_vec()), (STREAM, OURS.to_vec())]);
    assert_eq!(PASSED.load(Relaxed), 1);

    // A device of another form is left alone.
    let odd = Box::leak(Box::new([0x1234usize; 160]));
    let object = Box::leak(Box::new([odd.as_ptr() as usize]));
    assert!(take_over(object.as_ptr() as usize).is_err());
    assert!(odd.iter().all(|&f| f == 0x1234));
    assert!(take_over(8).is_err());
}

#[test]
fn a_streams_pixel_program_is_found() {
    let s = stream_of(b"x");
    let bytes: Vec<u8> = s.iter().flat_map(|w| w.to_le_bytes()).collect();
    assert_eq!((program(&bytes, 0), program(&bytes, 1)), (Some(24), None));
    // Cut short, of an unknown type, or without one.
    assert_eq!(program(&bytes[..32], 0), None);
    assert_eq!(program(&[99, 0, 0, 0, 0, 0, 0, 0], 0), None);
    assert_eq!(program(&bytes[..16], 0), None);
}
