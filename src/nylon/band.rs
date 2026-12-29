//! The band of lace of the thigh-highs: a pattern in place of the title's, its
//! relief, and the cut at the top, straight or in small arches.
//!
//! **Relief.** How a height becomes a normal was read off the title's own lace.
//! There both channels fall where the mask's alpha rises (correlation -0.51
//! each, 0.00 across), and one surface explains both channels only with rows
//! counted downward: the thread is the high part, and a normal is minus the
//! slope along x and along y. Its slopes on the thread have a root mean square
//! of 0.208 and a 99th percentile of 0.58. Floral, Vine and Geometric reach
//! that when their whole range of height is 2.3, 2.1 and 1.5 texels: [`DEPTH`]
//! is the mean, one scale for all, as the files have it.
//!
//! **Cut.** The passes cut the mask at a half and filter it. So in each level
//! the two texels about the cut are such that the filtered alpha is a half
//! exactly at the cut: the edge neither creeps nor frays with the distance.

use super::halved;
use std::sync::{Arc, LazyLock};

const SIDE: usize = 512;
/// The levels of the mask and the normal map.
const LEVELS: u32 = 8;
/// The band starts at column 369, its first block at 368.
const FIRST: usize = super::combfix::EDGE as usize;
/// The whole range of a height file, in texels of the finest level.
const DEPTH: f32 = 2.0;
/// A texel along x is so much longer on the leg than one along y.
const ALONG: f32 = 1.34;
/// The sheen map on a pattern: the title's own on its thread (its mean, and
/// its value where the cloth is solid). Green is the roughness.
const THREAD: [u8; 4] = [0, 243, 178, 254];
/// The same on satin: half matte, as woven elastic is.
const SATIN: [u8; 4] = [0, 200, 178, 254];

/// A lace pattern: the alpha of each level of the mask, and its relief. Only
/// the band counts.
#[derive(Clone)]
pub struct Pattern {
    pub levels: Arc<Vec<Vec<u8>>>,
    /// 0..1, by level; none: flat.
    pub heights: Option<Arc<Vec<Vec<f32>>>>,
    /// Smoother than lace.
    pub satin: bool,
    /// It has an edge of its own: from this column on there is no thread at all,
    /// up to the end. Such a pattern is not cut, nor given a cord.
    pub edge: Option<u32>,
    /// Tells one from another.
    pub hash: u64,
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool {
        self.hash == other.hash
    }
}

impl std::fmt::Debug for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pattern({:016x})", self.hash)
    }
}

