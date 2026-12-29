//! Which of the title's texture levels are ours, and what they become.
//!
//! A level is known by a hash of its first row of blocks, then by one of the
//! whole of it ([`known_levels`]). No other of 3617 textures dumped from the
//! game shares even a 4x4 level with these seven. Still the smallest levels
//! are little to go by, so they count only behind the level before them, in
//! the same texture on the card.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::nylon::band::{Cut, Pattern};
use crate::nylon::combfix::{Map, Maps, Wanted};
use crate::nylon::{Look, Shifts, Way, fishnet};

mod known_levels;
pub use known_levels::KNOWN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    NetMask,
    NetSheen,
    NetNormal,
    Mask,
    Diffuse,
    Sheen,
    Normal,
}

impl Texture {
    pub const ALL: [Texture; 7] = [
        Texture::NetMask,
        Texture::NetSheen,
        Texture::NetNormal,
        Texture::Mask,
        Texture::Diffuse,
        Texture::Sheen,
        Texture::Normal,
    ];

    pub fn garment(self) -> Garment {
        if self.map().is_some() { Garment::Combfix } else { Garment::Fishnet }
    }

    /// The levels it has in the game, from its finest to 4x4.
    pub fn levels(self) -> u32 {
        KNOWN.iter().filter(|k| k.texture == self).count() as u32
    }

    /// Which of the thigh-highs' maps it is; none of the fishnet's.
    fn map(self) -> Option<Map> {
        match self {
            Texture::NetMask | Texture::NetSheen | Texture::NetNormal => None,
            Texture::Mask => Some(Map::Mask),
            Texture::Diffuse => Some(Map::Diffuse),
            Texture::Sheen => Some(Map::Sheen),
            Texture::Normal => Some(Map::Normal),
        }
    }
}

/// What a texel's block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    A8,
    Bc3,
    Bc5,
    Bc7,
}

impl Kind {
    /// Of a DXGI format, whatever its view (typeless, sRGB).
    pub fn of(format: i32) -> Option<Kind> {
        match format {
            60..=65 => Some(Kind::A8),
            76..=78 => Some(Kind::Bc3),
            82..=84 => Some(Kind::Bc5),
            97..=99 => Some(Kind::Bc7),
            _ => None,
        }
    }

    /// The bytes of a row of a level `side` texels wide, and its rows.
    pub fn shape(self, side: u32) -> (usize, usize) {
        let side = side as usize;
        if self == Kind::A8 { (side, side) } else { (side / 4 * 16, side / 4) }
    }
}

#[derive(Debug)]
pub struct Known {
    pub texture: Texture,
    pub level: u32,
    pub kind: Kind,
    pub side: u32,
    pub row: u64,
    pub all: u64,
}

const START: u64 = 0xcbf2_9ce4_8422_2325;

fn hash(mut h: u64, bytes: &[u8]) -> u64 {
    for word in bytes.chunks(8) {
        let mut v = [0; 8];
        v[..word.len()].copy_from_slice(word);
        h = (h ^ u64::from_le_bytes(v)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub fn hash_of(bytes: &[u8]) -> u64 {
    hash(START, bytes)
}

/// The known level (its place in `known`) whose rows lie `pitch` bytes apart
/// at `at`, and its bytes without the gaps.
///
/// # Safety
/// The rows of a level of this kind and side are readable at `at`.
pub unsafe fn find(known: &[Known], at: *const u8, pitch: usize, side: u32, kind: Kind) -> Option<(usize, Vec<u8>)> {
    // SAFETY: by contract.
    unsafe { search(known, at, pitch, side, kind) }.ok()
}

/// As [`find`]; if it is none of them, the one whose first row it has, if any.
///
/// # Safety
/// As [`find`].
pub unsafe fn search(known: &[Known], at: *const u8, pitch: usize, side: u32, kind: Kind) -> Result<(usize, Vec<u8>), Option<usize>> {
    let (row, rows) = kind.shape(side);
    let of = |k: &Known| k.side == side && k.kind == kind;
    if pitch < row || !known.iter().any(of) {
        return Err(None);
    }
    // (Upload memory is slow to read: once, into memory of our own.)
    // SAFETY: by contract.
    let read = |y: usize, to: &mut [u8]| unsafe { std::ptr::copy_nonoverlapping(at.add(y * pitch), to.as_mut_ptr(), row) };
    let mut bytes = vec![0; row];
    read(0, &mut bytes);
    let first = hash(START, &bytes);
    let Some(near) = known.iter().position(|k| of(k) && k.row == first) else { return Err(None) };
    bytes.resize(row * rows, 0);
    for (y, to) in bytes.chunks_exact_mut(row).enumerate().skip(1) {
        read(y, to);
    }
    let all = hash(START, &bytes);
    known.iter().position(|k| of(k) && k.row == first && k.all == all).map(|i| (i, bytes)).ok_or(Some(near))
}

/// Levels up to this side need the one before them ahead of them.
const SMALL: u32 = 16;

/// The textures on the card that got a level of ours lately.
#[derive(Default)]
pub struct Seen(Mutex<VecDeque<(usize, Texture, u32)>>);

impl Seen {
    /// Whether the level goes into texture `to` as one of ours.
    pub fn admits(&self, to: usize, k: &Known) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let before = seen.iter().position(|&(t, x, _)| (t, x) == (to, k.texture));
        if k.side <= SMALL && !before.is_some_and(|i| k.level == seen[i].2 + 1 || k.level == seen[i].2) {
            return false;
        }
        if let Some(i) = before {
            seen.remove(i);
        }
        seen.push_front((to, k.texture, k.level));
        seen.truncate(64);
        true
    }
}

/// What is worn: each has its own look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Garment {
    /// The lace-top thigh-highs.
    Combfix,
    /// The fishnet tights.
    Fishnet,
}

impl Garment {
    pub const ALL: [Garment; 2] = [Garment::Combfix, Garment::Fishnet];

    /// Its section of the ini, and its name in the log.
    pub fn name(self) -> &'static str {
        ["combfix", "fishnet"][self as usize]
    }
}

