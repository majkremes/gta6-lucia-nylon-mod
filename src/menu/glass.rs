//! The panel on the screen: the game's picture behind it blurred, then the
//! panel's own picture over it, into a buffer of the swap chain.
//!
//! All with lists of ours on the queue the runner presents with. Nothing of
//! the swap chain is kept from one frame to the next.

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use windows::Win32::Foundation::{CloseHandle, HANDLE, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::Interface;

/// The panel's picture, handed from the mod's thread to the presenting one.
#[derive(Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Its place in the window, and pixels to a unit.
    pub at: (i32, i32),
    pub scale: f32,
    pub px: Vec<[u8; 4]>,
    /// The rows not on the card yet.
    pub fresh: std::ops::Range<usize>,
}

/// How the window's values are meant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Light {
    Srgb,
    /// HDR10, and the nits of SDR white.
    Hdr10(f32),
    /// Linear, 1 = 80 nits.
    Linear(f32),
}

/// Frames whose lists may be under way. (The runner itself has up to three.)
const SLOTS: usize = 4;
const HALF: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
const NUMBERS: u32 = 16;

struct Slot {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    /// Behind it the slot's last list is done.
    fence: u64,
    /// For the picture: the buffer and where it is mapped.
    upload: Option<(ID3D12Resource, usize)>,
}

/// What depends on sizes.
struct Sized {
    /// Region, panel, and the window's format.
    made_for: ([u32; 2], [u32; 2], DXGI_FORMAT, u32),
    copied: ID3D12Resource,
    quarter: ID3D12Resource,
    small: [ID3D12Resource; 2],
    drawn: ID3D12Resource,
    pitch: u32,
}

pub struct Glass {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    event: HANDLE,
    value: u64,
    next: usize,
    slots: Vec<Slot>,
    root: ID3D12RootSignature,
    passes: [ID3D12PipelineState; 3],
    compose: Vec<(DXGI_FORMAT, ID3D12PipelineState)>,
    views: ID3D12DescriptorHeap,
    targets: ID3D12DescriptorHeap,
    sized: Option<Sized>,
}

// SAFETY: D3D12's objects are free-threaded; the event is a handle.
unsafe impl Send for Glass {}

type Result<T> = std::result::Result<T, String>;

fn said(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |e| format!("{what}: {e}")
}

