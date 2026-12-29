//! A runner in small: it fills a texture and a buffer as the real ones do,
//! while an overlay (`examples/overlay.rs`) takes over the submissions. Each to
//! be run by itself: the hooks are the process's.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::HSTRING;

use super::*;
use crate::live;
use crate::textures::{self, Garment, KNOWN, Shown, Texture};

const WHAT_IS_WORN: Garment = Garment::Fishnet;
const TEXTURE: Texture = Texture::NetMask;
const MESH: u64 = 4242;

/// Which queue a list with a copy into a buffer went to.
static MESH_LIST: AtomicUsize = AtomicUsize::new(0);
static MESH_QUEUE: AtomicUsize = AtomicUsize::new(0);

/// The list that filled a texture last.
static FILLED_BY: AtomicUsize = AtomicUsize::new(0);

fn level(l: &Level) {
    FILLED_BY.store(l.to.list, Relaxed);
    let Some(i) = KNOWN.iter().position(|k| k.texture == TEXTURE && k.side == l.side) else { return };
    textures::keep(i, vec![0; (l.side * l.side) as usize]);
    live::arrived(&l.to, i, live::now(WHAT_IS_WORN).unwrap().key(TEXTURE));
}

fn sent(lists: &[usize], queue: &ID3D12CommandQueue) {
    live::sent(lists, queue);
    if lists.contains(&MESH_LIST.load(Relaxed)) {
        MESH_QUEUE.store(queue.as_raw() as usize, Relaxed);
    }
}

fn region(r: &Region) {
    MESH_LIST.store(r.list, Relaxed);
    note_regions(std::iter::once(r.to.as_raw() as usize), true);
}

struct Runner {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    copies: ID3D12CommandQueue,
    fence: ID3D12Fence,
    value: Cell<u64>,
}

impl Runner {
    fn new() -> Runner {
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let queue = |kind| device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).unwrap();
            let (queue, copies) = (queue(D3D12_COMMAND_LIST_TYPE_DIRECT), queue(D3D12_COMMAND_LIST_TYPE_COPY));
            let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            Runner { device, queue, copies, fence, value: Cell::new(0) }
        }
    }

    fn run(&self, queue: &ID3D12CommandQueue, record: impl FnOnce(&ID3D12GraphicsCommandList)) {
        unsafe {
            let kind = queue.GetDesc().Type;
            let a: ID3D12CommandAllocator = self.device.CreateCommandAllocator(kind).unwrap();
            let list: ID3D12GraphicsCommandList = self.device.CreateCommandList(0, kind, &a, None).unwrap();
            record(&list);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            self.value.set(self.value.get() + 1);
            queue.Signal(&self.fence, self.value.get()).unwrap();
            while self.fence.GetCompletedValue() < self.value.get() {
                std::thread::yield_now();
            }
        }
    }

    fn resource(&self, heap: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let mut made: Option<ID3D12Resource> = None;
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made) }.unwrap();
        made.unwrap()
    }

    fn buffer(&self, heap: D3D12_HEAP_TYPE, len: u64) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: len,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let state = match heap {
            D3D12_HEAP_TYPE_UPLOAD => D3D12_RESOURCE_STATE_GENERIC_READ,
            D3D12_HEAP_TYPE_READBACK => D3D12_RESOURCE_STATE_COPY_DEST,
            _ => D3D12_RESOURCE_STATE_COMMON,
        };
        self.resource(heap, &desc, state)
    }

    /// A texture as the runner has it: made, filled with zeros and left to be
    /// read by the programs, all in one list.
    fn texture(&self) -> ID3D12Resource {
        let mips = TEXTURE.levels();
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 512,
            Height: 512,
            DepthOrArraySize: 1,
            MipLevels: mips as u16,
            Format: DXGI_FORMAT_R8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        let t = self.resource(D3D12_HEAP_TYPE_DEFAULT, &desc, D3D12_RESOURCE_STATE_COPY_DEST);
        let up = self.buffer(D3D12_HEAP_TYPE_UPLOAD, 1 << 20);
        let (places, _) = self.places(&t);
        self.run(&self.queue, |list| unsafe {
            for (sub, f) in places.iter().enumerate() {
                list.CopyTextureRegion(&of(&t, sub as u32), 0, 0, 0, &at(&up, *f), None);
            }
            list.ResourceBarrier(&[barrier(&t, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
        });
        t
    }

    fn places(&self, t: &ID3D12Resource) -> (Vec<D3D12_PLACED_SUBRESOURCE_FOOTPRINT>, u64) {
        unsafe {
            let desc = t.GetDesc();
            let mut places = vec![Default::default(); usize::from(desc.MipLevels)];
            let mut size = 0;
            self.device.GetCopyableFootprints(&desc, 0, u32::from(desc.MipLevels), 0, Some(places.as_mut_ptr()), None, None, Some(&mut size));
            (places, size)
        }
    }

    /// The finest level as it is on the card.
    fn read(&self, t: &ID3D12Resource) -> Vec<u8> {
        self.read_level(t, 0)
    }

    fn read_level(&self, t: &ID3D12Resource, level: u32) -> Vec<u8> {
        let (places, size) = self.places(t);
        let back = self.buffer(D3D12_HEAP_TYPE_READBACK, size);
        let rest = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        self.run(&self.queue, |list| unsafe {
            list.ResourceBarrier(&[barrier(t, rest, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&at(&back, places[level as usize]), 0, 0, 0, &of(t, level), None);
            list.ResourceBarrier(&[barrier(t, D3D12_RESOURCE_STATE_COPY_SOURCE, rest)]);
        });
        unsafe {
            let data = mapped(&back).unwrap();
            let f = places[level as usize];
            let (side, data) = (512 >> level, data.add(f.Offset as usize));
            (0..side).flat_map(|y| std::slice::from_raw_parts(data.add(y * f.Footprint.RowPitch as usize), side).to_vec()).collect()
        }
    }

    /// The mesh's way: a copy into a buffer, on the copy queue.
    fn mesh(&self) -> bool {
        let (up, to) = (self.buffer(D3D12_HEAP_TYPE_UPLOAD, MESH), self.buffer(D3D12_HEAP_TYPE_DEFAULT, MESH));
        MESH_QUEUE.store(0, Relaxed);
        self.run(&self.copies, |list| unsafe { list.CopyBufferRegion(&to, 0, &up, 0, MESH) });
        MESH_QUEUE.load(Relaxed) == self.copies.as_raw() as usize
    }
}

fn of(t: &ID3D12Resource, sub: u32) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(t) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: sub },
    }
}

fn at(b: &ID3D12Resource, f: D3D12_PLACED_SUBRESOURCE_FOOTPRINT) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(b) },
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f },
    }
}

