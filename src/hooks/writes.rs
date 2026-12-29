//! Writes to textures that are on the card already.
//!
//! One list of ours on the queue the runner fills them on: each texture from
//! its resting state to a copy's destination, its levels, and back. The
//! runner's own lists leave a texture in that state at their end, so between
//! any two of them is a place for ours. The textures are held until the card
//! has finished; the runner gives a texture's memory back only when the last
//! hold on it goes.

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::core::Interface;

use super::copies::unseen;

/// What a texture gets: by subresource the rows, without gaps, and how many
/// bytes one has.
pub struct Write {
    pub texture: ID3D12Resource,
    pub rest: D3D12_RESOURCE_STATES,
    pub levels: Vec<(u32, Vec<u8>, usize)>,
}

/// Work the card may not have finished.
pub struct Sent {
    fence: ID3D12Fence,
    _held: (ID3D12CommandAllocator, ID3D12GraphicsCommandList, ID3D12Resource, Vec<ID3D12Resource>),
}

impl Sent {
    pub fn done(&self) -> bool {
        // SAFETY: a live fence. (A lost device gives the greatest number.)
        unsafe { self.fence.GetCompletedValue() >= 1 }
    }
}

fn transition(t: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: a pointer without a count of its own; the texture
                // outlives the barrier.
                pResource: unsafe { std::mem::transmute_copy(t) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

/// Sends `writes` to `queue`.
pub fn send(queue: &ID3D12CommandQueue, writes: &[Write]) -> Result<Sent, String> {
    unseen(|| send_all(queue, writes))
}

fn send_all(queue: &ID3D12CommandQueue, writes: &[Write]) -> Result<Sent, String> {
    let said = |what: &'static str| move |e: windows::core::Error| format!("{what}: {e}");
    // SAFETY: plain D3D12 on live objects; what the list names is held by
    // `Sent`, and every footprint lies in the buffer.
    unsafe {
        let mut device: Option<ID3D12Device> = None;
        queue.GetDevice(&mut device).map_err(said("the queue's device"))?;
        let device = device.ok_or("no device")?;
        // Where each level lies in the upload buffer.
        let mut places = Vec::new();
        let mut total = 0u64;
        for w in writes {
            let desc = w.texture.GetDesc();
            for (sub, bytes, row) in &w.levels {
                let mut f = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
                let (mut rows, mut row_bytes, mut size) = (0, 0, 0);
                let at = total.next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT));
                device.GetCopyableFootprints(&desc, *sub, 1, at, Some(&mut f), Some(&mut rows), Some(&mut row_bytes), Some(&mut size));
                if row_bytes != *row as u64 || rows as usize * row != bytes.len() || size == u64::MAX {
                    return Err(format!("level {sub} has rows of another size"));
                }
                places.push(f);
                total = at + size;
            }
        }
        let buffer = upload(&device, total)?;
        let mut data: *mut c_void = std::ptr::null_mut();
        buffer.Map(0, None, Some(&mut data)).map_err(said("the upload memory"))?;
        for ((_, bytes, row), f) in writes.iter().flat_map(|w| &w.levels).zip(&places) {
            for (y, from) in bytes.chunks_exact(*row).enumerate() {
                let to = data.cast::<u8>().add(f.Offset as usize + y * f.Footprint.RowPitch as usize);
                std::ptr::copy_nonoverlapping(from.as_ptr(), to, *row);
            }
        }
        buffer.Unmap(0, None);

        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).map_err(said("the allocator"))?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).map_err(said("the list"))?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(said("the fence"))?;
        let all = |back: bool| -> Vec<D3D12_RESOURCE_BARRIER> {
            let one = |w: &Write| {
                let (a, b) = (w.rest, D3D12_RESOURCE_STATE_COPY_DEST);
                if back { transition(&w.texture, b, a) } else { transition(&w.texture, a, b) }
            };
            writes.iter().map(one).collect()
        };
        list.ResourceBarrier(&all(false));
        let mut place = places.into_iter();
        for w in writes {
            for ((sub, ..), f) in w.levels.iter().zip(&mut place) {
                let to = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&w.texture),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: *sub },
                };
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&buffer),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f },
                };
                list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            }
        }
        list.ResourceBarrier(&all(true));
        list.Close().map_err(said("the list"))?;
        queue.ExecuteCommandLists(&[Some(list.cast().map_err(said("the list"))?)]);
        let held = (allocator, list, buffer, writes.iter().map(|w| w.texture.clone()).collect());
        let sent = Sent { fence, _held: held };
        if let Err(e) = queue.Signal(&sent.fence, 1) {
            // Nothing says when the card is done: held for good.
            std::mem::forget(sent);
            return Err(format!("the fence: {e}"));
        }
        Ok(sent)
    }
}

