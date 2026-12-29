//! The thigh-highs' mesh on the card: changed on its way there, and written
//! again when its length or its band is to be another.
//!
//! The runner keeps the title's vertices in large buffers, many meshes in one,
//! and fills each once, on its copy queue. It uses a mesh's memory for another
//! one when the title has let go of it, and does not say so; but the other one
//! is copied there first. So:
//!
//! - every copy into such a buffer is looked at ([`region`]): what it covers is
//!   no longer known;
//! - what is written again ([`turn`]) goes to the very queue that filled it, and
//!   under the lock those looks take. Whatever the runner copies there after
//!   that comes after ours on that queue too, and has the last word.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{ID3D12CommandQueue, ID3D12Resource};
use windows::core::Interface;

use crate::fit::{self, Fit, HEAD, KNOWN, Mesh, Shape};
use crate::hooks::copies::{self, Region};
use crate::hooks::writes::{self, Bytes, Sent};

/// The runner cuts the memory of its meshes in units of this.
const UNIT: u64 = 256;

struct Place {
    id: u64,
    buffer: ID3D12Resource,
    at: u64,
    which: usize,
    /// None: a copy of ours went wrong, it stays.
    shows: Option<Shape>,
    /// The list that fills it, not submitted yet; 0: none.
    list: usize,
    queue: Option<ID3D12CommandQueue>,
}

impl Place {
    fn meets(&self, buffer: usize, at: u64, len: u64) -> bool {
        self.buffer.as_raw() as usize == buffer && at < self.at + KNOWN[self.which].len as u64 && self.at < at + len
    }
}

struct State {
    all: Vec<Place>,
    wanted: Shape,
    next: u64,
}

static STATE: Mutex<State> = Mutex::new(State { all: Vec::new(), wanted: Shape { fit: Fit { length: 0.0, height: 0.0 }, edge: 0.0, out: 0.0, sink: 0.0 }, next: 1 });
/// The title's own, and what is known of it. In memory only.
static OWN: [OnceLock<(Vec<u8>, Mesh)>; KNOWN.len()] = [const { OnceLock::new() }; KNOWN.len()];

/// For the log: meshes that came, written again, and the time of the last in µs.
pub static CAME: AtomicU32 = AtomicU32::new(0);
pub static AGAIN: AtomicU32 = AtomicU32::new(0);
pub static AGAIN_TIME: AtomicU64 = AtomicU64::new(0);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    fn note(&self) {
        copies::note_regions(self.all.iter().map(|p| p.buffer.as_raw() as usize), self.all.iter().any(|p| p.list != 0));
    }
}

/// Has the mesh so from now on: at once where it comes, with the next [`turn`]
/// where it is.
pub fn show(shape: Shape) {
    state().wanted = shape;
}

/// Where in a copy of this length mesh `which` can lie. (Copies whose ends meet
/// may be sent as one. All but the last then fill whole units, and a mesh of
/// ours does not. The title may round its size up a little.)
fn within(which: usize, len: u64) -> Option<u64> {
    let more = len.checked_sub(KNOWN[which].len as u64)?;
    (more % UNIT < 16).then_some(more - more % UNIT)
}

pub fn wants(len: u64) -> bool {
    (0..KNOWN.len()).any(|i| within(i, len).is_some())
}

/// Bytes on their way into a buffer on the card.
pub fn region(r: &Region) {
    let ours = (0..KNOWN.len()).find_map(|i| {
        let (before, from) = (within(i, r.len)?, r.from?);
        // SAFETY: within the copy, whose bytes are readable at `from`.
        let bytes = |len| unsafe { std::slice::from_raw_parts(from.add(before as usize), len) };
        // (Upload memory is slow to read: the header says enough of most.)
        (fit::hash(bytes(HEAD)) == KNOWN[i].head).then(|| (i, before, bytes(KNOWN[i].len).to_vec()))
    });
    let ours = ours.filter(|(i, _, own)| {
        let known = fit::hash(own) == KNOWN[*i].all;
        if !known {
            crate::say!("WARN  a mesh of {} bytes looks like the thigh-highs' but is another: it stays", own.len());
        }
        known
    });
    let buffer = r.to.as_raw() as usize;
    let mut s = state();
    s.all.retain(|p| !p.meets(buffer, r.at, r.len));
    if let Some((i, before, own)) = ours {
        if OWN[i].get().is_none()
            && let Some(mesh) = Mesh::read(&own)
        {
            let _ = OWN[i].set((own, mesh));
        }
        if let Some((own, mesh)) = OWN[i].get() {
            CAME.fetch_add(1, Relaxed);
            let shape = s.wanted;
            if let Some(from) = r.from.filter(|_| !shape.own()) {
                let made = mesh.made(own, shape);
                // SAFETY: as above, and the memory is mapped for writing.
                unsafe { std::ptr::copy_nonoverlapping(made.as_ptr(), from.add(before as usize), made.len()) };
            }
            let id = s.next;
            s.next += 1;
            s.all.push(Place { id, buffer: r.to.clone(), at: r.at + before, which: i, shows: Some(shape), list: r.list, queue: None });
        }
    }
    s.note();
}