fn fnv(h: u64, bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(h, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// The levels there are in a 512x512 DDS file of the DXGI format `format`,
/// `size` bytes a texel; `old`: the pixel format flag and bits of a header
/// without DX10 that is as good.
fn dds(bytes: &[u8], format: u32, size: usize, old: Option<(u32, u32)>, name: &str) -> Result<Vec<Vec<u8>>, String> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if bytes.get(..4) != Some(b"DDS ") {
        return Err("not a DDS file".into());
    }
    let (Some(height), Some(width), Some(mips), Some(flags), Some(four)) = (word(12), word(16), word(28), word(80), word(84)) else {
        return Err("cut short".into());
    };
    let (fits, mut at) = match &four.to_le_bytes() {
        b"DX10" => (word(128) == Some(format), 148),
        _ => (old.is_some_and(|(flag, bits)| flags & flag != 0 && flags & 4 == 0 && word(88) == Some(bits)), 128),
    };
    if !fits || (width as usize, height as usize) != (SIDE, SIDE) {
        return Err(format!("{width}x{height}, not 512x512 {name}, or of another format"));
    }
    let mut levels = Vec::new();
    for level in 0..mips.clamp(1, LEVELS) {
        let len = (SIDE >> level) * (SIDE >> level) * size;
        let Some(l) = bytes.get(at..at + len) else { break };
        levels.push(l.to_vec());
        at += len;
    }
    if levels.is_empty() { Err("no pixels".into()) } else { Ok(levels) }
}

impl Pattern {
    /// Of a DDS file: 512x512 A8, with levels or without. Those it lacks are
    /// made from the one before.
    pub fn parse(file: &[u8]) -> Result<Pattern, String> {
        // (An old header: alpha only, 8 bits.)
        let mut levels = dds(file, 65, 1, Some((2, 8)), "A8_UNORM")?;
        for level in 0..LEVELS as usize {
            let s = SIDE >> level;
            if level == levels.len() {
                let finer: Vec<f32> = levels[level - 1].iter().map(|v| f32::from(*v)).collect();
                levels.push(halved(&finer, 2 * s).into_iter().map(|v| v.round() as u8).collect());
            }
            // Column 368 goes on with the next, as do the coarser ones it is in.
            if level < 3 {
                let edge = FIRST >> level;
                for row in levels[level].chunks_exact_mut(s) {
                    row[edge] = row[edge + 1];
                }
            }
        }
        let ends = (FIRST..SIDE).rev().find(|x| levels[0].iter().skip(*x).step_by(SIDE).any(|a| *a > 0)).map_or(FIRST, |x| x + 1);
        let edge = (ends <= SIDE - BARE).then_some(ends as u32);
        let hash = fnv(0xcbf2_9ce4_8422_2325, levels.iter().flatten().copied());
        Ok(Pattern { levels: levels.into(), heights: None, satin: false, edge, hash })
    }

    /// With the relief of a DDS file: 512x512 R16.
    pub fn raised(mut self, file: &[u8]) -> Result<Pattern, String> {
        let raw = dds(file, 56, 2, None, "R16_UNORM")?;
        self.hash = fnv(self.hash ^ 1, raw.iter().flatten().copied());
        let texel = |b: &[u8]| f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.0;
        let mut heights: Vec<Vec<f32>> = raw.iter().map(|l| l.chunks_exact(2).map(texel).collect()).collect();
        while heights.len() < LEVELS as usize {
            let next = halved(&heights[heights.len() - 1], SIDE >> (heights.len() - 1));
            heights.push(next);
        }
        self.heights = Some(heights.into());
        Ok(self)
    }

    pub fn smooth(mut self) -> Pattern {
        self.satin = true;
        self.hash = fnv(self.hash, [2]);
        self
    }

    /// What the sheen map has on the band.
    pub fn sheen(&self) -> [u8; 4] {
        if self.satin { SATIN } else { THREAD }
    }

    /// The slope at a texel of level `level`, along x and y.
    pub fn slope(&self, level: u32, x: usize, y: usize) -> [f32; 2] {
        let Some(heights) = &self.heights else { return [0.0; 2] };
        let (h, s) = (&heights[level as usize], SIDE >> level);
        // (Beside the band is the leg, which has no height; along y it repeats.)
        let first = FIRST.div_ceil(1 << level).min(s - 1);
        let at = |x: usize, y: usize| h[y % s * s + x.clamp(first, s - 1)];
        let step = DEPTH / (1 << level) as f32 / 2.0;
        [(at(x + 1, y) - at(x.max(1) - 1, y)) * step / ALONG, (at(x, y + 1) - at(x, y + s - 1)) * step]
    }
}

/// The two channels of the normal map for a slope.
pub fn normal([x, y]: [f32; 2]) -> [u8; 2] {
    let long = (1.0 + x * x + y * y).sqrt();
    [x, y].map(|v| (128.0 - 127.0 * v / long).round() as u8)
}

/// The slope of a texel of the normal map.
fn slope_of(n: [u8; 2]) -> [f32; 2] {
    let [x, y] = n.map(|v| (f32::from(v) - 128.0) / 127.0);
    let up = (1.0 - x * x - y * y).max(0.05).sqrt();
    [-x / up, -y / up]
}

/// Where the cut can be, in columns of the finest level. At the end it is none.
pub const CUTS: std::ops::RangeInclusive<u32> = 400..=512;
/// Where the patterns have their own line under the cut.
pub const DRAWN: u32 = 484;

/// So many columns without any thread at the end are an edge of its own.
const BARE: usize = 8;

/// How the lace ends at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// In the title's own wave.
    Natural,
    Straight,
    /// In small arches with a cord along them.
    Scalloped,
}

