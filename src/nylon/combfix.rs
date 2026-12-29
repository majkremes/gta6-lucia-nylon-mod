//! The nylons on the lace-top thigh-highs ("combfix").
//!
//! The mask is the alpha of a BC7 texture: the leg's net at the left, a band
//! of lace from [`EDGE`] on at the right. A nylon has whole cloth for the leg
//! and keeps the lace as the title has it, block for block; where a block of a
//! coarse level has both it is encoded anew, from the title's own block. The
//! programs with our code ([`super::code`]) leave the lace to the title. A
//! pattern and the straight top edge ([`super::band`]) change its blocks too.
//!
//! A block of BC7 has not the 16 exact values that the fishnet's last level
//! holds, so here they are 16 blocks of one value each: level [`MARK_LEVEL`],
//! the third from the last, whatever levels the card has. The last level is
//! [`NOTE`] all over, which sends the programs there.
//!
//! texmod made these from dumps of the title's textures. Here each level is
//! made from the level itself, as it passes: [`Maps::level`].

use super::band::{Cut, Pattern};
use super::*;

const MASK_SIDE: u32 = 512;
const SHEEN_SIDE: u32 = 256;

/// The first column of the mask that is not the leg's, of [`MASK_SIDE`].
pub(super) const EDGE: u32 = 368;
/// The same for the programs, in 128ths of the side.
const EDGE_MARK: u8 = (EDGE / 4) as u8;
const MARK_LEVEL: u32 = 5;
/// The alpha of the last level. Not a value of the lace or the cloth.
pub(super) const NOTE: u8 = 171;
/// The colour under the mask, that of the title's thread (its mean).
const THREAD: [u8; 3] = [0, 126, 0];
/// Cells of the sparkles along the mask's side (texmod's `combfix_glitter_cells`).
const CELLS: u32 = 2 * mark::CELLS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Map {
    Mask,
    Diffuse,
    Sheen,
    Normal,
}

// ---- blocks ------------------------------------------------------------

/// The texels of a BC7 block of mode 6 or 7; none for another mode. (The mask
/// has no other.)
fn read_bc7(block: &[u8]) -> Option<[[u8; 4]; 16]> {
    const WEIGHTS: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let bits = u128::from_le_bytes(block.try_into().ok()?);
    let get = |at: usize, n: usize| (bits >> at & ((1 << n) - 1)) as u32;
    if get(0, 8) == 128 {
        return Some(read_mode7(get));
    }
    (get(0, 7) == 64).then(|| {
        std::array::from_fn(|i| {
            let index = if i == 0 { get(65, 3) } else { get(64 + 4 * i, 4) } as usize;
            std::array::from_fn(|c| {
                let [a, b] = [0, 1].map(|e| get(7 + 14 * c + 7 * e, 7) << 1 | get(63 + e, 1));
                ((a * (64 - WEIGHTS[index]) + b * WEIGHTS[index] + 32) >> 6) as u8
            })
        })
    })
}

