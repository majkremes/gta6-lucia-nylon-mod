//! The garments' textures on the card: noted as they are filled, written to
//! again when their garment is to look otherwise.
//!
//! Each texture noted has a key for what it shows ([`Textures::key`]). When
//! the garment's key is another, [`turn`] writes all its levels at once, made
//! from the title's own, which were kept on their way ([`textures::keep`]).
//! The hooks only note; the work is the mod's thread's.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use crate::hooks::copies::{self, Place};
use crate::hooks::writes::{self, Sent, Write};
use crate::textures::{self, Garment, KNOWN, Shown, Texture, Textures};

/// Of a key: what the texture shows is not of one look.
const MIXED: u64 = 0;
/// In place of a list: it went by unseen.
pub const UNSEEN: usize = usize::MAX;

struct OnCard {
    texture: ID3D12Resource,
    what: Texture,
    /// The title's level that is its first.
    top: u32,
    mips: u32,
    key: u64,
    /// A list not submitted yet that copies into it; 0: none.
    list: usize,
    since: Instant,
    /// The state between the runner's lists.
    rest: Option<D3D12_RESOURCE_STATES>,
    /// Counts what was copied into it.
    changes: u32,
    /// Not to be written to: something was not as known.
    left: bool,
}

impl OnCard {
    fn at(&self) -> usize {
        self.texture.as_raw() as usize
    }
}

#[derive(Default)]
struct Live {
    all: Vec<OnCard>,
    queue: Option<ID3D12CommandQueue>,
}

impl Live {
    fn note(&self) {
        copies::note(self.all.len(), self.all.iter().filter(|t| t.list != 0).count());
    }
}

static LIVE: Mutex<Live> = Mutex::new(Live { all: Vec::new(), queue: None });
static NOW: RwLock<[Option<Arc<Textures>>; 2]> = RwLock::new([None, None]);

/// Counts for the log, by [`Texture`]: textures filled, levels in all, the
/// finest side seen, levels left as they were; by garment: textures written
/// to again, and the time of it in µs.
#[derive(Default)]
pub struct Count {
    pub filled: AtomicU32,
    pub levels: AtomicU32,
    pub finest: AtomicU32,
    pub refused: AtomicU32,
    /// Small levels like one of ours, but without the finer ones ahead of them:
    /// of another texture, which is none of our business.
    pub alike: AtomicU32,
}
pub static COUNTS: [Count; 7] =
    [const { Count { filled: AtomicU32::new(0), levels: AtomicU32::new(0), finest: AtomicU32::new(0), refused: AtomicU32::new(0), alike: AtomicU32::new(0) } }; 7];
pub static AGAIN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
pub static AGAIN_TIME: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Why a texture is not as it is to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// No program of the game has our code yet.
    NoProgram,
    /// It lies where the CPU cannot write; known by its size alone.
    NotWritable,
    /// It begins as ours does, and goes on otherwise.
    Altered,
    /// A level that is not known came into a texture of ours.
    Unknown,
    /// What it is to become could not be made.
    NotMade,
    /// The texture on the card has another number of levels or layers.
    Shape,
    /// Another texture of ours came into the same one on the card.
    Reused,
    /// Its levels lie in other places than in the game's.
    Order,
    /// The list that filled it was not seen submitted.
    NotSent,
    /// Its state on the card is not known.
    State,
    /// Not all of the game's own levels were seen.
    Missing,
    /// The card refused the write.
    Failed,
}

impl Why {
    const ALL: [Why; 12] = [
        Why::NoProgram, Why::NotWritable, Why::Altered, Why::Unknown, Why::NotMade, Why::Shape,
        Why::Reused, Why::Order, Why::NotSent, Why::State, Why::Missing, Why::Failed,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Why::NoProgram => "no program had the nylon yet",
            Why::NotWritable => "a level of its size was where the CPU cannot write",
            Why::Altered => "unknown content (it begins as the game's own)",
            Why::Unknown => "unknown content in a texture of ours",
            Why::NotMade => "its new level could not be made",
            Why::Shape => "other levels or layers than known",
            Why::Reused => "its place on the card has another texture",
            Why::Order => "its levels are in another order",
            Why::NotSent => "its upload was not seen submitted",
            Why::State => "its state on the card is not known",
            Why::Missing => "not all of its own levels were seen",
            Why::Failed => "the card refused the write",
        }
    }
}