fn barrier(t: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: a pointer without a count of its own; the resource
                // outlives the barrier.
                pResource: unsafe { std::mem::transmute_copy(t) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

fn whole(t: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: as in `barrier`.
        pResource: unsafe { std::mem::transmute_copy(t) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    }
}

const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
const DRAWN: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

/// The view of a swap chain's buffer that takes values as they are.
fn plain(f: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match f {
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT => f,
        _ => return None,
    })
}

impl Glass {
    pub fn new(queue: &ID3D12CommandQueue) -> Result<Glass> {
        // SAFETY: plain creation of objects on the queue's device.
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            queue.GetDevice(&mut device).map_err(said("the queue's device"))?;
            let device = device.ok_or("no device")?;
            let root: ID3D12RootSignature = device.CreateRootSignature(0, include_bytes!("shaders/ROOT.cso")).map_err(said("the root signature"))?;
            let pass = |shader| pipeline(&device, &root, shader, HALF);
            let passes = [
                pass(include_bytes!("shaders/first.cso"))?,
                pass(include_bytes!("shaders/second.cso"))?,
                pass(include_bytes!("shaders/blur.cso"))?,
            ];
            let heap = |kind, n, flags| {
                let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: n, Flags: flags, NodeMask: 0 };
                device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&desc).map_err(said("a descriptor heap"))
            };
            // (Of five tables of three.)
            let views = heap(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 15, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE)?;
            let targets = heap(D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 4, D3D12_DESCRIPTOR_HEAP_FLAG_NONE)?;
            let mut slots = Vec::new();
            for _ in 0..SLOTS {
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).map_err(said("an allocator"))?;
                let list: ID3D12GraphicsCommandList =
                    device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).map_err(said("a list"))?;
                list.Close().map_err(said("a list"))?;
                slots.push(Slot { allocator, list, fence: 0, upload: None });
            }
            let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(said("the fence"))?;
            let event = CreateEventW(None, false, false, None).map_err(said("the event"))?;
            Ok(Glass { device, queue: queue.clone(), fence, event, value: 0, next: 0, slots, root, passes, compose: Vec::new(), views, targets, sized: None })
        }
    }

    pub fn queue(&self) -> &ID3D12CommandQueue {
        &self.queue
    }

    /// Whether the card is done with all of it.
    pub fn idle(&self) -> bool {
        // SAFETY: a live fence.
        unsafe { self.fence.GetCompletedValue() >= self.value }
    }

    /// Waits for the card, `ms` at most.
    pub fn wait(&self, value: u64, ms: u32) -> bool {
        // SAFETY: a live fence and event of ours.
        unsafe {
            if self.fence.GetCompletedValue() >= value {
                return true;
            }
            self.fence.SetEventOnCompletion(value, self.event).is_ok() && {
                WaitForSingleObject(self.event, ms);
                self.fence.GetCompletedValue() >= value
            }
        }
    }

    pub fn finish(&self, ms: u32) -> bool {
        self.wait(self.value, ms)
    }

    fn texture(&self, w: u32, h: u32, format: DXGI_FORMAT, target: bool) -> Result<ID3D12Resource> {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(w.max(1)),
            Height: h.max(1),
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: if target { D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET } else { D3D12_RESOURCE_FLAG_NONE },
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut t = None;
        // SAFETY: a plain creation.
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, READ, None, &mut t) }.map_err(said("a texture"))?;
        t.ok_or_else(|| "no texture".into())
    }

    fn cpu(&self, heap: &ID3D12DescriptorHeap, kind: D3D12_DESCRIPTOR_HEAP_TYPE, i: usize) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        // SAFETY: a live heap; `i` is within it.
        unsafe {
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: heap.GetCPUDescriptorHandleForHeapStart().ptr + i * self.device.GetDescriptorHandleIncrementSize(kind) as usize }
        }
    }

    /// The textures for these sizes; the card is done with the old ones.
    fn size(&mut self, region: [u32; 2], panel: [u32; 2], format: DXGI_FORMAT, second: u32) -> Result<bool> {
        let made_for = (region, panel, format, second);
        if self.sized.as_ref().is_some_and(|s| s.made_for == made_for) {
            return Ok(false);
        }
        if !self.finish(1000) {
            return Err("the card does not finish".into());
        }
        self.sized = None;
        let [w, h] = region;
        let copied = self.texture(w, h, format, false)?;
        let quarter = self.texture(w.div_ceil(4), h.div_ceil(4), HALF, true)?;
        let small = || self.texture(w.div_ceil(4 * second), h.div_ceil(4 * second), HALF, true);
        let small = [small()?, small()?];
        let drawn = self.texture(panel[0], panel[1], DRAWN, false)?;
        let pitch = (panel[0] * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        // SAFETY: views of live textures, in heaps of ours the card does not use.
        unsafe {
            const VIEWS: D3D12_DESCRIPTOR_HEAP_TYPE = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            let tables = [[&copied, &small[0], &drawn], [&copied; 3], [&quarter; 3], [&small[0]; 3], [&small[1]; 3]];
            for (i, t) in tables.into_iter().flatten().enumerate() {
                self.device.CreateShaderResourceView(t, None, self.cpu(&self.views, VIEWS, i));
            }
            for (i, t) in [&quarter, &small[0], &small[1]].into_iter().enumerate() {
                self.device.CreateRenderTargetView(t, None, self.cpu(&self.targets, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, i));
            }
            for i in 0..self.slots.len() {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: u64::from(pitch) * u64::from(panel[1].max(1)),
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
                let mut buffer: Option<ID3D12Resource> = None;
                self.device
                    .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut buffer)
                    .map_err(said("upload memory"))?;
                let buffer = buffer.ok_or("no upload memory")?;
                let mut data: *mut c_void = std::ptr::null_mut();
                buffer.Map(0, None, Some(&mut data)).map_err(said("upload memory"))?;
                self.slots[i].upload = Some((buffer, data as usize));
            }
        }
        self.sized = Some(Sized { made_for, copied, quarter, small, drawn, pitch });
        Ok(true)
    }

    /// Draws `picture` into `back`, a buffer in the state PRESENT, and sends
    /// that. False: not this time, the card is behind.
    pub fn show(&mut self, back: &ID3D12Resource, light: Light, picture: &mut Picture) -> Result<bool> {
        // SAFETY: a live texture.
        let desc = unsafe { back.GetDesc() };
        let format = plain(desc.Format).ok_or_else(|| format!("a window of format {}", desc.Format.0))?;
        let (w, h) = (desc.Width as i32, desc.Height as i32);
        let (pw, ph) = (picture.width as i32, picture.height as i32);
        if pw == 0 || ph == 0 || picture.px.len() != picture.width * picture.height {
            return Ok(false);
        }
        // The shadow's reach.
        let reach = (128.0 * picture.scale).ceil() as i32;
        let (x, y) = picture.at;
        let (x0, y0) = ((x - reach).clamp(0, w), (y - reach).clamp(0, h));
        let (x1, y1) = ((x + pw + reach).clamp(0, w), (y + ph + reach).clamp(0, h));
        if x1 <= x0 || y1 <= y0 {
            return Ok(false);
        }
        let region = [(x1 - x0) as u32, (y1 - y0) as u32];
        let second = if picture.scale < 1.75 { 2 } else { 4 };

        let slot = self.next % self.slots.len();
        // (Its list may be under way: a moment, else this frame is without.)
        if !self.wait(self.slots[slot].fence, 100) {
            return Ok(false);
        }
        if self.size(region, [pw as u32, ph as u32], format, second)? {
            picture.fresh = 0..picture.height;
        }
        if !self.compose.iter().any(|(f, _)| *f == format) {
            let made = pipeline(&self.device, &self.root, include_bytes!("shaders/compose.cso"), format)?;
            self.compose.push((format, made));
        }
        let compose = &self.compose.iter().find(|(f, _)| *f == format).ok_or("no pipeline")?.1;
        let sized = self.sized.as_ref().ok_or("no textures")?;
        let Slot { allocator, list, upload, .. } = &self.slots[slot];
        const RT: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
        // SAFETY: a list of ours the card is done with; all it names is held
        // by `self` until the fence, but the buffer of the swap chain, which
        // is presented behind this list.
        unsafe {
            allocator.Reset().map_err(said("the allocator"))?;
            list.Reset(allocator, None).map_err(said("the list"))?;
            let fresh = picture.fresh.start.min(picture.height)..picture.fresh.end.min(picture.height);
            if !fresh.is_empty() {
                let (buffer, data) = upload.as_ref().ok_or("no upload memory")?;
                let pitch = sized.pitch as usize;
                for row in fresh.clone() {
                    let from = &picture.px[row * picture.width..][..picture.width];
                    std::ptr::copy_nonoverlapping(from.as_ptr(), (*data as *mut u8).add(row * pitch).cast(), picture.width);
                }
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(buffer),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DRAWN, Width: pw as u32, Height: ph as u32, Depth: 1, RowPitch: sized.pitch },
                        },
                    },
                };
                let part = D3D12_BOX { left: 0, top: fresh.start as u32, front: 0, right: pw as u32, bottom: fresh.end as u32, back: 1 };
                list.ResourceBarrier(&[barrier(&sized.drawn, READ, D3D12_RESOURCE_STATE_COPY_DEST)]);
                list.CopyTextureRegion(&whole(&sized.drawn), 0, fresh.start as u32, 0, &from, Some(&part));
                list.ResourceBarrier(&[barrier(&sized.drawn, D3D12_RESOURCE_STATE_COPY_DEST, READ)]);
            }

            const PRESENT: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PRESENT;
            const SOURCE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_SOURCE;
            list.ResourceBarrier(&[barrier(back, PRESENT, SOURCE), barrier(&sized.copied, READ, D3D12_RESOURCE_STATE_COPY_DEST)]);
            let part = D3D12_BOX { left: x0 as u32, top: y0 as u32, front: 0, right: x1 as u32, bottom: y1 as u32, back: 1 };
            list.CopyTextureRegion(&whole(&sized.copied), 0, 0, 0, &whole(back), Some(&part));
            list.ResourceBarrier(&[barrier(back, SOURCE, RT), barrier(&sized.copied, D3D12_RESOURCE_STATE_COPY_DEST, READ)]);

            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetGraphicsRootSignature(&self.root);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            let (mode, paper) = match light {
                Light::Srgb => (0.0, 1.0),
                Light::Hdr10(p) => (1.0, p),
                Light::Linear(p) => (2.0, p),
            };
            let s = picture.scale;
            let factor = 4.0 * second as f32;
            let numbers = |across: [f32; 2], factor: f32| -> [f32; NUMBERS as usize] {
                let [rw, rh] = region.map(|v| v as f32);
                let sigma = 30.0 * s / (4.0 * second as f32);
                let r = super::page::RADIUS * s;
                [x0 as f32, y0 as f32, rw, rh, x as f32, y as f32, pw as f32, ph as f32, r, s, mode, paper, across[0], across[1], sigma, factor]
            };
            let step = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            let table = |i: u32| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.views.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(3 * i * step) };
            let target = |i: usize| self.cpu(&self.targets, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, i);
            let draw = |state: &ID3D12PipelineState, to: D3D12_CPU_DESCRIPTOR_HANDLE, area: [i32; 4], from: u32, n: [f32; NUMBERS as usize]| {
                let [l, t, r, b] = area;
                list.SetPipelineState(state);
                list.OMSetRenderTargets(1, Some(&to), false, None);
                // (The viewport from the corner: the shaders go by the pixel's place.)
                list.RSSetViewports(&[D3D12_VIEWPORT { Width: r as f32, Height: b as f32, MaxDepth: 1.0, ..Default::default() }]);
                list.RSSetScissorRects(&[RECT { left: l, top: t, right: r, bottom: b }]);
                list.SetGraphicsRoot32BitConstants(0, NUMBERS, n.as_ptr().cast(), 0);
                list.SetGraphicsRootDescriptorTable(1, table(from));
                list.DrawInstanced(3, 1, 0, 0);
            };
            let q = [0, 0, region[0].div_ceil(4) as i32, region[1].div_ceil(4) as i32];
            let k = [0, 0, region[0].div_ceil(4 * second) as i32, region[1].div_ceil(4 * second) as i32];
            let [a, b] = &sized.small;
            list.ResourceBarrier(&[barrier(&sized.quarter, READ, RT), barrier(a, READ, RT)]);
            draw(&self.passes[0], target(0), q, 1, numbers([0.0; 2], 4.0));
            list.ResourceBarrier(&[barrier(&sized.quarter, RT, READ)]);
            draw(&self.passes[1], target(1), k, 2, numbers([0.0; 2], second as f32));
            list.ResourceBarrier(&[barrier(a, RT, READ), barrier(b, READ, RT)]);
            draw(&self.passes[2], target(2), k, 3, numbers([1.0, 0.0], 1.0));
            list.ResourceBarrier(&[barrier(b, RT, READ), barrier(a, READ, RT)]);
            draw(&self.passes[2], target(1), k, 4, numbers([0.0, 1.0], 1.0));
            list.ResourceBarrier(&[barrier(a, RT, READ)]);

            let view = D3D12_RENDER_TARGET_VIEW_DESC { Format: format, ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.device.CreateRenderTargetView(back, Some(&view), target(3));
            draw(compose, target(3), [x0, y0, x1, y1], 0, numbers([0.0; 2], factor));
            list.ResourceBarrier(&[barrier(back, RT, PRESENT)]);
            list.Close().map_err(said("the list"))?;
            self.queue.ExecuteCommandLists(&[Some(list.cast().map_err(said("the list"))?)]);
            self.value += 1;
            self.slots[slot].fence = self.value;
            self.next += 1;
            self.queue.Signal(&self.fence, self.value).map_err(said("the fence"))?;
        }
        picture.fresh = 0..0;
        Ok(true)
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        // (Nothing the card still reads may go.)
        if !self.finish(2000) {
            crate::say!("WARN  menu: the card does not finish: what it reads is kept");
            for s in self.slots.drain(..) {
                std::mem::forget(s);
            }
            std::mem::forget(self.sized.take());
            std::mem::forget((self.root.clone(), self.passes.clone(), self.views.clone(), self.fence.clone()));
            for (_, p) in self.compose.drain(..) {
                std::mem::forget(p);
            }
        }
        // SAFETY: an event of ours, waited for by nobody any more.
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

fn pipeline(device: &ID3D12Device, root: &ID3D12RootSignature, shader: &[u8], format: DXGI_FORMAT) -> Result<ID3D12PipelineState> {
    let code = |b: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: b.as_ptr().cast(), BytecodeLength: b.len() };
    let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
    formats[0] = format;
    let mut blend = D3D12_BLEND_DESC::default();
    // (Not the alpha.)
    blend.RenderTarget[0].RenderTargetWriteMask = 7;
    let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        // SAFETY: a pointer without a count of its own, alive for the call.
        pRootSignature: unsafe { std::mem::transmute_copy(root) },
        VS: code(include_bytes!("shaders/vertex.cso")),
        PS: code(shader),
        BlendState: blend,
        SampleMask: u32::MAX,
        RasterizerState: D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_NONE, DepthClipEnable: true.into(), ..Default::default() },
        PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        NumRenderTargets: 1,
        RTVFormats: formats,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    // SAFETY: a whole description, alive for the call.
    unsafe { device.CreateGraphicsPipelineState(&desc) }.map_err(said("a pipeline"))
}

#[cfg(test)]
mod tests;