/// Mode 7: two pairs of ends, 5 bits a channel and a lowest one for each end.
fn read_mode7(get: impl Fn(usize, usize) -> u32) -> [[u8; 4]; 16] {
    /// Which texels go by the second pair, and the first of them whose index
    /// has one bit.
    #[rustfmt::skip]
    const PARTS: [u16; 64] = [
        0xcccc, 0x8888, 0xeeee, 0xecc8, 0xc880, 0xfeec, 0xfec8, 0xec80,
        0xc800, 0xffec, 0xfe80, 0xe800, 0xffe8, 0xff00, 0xfff0, 0xf000,
        0xf710, 0x008e, 0x7100, 0x08ce, 0x008c, 0x7310, 0x3100, 0x8cce,
        0x088c, 0x3110, 0x6666, 0x366c, 0x17e8, 0x0ff0, 0x718e, 0x399c,
        0xaaaa, 0xf0f0, 0x5a5a, 0x33cc, 0x3c3c, 0x55aa, 0x9696, 0xa55a,
        0x73ce, 0x13c8, 0x324c, 0x3bdc, 0x6996, 0xc33c, 0x9966, 0x0660,
        0x0272, 0x04e4, 0x4e40, 0x2720, 0xc936, 0x936c, 0x39c6, 0x639c,
        0x9336, 0x9cc6, 0x817e, 0xe718, 0xccf0, 0x0fcc, 0x7744, 0xee22,
    ];
    #[rustfmt::skip]
    const ANCHORS: [u8; 64] = [
        15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
        15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
        15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6,
        6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
    ];
    const WEIGHTS: [u32; 4] = [0, 21, 43, 64];
    let part = get(8, 6) as usize;
    let mut at = 98;
    std::array::from_fn(|i| {
        let n = if i == 0 || i == usize::from(ANCHORS[part]) { 1 } else { 2 };
        let weight = WEIGHTS[get(at, n) as usize];
        at += n;
        let pair = usize::from(PARTS[part] >> i & 1) * 2;
        std::array::from_fn(|c| {
            let [a, b] = [pair, pair + 1].map(|e| {
                let v = get(14 + 20 * c + 5 * e, 5) << 1 | get(94 + e, 1);
                v << 2 | v >> 4
            });
            ((a * (64 - weight) + b * weight + 32) >> 6) as u8
        })
    })
}

/// A BC7 block of `alpha` over one colour. Its least and its most alpha are
/// exact, so a block of one or two values is.
fn alpha_bc7(alpha: [u8; 16], colour: [u8; 3]) -> [u8; 16] {
    let (least, most) = (alpha.iter().min().copied().unwrap_or(0), alpha.iter().max().copied().unwrap_or(0));
    let end = |a: u8| [colour[0], colour[1], colour[2], a];
    let span = f32::from((most - least).max(1));
    mode6([end(least), end(most)], [least & 1, most & 1], alpha.map(|a| f32::from(a - least) / span))
}

/// The values of a BC4 block (one half of a BC5 one, the alpha of a BC3 one).
fn read_bc4(block: &[u8]) -> [u8; 16] {
    let (a, b) = (u32::from(block[0]), u32::from(block[1]));
    let bits = (0..6).fold(0u64, |bits, i| bits | u64::from(block[2 + i]) << (8 * i));
    std::array::from_fn(|i| match (bits >> (3 * i) & 7) as u32 {
        0 => a as u8,
        1 => b as u8,
        k if a > b => (((8 - k) * a + (k - 1) * b + 3) / 7) as u8,
        6 => 0,
        7 => 255,
        k => (((6 - k) * a + (k - 1) * b + 2) / 5) as u8,
    })
}

