//! On a real device, over the design's scenery. `LUCIA_NYLON_PREVIEW`: a folder
//! that gets the pictures as `<name>-<width>x<height>.rgba`.
//! `LUCIA_NYLON_DEBUG_LAYER=1`: D3D12's debug layer has to find nothing.

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;

use super::super::canvas::Canvas;
use super::super::page::{LEFT, TOP};
use super::super::tests::states;
use super::*;

struct Card {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
}

fn card() -> Card {
    unsafe {
        if std::env::var("LUCIA_NYLON_DEBUG_LAYER").is_ok_and(|v| v == "1") {
            let mut debug: Option<ID3D12Debug> = None;
            D3D12GetDebugInterface(&mut debug).expect("the debug layer (Windows' Graphics Tools)");
            debug.unwrap().EnableDebugLayer();
        }
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let queue = device.CreateCommandQueue(&desc).unwrap();
        Card { device, queue }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let found = crate::hooks::present::errors(&self.device);
            assert!(found.is_empty(), "{found:#?}");
        }
    }
}

impl Card {
    fn buffer(&self, kind: D3D12_HEAP_TYPE, len: u64, state: D3D12_RESOURCE_STATES) -> (ID3D12Resource, *mut u8) {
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
        let mut r: Option<ID3D12Resource> = None;
        let mut data: *mut c_void = std::ptr::null_mut();
        unsafe {
            self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut r).unwrap();
            let r = r.unwrap();
            r.Map(0, None, Some(&mut data)).unwrap();
            (r, data.cast())
        }
    }

    fn run(&self, record: impl FnOnce(&ID3D12GraphicsCommandList)) {
        unsafe {
            let a: ID3D12CommandAllocator = self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &a, None).unwrap();
            record(&list);
            list.Close().unwrap();
            self.queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = self.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            self.queue.Signal(&fence, 1).unwrap();
            while fence.GetCompletedValue() < 1 {
                std::thread::yield_now();
            }
        }
    }

    /// A window's buffer that shows `px` (4 bytes each), as presented.
    fn window(&self, w: u32, h: u32, format: DXGI_FORMAT, px: &[u32]) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(w),
            Height: h,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut t: Option<ID3D12Resource> = None;
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut t) }.unwrap();
        let t = t.unwrap();
        let pitch = (w * 4).next_multiple_of(256);
        let (up, data) = self.buffer(D3D12_HEAP_TYPE_UPLOAD, u64::from(pitch * h), D3D12_RESOURCE_STATE_GENERIC_READ);
        for (y, row) in px.chunks_exact(w as usize).enumerate() {
            unsafe { std::ptr::copy_nonoverlapping(row.as_ptr(), data.add(y * pitch as usize).cast(), row.len()) };
        }
        self.run(|list| unsafe {
            list.CopyTextureRegion(&whole(&t), 0, 0, 0, &foot(&up, format, w, h, pitch), None);
            list.ResourceBarrier(&[barrier(&t, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PRESENT)]);
        });
        t
    }

    fn read(&self, t: &ID3D12Resource, w: u32, h: u32, format: DXGI_FORMAT) -> Vec<u32> {
        let pitch = (w * 4).next_multiple_of(256);
        let (to, data) = self.buffer(D3D12_HEAP_TYPE_READBACK, u64::from(pitch * h), D3D12_RESOURCE_STATE_COPY_DEST);
        self.run(|list| unsafe {
            list.ResourceBarrier(&[barrier(t, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&foot(&to, format, w, h, pitch), 0, 0, 0, &whole(t), None);
            list.ResourceBarrier(&[barrier(t, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT)]);
        });
        (0..h as usize).flat_map(|y| unsafe { std::slice::from_raw_parts(data.add(y * pitch as usize).cast::<u32>(), w as usize) }.to_vec()).collect()
    }
}

fn foot(b: &ID3D12Resource, format: DXGI_FORMAT, w: u32, h: u32, pitch: u32) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(b) },
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: w, Height: h, Depth: 1, RowPitch: pitch },
            },
        },
    }
}