/// How often, by texture and reason, and the side of the level it was last.
static WHY: [[(AtomicU32, AtomicU32); 12]; 7] = [const { [const { (AtomicU32::new(0), AtomicU32::new(0)) }; 12] }; 7];

pub fn note(what: Texture, why: Why, side: u32) {
    let (n, last) = &WHY[what as usize][why as usize];
    n.fetch_add(1, Relaxed);
    last.store(side, Relaxed);
}

/// Of `what`: each reason, how often, and the side of the last level (0: of the
/// whole texture).
fn reasons(what: Texture) -> Vec<(Why, u32, u32)> {
    let of = |w: Why| {
        let (n, side) = &WHY[what as usize][w as usize];
        (w, n.load(Relaxed), side.load(Relaxed))
    };
    let came = COUNTS[what as usize].levels.load(Relaxed) > 0;
    // (By size alone it may be any texture: no reason if this one came.)
    Why::ALL.into_iter().map(of).filter(|r| r.1 > 0 && !(came && r.0 == Why::NotWritable)).collect()
}

/// Which textures were not changed, why and how often: one line, or none.
pub fn unchanged() -> Option<String> {
    let mut parts = Vec::new();
    for t in Texture::ALL {
        let list: Vec<String> = reasons(t)
            .into_iter()
            .map(|(w, n, side)| format!("{} ({n}x{})", w.words(), if side > 0 { format!(", last {side} wide") } else { String::new() }))
            .collect();
        if !list.is_empty() {
            parts.push(format!("{t:?}: {}", list.join(", ")));
        }
    }
    // (All but one of a garment's came: that one is missed.)
    for g in Garment::ALL {
        let of = || Texture::ALL.into_iter().filter(move |t| t.garment() == g);
        let came = |t: &Texture| COUNTS[*t as usize].levels.load(Relaxed) > 0;
        if of().any(|t| came(&t)) {
            parts.extend(of().filter(|t| !came(t) && reasons(*t).is_empty()).map(|t| format!("{t:?}: never seen")));
        }
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The first reason that keeps a texture as it was for good.
pub fn worst() -> Option<&'static str> {
    let all: Vec<_> = Texture::ALL.into_iter().flat_map(reasons).collect();
    let lasting = [Why::NotMade, Why::Reused, Why::Order, Why::NotSent, Why::State, Why::Missing, Why::Failed];
    lasting.into_iter().find(|w| all.iter().any(|r| r.0 == *w)).map(Why::words)
}

/// A level that is not known goes into `to`: noted if that is one of ours.
pub fn strange(to: &Place, side: u32) {
    let at = to.texture.as_raw() as usize;
    let what = live().all.iter().find(|t| t.at() == at).map(|t| t.what);
    if let Some(what) = what {
        note(what, Why::Unknown, side);
    }
}

fn live() -> MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The textures `g` is shown with now.
pub fn now(g: Garment) -> Option<Arc<Textures>> {
    NOW.read().unwrap_or_else(|e| e.into_inner())[g as usize].clone()
}

/// Has `g` shown so from now on: uploads at once, what is on the card with the
/// next [`turn`].
pub fn show(g: Garment, shown: Shown) {
    let new = Arc::new(Textures::new(g, shown));
    NOW.write().unwrap_or_else(|e| e.into_inner())[g as usize] = Some(new);
}

/// Notes a copy into `to`, whose first level is the title's `top`-th.
fn filled(live: &mut Live, to: &Place, what: Texture, key: u64) {
    let at = to.texture.as_raw() as usize;
    let i = match live.all.iter().position(|t| t.at() == at) {
        // (Its address is its own as long as it is held here.)
        Some(i) if live.all[i].what == what => i,
        Some(i) => {
            if !std::mem::replace(&mut live.all[i].left, true) {
                note(what, Why::Reused, 0);
            }
            return;
        }
        None => {
            // SAFETY: a live texture.
            let desc = unsafe { to.texture.GetDesc() };
            let mips = u32::from(desc.MipLevels);
            let Some(top) = what.levels().checked_sub(mips).filter(|_| desc.DepthOrArraySize == 1) else {
                note(what, Why::Shape, 0);
                return;
            };
            COUNTS[what as usize].filled.fetch_add(1, Relaxed);
            let texture = to.texture.clone();
            let since = Instant::now();
            live.all.push(OnCard { texture, what, top, mips, key, list: 0, since, rest: None, changes: 0, left: false });
            live.all.len() - 1
        }
    };
    let t = &mut live.all[i];
    if t.key != key {
        t.key = MIXED;
    }
    (t.list, t.since, t.rest) = (to.list, Instant::now(), None);
    t.changes += 1;
    live.note();
}

/// Known level `i` went into `to`, as `key` has it.
pub fn arrived(to: &Place, i: usize, key: u64) {
    let k = &KNOWN[i];
    let c = &COUNTS[k.texture as usize];
    c.levels.fetch_add(1, Relaxed);
    c.finest.fetch_max(k.side, Relaxed);
    let mut live = live();
    filled(&mut live, to, k.texture, key);
    let at = to.texture.as_raw() as usize;
    if let Some(t) = live.all.iter_mut().find(|t| t.at() == at && t.top + to.sub != k.level) {
        if !std::mem::replace(&mut t.left, true) {
            note(k.texture, Why::Order, k.side);
        }
    }
}

/// A level of the texture at `from` was copied into another, on the card: as
/// the runner does when a texture gets finer levels, or fewer.
pub fn moved(from: usize, _: u32, to: &Place) {
    let mut live = live();
    let Some((what, key)) = live.all.iter().find(|t| t.at() == from).map(|t| (t.what, t.key)) else { return };
    filled(&mut live, to, what, key);
}

pub fn rests(list: usize, texture: usize, state: D3D12_RESOURCE_STATES) {
    if [D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE].contains(&state) {
        return;
    }
    if let Some(t) = live().all.iter_mut().find(|t| t.list == list && t.at() == texture) {
        t.rest = Some(state);
    }
}

pub fn sent(lists: &[usize], queue: &ID3D12CommandQueue) {
    let mut live = live();
    let mut any = false;
    for t in live.all.iter_mut().filter(|t| t.list != 0 && lists.contains(&t.list)) {
        t.list = 0;
        any = true;
    }
    if any {
        // SAFETY: a live queue.
        if live.queue.is_none() && unsafe { queue.GetDesc() }.Type == D3D12_COMMAND_LIST_TYPE_DIRECT {
            live.queue = Some(queue.clone());
        }
        live.note();
    }
}

/// The lists waited for may have gone by unseen: they are waited for no more,
/// and nothing is written to what they filled. (A later list may have the
/// address of one.) `then` is called before a new one can be noted.
pub fn lost(then: &dyn Fn()) {
    let mut live = live();
    for t in live.all.iter_mut().filter(|t| t.list != 0) {
        t.list = UNSEEN;
    }
    then();
}

/// Lets go of the textures the runner has let go of; which garments are on the
/// card.
pub fn sweep() -> [bool; 2] {
    let mut gone = Vec::new();
    let mut on = [false; 2];
    {
        let mut live = live();
        let mut i = 0;
        while i < live.all.len() {
            // (Nobody else has it: nobody can copy into it any more either.)
            if writes::holds(&live.all[i].texture) == 1 {
                gone.push(live.all.swap_remove(i));
            } else {
                on[live.all[i].what.garment() as usize] = true;
                i += 1;
            }
        }
        if !gone.is_empty() {
            live.note();
        }
    }
    // (Outside the lock: the runner takes its memory back in here.)
    drop(gone);
    on
}

/// How many of `what` are on the card, and how many of them cannot be written
/// to.
pub fn on_card(what: Texture) -> (usize, usize) {
    let live = live();
    let of = || live.all.iter().filter(|t| t.what == what);
    (of().count(), of().filter(|t| t.left).count())
}

/// Work sent, held until the card is done.
#[derive(Default)]
pub struct Work(Vec<Sent>);

/// Writes to the textures that do not show what they are to.
pub fn turn(work: &mut Work) {
    work.0.retain(|s| !s.done());
    if work.0.len() > 8 {
        return; // (the card is behind)
    }
    let shown = Garment::ALL.map(now);
    let mut jobs = Vec::new();
    let queue;
    {
        let mut live = live();
        let Live { all, queue: q } = &mut *live;
        queue = q.clone();
        for t in all.iter_mut().filter(|t| !t.left) {
            let Some(textures) = &shown[t.what.garment() as usize] else { continue };
            let key = textures.key(t.what);
            if t.key == key {
                continue;
            }
            if t.list != 0 {
                // (Lists are submitted within a frame or a few.)
                if t.since.elapsed() > Duration::from_secs(10) {
                    t.left = true;
                    note(t.what, Why::NotSent, 0);
                    crate::say!("WARN  {:?}: the list that filled it was not seen submitted: it changes at its next upload", t.what);
                }
                continue;
            }
            let Some(rest) = t.rest else {
                t.left = true;
                note(t.what, Why::State, 0);
                crate::say!("WARN  {:?}: its state is not known: it changes at its next upload", t.what);
                continue;
            };
            jobs.push((t.texture.clone(), t.what, t.top, t.mips, rest, key, t.changes));
        }
        live.note();
    }
    if jobs.is_empty() {
        return;
    }
    let Some(queue) = queue else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| crate::say!("WARN  the queue that fills the textures is not a graphics queue: they change at their next upload"));
        return;
    };
    let began = Instant::now();
    let mut writes = Vec::new();
    let mut done = Vec::new();
    for (texture, what, top, mips, rest, key, changes) in jobs {
        let textures = shown[what.garment() as usize].as_ref().expect("has a key");
        let level = |sub: u32| {
            let i = textures::known(what, top + sub)?;
            Some((sub, textures.made(i)?.to_vec(), KNOWN[i].kind.shape(KNOWN[i].side).0))
        };
        let levels: Option<Vec<_>> = (0..mips).map(level).collect();
        done.push((texture.as_raw() as usize, what, key, changes, levels.is_some()));
        if let Some(levels) = levels {
            writes.push(Write { texture, rest, levels });
        }
    }
    let result = if writes.is_empty() { Ok(()) } else { writes::send(&queue, &writes).map(|s| work.0.push(s)) };
    drop(writes);
    if let Err(e) = &result {
        crate::say!("ERROR textures on the card: {e}: they change at their next upload");
    }
    let mut live = live();
    for (at, what, key, changes, whole) in done {
        let Some(t) = live.all.iter_mut().find(|t| t.at() == at) else { continue };
        if !whole {
            crate::say!("WARN  {what:?}: not all of the game's own levels were seen: it changes at its next upload");
        }
        if !whole || result.is_err() {
            t.left = true;
            note(what, if whole { Why::Failed } else { Why::Missing }, 0);
        } else {
            // (Something copied into it meanwhile: written to once more.)
            t.key = if t.changes == changes { key } else { MIXED };
            AGAIN[what.garment() as usize].fetch_add(1, Relaxed);
            AGAIN_TIME[what.garment() as usize].store(began.elapsed().as_micros() as u64, Relaxed);
        }
    }
}