/// A BC4 block of `values`, its least and most exact.
fn bc4(values: [u8; 16]) -> [u8; 8] {
    let (least, most) = (values.iter().min().copied().unwrap_or(0), values.iter().max().copied().unwrap_or(0));
    let mut bits = 0u64;
    if most > least {
        for (i, v) in values.into_iter().enumerate() {
            // From the most (0) to the least (7), in the order of the format.
            let step = (f32::from(most - v) / f32::from(most - least) * 7.0).round() as u64;
            bits |= (match step { 0 => 0, 7 => 1, k => k + 1 }) << (3 * i);
        }
    }
    let mut block = [most, least, 0, 0, 0, 0, 0, 0];
    block[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    block
}

/// Two halves of a block.
fn joined(a: [u8; 8], b: [u8; 8]) -> [u8; 16] {
    std::array::from_fn(|i| if i < 8 { a[i] } else { b[i - 8] })
}

// ---- the maps ----------------------------------------------------------

/// How the columns of the block at `block` of a level lie to its edge.
enum Side {
    Leg,
    Lace,
    /// The columns of the block before this one are the leg's.
    Both(usize),
}

fn side(column: usize, edge: usize) -> Side {
    match edge.saturating_sub(column * 4) {
        0 => Side::Lace,
        n @ 1..4 => Side::Both(n),
        _ => Side::Leg,
    }
}

/// Whether the leg's texel `x`, `y` of the mask is a sparkle's: a quarter of
/// its cell, as on the fishnet.
fn sparkles(look: &Look, x: u32, y: u32) -> bool {
    let half = MASK_SIDE / CELLS / 2;
    let (x, y) = (x / half, y / half);
    speck(look, y / 2 * CELLS + x / 2) == Some((y & 1) * 2 + (x & 1))
}

/// Which texels of each level of the mask are a sparkle's: 1, else 0.
///
/// The mean of four texels is no sparkle where one of them is, and the leg is
/// seldom drawn from the finest level. So a coarser texel is what one of its
/// four is, the one its number picks: every level has the share of sparkles of
/// the first, each over one of a finer level.
fn specks(look: &Look) -> Vec<Vec<f32>> {
    let first = (0..MASK_SIDE * MASK_SIDE).map(|i| f32::from(u8::from(sparkles(look, i % MASK_SIDE, i / MASK_SIDE))));
    let mut levels = vec![first.collect::<Vec<f32>>()];
    for level in 1..8 {
        let (finer, s) = (&levels[level - 1], (MASK_SIDE >> level) as usize);
        let one = |i: usize| {
            let pick = (scattered((level * s * s + i) as u64) >> 62) as usize;
            finer[(i / s * 2 + pick / 2) * 2 * s + i % s * 2 + pick % 2]
        };
        levels.push((0..s * s).map(one).collect());
    }
    levels
}

/// The share of sparkle of each texel of the sheen map's levels.
fn shares(specks: &[Vec<f32>]) -> Vec<Vec<f32>> {
    // A pixel takes from this map the level before the mask's: level n here
    // has the sparkles of level n + 1 there.
    let mut mean = halved(&specks[0], MASK_SIDE as usize);
    let mut finest = specks[1].clone();
    for (s, share) in finest.iter_mut().zip(&mean) {
        // (And of the finest, seen close up: such a sparkle is a quarter of a
        // texel here, half as glossy, or it is lost.)
        *s = s.max((2.0 * share).min(1.0));
    }
    let mut levels = Vec::new();
    for level in 0..7u32 {
        // (The mask is not read from its marks on: the mean is enough.)
        levels.push(match level {
            0 => finest.clone(),
            _ if level + 1 < MARK_LEVEL => specks[level as usize + 1].clone(),
            _ => mean.clone(),
        });
        mean = halved(&mean, (SHEEN_SIDE >> level) as usize);
    }
    levels
}

/// The leg of each map for one look.
pub struct Maps {
    specks: Vec<Vec<f32>>,
    shares: Vec<Vec<f32>>,
    ends: [[u8; 4]; 2],
    /// By block of [`MARK_LEVEL`] the values of its left and right half; none:
    /// the title's own leg and lace, but for a pattern and the cut.
    marks: Option<[[u8; 16]; 2]>,
    /// The band's shift, in the level behind the marks.
    band: [u8; PLACES],
    /// The leg is the title's own.
    plain: bool,
    pattern: Option<Pattern>,
    cut: Option<Cut>,
    relief: f32,
    /// The wet film on the lace.
    lace_film: f32,
}

/// How the thigh-highs are to be.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    /// None: the title's own leg.
    pub look: Option<Look>,
    /// The leg keeps the title's own colour, as the lace does.
    pub follow: bool,
    pub way: Way,
    /// The lace's colour and pattern, if not the title's.
    pub lace: Option<[u8; 3]>,
    pub pattern: Option<Pattern>,
    /// The top edge; none: the title's, or the pattern's own.
    pub cut: Option<Cut>,
    /// How strong the relief of a pattern is, and that of the line under the cut.
    pub relief: f32,
    /// How far foot and band are drawn nearer to the camera. (With one the mask
    /// has marks, also on the title's own leg and lace, which stay as they are.)
    pub shifts: Shifts,
}