/// The design's street, without the leg.
fn scenery(w: u32, h: u32) -> Vec<[f32; 3]> {
    let hex = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
    let sky = [(0.0, 0x6d8ba1), (0.46, 0xa9b5b4), (0.58, 0x7b7d72), (1.0, 0x4c4d48)].map(|(t, c)| (t, hex(c)));
    let boxes = [
        (0, 560, 1920, 90, 0x3b5b52), (120, 430, 520, 150, 0xd7d3c6), (1500, 400, 420, 180, 0xd7d3c6), (160, 465, 130, 60, 0x5b7480),
        (320, 465, 130, 60, 0x5b7480), (1550, 440, 150, 70, 0x5b7480), (0, 640, 1920, 440, 0x8d897c), (0, 840, 1920, 240, 0xa29d8e),
    ];
    let s = h as f32 / 1080.0;
    let mut px = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let t = v / 1080.0;
            let k = sky.windows(2).find(|k| t <= k[1].0).unwrap();
            let f = (t - k[0].0) / (k[1].0 - k[0].0);
            let mut c = [0, 1, 2].map(|i| k[0].1[i] * (1.0 - f) + k[1].1[i] * f);
            for (bx, by, bw, bh, col) in boxes {
                if u >= bx as f32 && u < (bx + bw) as f32 && v >= by as f32 && v < (by + bh) as f32 {
                    c = hex(col);
                }
            }
            px.push(c);
        }
    }
    px
}

fn eight(px: &[[f32; 3]]) -> Vec<u32> {
    px.iter().map(|c| c.iter().rev().fold(255u32, |a, v| a << 8 | (v * 255.0).round() as u32)).collect()
}