fn barrier(t: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(t) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
        ..Default::default()
    }
}

/// Another mod, under a name of its own (each a module by itself), at the
/// function every queue shares.
struct Overlay(windows::Win32::Foundation::HMODULE);

impl Overlay {
    fn load() -> Overlay {
        Overlay::named("RTSSHooks64.dll")
    }

    fn named(name: &str) -> Overlay {
        let built = std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("examples").join("overlay.dll");
        let dir = std::env::temp_dir().join(format!("lucia-nylon-overlay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join(name);
        std::fs::copy(built, &to).expect("examples/overlay.rs, built (cargo test does)");
        Overlay(unsafe { LoadLibraryW(&HSTRING::from(to.as_os_str())) }.unwrap())
    }

    fn hook(&self, r: &Runner) {
        unsafe {
            let hook: unsafe extern "C" fn(usize) = std::mem::transmute(GetProcAddress(self.0, s!("overlay_hook")).unwrap());
            hook(r.queue.vtable().ExecuteCommandLists as usize);
        }
    }

    /// The other way: in the queues' table.
    fn hook_table(&self, r: &Runner) {
        unsafe {
            let hook: unsafe extern "C" fn(*const usize) = std::mem::transmute(GetProcAddress(self.0, s!("overlay_table")).unwrap());
            hook((&raw const r.queue.vtable().ExecuteCommandLists).cast());
        }
    }

    fn calls(&self) -> u32 {
        unsafe { std::mem::transmute::<_, extern "C" fn() -> u32>(GetProcAddress(self.0, s!("overlay_calls")).unwrap())() }
    }
}

fn set_hooks() {
    let wants = |side, format| KNOWN.iter().any(|k| k.texture == TEXTURE && k.side == side) && format == DXGI_FORMAT_R8_UNORM.0;
    let calls = Calls { wants, level, unwritable: |_, _| {}, moved: live::moved, rests: live::rests, sent, lost: live::lost, wants_region: |n| n == MESH, region };
    install(calls).unwrap().1.unwrap();
}

/// A look by its coverage alone.
fn show(centre: f32) {
    live::show(WHAT_IS_WORN, Shown { look: Some(crate::nylon::Look { centre, ..Default::default() }), ..Default::default() });
}

/// What the finest level is to be now.
fn wanted() -> Vec<u8> {
    let i = textures::known(TEXTURE, 0).unwrap();
    live::now(WHAT_IS_WORN).unwrap().made(i).unwrap().to_vec()
}

/// Has another look, and gives the mod's thread its turns.
fn change(centre: f32) {
    show(centre);
    let mut work = live::Work::default();
    for _ in 0..20 {
        live::turn(&mut work);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Some seconds of play, as the mod's thread sees them.
fn play(r: &Runner) {
    for _ in 0..6 {
        let t = r.texture();
        drop(t);
        live::sweep();
        keep_submissions();
    }
}

fn entry(r: &Runner) -> usize {
    r.queue.vtable().ExecuteCommandLists as usize
}

#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn without_an_overlay_the_table_stays_as_it_is() {
    let r = Runner::new();
    set_hooks();
    let before = entry(&r);
    show(0.3);
    play(&r);
    let t = r.texture();
    change(0.9);
    assert!(r.read(&t) == wanted() && r.mesh());
    assert_eq!(entry(&r), before);
    assert_eq!(*WAY.lock().unwrap(), Way::Detour { missed: 0 });
    assert_eq!((watch::worst(), watch::lives_with()), (None, None));
}

/// Smoothing on and off on a texture that is on the card: every level is what it
/// is to be, and off is byte for byte what it was.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn smoothing_changes_on_the_card_and_goes_again() {
    let r = Runner::new();
    set_hooks();
    show(0.3);
    let t = r.texture();
    change(0.4);
    let levels = || (0..TEXTURE.levels()).map(|l| r.read_level(&t, l)).collect::<Vec<_>>();
    let wanted = || (0..TEXTURE.levels()).map(|l| live::now(WHAT_IS_WORN).unwrap().made(textures::known(TEXTURE, l).unwrap()).unwrap().to_vec()).collect::<Vec<_>>();
    let off = levels();
    assert!(off == wanted());
    let turn = |smooth| {
        let way = crate::nylon::Way { smooth, ..Default::default() };
        live::show(WHAT_IS_WORN, Shown { look: Some(crate::nylon::Look { centre: 0.4, ..Default::default() }), way, ..Default::default() });
        let mut work = live::Work::default();
        for _ in 0..20 {
            live::turn(&mut work);
            std::thread::sleep(Duration::from_millis(5));
        }
        levels()
    };
    for fill in [0.6, 0.85] {
        let on = turn(Some(crate::nylon::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }));
        assert!(on == wanted() && on[6] != off[6] && on[7] != off[7] && on[..6] == off[..6]);
    }
    assert!(turn(None) == off, "as it was");
    // The wet film's slider, with and without smoothing: at 0 it is gone again.
    for smooth in [None, Some(crate::nylon::Smooth { fill: 1.0, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND })] {
        let turn = |film| {
            let way = crate::nylon::Way { smooth, ..Default::default() };
            live::show(WHAT_IS_WORN, Shown { look: Some(crate::nylon::Look { centre: 0.4, film, ..Default::default() }), way, ..Default::default() });
            let mut work = live::Work::default();
            for _ in 0..20 {
                live::turn(&mut work);
                std::thread::sleep(Duration::from_millis(5));
            }
            levels()
        };
        let dry = turn(0.0);
        for film in [0.5, 1.0] {
            let wet = turn(film);
            assert!(wet == wanted() && wet[7] != dry[7] && wet[..7] == dry[..7]);
        }
        assert!(turn(0.0) == dry && (smooth.is_some() || dry == off));
    }
}

/// It comes later, puts our jump back for each call, and so we are called.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn an_overlay_after_us_passes_the_calls_on() {
    let r = Runner::new();
    set_hooks();
    let (o, before) = (Overlay::load(), entry(&r));
    o.hook(&r);
    show(0.3);
    play(&r);
    let t = r.texture();
    change(0.9);
    assert!(r.read(&t) == wanted() && r.mesh());
    assert_eq!((entry(&r), *WAY.lock().unwrap()), (before, Way::Detour { missed: 0 }), "nothing more is needed");
    assert!(o.calls() > 5);
}