/// How a garment is to look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// None: as the game has it.
    pub look: Option<Look>,
    pub way: Way,
    // The rest is the combfix's alone.
    /// The leg keeps the game's own colour.
    pub follow: bool,
    /// The lace's colour and pattern; none: as the game has them.
    pub lace: Option<[u8; 3]>,
    pub pattern: Option<Pattern>,
    /// The top edge; none: as the game or the pattern has it.
    pub cut: Option<Cut>,
    /// `lace_relief`: of the pattern and of the line under the cut.
    pub relief: f32,
    /// How far foot and band are drawn nearer to the camera.
    pub shifts: Shifts,
}

impl Shown {
    /// Nothing of it is ours.
    fn own(&self) -> bool {
        self.look.is_none() && self.lace.is_none() && self.pattern.is_none() && self.cut.is_none() && self.shifts.none()
    }
}

/// The title's own level behind each of [`KNOWN`], as it was seen on its way
/// to the card. In memory only, for as long as the game runs.
static OWN: [OnceLock<Vec<u8>>; KNOWN.len()] = [const { OnceLock::new() }; KNOWN.len()];

/// Keeps `own` as the title's level `i`.
pub fn keep(i: usize, own: Vec<u8>) {
    let _ = OWN[i].set(own);
}

/// The place in [`KNOWN`] of a level.
pub fn known(texture: Texture, level: u32) -> Option<usize> {
    KNOWN.iter().position(|k| (k.texture, k.level) == (texture, level))
}

/// The textures of a garment in one look.
pub struct Textures {
    pub shown: Shown,
    net: Vec<Vec<Vec<u8>>>,
    maps: Option<Maps>,
    /// Each known level once made. (It is a function of the title's level,
    /// and that is known by its hash.)
    made: Vec<OnceLock<Option<Vec<u8>>>>,
}

impl Textures {
    pub fn new(garment: Garment, shown: Shown) -> Textures {
        let (mut net, mut maps) = (Vec::new(), None);
        match (garment, &shown.look) {
            (Garment::Fishnet, Some(look)) => net = vec![fishnet::mask(look, shown.way), fishnet::sheen(look, shown.way), fishnet::normal()],
            (Garment::Combfix, _) if !shown.own() => {
                let Shown { look, way, follow, lace, pattern, cut, relief, shifts } = shown.clone();
                maps = Some(Maps::new(&Wanted { look, follow, way, lace, pattern, cut, relief, shifts }));
            }
            _ => {}
        }
        Textures { shown, net, maps, made: KNOWN.iter().map(|_| OnceLock::new()).collect() }
    }