impl Edge {
    pub const ALL: [Edge; 3] = [Edge::Natural, Edge::Straight, Edge::Scalloped];

    /// In the menu; in small letters in the ini.
    pub fn name(self) -> &'static str {
        ["Natural", "Straight", "Scalloped"][self as usize]
    }

    pub fn named(name: &str) -> Option<Edge> {
        Edge::ALL.into_iter().find(|e| e.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// Rows of the finest level to an arch, and how deep the arches are.
const ARCH: usize = 32;
const DEEP: f32 = 6.0;
/// The cord lies within so many columns below the cut.
const CORD: usize = 12;

/// By how many columns an arch falls short at row `y`, any part of one.
fn short(y: f32) -> f32 {
    let f = (y / ARCH as f32).rem_euclid(1.0) * 2.0 - 1.0;
    DEEP * (1.0 - (1.0 - f.abs().powf(2.2)).max(0.0).sqrt())
}

/// What an arch is made of, by row of the finest level: its mean [`short`]; and
/// for the columns from [`CORD`] before the cut on how high the cord is there,
/// and whether that is the cord's.
struct Arch {
    short: [f32; ARCH],
    cord: [[f32; CORD]; ARCH],
    on: [[f32; CORD]; ARCH],
}

static ARCHES: LazyLock<Arch> = LazyLock::new(|| {
    let mut a = Arch { short: [0.0; ARCH], cord: [[0.0; CORD]; ARCH], on: [[0.0; CORD]; ARCH] };
    let line: Vec<[f32; 2]> = (-64..(ARCH as i32 + 8) * 8).map(|i| i as f32 / 8.0).map(|y| [CORD as f32 - short(y), y]).collect();
    for y in 0..ARCH {
        a.short[y] = (0..8).map(|i| short(y as f32 + (i as f32 + 0.5) / 8.0)).sum::<f32>() / 8.0;
        for x in 0..CORD {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let far = line.iter().map(|p| (p[0] - cx).hypot(p[1] - cy)).fold(f32::MAX, f32::min);
            if cx < CORD as f32 - short(cy) && far < 3.4 {
                // (As high and as wide as the straight edge's line.)
                a.cord[y][x] = 0.25 * (-((far - 1.6) / 0.95).powi(2)).exp();
                a.on[y][x] = 1.0;
            }
        }
    }
    a
});

/// The top edge: no cloth from column `top` of the finest level on, or a little
/// earlier between two arches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub top: u32,
    pub arches: bool,
}

impl Cut {
    pub fn straight(top: u32) -> Cut {
        Cut { top, arches: false }
    }

    /// Of row `y` of a level: the last texel whose centre lies before the cut,
    /// and how far on the way to the next centre the cut is.
    fn place(self, level: u32, y: usize) -> (usize, f32) {
        let mut top = self.top as f32;
        if self.arches {
            // (The mean of the row: farther away the arches become a line.)
            let rows = 1usize << level;
            top -= (y * rows..(y + 1) * rows).map(|r| ARCHES.short[r % ARCH]).sum::<f32>() / rows as f32;
        }
        let at = top / (1 << level) as f32 - 0.5;
        (at.floor() as usize, at.fract())
    }

    /// The mean of the arches' `of` over a texel of a level.
    fn mean(self, of: &[[f32; CORD]; ARCH], level: u32, x: usize, y: usize) -> f32 {
        let (wide, first) = (1usize << level, self.top as usize - CORD);
        let columns = (x * wide).max(first)..((x + 1) * wide).min(first + CORD);
        if columns.is_empty() {
            return 0.0;
        }
        let row = |r: usize| of[r % ARCH][columns.start - first..columns.end - first].iter().sum::<f32>();
        (y * wide..(y + 1) * wide).map(row).sum::<f32>() / (wide * wide) as f32
    }

    /// Whether it changes the alpha of the block at `column` of a level.
    pub fn touches(self, level: u32, column: usize) -> bool {
        if self.arches {
            return ((column * 4 + 5) << level) > self.top as usize - CORD;
        }
        column * 4 + 3 >= self.place(level, 0).0
    }

    /// The alpha of the texel `x`, `y` of a level, which was `alpha`.
    pub fn alpha(self, level: u32, x: usize, y: usize, alpha: u8) -> u8 {
        const HALF: f32 = 127.5;
        let (last, t) = self.place(level, y);
        // (The cord is whole thread, also over a hole of the pattern.)
        let alpha = match self.arches {
            true => (f32::from(alpha) + (255.0 - f32::from(alpha)) * self.mean(&ARCHES.on, level, x, y)).round() as u8,
            false => alpha,
        };
        let pair = if t < 0.5 { [HALF / (1.0 - t), 0.0] } else { [255.0, 255.0 - HALF / t] };
        match x.checked_sub(last) {
            None => alpha,
            Some(i) => pair.get(i).map_or(0, |v| v.round() as u8),
        }
    }

    /// Whether the block at `column` of the normal map has some of the line
    /// under the cut: four texels of the finest level, the next two levels' too.
    pub fn lines(self, level: u32, column: usize) -> bool {
        let (from, to) = ((column * 4) << level, (column * 4 + 4) << level);
        level < 3 && to > self.top as usize - if self.arches { CORD } else { 4 } && from < self.top as usize
    }

    /// The normal of the texel `x`, `y`, which was `own`, with that line: as
    /// high and as wide as the one the patterns have. `drawn`: `own` is of a
    /// pattern, whose straight line would run across the arches: it goes.
    pub fn line(self, level: u32, x: usize, y: usize, own: [u8; 2], relief: f32, drawn: bool) -> [u8; 2] {
        if self.arches {
            let (a, wide) = (&*ARCHES, 1usize << level);
            let mut share = self.mean(&a.on, level, x, y);
            if drawn && x * wide >= (DRAWN - DEEP as u32) as usize {
                share = 1.0;
            }
            if share == 0.0 {
                return own;
            }
            let [sx, sy] = slope_of(own).map(|v| v * (1.0 - share));
            let at = |x: usize, y: usize| self.mean(&a.cord, level, x, y);
            let step = DEPTH / wide as f32 / 2.0 * relief;
            let rows = SIDE >> level;
            return normal([sx + (at(x + 1, y) - at(x - 1, y)) * step / ALONG, sy + (at(x, y + 1) - at(x, (y + rows - 1) % rows)) * step]);
        }
        // Heights of the columns from five before the cut on (Plain satin's).
        const LINE: [f32; 6] = [0.0, 0.022, 0.157, 0.249, 0.1, 0.0];
        let wide = 1usize << level;
        let before = self.top as usize - 5;
        let mean = |x: usize| (x * wide..(x + 1) * wide).map(|c| c.checked_sub(before).and_then(|i| LINE.get(i)).unwrap_or(&0.0)).sum::<f32>() / wide as f32;
        let share = (x * wide..(x + 1) * wide).filter(|c| (before + 1..before + 5).contains(c)).count() as f32 / wide as f32;
        if share == 0.0 {
            return own;
        }
        let [sx, sy] = slope_of(own).map(|v| v * (1.0 - share));
        let up = (mean(x + 1) - mean(x - 1)) / 2.0 * DEPTH / wide as f32 / ALONG * relief;
        normal([sx + up, sy])
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A DDS file of one level.
    pub(crate) fn file(format: u32, texels: impl Iterator<Item = u8>) -> Vec<u8> {
        let mut dds = vec![0u8; 148];
        dds[..4].copy_from_slice(b"DDS ");
        for (at, v) in [(12, 512u32), (16, 512), (28, 1), (80, 4), (84, u32::from_le_bytes(*b"DX10")), (128, format)] {
            dds[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        dds.extend(texels);
        dds
    }

    pub(crate) fn alpha_file(of: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        file(65, (0..SIDE * SIDE).map(|i| of(i % SIDE, i / SIDE)))
    }

    pub(crate) fn height_file(of: impl Fn(usize, usize) -> f32) -> Vec<u8> {
        file(56, (0..SIDE * SIDE).flat_map(|i| ((of(i % SIDE, i / SIDE) * 65535.0) as u16).to_le_bytes()))
    }

    /// In every level the filtered alpha of a solid cloth is a half at the cut,
    /// more before it, less behind.
    #[test]
    fn the_cut_is_at_one_place_in_every_level() {
        for top in CUTS.step_by(1).filter(|t| *t < 512) {
            for level in 0..LEVELS {
                let (cut, side) = (Cut::straight(top), SIDE >> level);
                let row: Vec<f32> = (0..side).map(|x| f32::from(cut.alpha(level, x, 3, 255))).collect();
                let at = |u: f32| {
                    let x = u / (1 << level) as f32 - 0.5;
                    let (i, t) = (x.floor() as usize, x.fract());
                    row[i] * (1.0 - t) + row.get(i + 1).unwrap_or(&0.0) * t
                };
                assert!((at(top as f32) - 127.5).abs() <= 1.0, "{top} level {level}: {}", at(top as f32));
                assert!(row.windows(2).all(|w| w[0] >= w[1]), "{top} level {level}");
                for x in 0..side {
                    assert!(cut.touches(level, x / 4) || cut.alpha(level, x, 3, 77) == 77);
                }
            }
        }
    }

    /// The satin the package has: an edge of its own, which nothing cuts; and
    /// its ribs, which lie across the band's rows, fade level by level.
    #[test]
    fn the_satin_is_not_cut_and_does_not_shimmer() {
        let (alpha, relief) = (include_bytes!("../../lace/Plain satin.dds"), include_bytes!("../../lace/Plain satin.height.dds"));
        let p = Pattern::parse(alpha).unwrap().raised(relief).unwrap().smooth();
        assert_eq!(p.edge, Some(DRAWN));
        for row in p.levels[0].chunks_exact(SIDE) {
            assert!(row[FIRST..DRAWN as usize].iter().all(|a| *a == 255) && row[DRAWN as usize..].iter().all(|a| *a == 0));
        }
        let steep = |level: u32| {
            let side = SIDE >> level;
            let columns = (400 >> level)..(470 >> level);
            let all = (0..side).flat_map(|y| columns.clone().map(move |x| (x, y)));
            all.map(|(x, y)| p.slope(level, x, y)).fold([0.0f32; 2], |m, s| [m[0].max(s[0].abs()), m[1].max(s[1].abs())])
        };
        let slopes: Vec<_> = (0..6).map(steep).collect();
        println!("steepest, by level: {slopes:?}");
        for w in slopes.windows(2) {
            assert!(w[1][0] <= w[0][0] * 1.02 + 0.002 && w[1][1] <= w[0][1] * 1.02 + 0.002, "{slopes:?}");
        }
    }

    /// The arches: 16 of them, 6 columns deep, each row's edge where the formula
    /// has it, whole along the cord, and farther away one line at their mean.
    #[test]
    fn the_arches_are_where_they_are_drawn() {
        let mean = (0..3200).map(|i| short(i as f32 / 100.0)).sum::<f32>() / 3200.0;
        for top in [400, 470, 484, 500] {
            let cut = Cut { top, arches: true };
            for level in 0..LEVELS {
                let side = SIDE >> level;
                for y in 0..side.min(64) {
                    let row: Vec<f32> = (0..side).map(|x| f32::from(cut.alpha(level, x, y, 200))).collect();
                    let last = row.iter().rposition(|a| *a >= 127.5).unwrap();
                    let at = (last as f32 + 0.5 + (row[last] - 127.5) / (row[last] - row.get(last + 1).unwrap_or(&0.0))) * (1 << level) as f32;
                    let want = match level {
                        0 => top as f32 - ARCHES.short[y % ARCH],
                        5.. => top as f32 - mean,
                        _ => at.clamp(top as f32 - DEEP, top as f32),
                    };
                    assert!((at - want).abs() < 0.3 * (1 << level) as f32, "{top} level {level} row {y}: {at}, not {want}");
                    // Nothing astray: whole before it, none behind.
                    assert!(row[..last.saturating_sub(1)].iter().all(|a| *a >= 199.0) && row.iter().skip(last + 2).all(|a| *a == 0.0), "{top} level {level} row {y}");
                    for x in 0..side {
                        assert!(cut.touches(level, x / 4) || cut.alpha(level, x, y, 77) == 77);
                    }
                }
            }
            // The cord closes the holes along the edge, two texels wide or so.
            for y in 0..64 {
                let (last, _) = cut.place(0, y);
                assert!(cut.alpha(0, last - 1, y, 0) == 255 && cut.alpha(0, top as usize - CORD - 1, y, 0) == 0, "row {y}");
            }
        }
        assert_eq!((short(16.0), short(0.0), short(48.0)), (0.0, DEEP, 0.0));
        // Up to the cord and down behind it; nothing with no relief.
        let cut = Cut { top: 484, arches: true };
        let n = |x, relief| cut.line(0, x, 16, [128; 2], relief, false);
        assert!(n(481, 1.0)[0] < 128 && n(483, 1.0)[0] > 128 && n(474, 1.0) == [128; 2] && n(481, 0.0) == [128; 2]);
        // On the flanks it runs across: they lean to either side.
        let flank = |y| (470..484).map(|x| i32::from(cut.line(0, x, y, [128; 2], 1.0, false)[1]) - 128).max_by_key(|v| v.abs()).unwrap();
        assert!(flank(2) != 0 && flank(2) == -flank(29), "{} {}", flank(2), flank(29));
    }

    #[test]
    fn an_edge_of_its_own_is_seen_in_the_file() {
        let of = |to: usize| Pattern::parse(&alpha_file(|x, y| if x < to - y % 5 { 255 } else { 0 })).unwrap().edge;
        assert_eq!([of(484), of(470), of(504), of(505), of(512)], [Some(484), Some(470), Some(504), None, None]);
        // One stray texel at the end, and it is none.
        assert_eq!(Pattern::parse(&alpha_file(|x, y| if x < 484 || (x, y) == (511, 77) { 255 } else { 0 })).unwrap().edge, None);
    }

    #[test]
    fn a_normal_leans_away_from_the_height() {
        // A ridge along y at column 440, one along x at row 0 (it repeats).
        let p = Pattern::parse(&alpha_file(|_, _| 255)).unwrap();
        assert_eq!(p.slope(0, 440, 0), [0.0; 2]);
        let q = p.clone().raised(&height_file(|x, _| if x == 440 { 1.0 } else { 0.0 })).unwrap();
        assert!(p != q);
        let n = |x, y| normal(q.slope(0, x, y));
        assert!(n(439, 9)[0] < 128 && n(441, 9)[0] > 128 && n(439, 9)[1] == 128);
        let q = p.raised(&height_file(|_, y| if y == 0 { 1.0 } else { 0.0 })).unwrap();
        let n = |x, y| normal(q.slope(0, x, y));
        assert!(n(440, 511)[1] < 128 && n(440, 1)[1] > 128 && n(440, 1)[0] == 128);
        // The same height is less steep along x.
        assert!((q.slope(0, 440, 1)[1] / -1.0 - 1.0).abs() < 1e-3);
    }
}
