//! With a graphics card: the runner's way of filling its buffers, in small.

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::*;

#[test]
fn only_a_copy_that_ends_with_one_is_looked_at() {
    for k in &KNOWN {
        let len = k.len as u64;
        assert!(wants(len) && wants(len + 256) && wants(len + 77 * 256));
        assert!(!wants(len - 256) && wants(len + 4) && !wants(len + 16) && !wants(256) && len % UNIT != 0);
    }
}

struct Runner {
    device: ID3D12Device,
    copy: ID3D12CommandQueue,
    fence: ID3D12Fence,
    count: std::cell::Cell<u64>,
}

type Upload = (ID3D12Resource, ID3D12GraphicsCommandList, ID3D12CommandAllocator);

impl Runner {
    fn buffer(&self, kind: D3D12_HEAP_TYPE, state: D3D12_RESOURCE_STATES, len: u64) -> ID3D12Resource {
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
        let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
        let mut b: Option<ID3D12Resource> = None;
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut b) }.unwrap();
        b.unwrap()
    }

    fn list(&self) -> (ID3D12GraphicsCommandList, ID3D12CommandAllocator) {
        unsafe {
            let a: ID3D12CommandAllocator = self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY).unwrap();
            (self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &a, None).unwrap(), a)
        }
    }

    /// Records a copy of `bytes` to `at`, not submitted.
    fn record(&self, to: &ID3D12Resource, at: u64, bytes: &[u8]) -> Upload {
        let up = self.buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, bytes.len() as u64 + 512);
        let (list, a) = self.list();
        unsafe {
            let mut p = std::ptr::null_mut();
            up.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>().add(512), bytes.len());
            list.CopyBufferRegion(to, at, &up, 512, bytes.len() as u64);
            list.Close().unwrap();
        }
        (up, list, a)
    }

    fn send(&self, list: &ID3D12GraphicsCommandList) {
        unsafe { self.copy.ExecuteCommandLists(&[Some(list.cast().unwrap())]) };
    }

    fn wait(&self) {
        self.count.set(self.count.get() + 1);
        unsafe { self.copy.Signal(&self.fence, self.count.get()) }.unwrap();
        while unsafe { self.fence.GetCompletedValue() } < self.count.get() {
            std::thread::yield_now();
        }
    }

    fn read(&self, from: &ID3D12Resource, at: u64, len: usize) -> Vec<u8> {
        let back = self.buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, len as u64);
        let (list, _a) = self.list();
        unsafe {
            list.CopyBufferRegion(&back, 0, from, at, len as u64);
            list.Close().unwrap();
            self.send(&list);
            self.wait();
            let mut p = std::ptr::null_mut();
            back.Map(0, None, Some(&mut p)).unwrap();
            std::slice::from_raw_parts(p.cast::<u8>(), len).to_vec()
        }
    }
}

#[test]
#[ignore = "needs a graphics card and LUCIA_NYLON_MESHES"]
fn the_mesh_follows_on_the_card() {
    let dir = std::path::PathBuf::from(std::env::var_os("LUCIA_NYLON_MESHES").unwrap());
    let own = std::fs::read(dir.join("165068.bin")).unwrap();
    let mesh = Mesh::read(&own).unwrap();
    let calls = copies::Calls {
        unwritable: |_, _| {},
        wants: |_, _| false,
        level: |_| {},
        moved: |_, _, _| {},
        rests: |_, _, _| {},
        sent,
        lost: |then| super::lost(then),
        wants_region: wants,
        region,
    };
    copies::install(calls).unwrap().1.unwrap();
    let mut device: Option<ID3D12Device> = None;
    unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device) }.unwrap();
    let device = device.unwrap();
    let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, ..Default::default() };
    let copy = unsafe { device.CreateCommandQueue(&desc) }.unwrap();
    let fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    let r = Runner { device, copy, fence, count: Default::default() };
    let large = r.buffer(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, 8 << 20);
    let fit = |length, height| Shape { fit: Fit { length, height }, ..Default::default() };
    let mut work = Vec::new();
    // 0 and 0: what the title sent.
    let (_u, list, _a) = r.record(&large, 65536, &own);
    turn(&mut work);
    assert!(work.is_empty(), "its list is not submitted yet");
    r.send(&list);
    turn(&mut work);
    assert!(work.is_empty() && r.read(&large, 65536, own.len()) == own);
    // Two meshes in one copy, with a fit from the start; the other stays.
    show(fit(3.0, 2.0));
    let other: Vec<u8> = (0..2560u32).map(|i| (i * 7) as u8).collect();
    let both = [&other[..], &own[..], &[0; 4]].concat(); // (the size rounded up)
    let (_u, list, _a) = r.record(&large, 1 << 20, &both);
    show(fit(4.0, 1.0));
    turn(&mut work); // (the first is due, the second not submitted)
    assert_eq!(work.len(), 1);
    r.send(&list);
    let made = |f| mesh.made(&own, f);
    assert!(r.read(&large, 65536, own.len()) == made(fit(4.0, 1.0)));
    let back = r.read(&large, 1 << 20, both.len());
    assert!(back[..2560] == other[..] && back[2560..both.len() - 4] == made(fit(3.0, 2.0))[..]);
    // Live: both follow, and nothing beside them changes.
    turn(&mut work);
    let back = r.read(&large, 1 << 20, both.len() + 4096);
    assert!(back[..2560] == other[..] && back[2560..both.len() - 4] == made(fit(4.0, 1.0))[..] && back[both.len()..].iter().all(|b| *b == 0));
    show(fit(0.0, 0.0));
    turn(&mut work);
    assert!(r.read(&large, 65536, own.len()) == own && r.read(&large, (1 << 20) + 2560, own.len()) == own, "back at 0 and 0: the title's bytes");
    // The memory of the first goes to another mesh: ours is never written there again,
    // neither before that copy is submitted nor after.
    let another = vec![0x5A; 4096];
    let (_u, list, _a) = r.record(&large, 65536 + 8192, &another);
    show(fit(6.0, 4.0));
    let sent = work.len();
    turn(&mut work);
    r.send(&list);
    turn(&mut work);
    assert!(work.len() <= sent + 1 && on_card() == (1, 0));
    let back = r.read(&large, 65536, own.len());
    assert!(back[..8192] == own[..8192] && back[8192..8192 + 4096] == another[..] && back[12288..] == own[12288..]);
    assert!(r.read(&large, (1 << 20) + 2560, own.len()) == made(fit(6.0, 4.0)));
    // What the looking costs, by copy.
    let (up, small) = (r.buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, 4096), r.buffer(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, 4096));
    let time = |unseen: bool| {
        let (list, _a) = r.list();
        let began = std::time::Instant::now();
        let all = || (0..100_000).for_each(|_| unsafe { list.CopyBufferRegion(&small, 0, &up, 0, 256) });
        if unseen { copies::unseen(all) } else { all() }
        let t = began.elapsed().as_nanos() / 100_000;
        unsafe { list.Close() }.unwrap();
        t
    };
    println!("a copy with the detour: {} ns, {} ns, {} ns; writing again took {} µs for the last", time(false), time(true), time(false), AGAIN_TIME.load(Relaxed));
    // Let go of: so do we.
    r.wait();
    work.iter().for_each(|w| while !w.done() { std::thread::yield_now() });
    work.clear();
    drop((large, list));
    drop((_u, _a));
    println!("left after the buffer went: {}", sweep());
}