impl Maps {
    pub fn new(wanted: &Wanted) -> Maps {
        let plain = wanted.look.is_none();
        let look = &wanted.look.unwrap_or_default();
        let mut marks = marks(look, wanted.way);
        // (The flags are a number on top of 128.)
        let bits = [(wanted.follow, mark::FOLLOW_BIT), (wanted.lace.is_some(), mark::LACE_BIT), (plain, mark::PLAIN_BIT)];
        marks[MAGIC.len() + mark::FLAGS] += bits.iter().map(|(on, bit)| u8::from(*on) << bit).sum::<u8>();
        // No reinforced toe: the foot has the leg's texels. So the wet film's
        // place is there.
        marks[MAGIC.len() + mark::TOE_COVER] = marks[MAGIC.len() + mark::COUNT];
        marks[MAGIC.len() + mark::LACE] = 128 + EDGE_MARK;
        // (Without a colour both halves are one value.)
        let mut right = marks;
        if let Some(colour) = wanted.lace {
            let (upper, low) = roots(colour);
            right[mark::LACE_COLOUR..][..3].copy_from_slice(&upper);
            right[mark::LACE_LOW] = 128 + low;
        }
        let shifts = &wanted.shifts;
        if shifts.foot > 0 {
            right[MAGIC.len() + mark::FOOT] = 128 + shifts.foot;
        }
        right[mark::LEG] = 128 + shifts.leg;
        if let Some(smooth) = &wanted.way.smooth {
            right[mark::SMOOTH..][..5].copy_from_slice(&smooth.texels());
        }
        let lace_film = if wanted.pattern.as_ref().is_some_and(|p| p.satin) { look.film } else { 0.0 };
        if look.film > 0.0 {
            right[mark::LACE_FILM] = 128 + (lace_film * 127.0).round() as u8;
        }
        right[mark::SCALE] = 128 + shifts.scale;
        marks[mark::BAND] = 128 + (shifts.full - mark::FULL_FROM) as u8;
        right[mark::BAND] = 128 + shifts.repeats;
        let marks = (!plain || wanted.lace.is_some() || !shifts.none()).then_some([marks, right]);
        let (specks, shares) = if plain { Default::default() } else { let s = specks(look); let of = shares(&s); (s, of) };
        Maps { shares, specks, ends: sheens(look, wanted.way), marks, band: shifts.band, plain, pattern: wanted.pattern.clone(), cut: wanted.cut, relief: wanted.relief, lace_film }
    }

    /// Whether [`Maps::level`] changes the lace's blocks too.
    pub fn lace_too(&self, map: Map) -> bool {
        self.pattern.is_some() || (self.cut.is_some() && map != Map::Sheen)
    }

    /// How many blocks of a row, from the left, [`Maps::level`] may change;
    /// the others are the lace's.
    pub fn columns(map: Map, level: u32) -> usize {
        let (side, edge) = if map == Map::Sheen { (SHEEN_SIDE, EDGE / 2) } else { (MASK_SIDE, EDGE) };
        if map == Map::Mask && level >= MARK_LEVEL { (side >> level) as usize / 4 } else { ((edge >> level) as usize).div_ceil(4) }
    }