    /// What tells the texels of `texture` in this look from those in another.
    /// Never 0.
    pub fn key(&self, texture: Texture) -> u64 {
        let s = &self.shown;
        // (What does not count for this texture is left out: it is not
        // written again for that.)
        let pattern = s.pattern.as_ref().map(|p| p.hash);
        let cut = s.cut.map(|c| c.top | u32::from(c.arches) << 16);
        // What of the band is ours on this texture.
        let band = match texture {
            Texture::Mask | Texture::Diffuse => [pattern, cut.map(u64::from), None],
            Texture::Normal => [pattern, cut.map(u64::from), (pattern.is_some() || cut.is_some()).then_some(s.relief.to_bits().into())],
            Texture::Sheen => [s.pattern.as_ref().map(|p| u64::from(p.satin)), None, None],
            _ => [None; 3],
        };
        let banded = band.iter().any(Option::is_some);
        if s.look.is_none() && !banded && !(texture == Texture::Mask && (s.lace.is_some() || !s.shifts.none())) {
            return 1;
        }
        let l = s.look.unwrap_or_default();
        let flags = [s.look.is_some(), s.follow, s.way.coverage].map(|b| f32::from(u8::from(b)));
        let of: &[f32] = match texture {
            Texture::NetNormal => return 2,
            Texture::Normal | Texture::Diffuse if !banded => return 2,
            Texture::Normal | Texture::Diffuse => &flags[..1],
            Texture::NetSheen | Texture::Sheen => &[l.sheen, l.glitter, l.density, flags[0]],
            Texture::NetMask | Texture::Mask => {
                let [r, g, b] = l.colour.map(f32::from);
                let [x, y, z] = s.lace.map_or([-1.0; 3], |c| c.map(f32::from));
                let [look, follow, coverage] = flags;
                let steps = f32::from(s.way.steps);
                &[l.centre, l.edge, l.power, l.toe, r, g, b, l.glitter, l.density, l.twinkle, look, follow, coverage, steps, x, y, z]
            }
        };
        let band = band.iter().flat_map(|b| b.map_or([0; 9], |v| {
            let [a, b, c, d, e, f, g, h] = v.to_le_bytes();
            [1, a, b, c, d, e, f, g, h]
        }));
        let shifts = if texture == Texture::Mask && !s.shifts.none() { s.shifts.bytes() } else { Vec::new() };
        // (Without smoothing the key is as it was.)
        let smooth = s.way.smooth.filter(|_| s.look.is_some()).map_or(Vec::new(), |w| match texture {
            Texture::NetMask | Texture::Mask => [&w.fill.to_bits().to_le_bytes()[..], &w.skin, &w.blend.to_bits().to_le_bytes(), &[1]].concat(),
            Texture::NetSheen | Texture::Sheen => [&w.fill.to_bits().to_le_bytes()[..], &l.centre.to_bits().to_le_bytes(), &[2]].concat(),
            _ => Vec::new(),
        });
        // (Nor without a wet film.)
        let film = Some(l.film).filter(|f| *f > 0.0 && matches!(texture, Texture::NetSheen | Texture::Sheen | Texture::NetMask | Texture::Mask));
        let film = film.map_or(Vec::new(), |f| [&f.to_bits().to_le_bytes()[..], &[u8::from(s.pattern.as_ref().is_some_and(|p| p.satin)), 3]].concat());
        let bytes: Vec<u8> = of.iter().flat_map(|v| v.to_bits().to_le_bytes()).chain(band).chain(shifts).chain(smooth).chain(film).collect();
        hash(START, &bytes) | 4
    }

    /// What level `level` of `texture` becomes, from the title's own.
    pub fn level(&self, texture: Texture, level: u32, own: &[u8]) -> Option<Vec<u8>> {
        match (texture.map(), &self.maps) {
            _ if self.shown.own() => Some(own.to_vec()),
            (Some(map), Some(maps)) => maps.level(map, level, own),
            (None, _) => self.net.get(texture as usize)?.get(level as usize).filter(|m| m.len() == own.len()).cloned(),
            _ => None,
        }
    }

    /// Known level `i` whole, if the title's own was seen.
    pub fn made(&self, i: usize) -> Option<&[u8]> {
        let own = OWN[i].get()?;
        self.make(i, own)
    }

    fn make(&self, i: usize, own: &[u8]) -> Option<&[u8]> {
        self.made[i].get_or_init(|| self.level(KNOWN[i].texture, KNOWN[i].level, own)).as_deref()
    }

    /// Writes known level `i` over the title's own (`own`), which lies at `at`
    /// with its rows `pitch` bytes apart. False: left as it is.
    ///
    /// # Safety
    /// The level's rows are writable at `at`.
    pub unsafe fn write(&self, i: usize, own: &[u8], at: *mut u8, pitch: usize) -> bool {
        let k = &KNOWN[i];
        if self.shown.own() {
            return true;
        }
        let Some(made) = self.make(i, own) else { return false };
        let row = k.kind.shape(k.side).0;
        // (The rest of a row is the lace: not touched, but for a pattern or the cut.)
        let whole = |map| self.maps.as_ref().is_some_and(|m| m.lace_too(map));
        let ours = k.texture.map().filter(|map| !whole(*map)).map_or(row, |map| Maps::columns(map, k.level) * 16);
        for (y, from) in made.chunks_exact(row).enumerate() {
            // SAFETY: by contract; `ours` is at most a row.
            unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), at.add(y * pitch), ours.min(row)) };
        }
        true
    }
}

#[cfg(test)]
pub(crate) mod tests;