/// It was there first: with its first call our jump is gone for good.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn an_overlay_before_us_is_lived_with() {
    let r = Runner::new();
    let (o, before) = (Overlay::load(), entry(&r));
    o.hook(&r);
    set_hooks();
    show(0.3);
    drop(r.texture());
    live::sweep();
    // As it was with 1.4.1: filled, and never seen submitted.
    let lost = r.texture();
    let (filled, list) = (r.read(&lost), FILLED_BY.load(Relaxed));
    change(0.9);
    assert!(r.read(&lost) == filled && !r.mesh(), "nothing is written without knowing");
    assert!(watch::in_front(WHAT[3]).is_some_and(|by| by.starts_with("RTSS")));

    play(&r);
    assert_eq!(*WAY.lock().unwrap(), Way::Works);
    assert_ne!(entry(&r), before);
    assert_eq!((watch::worst(), watch::lives_with().as_deref()), (None, Some("RivaTuner (RTSS)")), "present and handled, no conflict");
    // The address of the list that went by unseen is another's now.
    live::sent(&[list], &r.queue);
    let t = r.texture();
    for centre in [0.2, 0.7, 0.5] {
        change(centre);
        assert!(r.read(&t) == wanted(), "each preset shows at once");
    }
    assert!(r.mesh(), "the copy queue is known too, for the length");
    assert!(r.read(&lost) == filled, "of that one nothing is known still");

    // It goes on as before, and nobody writes over it again and again.
    let (calls, set) = (o.calls(), entry(&r));
    let head = memory::read(before, 16);
    play(&r);
    assert!(o.calls() > calls && entry(&r) == set && memory::read(before, 16) == head);
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(11) {
        watch::FRAMES.fetch_add(20, Relaxed);
        r.run(&r.queue, |_| {});
        watch::check();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(watch::worst(), None, "also when enough time went by for a conflict");
}