    /// Level `level` of `map` made from the title's own, `own`: its blocks row
    /// by row, no gaps. None where a block to be read is of another form than
    /// the known one.
    pub fn level(&self, map: Map, level: u32, own: &[u8]) -> Option<Vec<u8>> {
        let whole = if map == Map::Sheen { SHEEN_SIDE } else { MASK_SIDE };
        let s = (whole >> level) as usize;
        let blocks = s / 4;
        if s < 4 || own.len() != blocks * blocks * 16 {
            return None;
        }
        if map == Map::Mask && level >= MARK_LEVEL && let Some([left, right]) = &self.marks {
            let block = |i: usize| match level {
                MARK_LEVEL => std::array::from_fn(|t| if t % 4 < 2 { left[i] } else { right[i] }),
                7 => [NOTE; 16],
                // (Whole cloth for a pass that does not know them. A block has
                // 16 places that follow each other: the more exact it is.)
                _ => std::array::from_fn(|t| 128 + self.band[16 * i + t]),
            };
            return Some((0..blocks * blocks).flat_map(|i| alpha_bc7(block(i), THREAD)).collect());
        }
        if self.plain && !self.lace_too(map) {
            return Some(own.to_vec());
        }
        let edge = ((if map == Map::Sheen { EDGE / 2 } else { EDGE }) >> level) as usize;
        let mut out = own.to_vec();
        for (block, to) in out.chunks_exact_mut(16).enumerate() {
            let first = block / blocks * 4 * s + block % blocks * 4;
            let at = |i: usize| first + i / 4 * s + i % 4;
            let own: [u8; 16] = (&*to).try_into().ok()?;
            let n = match side(block % blocks, edge) {
                Side::Lace => 0,
                Side::Both(n) => n,
                Side::Leg => 4,
            };
            if n < 4 && self.laced(map, level, block % blocks) {
                to.copy_from_slice(&self.lace_block(map, level, &own, n, block % blocks * 4, block / blocks * 4)?);
                continue;
            }
            if n == 0 || self.plain {
                continue;
            }
            // The halves of a block: ours for the leg's columns.
            let half = |own: &[u8], value: u8| {
                let texels = if n < 4 { read_bc4(own) } else { [value; 16] };
                bc4(std::array::from_fn(|i| if i % 4 < n { value } else { texels[i] }))
            };
            let new = match map {
                Map::Mask => {
                    let leg = |i: usize| if self.specks[level as usize][at(i)] >= 0.5 { mark::SPECK } else { mark::BODY };
                    let lace = if n < 4 { read_bc7(&own)? } else { [[0; 4]; 16] };
                    alpha_bc7(std::array::from_fn(|i| if i % 4 < n { leg(i) } else { lace[i][3] }), THREAD)
                }
                // (The colours stay as they are.)
                Map::Diffuse => joined(half(&own[..8], 255), std::array::from_fn(|i| own[8 + i])),
                Map::Sheen if n == 4 => bc7(self.ends, std::array::from_fn(|i| self.shares[level as usize][at(i)])),
                // (The lace's map is one colour.)
                Map::Sheen => bc7([self.ends[0], read_bc7(&own)?[3]], std::array::from_fn(|i| f32::from(u8::from(i % 4 >= n)))),
                Map::Normal => joined(half(&own[..8], 0x80), half(&own[8..], 0x80)),
            };
            to.copy_from_slice(&new);
        }
        Some(out)
    }

    /// Whether the columns of the lace of the block at `column` become others.
    fn laced(&self, map: Map, level: u32, column: usize) -> bool {
        self.lace_too(map)
            && (self.pattern.is_some()
                || self.cut.is_some_and(|c| if map == Map::Normal { c.lines(level, column) } else { c.touches(level, column) }))
    }