/// Bytes for a place in a buffer on the card.
pub struct Bytes<'a> {
    pub buffer: &'a ID3D12Resource,
    pub at: u64,
    pub bytes: &'a [u8],
}

/// A list that writes them, not sent yet.
pub struct Ready {
    list: ID3D12CommandList,
    sent: Sent,
}

/// Has it all made for `queue`. (No barriers: a buffer is as good as in every
/// state at the start of a list, and between lists has none.)
pub fn ready(queue: &ID3D12CommandQueue, to: Bytes) -> Result<Ready, String> {
    let said = |what: &'static str| move |e: windows::core::Error| format!("{what}: {e}");
    // SAFETY: plain D3D12 on live objects; what the list names is held by `Sent`.
    unseen(|| unsafe {
        let mut device: Option<ID3D12Device> = None;
        queue.GetDevice(&mut device).map_err(said("the queue's device"))?;
        let device = device.ok_or("no device")?;
        let len = to.bytes.len() as u64;
        if to.at + len > to.buffer.GetDesc().Width {
            return Err("it does not fit".into());
        }
        let upload = upload(&device, len)?;
        let mut data: *mut c_void = std::ptr::null_mut();
        upload.Map(0, None, Some(&mut data)).map_err(said("the upload memory"))?;
        std::ptr::copy_nonoverlapping(to.bytes.as_ptr(), data.cast::<u8>(), to.bytes.len());
        upload.Unmap(0, None);
        let kind = queue.GetDesc().Type;
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).map_err(said("the allocator"))?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).map_err(said("the list"))?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(said("the fence"))?;
        list.CopyBufferRegion(to.buffer, to.at, &upload, 0, len);
        list.Close().map_err(said("the list"))?;
        let plain = list.cast().map_err(said("the list"))?;
        Ok(Ready { list: plain, sent: Sent { fence, _held: (allocator, list, upload, vec![to.buffer.clone()]) } })
    })
}

impl Ready {
    pub fn send(self, queue: &ID3D12CommandQueue) -> Result<Sent, String> {
        let Ready { list, sent } = self;
        // SAFETY: a closed list for a queue of this kind.
        unseen(|| unsafe {
            queue.ExecuteCommandLists(&[Some(list)]);
            if let Err(e) = queue.Signal(&sent.fence, 1) {
                // Nothing says when the card is done: held for good.
                std::mem::forget(sent);
                return Err(format!("the fence: {e}"));
            }
            Ok(sent)
        })
    }
}

/// Upload memory of so many bytes.
fn upload(device: &ID3D12Device, len: u64) -> Result<ID3D12Resource, String> {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: len.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut buffer: Option<ID3D12Resource> = None;
    // SAFETY: a plain call on a live device.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut buffer) }
        .map_err(|e| format!("the upload memory: {e}"))?;
    buffer.ok_or("no upload memory".into())
}

/// How many holds there are on a texture, one of them the caller's.
pub fn holds(texture: &ID3D12Resource) -> u32 {
    let raw = texture.as_raw();
    let unknown = &texture.vtable().base__.base__.base__.base__;
    // SAFETY: a live object; its count is as before in the end.
    unsafe {
        (unknown.AddRef)(raw);
        (unknown.Release)(raw)
    }
}