/// Changes show at once, for the textures and the mesh; and each of `others`
/// gets every submission exactly once.
fn all_works(r: &Runner, others: &[&Overlay]) {
    let t = r.texture();
    for centre in [0.2, 0.7] {
        change(centre);
        assert!(r.read(&t) == wanted());
    }
    assert!(r.mesh());
    let before: Vec<u32> = others.iter().map(|o| o.calls()).collect();
    for _ in 0..10 {
        r.run(&r.queue, |_| {});
    }
    for (o, n) in others.iter().zip(before) {
        assert_eq!(o.calls() - n, 10, "another mod's hook works as without us");
    }
    assert_eq!(watch::worst(), None);
}

/// Two of them ahead of us, whatever their names.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn two_others_before_us() {
    let r = Runner::new();
    let (a, b) = (Overlay::named("ScriptHookVI.dll"), Overlay::named("some other mod.dll"));
    a.hook(&r);
    b.hook(&r);
    set_hooks();
    show(0.3);
    play(&r);
    assert_eq!((*WAY.lock().unwrap(), watch::lives_with().as_deref()), (Way::Works, Some("some other mod.dll")));
    all_works(&r, &[&a, &b]);
}

/// One was there, one comes after: that one puts our jump back each time.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn one_before_and_one_after_us() {
    let r = Runner::new();
    let (a, b) = (Overlay::named("ScriptHookVI.dll"), Overlay::load());
    a.hook(&r);
    set_hooks();
    b.hook(&r);
    show(0.3);
    play(&r);
    all_works(&r, &[&a, &b]);
}

/// One took our place, and only then comes the next, both ways there are.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn others_come_after_the_table_leads_to_us() {
    let r = Runner::new();
    let (a, b, c) = (Overlay::named("ScriptHookVI.dll"), Overlay::load(), Overlay::named("third.dll"));
    a.hook(&r);
    set_hooks();
    show(0.3);
    play(&r);
    assert_eq!(*WAY.lock().unwrap(), Way::Works);
    // (It looks the function up in the table, and so finds ours.)
    b.hook(&r);
    all_works(&r, &[&a, &b]);
    c.hook_table(&r);
    play(&r);
    all_works(&r, &[&a, &b, &c]);
}

/// Another is in the table already as our jump is lost.
#[test]
#[ignore = "needs a D3D12 adapter and a process of its own"]
fn another_in_the_table_before_us() {
    let r = Runner::new();
    let (a, c) = (Overlay::load(), Overlay::named("ScriptHookVI.dll"));
    a.hook(&r);
    set_hooks();
    c.hook_table(&r);
    show(0.3);
    play(&r);
    assert_eq!(*WAY.lock().unwrap(), Way::Works);
    all_works(&r, &[&a, &c]);
}