    /// A block whose columns from `n` on are the lace: the pattern's or the
    /// title's own, with the cut. `x`, `y`: its first texel.
    fn lace_block(&self, map: Map, level: u32, own: &[u8; 16], n: usize, x: usize, y: usize) -> Option<[u8; 16]> {
        let s = (MASK_SIDE >> level) as usize;
        let (pattern, plain) = (self.pattern.as_ref(), self.plain);
        // The alpha of texel `i`, whose own is `own`; the leg's `leg`.
        let alpha = |i: usize, own: u8, leg: u8| {
            let (x, y) = (x + i % 4, y + i / 4);
            if i % 4 < n {
                return leg;
            }
            let a = pattern.map_or(own, |p| p.levels[level as usize][y * s + x]);
            self.cut.map_or(a, |c| c.alpha(level, x, y, a))
        };
        Some(match map {
            Map::Mask => {
                let texels = read_bc7(own)?;
                // (How light the thread is stays, by the block. Under a pattern
                // it is even: the title's flowers are in it.)
                let mean = (texels.iter().map(|t| u32::from(t[1])).sum::<u32>() / 16) as u8;
                let green = if pattern.is_some() && n == 0 { mark::LACE_GREEN } else { mean };
                let leg = |i: usize| match plain {
                    true => texels[i][3],
                    false if self.specks[level as usize][(y + i / 4) * s + x + i % 4] >= 0.5 => mark::SPECK,
                    false => mark::BODY,
                };
                alpha_bc7(std::array::from_fn(|i| alpha(i, texels[i][3], if i % 4 < n { leg(i) } else { 0 })), [0, green, 0])
            }
            Map::Diffuse => {
                let texels = read_bc4(own);
                let made = bc4(std::array::from_fn(|i| alpha(i, texels[i], if plain { texels[i] } else { 255 })));
                // (The title's lace is black with its holes in grey, the leg is
                // black: so is a pattern, all over.)
                joined(made, if pattern.is_some() { [0; 8] } else { std::array::from_fn(|i| own[8 + i]) })
            }
            Map::Sheen => {
                let [r, mut g, b, a] = pattern?.sheen();
                if self.lace_film > 0.0 {
                    g = (f32::from(g) + (LACE_FILM_ROUGHNESS * 255.0 - f32::from(g)) * self.lace_film).round() as u8;
                }
                if n == 0 {
                    // (7 of 15 on the way, at which all four are exact.)
                    return Some(mode6([[r, g - 1, b, a], [r, g + 2, b, a]], [0, 1], [7.0 / 15.0; 16]));
                }
                let leg = if plain { read_bc7(own)?[0] } else { self.ends[0] };
                bc7([leg, [r, g, b, a]], std::array::from_fn(|i| f32::from(u8::from(i % 4 >= n))))
            }
            Map::Normal => {
                let (red, green) = (read_bc4(&own[..8]), read_bc4(&own[8..]));
                let texels: [[u8; 2]; 16] = std::array::from_fn(|i| {
                    let (own, x) = ([red[i], green[i]], x + i % 4);
                    if i % 4 < n {
                        return if plain { own } else { [0x80; 2] };
                    }
                    let own = pattern.map_or(own, |p| band::normal(p.slope(level, x, y + i / 4).map(|v| v * self.relief)));
                    // (The patterns have their line where the cut is meant to be.)
                    match self.cut {
                        Some(c) if c.lines(level, x / 4) && (pattern.is_none() || c.arches || c.top != band::DRAWN) => c.line(level, x, y + i / 4, own, self.relief, pattern.is_some()),
                        _ => own,
                    }
                });
                joined(bc4(texels.map(|t| t[0])), bc4(texels.map(|t| t[1])))
            }
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The alpha of level `level` of a mask whose lace is 60 all over.
    pub(in super::super) fn mask_alpha(maps: &Maps, level: u32) -> Vec<u8> {
        let side = (MASK_SIDE >> level) as usize;
        let blocks = side / 4;
        let own = alpha_bc7([60; 16], THREAD).repeat(blocks * blocks);
        let made = maps.level(Map::Mask, level, &own).unwrap();
        let mut to = vec![0; side * side];
        for (b, block) in made.chunks_exact(16).enumerate() {
            for (i, t) in read_bc7(block).unwrap().into_iter().enumerate() {
                to[(b / blocks * 4 + i / 4) * side + b % blocks * 4 + i % 4] = t[3];
            }
        }
        to
    }

    #[test]
    fn the_switch_is_one_mark_and_the_lace_stays() {
        let look = Look::default();
        let of = |follow| {
            let maps = Maps::new(&Wanted { look: Some(look), follow, ..Default::default() });
            (0..8).map(|l| mask_alpha(&maps, l)).collect::<Vec<_>>()
        };
        let (off, on) = (of(false), of(true));
        for level in 0..8usize {
            let other = off[level].iter().zip(&on[level]).filter(|(a, b)| a != b).count();
            assert_eq!(other, if level == MARK_LEVEL as usize { 16 } else { 0 }, "level {level}");
        }
        for level in 0..MARK_LEVEL as usize {
            let (side, edge) = (512 >> level, (EDGE as usize).div_ceil(1 << level));
            assert!((0..side * side).filter(|i| i % side >= edge).all(|i| off[level][i] == 60), "level {level}");
        }
    }
}