/// A grey-axis PQ code of an sRGB colour at `paper` nits, and back.
fn pq(c: [f32; 3], paper: f32) -> u32 {
    let l = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    let m = [[0.627404, 0.329283, 0.043313], [0.069097, 0.919540, 0.011362], [0.016391, 0.088013, 0.895595]];
    let code = m.map(|r: [f32; 3]| {
        let y = ((r[0] * l[0] + r[1] * l[1] + r[2] * l[2]) * paper / 10000.0).max(0.0).powf(0.159_301_76);
        ((0.835_937_5 + 18.851_563 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
    });
    let [r, g, b] = code.map(|v| (v * 1023.0).round() as u32);
    3 << 30 | b << 20 | g << 10 | r
}

fn picture(c: &Canvas, scale: f32) -> Picture {
    Picture {
        width: c.width,
        height: c.height,
        at: ((LEFT * scale).round() as i32, (TOP * scale).round() as i32),
        scale,
        px: c.px.clone(),
        fresh: 0..c.height,
    }
}

#[test]
#[ignore = "needs a D3D12 adapter"]
fn the_panel_is_drawn_over_the_picture() {
    let card = card();
    let mut glass = Glass::new(&card.queue).unwrap();
    let out = std::env::var("LUCIA_NYLON_PREVIEW").ok().map(std::path::PathBuf::from);
    let (mut canvas, mut spent) = (Canvas::new(), Vec::new());
    for (w, h) in [(1920, 1080), (3840, 2160), (3440, 1440), (2560, 1440), (1280, 720)] {
        let behind = scenery(w, h);
        let back = eight(&behind);
        let s = super::super::scale(w, h);
        for (name, mut room) in states() {
            let small = !matches!((w, h), (1920, 1080) | (3840, 2160));
            if small && !matches!(name, "design" | "fit") {
                continue;
            }
            let began = std::time::Instant::now();
            room.draw(&mut canvas, s);
            spent.push((h, began.elapsed().as_secs_f32() * 1000.0));
            let window = card.window(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, &back);
            let mut p = picture(&canvas, s);
            assert!(glass.show(&window, Light::Srgb, &mut p).unwrap());
            assert!(p.fresh.is_empty());
            let shown = card.read(&window, w, h, DXGI_FORMAT_R8G8B8A8_UNORM);
            // Away from the panel nothing changed.
            for (x, y) in [(w - 1, 0), (w - 1, h - 1), (w / 2 + 200, h / 2)] {
                let i = (y * w + x) as usize;
                assert_eq!(shown[i], back[i], "{name} {w}x{h} at {x}, {y}");
            }
            if let Some(dir) = &out {
                let bytes: Vec<u8> = shown.iter().flat_map(|p| p.to_le_bytes()).collect();
                std::fs::write(dir.join(format!("{name}-{w}x{h}.rgba")), bytes).unwrap();
            }
        }
    }
    println!("ms to draw the panel, by height: {:?}", spent.iter().map(|(h, t)| format!("{h}: {t:.1}")).collect::<Vec<_>>());
}

/// On HDR10 the panel is as bright as SDR white, and what is bright behind it
/// is no brighter through it; linear windows the same.
#[test]
#[ignore = "needs a D3D12 adapter"]
fn hdr_shows_the_same_panel() {
    let card = card();
    let mut glass = Glass::new(&card.queue).unwrap();
    let (w, h, paper) = (1920, 1080, 200.0);
    let behind = scenery(w, h);
    let mut room = super::super::tests::Room::new("hdr");
    let mut canvas = Canvas::new();
    room.draw(&mut canvas, 1.0);
    let sdr = card.window(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, &eight(&behind));
    glass.show(&sdr, Light::Srgb, &mut picture(&canvas, 1.0)).unwrap();
    let sdr = card.read(&sdr, w, h, DXGI_FORMAT_R8G8B8A8_UNORM);
    let codes: Vec<u32> = behind.iter().map(|c| pq(*c, paper)).collect();
    let hdr = card.window(w, h, DXGI_FORMAT_R10G10B10A2_UNORM, &codes);
    glass.show(&hdr, Light::Hdr10(paper), &mut picture(&canvas, 1.0)).unwrap();
    let hdr = card.read(&hdr, w, h, DXGI_FORMAT_R10G10B10A2_UNORM);
    let mut most = 0;
    for i in (0..sdr.len()).step_by(37) {
        let c = [0, 8, 16].map(|s| (sdr[i] >> s & 255) as f32 / 255.0);
        // (Within what two steps of 255 more or less would be.)
        let [low, high] = [-2.5, 2.5].map(|d| pq(c.map(|v| (v + d / 255.0).clamp(0.0, 1.0)), paper));
        for s in [0, 10, 20] {
            let (v, a, b) = (hdr[i] >> s & 1023, low >> s & 1023, high >> s & 1023);
            most = most.max(a.saturating_sub(v)).max(v.saturating_sub(b));
        }
    }
    assert!(most <= 1, "{most} of 1023 off");
}

/// Changes of a part, many frames at once, another size, then the end.
#[test]
#[ignore = "needs a D3D12 adapter"]
fn frames_in_flight_and_new_sizes() {
    let card = card();
    let mut glass = Glass::new(&card.queue).unwrap();
    let mut room = super::super::tests::Room::new("flight");
    let mut canvas = Canvas::new();
    let grey = |w: u32, h: u32| vec![0xFF80_8080u32; (w * h) as usize];
    for (w, h) in [(1920, 1080), (1280, 720), (2560, 1080), (1920, 1080)] {
        let s = super::super::scale(w, h);
        let window = card.window(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, &grey(w, h));
        room.draw(&mut canvas, s);
        let mut p = picture(&canvas, s);
        let began = std::time::Instant::now();
        for i in 0..120 {
            // One row more each time, as a slider would.
            if i > 0 {
                let y = i % p.height;
                let width = p.width;
                p.px[y * width..][..width].fill([200, 0, 0, 255]);
                p.fresh = y..y + 1;
            }
            assert!(glass.show(&window, Light::Srgb, &mut p).unwrap());
        }
        println!("{w}x{h}: {:.3} ms a frame", began.elapsed().as_secs_f32() * 1000.0 / 120.0);
        let shown = card.read(&window, w, h, DXGI_FORMAT_B8G8R8A8_UNORM);
        let (x, y) = (p.at.0 as u32 + p.width as u32 / 2, p.at.1 as u32 + 60);
        assert_eq!(shown[(y * w + x) as usize] & 0xFF_FFFF, 200 << 16, "row 60 arrived");
    }
    assert!(glass.finish(1000) && glass.idle());
}