/// These lists were submitted to the queue.
pub fn sent(lists: &[usize], queue: &ID3D12CommandQueue) {
    let mut s = state();
    for p in s.all.iter_mut().filter(|p| p.list != 0 && lists.contains(&p.list)) {
        (p.list, p.queue) = (0, Some(queue.clone()));
    }
    s.note();
}

/// As [`crate::live::lost`].
pub fn lost(then: &dyn Fn()) {
    let mut s = state();
    for p in s.all.iter_mut().filter(|p| p.list != 0) {
        p.list = crate::live::UNSEEN;
    }
    then();
}

/// Lets go of buffers the runner has let go of; how many meshes are left.
pub fn sweep() -> usize {
    let mut gone = Vec::new();
    let left = {
        let mut s = state();
        // (Several meshes may lie in one buffer: each has a hold on it.)
        let ours = |s: &State, b: usize| s.all.iter().filter(|p| p.buffer.as_raw() as usize == b).count() as u32;
        let dead: Vec<usize> =
            s.all.iter().filter(|p| writes::holds(&p.buffer) == ours(&s, p.buffer.as_raw() as usize)).map(|p| p.buffer.as_raw() as usize).collect();
        let mut i = 0;
        while i < s.all.len() {
            if dead.contains(&(s.all[i].buffer.as_raw() as usize)) { gone.push(s.all.swap_remove(i)) } else { i += 1 }
        }
        s.note();
        s.all.len()
    };
    // (Outside the lock: the runner takes its memory back in here.)
    drop(gone);
    left
}

/// How many are known on the card, and of them those that cannot be changed.
pub fn on_card() -> (usize, usize) {
    let s = state();
    (s.all.len(), s.all.iter().filter(|p| p.shows.is_none()).count())
}

/// Writes to the meshes that do not have the shape they are to.
pub fn turn(work: &mut Vec<Sent>) {
    work.retain(|s| !s.done());
    if work.len() > 4 {
        return; // (the card is behind)
    }
    let (shape, jobs) = {
        let s = state();
        let shape = s.wanted;
        let due = s.all.iter().filter(|p| p.list == 0 && p.shows.is_some_and(|f| f != shape));
        (shape, due.filter_map(|p| Some((p.id, p.buffer.clone(), p.at, p.which, p.queue.clone()?))).collect::<Vec<_>>())
    };
    if jobs.is_empty() {
        return;
    }
    let began = Instant::now();
    let mut made: [Option<Arc<Vec<u8>>>; KNOWN.len()] = Default::default();
    for (id, buffer, at, which, queue) in jobs {
        let Some((own, mesh)) = OWN[which].get() else { continue };
        let bytes = made[which].get_or_insert_with(|| Arc::new(mesh.made(own, shape))).clone();
        // All that takes time first; then, with nobody copying, the last look.
        let ready = writes::ready(&queue, Bytes { buffer: &buffer, at, bytes: &bytes });
        let mut s = state();
        let Some(p) = s.all.iter_mut().find(|p| p.id == id && p.list == 0) else { continue };
        match ready.and_then(|r| r.send(&queue)) {
            Ok(sent) => {
                p.shows = Some(shape);
                work.push(sent);
                AGAIN.fetch_add(1, Relaxed);
            }
            Err(e) => {
                p.shows = None;
                crate::say!("ERROR the thigh-highs' mesh: {e}: it changes when it is loaded next");
            }
        }
    }
    AGAIN_TIME.store(began.elapsed().as_micros() as u64, Relaxed);
}

#[cfg(test)]
mod tests;
