//! The thigh-highs' length and the height of their lace band: the garment's
//! own vertices, moved in the rest pose.
//!
//! The title keeps a mesh as one blob: a header, then the vertices' attributes.
//! Every program that places it (the skinning, that of the far shadows, the
//! drawing) finds the positions through that header. So with the blob changed
//! before the skinning, colour, shadow and motion vectors follow by themselves.
//!
//! A vertex that goes up slides on the garment's own outer surface: it gets the
//! radius that surface has so much higher at the same place around the leg, and
//! also its bones' weights and its normal, or a bent knee would pull the cloth
//! along with the wrong part of the leg. An inner layer keeps its distance to
//! the outer one. Above the band there is no such surface: there the thigh goes
//! on by a few numbers ([`ABOVE`]), and the weights with the slope they had.
//!
//! **Down the leg.** With a shorter stocking the band slides down on the
//! stocking itself, which is there all the way: down to an ankle sock. Its rows
//! come to lie level. The leg's vertices above the new hem go straight down to
//! the hem ([`Mesh::down`]): all triangles up there lie in its line, a hair's
//! breadth within the leg, where nobody sees them. What is below the hem stays
//! as it is; what went there gets the place on the texture that belongs there,
//! so that the cloth is no denser. The band laps over that line a little.
//!
//! **Top edge.** The title's cloth stands off the thigh there: the band can be
//! drawn in, more toward the edge, and let out behind, below the buttock
//! ([`Shape`]). What is drawn in goes into the skin in places, so just that
//! much it is drawn nearer to the camera too ([`Shape::shifts`]).
//!
//! Lengths are metres here. The rest pose stands along the first stored axis
//! (the second is sideways, 0 between the legs; the third is front to back).

use std::collections::HashSet;
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

/// `length_cm` and `lace_height_cm`; 0: as the game has it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fit {
    pub length: f32,
    pub height: f32,
}

/// The least and the most of each, in centimetres.
pub const LENGTH: (f32, f32) = (-56.0, 6.0);
pub const HEIGHT: (f32, f32) = (-6.8, 4.0);
/// How tall the part of the band is that one sees, as the title has it.
pub const TALL: f32 = 8.3;

impl Fit {
    pub fn own(self) -> bool {
        self == Fit::default()
    }
}

/// All that shapes the mesh.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shape {
    pub fit: Fit,
    /// Millimetres by which the top edge is drawn in (`edge_fit_mm`), and let
    /// out behind (`back_out_mm`).
    pub edge: f32,
    pub out: f32,
    /// The most by which the band is drawn nearer ([`Shape::under`]): its inner
    /// layer lies that much deeper, or it would come out of the skin.
    pub sink: f32,
}

/// How far the cloth is drawn nearer to the camera, in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Depth {
    /// `foot_fix_mm`, `leg_fix_mm`, `top_fix_mm`, `back_fix_mm`.
    pub foot: f32,
    pub leg: f32,
    pub top: f32,
    pub back: f32,
    /// `debug_shift_mm`: the whole band by so much.
    pub debug: f32,
}

/// Farther than this the lace would show through a finger that lies on it.
pub const DEEPEST: f32 = 14.0;
/// Below the knee the band lies on a firm leg: no more than this is needed.
const LOW: f32 = 3.0;

impl Shape {
    /// The title's own mesh.
    pub fn own(self) -> bool {
        self == Shape::default()
    }

    /// What the band's vertices are moved by at the edge, by the place around
    /// the leg: outwards, in metres.
    fn pull(self, angle: f64) -> f64 {
        let on = goal(self.fit).thigh / 1000.0;
        (behind(angle) * f64::from(self.out) - drawn(angle) * f64::from(self.edge)) * on
    }

    /// The shape for such a depth. (`debug_shift_mm` is to show all there is.)
    pub fn under(self, d: Depth) -> Shape {
        Shape { sink: self.shifts(Depth { debug: 0.0, ..d }, 484).band_most().max(d.leg), ..self }
    }

    /// The shifts of the depth, with the cloth ending at `column` of the mask.
    pub fn shifts(self, d: Depth, column: u32) -> crate::nylon::Shifts {
        use crate::nylon::{PLACES, Shifts};
        let g = goal(self.fit);
        let low = f64::from(d.top.min(LOW)) * (1.0 - g.thigh);
        let band = std::array::from_fn(|i| {
            if d.debug > 0.0 {
                return d.debug;
            }
            let angle = angle_of((i as f64 + 0.5) / PLACES as f64);
            let back = behind(angle);
            let high = f64::from(d.top) * (1.0 - back) + f64::from(d.back) * back + drawn(angle) * f64::from(self.edge);
            ((high * g.thigh + low) as f32).min(DEEPEST)
        });
        // (Whole over the upper three fifths: skin comes through 2 cm below the edge too.)
        let hem = BAND.0 * 512.0;
        let full = hem + (f64::from(column).max(hem + 16.0) - hem) * 0.4;
        Shifts::new([d.foot, d.leg], band, full.round() as u32, g.repeats)
    }
}

/// How much of `edge_fit_mm` counts at an angle: all of it outside and inside,
/// a third in front, nothing behind.
fn drawn(angle: f64) -> f64 {
    let (s, c) = angle.sin_cos();
    if s > 0.0 { smooth(35.0, 80.0, s.atan2(c.abs()).to_degrees().mul_add(-1.0, 90.0)) } else { (1.0 + 2.0 * c * c) / 3.0 }
}

/// How much an angle is behind: the third below the buttock.
fn behind(angle: f64) -> f64 {
    let off = (angle.to_degrees() - 90.0 + 180.0).rem_euclid(360.0) - 180.0;
    1.0 - smooth(35.0, 70.0, off.abs())
}

/// The angle around the leg of a place along the lace's V, 0..1 from its seam to
/// its seam: measured, the same on both legs and every level of detail.
fn angle_of(place: f64) -> f64 {
    const V: [(f64, f64); 17] = [
        (-0.175, 199.4), (-0.052, 223.9), (0.064, 245.4), (0.183, 268.3), (0.301, 291.5), (0.414, 313.6),
        (0.524, 335.2), (0.636, 357.5), (0.741, 379.3), (0.842, 399.6), (0.943, 419.7), (1.048, 440.2),
        (1.154, 460.7), (1.260, 480.9), (1.389, 505.3), (1.521, 532.0), (1.657, 559.4),
    ];
    let v = V[0].0 + place * (V[16].0 - V[0].0);
    let i = V.partition_point(|p| p.0 <= v).clamp(1, 16);
    let ((a, x), (b, y)) = (V[i - 1], V[i]);
    (x + (y - x) * (v - a) / (b - a)).to_radians()
}

/// Where the band goes with a fit.
#[derive(Debug, Clone, Copy)]
struct Goal {
    /// It is not only made longer or taller: the ways below are for this one.
    low: bool,
    /// How far the rows are level, 0..1.
    level: f64,
    /// By how much edge and hem go up along the leg, in metres.
    edge_up: f64,
    hem_up: f64,
    /// Where they are once level.
    edge: f64,
    hem: f64,
    /// 1 on the thigh, 0 below the knee.
    thigh: f64,
    /// How many whole times the pattern goes around the leg.
    repeats: u8,
}

/// The edge one sees, as the title has it; its hem goes no lower than the
/// second, above the ankle's bone.
const EDGE: f64 = -0.30;
const LOWEST: f64 = -0.885;
/// The rows have become level with the band so far down.
const LEVEL: f64 = 0.10;
/// The leg's mean radius by height.
const ROUND: [[f64; 2]; 15] = [
    [-0.88, 0.0365], [-0.84, 0.037], [-0.80, 0.0405], [-0.76, 0.047], [-0.72, 0.0545], [-0.68, 0.058], [-0.64, 0.0605],
    [-0.60, 0.0595], [-0.56, 0.064], [-0.52, 0.0645], [-0.48, 0.064], [-0.44, 0.066], [-0.40, 0.071], [-0.34, 0.0735],
    [-0.30, 0.0787],
];

fn goal(fit: Fit) -> Goal {
    let (length, height) = (f64::from(fit.length) / 100.0, f64::from(fit.height) / 100.0);
    let level = smooth(0.0, LEVEL, -length);
    // (A taller band goes up on the thigh, as it always did; lower down the
    // length says where the edge is, and the hem gives way.)
    let edge_up = length + height.max(0.0) * (1.0 - level);
    let edge = EDGE + edge_up;
    let hem = (edge - f64::from(TALL) / 100.0 - height).max(LOWEST);
    let mut repeats = 1;
    let low = length < 0.0 || height < 0.0;
    if low {
        let round = |y: f64| {
            let i = ROUND.partition_point(|r| r[0] <= y).clamp(1, ROUND.len() - 1);
            let ([a, r], [b, s]) = (ROUND[i - 1], ROUND[i]);
            r + (s - r) * ((y - a) / (b - a)).clamp(0.0, 1.0)
        };
        let rest = f64::from(crate::nylon::LACE_REST);
        // The motifs as wide for their height as they are drawn.
        let best = (1.0 + rest) * round((edge + hem) / 2.0) / round(EDGE - 0.04) * f64::from(TALL) / 100.0 / (edge - hem);
        let off = |k: u8| ((f64::from(k) + rest) / best).ln().abs() - if k == 1 { 0.03 } else { 0.0 };
        repeats = (0..=14).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(1);
    }
    Goal { low, level, edge_up, hem_up: edge_up - height, edge, hem, thigh: smooth(-0.62, -0.52, edge), repeats }
}

impl From<Fit> for Shape {
    fn from(fit: Fit) -> Shape {
        Shape { fit, ..Shape::default() }
    }
}

/// A level of detail of the garment, by the size and hash of its blob.
#[derive(Debug)]
pub struct Known {
    pub len: usize,
    /// Of the header alone, and of all.
    pub head: u64,
    pub all: u64,
}

pub const HEAD: usize = 128;

/// The finest first.
pub const KNOWN: [Known; 3] = [
    Known { len: 165068, head: 0x44cf_1c6b_eb02_a316, all: 0xfb58_08dd_6450_30fe },
    Known { len: 127808, head: 0x0e8b_957a_7b6e_5051, all: 0x9f6d_b393_a161_34c5 },
    Known { len: 72608, head: 0xe072_a9b7_0f00_a02b, all: 0x56be_cc71_45df_0511 },
];

pub use crate::textures::hash_of as hash;

/// What the length moves: nothing below the knee, all of it from the hem on.
const KNEE: f64 = -0.60;
const HEM: f64 = -0.40;
/// A hem that goes up by more than the first pulls on more of the leg: at the
/// second, the most there is, all of it from so far below the knee on.
const FAR: (f64, f64) = (0.06, 0.128);
const BELOW: f64 = 0.18;
/// Between two of its corners stretched cloth is flat, and the leg is round: it
/// goes out until all of it is so far off the title's surface, but at most by
/// the second.
const CLEAR: f64 = 0.0005;
const EASE: f64 = 0.004;
/// The lace's part of the texture begins here along x; its lowest row, which
/// is the hem, ends at [`BAND`]`.0`, and the straight edge lies at `.1`.
const LACE: f64 = 0.7235;
const BAND: (f64, f64) = (0.755, 0.945);
/// The texture's place of the hem.
const LOWER: f64 = 0.732;
/// The middle of a leg by height: up, aside, to the front or back. Measured.
const MIDDLE: [[f64; 3]; 17] = [
    [-0.90, 0.152, 0.041],
    [-0.84, 0.151, 0.043],
    [-0.77, 0.150, 0.043],
    [-0.72, 0.147, 0.045],
    [-0.70, 0.147, 0.045],
    [-0.66, 0.146, 0.043],
    [-0.62, 0.143, 0.038],
    [-0.60, 0.140, 0.035],
    [-0.58, 0.136, 0.029],
    [-0.56, 0.130, 0.021],
    [-0.54, 0.125, 0.013],
    [-0.52, 0.119, 0.008],
    [-0.50, 0.116, 0.004],
    [-0.48, 0.114, 0.001],
    [-0.46, 0.113, -0.001],
    [-0.42, 0.1125, -0.003],
    [-0.38, 0.112, -0.005],
];
/// From here up the garment's own surface is no longer asked: it ends, higher
/// or lower around the leg.
const TOP: f64 = -0.30;
/// How the thigh's radius goes on above that, in millimetres: for each power of
/// the height (in 10 cm; 1, 2, 3) the mean, then cosine and sine of 1 to 4
/// times the angle. Fitted to a bare thigh, rather too wide than too narrow.
const ABOVE: [[f64; 9]; 3] = [
    [14.38, -6.55, -4.17, 2.42, -0.18, -1.41, -0.91, 1.27, 0.85],
    [-6.78, -3.06, -2.59, 4.60, 2.08, 1.09, 5.85, -4.07, -1.79],
    [0.11, 3.24, 3.83, -4.66, -0.84, -0.32, -4.37, 2.24, 1.25],
];
/// The weights' and the normals' slope at the top is taken over the first and
/// dies away over the second.
const SLOPE: (f64, f64) = (0.02, 0.03);
/// Nothing goes higher than this in front and outside, and at the back and
/// inside, where the buttock begins; the last bit is taken ever more slowly.
const HIGHEST: (f64, f64) = (-0.137, -0.182);
const SLOWLY: f64 = 0.012;
/// Between moved vertices the cloth is flat and the leg is round, so they lie a
/// little further out: by this from 1 cm up on, and by so much more for 6 cm.
const LOOSE: (f64, f64) = (0.0005, 0.0003);
/// So near to the middle between the legs a thigh may come.
const BETWEEN: f64 = 0.003;
/// A place on the surface is made from so many vertices around it.
const AROUND: usize = 14;
const RADIUS: f64 = 0.075;
/// Bones a mesh of this garment may name.
const BONES: usize = 64;
/// Vertices closer than this are one point of the cloth.
const SAME: f64 = 5e-5;
/// By how much the box of the positions grows: down and up along each axis.
/// (One box for every fit: a new one changes the positions alone.)
const GROWN: [[f64; 2]; 3] = [[0.0, 0.13], [0.04, 0.04], [0.04, 0.04]];

fn side(p: [f64; 3]) -> f64 {
    if p[1] < 0.0 { -1.0 } else { 1.0 }
}

/// Height `y`, or somewhat less where that is too high.
fn limited(y: f64, angle: f64) -> f64 {
    let a = angle.to_degrees().rem_euclid(360.0);
    let back = smooth(55.0, 80.0, a) * (1.0 - smooth(235.0, 265.0, a));
    let slow = HIGHEST.0 + (HIGHEST.1 - HIGHEST.0) * back - SLOWLY;
    if y > slow { slow + SLOWLY * (1.0 - (-(y - slow) / SLOWLY).exp()) } else { y }
}

/// The normal in the low 20 bits of its word: an octahedron unfolded, 10 bits
/// aside and 10 to the back. Up is the first axis here.
fn normal(w: u32) -> [f64; 3] {
    let [u, v] = [w & 1023, w >> 10 & 1023].map(|x| f64::from(x) / 1023.0 * 2.0 - 1.0);
    let up = 1.0 - u.abs() - v.abs();
    let fold = (-up).max(0.0);
    let n = [up, u - fold.copysign(u), v - fold.copysign(v)];
    let long = n.iter().map(|x| x * x).sum::<f64>().sqrt();
    n.map(|x| x / long)
}

fn packed(n: [f64; 3]) -> u32 {
    let sum = n.iter().map(|x| x.abs()).sum::<f64>().max(1e-9);
    let [up, mut u, mut v] = n.map(|x| x / sum);
    if up < 0.0 {
        (u, v) = ((1.0 - v.abs()).copysign(u), (1.0 - u.abs()).copysign(v));
    }
    let [u, v] = [u, v].map(|x| ((x + 1.0) / 2.0 * 1023.0).round().clamp(0.0, 1023.0) as u32);
    u | v << 10
}

/// The weights as a vertex has them: at most `most` of 8, the greatest first,
/// 255 in all; bone 0 where there is none.
fn shared_out(bones: &[f64; BONES], most: usize) -> [(u8, u8); 8] {
    let mut all: Vec<(usize, f64)> = bones.iter().copied().enumerate().filter(|b| b.1 >= 0.5).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(most.clamp(1, 8));
    let sum: f64 = all.iter().map(|b| b.1).sum();
    let mut parts: Vec<(usize, u32, f64)> = all.iter().map(|&(b, w)| (b, (w / sum * 255.0) as u32, (w / sum * 255.0).fract())).collect();
    // (What rounding down left over goes to those that lost most.)
    let left = 255 - parts.iter().map(|p| p.1).sum::<u32>().min(255);
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| parts[b].2.total_cmp(&parts[a].2).then(a.cmp(&b)));
    order.iter().cycle().take(if parts.is_empty() { 0 } else { left as usize }).for_each(|&i| parts[i].1 += 1);
    parts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = [(0, 0); 8];
    for (to, p) in out.iter_mut().zip(parts.iter().filter(|p| p.1 > 0)) {
        *to = (p.0 as u8, p.1 as u8);
    }
    out
}

/// Six equations; the seventh column is the right side.
fn solve(mut m: [[f64; 7]; 6]) -> [f64; 6] {
    for i in 0..6 {
        let best = (i..6).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs())).unwrap_or(i);
        m.swap(i, best);
        let row = m[i];
        for (j, other) in m.iter_mut().enumerate() {
            if j != i {
                let by = other[i] / row[i];
                (i..7).for_each(|k| other[k] -= by * row[k]);
            }
        }
    }
    std::array::from_fn(|i| m[i][6] / m[i][i])
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The middle of the leg at a height: a smooth line through [`MIDDLE`].
fn middle(y: f64) -> [f64; 2] {
    let m = &MIDDLE;
    let y = y.clamp(m[0][0], m[m.len() - 1][0]);
    let i = m.iter().rposition(|p| p[0] <= y).unwrap_or(0).min(m.len() - 2);
    let wide = |i: usize| m[i + 1][0] - m[i][0];
    let t = (y - m[i][0]) / wide(i);
    std::array::from_fn(|k| {
        let rise = |i: usize| (m[i + 1][k + 1] - m[i][k + 1]) / wide(i);
        let slope = |i: usize| if i == 0 || i == m.len() - 1 { 0.0 } else { (rise(i - 1) * wide(i) + rise(i) * wide(i - 1)) / (wide(i - 1) + wide(i)) };
        let (s, h) = (1.0 - t, wide(i));
        m[i][k + 1] * (1.0 + 2.0 * t) * s * s + slope(i) * h * t * s * s + m[i + 1][k + 1] * t * t * (3.0 - 2.0 * t) - slope(i + 1) * h * t * t * s
    })
}

/// How much further out than at [`TOP`] the thigh is `up` above it.
fn above(angle: f64, up: f64) -> f64 {
    let mut sum = 0.0;
    for (q, of) in ABOVE.iter().enumerate() {
        let mut a = of[0];
        for k in 1..=4 {
            let (s, c) = (k as f64 * angle).sin_cos();
            a += of[2 * k - 1] * c + of[2 * k] * s;
        }
        sum += a * (up / 0.1).powi(q as i32 + 1);
    }
    sum / 1000.0
}

/// How much further out than the surface cloth lies that went up by `up` to `y`.
fn loose(up: f64, y: f64) -> f64 {
    (LOOSE.0 * (up / 0.01).min(1.0) + LOOSE.1 * up / 0.06) * (1.0 - 0.8 * smooth(TOP, TOP + 0.06, y))
}

/// How much of a hem's way up a place on the leg goes with it.
fn spread(y: f64, up: f64) -> f64 {
    smooth(KNEE - BELOW * ((up - FAR.0) / (FAR.1 - FAR.0)).clamp(0.0, 1.0), HEM, y)
}

/// The points of a leg's cloth, and which of them are neighbours.
#[derive(Debug, Default)]
struct Web {
    /// Angle, height, and the vertices there, the leg's own first.
    points: Vec<(f64, f64, Vec<usize>)>,
    links: Vec<(usize, usize)>,
}

/// Around a leg: angles in order, and a number at each.
struct Ring(Vec<(f64, f64)>);

impl Ring {
    /// In between: on the way from the one to the next.
    fn at(&self, angle: f64) -> f64 {
        let of = &self.0;
        let (Some(first), Some(last)) = (of.first(), of.last()) else { return 0.0 };
        let i = of.partition_point(|p| p.0 <= angle);
        let a = if i == 0 { (last.0 - TAU, last.1) } else { of[i - 1] };
        let b = if i == of.len() { (first.0 + TAU, first.1) } else { of[i] };
        a.1 + (b.1 - a.1) * ((angle - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0)
    }
}

/// What a vertex is of: the stocking's leg, its band (both layers), or the disc
/// that closes the band's inner layer within the thigh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Leg,
    Lace,
    Cap,
}

/// The hem of a band that goes down: how high it was around the leg.
struct Hem {
    was: Ring,
    goal: Goal,
}

impl Hem {
    /// How high it is at an angle.
    fn line(&self, angle: f64) -> f64 {
        let y = self.was.at(angle) + self.goal.hem_up;
        y + (self.goal.hem - y) * self.goal.level
    }

    /// By how much it goes up there.
    fn up(&self, angle: f64) -> f64 {
        self.line(angle) - self.was.at(angle)
    }
}

/// Between these places on the texture the band's inner layer comes out of the
/// skin and goes up to the rim, where it meets the outer one.
const RIM: (f64, f64) = (0.935, 0.975);
/// So far the band laps over the leg's edge, and lies outside of it.
const LAP: (f64, f64) = (0.0012, 0.0003);
/// Half the angle between two of the band's columns.
const HALF: f64 = 0.2;

/// What the surface has at a place: the radius, the normal (up, away from the
/// other leg, to the back) and the bones' weights.
#[derive(Clone, PartialEq, Debug)]
struct Skin {
    radius: f64,
    normal: [f64; 3],
    bones: [f64; BONES],
}

impl Skin {
    const NONE: Skin = Skin { radius: 0.0, normal: [0.0; 3], bones: [0.0; BONES] };

    fn add(&mut self, by: f64, other: &Skin) {
        self.radius += by * other.radius;
        self.normal.iter_mut().zip(&other.normal).for_each(|(a, b)| *a += by * b);
        self.bones.iter_mut().zip(&other.bones).for_each(|(a, b)| *a += by * b);
    }
}

/// A vertex that can move.
struct Moving {
    vertex: usize,
    side: usize,
    angle: f64,
    own: Skin,
    /// The surface at its own height; at [`TOP`]; and by how much what is not
    /// the radius changes there, for each metre up.
    here: Skin,
    top: Skin,
    slope: Skin,
}

/// Which vertices make a place of a surface, and by how much each.
fn piece(of: &[(f64, f64, usize)], angle: f64, y: f64) -> Vec<(f64, usize)> {
        let turn = |a: f64| (a + PI).rem_euclid(TAU) - PI;
        let mut near: Vec<(f64, f64, f64, usize)> = of
            .iter()
            .map(|&(a, h, i)| {
                let (x, z) = (turn(a - angle) * RADIUS, h - y);
                (x * x + z * z, x, z, i)
            })
            .collect();
        if near.len() < AROUND {
            return Vec::new();
        }
        near.select_nth_unstable_by(AROUND - 1, |a, b| a.0.total_cmp(&b.0));
        let far = near[AROUND - 1].0.max(1e-9);
        near.truncate(AROUND);
        // (In an order that does not hang on the selection's: same bytes always.)
        near.sort_unstable_by_key(|n| n.3);
        let wide = far.sqrt();
        let rows: Vec<([f64; 6], f64, usize)> = near
            .iter()
            .map(|&(d, x, z, i)| {
                let (x, z) = (x / wide, z / wide);
                ([1.0, x, z, x * x, x * z, z * z], (1.0 - d / far).powi(2) / (d + 0.0015 * 0.0015), i)
            })
            .collect();
        let all: f64 = rows.iter().map(|r| r.1).sum();
        let mut m = [[0.0; 7]; 6];
        for (r, w, _) in &rows {
            for a in 0..6 {
                for b in 0..6 {
                    m[a][b] += w * r[a] * r[b];
                }
            }
        }
        for (a, stiff) in [0.0, 1e-4, 1e-4, 3e-3, 3e-3, 3e-3].into_iter().enumerate() {
            m[a][a] += all * stiff;
        }
        m[0][6] = 1.0;
        let c = solve(m);
        rows.iter().map(|(r, w, i)| (w * (0..6).map(|k| c[k] * r[k]).sum::<f64>(), *i)).collect()
}

/// Where the parts of a blob that change begin.
#[derive(Clone, Copy)]
struct Parts {
    normals: usize,
    uv: usize,
    weights: [usize; 2],
    bones: [usize; 2],
}

/// What of a blob its vertices' places need.
pub struct Mesh {
    at: usize,
    stride: usize,
    base: [f32; 3],
    step: [f32; 3],
    parts: Parts,
    /// The most bones a vertex has.
    most: usize,
    /// What the texture's places are stored in parts of.
    wide: f64,
    /// In the rest pose, and where on the texture.
    pub places: Vec<[f64; 3]>,
    pub uv: Vec<[f64; 2]>,
    /// By how much of the length and of the height each goes up.
    pub shares: Vec<[f64; 2]>,
    skins: Vec<Skin>,
    /// Made when something is to move for the first time.
    moving: OnceLock<Vec<Moving>>,
    outer: OnceLock<[Vec<(f64, f64, usize)>; 2]>,
    legs: OnceLock<[Vec<(f64, f64, usize)>; 2]>,
    webs: OnceLock<[Web; 2]>,
}

fn word(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The steps along the axes: 24, 24 and 16 bits.
const MOST: [u32; 3] = [0xFF_FFFF, 0xFF_FFFF, 0xFFFF];

fn steps(b: &[u8], at: usize) -> Option<[u32; 3]> {
    let (a, c) = (word(b, at)?, word(b, at + 4)?);
    Some([a >> 8, a & 0xFF | (c & 0xFFFF) << 8, c >> 16])
}

impl Mesh {
    /// None: not laid out as this garment is.
    pub fn read(b: &[u8]) -> Option<Mesh> {
        let float = |at| word(b, at).map(f32::from_bits);
        // (An attribute: its format, then stride and offset.)
        let of = |at| word(b, at).map(|w| (w & 15, (w >> 3 & 60) as usize, (w >> 7 & 0x1FF_FFFC) as usize));
        let ((kind, stride, at), (_, _, next)) = (of(0)?, of(8)?);
        let (uv_kind, uv_stride, uv_at) = of(12)?;
        if (kind, stride, uv_kind, uv_stride, word(b, 0x6C)?) != (2, 8, 8, 4, 1) || next <= at {
            return None;
        }
        // (The normal, two parts of four weights and two of their bones.)
        let part = |i: usize, kind: u32| of(4 * i).filter(|p| (p.0, p.1) == (kind, 4)).map(|p| p.2);
        let parts = Parts { normals: part(2, 1)?, uv: uv_at, weights: [part(6, 6)?, part(7, 6)?], bones: [part(8, 5)?, part(9, 5)?] };
        let n = (next - at) / stride;
        let three = |at: usize| Some([float(at)?, float(at + 4)?, float(at + 8)?]);
        let (base, step, wide) = (three(0x60)?, three(0x70)?, f64::from(float(0x7C)?));
        let mut mesh = Mesh {
            at,
            stride,
            base,
            step,
            parts,
            most: 0,
            wide,
            places: Vec::new(),
            uv: Vec::new(),
            shares: Vec::new(),
            skins: Vec::new(),
            moving: OnceLock::new(),
            outer: OnceLock::new(),
            legs: OnceLock::new(),
            webs: OnceLock::new(),
        };
        for i in 0..n {
            let q = steps(b, at + i * stride)?;
            mesh.places.push(std::array::from_fn(|k| f64::from(q[k]) * f64::from(step[k]) + f64::from(base[k])));
            let t = word(b, uv_at + i * uv_stride)?;
            mesh.uv.push([t as u16 as i16, (t >> 16) as i16].map(|v| f64::from(v) / 32767.0 * wide));
            let mut skin = Skin { normal: normal(word(b, parts.normals + 4 * i)?), ..Skin::NONE };
            skin.normal[1] *= side(mesh.places[i]);
            let mut count = 0;
            for k in 0..8 {
                let (w, bone) = (*b.get(parts.weights[k / 4] + 4 * i + k % 4)?, *b.get(parts.bones[k / 4] + 4 * i + k % 4)?);
                if w > 0 {
                    *skin.bones.get_mut(usize::from(bone))? += f64::from(w);
                    count += 1;
                }
            }
            mesh.most = mesh.most.max(count);
            mesh.skins.push(skin);
        }
        mesh.shares = mesh.weigh();
        Some(mesh)
    }

    pub fn lace(&self, i: usize) -> bool {
        self.uv[i][0] > LACE
    }

    fn weigh(&self) -> Vec<[f64; 2]> {
        let own = |i: usize| if self.lace(i) { ((self.uv[i][0] - BAND.0) / (BAND.1 - BAND.0)).max(0.0) } else { 0.0 };
        let near: Vec<usize> = (0..self.places.len()).filter(|&i| self.places[i][0] > HEM - 0.05).collect();
        let mut shares: Vec<[f64; 2]> = self.places.iter().map(|p| [smooth(KNEE, HEM, p[0]), 0.0]).collect();
        for &i in &near {
            // (Where two parts of the texture meet the cloth has a vertex for
            // each: they go together, and those of the hem with the leg.)
            let p = self.places[i];
            let same = near.iter().copied().filter(|&j| (0..3).all(|k| (self.places[j][k] - p[k]).abs() < SAME));
            let (mut sum, mut n, mut leg) = (0.0, 0.0, false);
            for j in same {
                (sum, n, leg) = (sum + own(j), n + 1.0, leg || !self.lace(j));
            }
            shares[i][1] = if leg { 0.0 } else { sum / n };
        }
        shares
    }

    /// The angle around the leg and the distance from its middle.
    fn around(&self, i: usize) -> (f64, f64) {
        let p = self.places[i];
        let m = middle(p[0]);
        let (x, z) = (p[1].abs() - m[0], p[2] - m[1]);
        (z.atan2(x), x.hypot(z))
    }

    /// The vertices of the outer surface by leg: angle, height, which; one for
    /// each point.
    fn outer(&self) -> &[Vec<(f64, f64, usize)>; 2] {
        self.outer.get_or_init(|| {
            let mut seen = HashSet::new();
            let mut all = [Vec::new(), Vec::new()];
            for (i, p) in self.places.iter().enumerate().filter(|(_, p)| p[0] > -0.97 && p[0] < TOP + 0.03) {
                let (angle, radius) = self.around(i);
                let n = self.skins[i].normal;
                let faces_out = n[1] * angle.cos() + n[2] * angle.sin() > 0.5;
                if faces_out && radius > 0.02 && seen.insert(p.map(|v| (v / SAME).round() as i64)) {
                    all[usize::from(p[1] > 0.0)].push((angle, p[0], i));
                }
            }
            all
        })
    }

    /// The outer surface at an angle and a height, up to [`TOP`]: a small curved
    /// piece laid through the vertices around, the near ones above all.
    fn surface(&self, of: &[(f64, f64, usize)], angle: f64, y: f64) -> Skin {
        let mut skin = Skin::NONE;
        for (by, i) in piece(of, angle, y) {
            let mut one = self.skins[i].clone();
            one.radius = self.around(i).1;
            skin.add(by, &one);
        }
        skin
    }

    fn moving(&self) -> &[Moving] {
        self.moving.get_or_init(|| {
            let outer = self.outer();
            let up = |i: &usize| self.shares[*i] != [0.0; 2] || self.places[*i][0] > KNEE - BELOW;
            (0..self.places.len())
                .filter(up)
                .map(|i| {
                    let (p, (angle, radius)) = (self.places[i], self.around(i));
                    let side = usize::from(p[1] > 0.0);
                    let at = |y: f64| self.surface(&outer[side], angle, y);
                    let top = at(TOP);
                    let mut slope = Skin::NONE;
                    slope.add(1.0 / SLOPE.0, &top);
                    slope.add(-1.0 / SLOPE.0, &at(TOP - SLOPE.0));
                    slope.radius = 0.0;
                    let mut m = Moving { vertex: i, side, angle, own: self.skins[i].clone(), here: Skin::NONE, top, slope };
                    m.own.radius = radius;
                    m.here = self.at(&m, p[0]);
                    m
                })
                .collect()
        })
    }

    /// The surface where vertex `m` would be at height `y`, above the band too.
    fn at(&self, m: &Moving, y: f64) -> Skin {
        if y <= TOP {
            return self.surface(&self.outer()[m.side], m.angle, y);
        }
        let mut skin = m.top.clone();
        skin.add(SLOPE.1 * (1.0 - (-(y - TOP) / SLOPE.1).exp()), &m.slope);
        skin.radius += above(m.angle, y - TOP);
        skin
    }

    /// The height at which vertex `m` is to be.
    fn height(&self, m: &Moving, up: f64) -> f64 {
        let y = self.places[m.vertex][0];
        if up == 0.0 { y } else { limited(y + up, m.angle).max(y) }
    }

    /// The points of the leg's cloth, by leg. Two are neighbours if no third lies
    /// well within the circle they span: the edges the title's triangles have, and
    /// the other way across where four make a square.
    fn webs(&self) -> &[Web; 2] {
        self.webs.get_or_init(|| {
            [0, 1].map(|side| {
                let mut web = Web::default();
                for &(angle, y, i) in self.legs()[side].iter().filter(|l| l.1 > -0.93) {
                    match web.points.iter_mut().find(|p| self.meet(p.2[0], i)) {
                        Some(p) => p.2.push(i),
                        None => web.points.push((angle, y, vec![i])),
                    }
                }
                for i in (0..self.places.len()).filter(|&i| self.places[i][0] > HEM - 0.05 && self.part(i) != Part::Leg) {
                    if let Some(p) = web.points.iter_mut().find(|p| self.meet(p.2[0], i)) {
                        p.2.push(i);
                    }
                }
                let flat = |a: &(f64, f64, Vec<usize>), b: &(f64, f64, Vec<usize>)| [((a.0 - b.0 + PI).rem_euclid(TAU) - PI) * RADIUS, a.1 - b.1];
                let far = |[x, z]: [f64; 2]| x * x + z * z;
                for (a, p) in web.points.iter().enumerate() {
                    let near: Vec<(usize, [f64; 2])> = web.points.iter().enumerate().map(|(b, q)| (b, flat(q, p))).filter(|(b, d)| *b != a && far(*d) < 0.05 * 0.05).collect();
                    for &(b, d) in near.iter().filter(|n| n.0 > a) {
                        // (A third in the circle sees the two at more than a right angle.)
                        let within = |e: [f64; 2]| {
                            let f = [e[0] - d[0], e[1] - d[1]];
                            e[0] * f[0] + e[1] * f[1] < -0.45 * (far(e) * far(f)).sqrt()
                        };
                        if !near.iter().any(|&(c, e)| c != b && within(e)) {
                            web.links.push((a, b));
                        }
                    }
                }
                web
            })
        })
    }

    /// Where vertex `i` of the leg goes with the hem, and what it has there; and
    /// whether that is because it lay above the hem. None: it stays.
    fn with_hem(&self, (angle, y, i): (f64, f64, usize), side: usize, hem: &Hem) -> Option<(f64, Skin, bool)> {
        let up = hem.up(angle);
        if up <= 0.0 {
            let to = hem.line(angle);
            return (y > to).then(|| (to, self.surface(&self.outer()[side], angle, to), true));
        }
        let up = spread(y, up) * up;
        if up == 0.0 {
            return None;
        }
        let all = self.moving();
        let m = &all[all.binary_search_by_key(&i, |m| m.vertex).ok()?];
        let to = limited(y + up, angle).max(y);
        let mut skin = m.own.clone();
        skin.add(1.0, &self.at(m, to));
        skin.add(-1.0, &m.here);
        skin.radius += loose(up, to);
        Some((to, skin, false))
    }

    /// By how much each vertex of the leg and of its hem goes further out, so
    /// that no cloth between them sinks into the leg.
    fn ease(&self, hems: &[Hem; 2]) -> Vec<f64> {
        let mut all = vec![0.0; self.places.len()];
        for (side, (web, hem)) in self.webs().iter().zip(hems).enumerate() {
            let goes: Vec<_> = web.points.iter().map(|p| self.with_hem((p.0, p.1, p.2[0]), side, hem)).collect();
            let places: Vec<[f64; 3]> = web
                .points
                .iter()
                .zip(&goes)
                .map(|(p, g)| g.as_ref().map_or(self.places[p.2[0]], |g| self.place(p.2[0], p.0, g.0, g.1.radius)))
                .collect();
            let folded = |i: usize| goes[i].as_ref().is_some_and(|g| g.2);
            let mut ease = vec![0.0f64; goes.len()];
            for &(a, b) in &web.links {
                if (goes[a].is_none() && goes[b].is_none()) || (folded(a) && folded(b)) {
                    continue;
                }
                for t in [0.25, 0.5, 0.75] {
                    let p: [f64; 3] = std::array::from_fn(|k| places[a][k] * (1.0 - t) + places[b][k] * t);
                    let c = middle(p[0]);
                    let (x, z) = (p[1].abs() - c[0], p[2] - c[1]);
                    let angle = z.atan2(x);
                    let ground = self.surface(&self.outer()[side], angle, p[0].min(TOP)).radius + if p[0] > TOP { above(angle, p[0] - TOP) } else { 0.0 };
                    let short = ground + CLEAR - x.hypot(z);
                    if short > 0.0 {
                        // (An end that stays leaves all of it to the other one.)
                        let (one, other) = (goes[a].is_some(), goes[b].is_some());
                        if one {
                            ease[a] = ease[a].max(if other { short } else { short / (1.0 - t) });
                        }
                        if other {
                            ease[b] = ease[b].max(if one { short } else { short / t });
                        }
                    }
                }
            }
            // (What has hardly moved is as good as the title has it.)
            for (e, (p, g)) in ease.iter_mut().zip(web.points.iter().zip(&goes)) {
                *e = e.min(EASE) * g.as_ref().map_or(0.0, |g| ((g.0 - p.1).abs() / 0.01).min(1.0));
            }
            for (i, p) in web.points.iter().enumerate().filter(|(i, _)| goes[*i].is_some()) {
                // All that lies in the hem's line goes out as one ring.
                let by = if folded(i) {
                    let near = |a: f64| 1.0 - smooth(0.12, 0.35, ((a - p.0 + PI).rem_euclid(TAU) - PI).abs());
                    (0..goes.len()).filter(|&j| folded(j) && ease[j] > 0.0).map(|j| ease[j] * near(web.points[j].0)).fold(0.0, f64::max)
                } else {
                    ease[i]
                };
                p.2.iter().for_each(|&v| all[v] = by);
            }
        }
        all
    }

    /// By how much vertex `m` is drawn in or let out: nothing at the hem, all of
    /// it at the edge.
    fn pull(&self, m: &Moving, shape: Shape) -> f64 {
        if self.shares[m.vertex][1] == 0.0 { 0.0 } else { shape.pull(m.angle) * self.shares[m.vertex][1].min(1.0) }
    }

    /// By how much vertex `m` goes deeper. The band's inner layer lies 1 to 5 mm
    /// under the skin, with the same holes as the outer one: only the skin hides
    /// it. At the rim it comes out and meets the outer one.
    fn sink(&self, m: &Moving, shape: Shape) -> f64 {
        if shape.sink == 0.0 || self.part(m.vertex) != Part::Lace {
            return 0.0;
        }
        // (Not by the texture's own places: vertices at one place differ there.)
        let share = self.shares[m.vertex][1];
        let u = BAND.0 + (BAND.1 - BAND.0) * share;
        let inner = smooth(0.002, 0.0035, m.here.radius - m.own.radius) * (1.0 - smooth(RIM.0, RIM.1, u));
        (1.5 * f64::from(shape.sink) + f64::from(shape.sink.min(3.0))) / 1000.0 * inner * (share * 2.5).min(1.0)
    }

    /// Where vertex `m` goes when the garment is made longer or taller, and what
    /// it has there.
    fn go(&self, m: &Moving, shape: Shape, ease: f64) -> ([f64; 3], Skin) {
        let (fit, pull) = (shape.fit, self.pull(m, shape) - self.sink(m, shape));
        let (p, [length, height]) = (self.places[m.vertex], self.shares[m.vertex]);
        let up = (length * f64::from(fit.length) + height * f64::from(fit.height)) / 100.0;
        if up == 0.0 {
            if pull == 0.0 {
                return (p, m.own.clone());
            }
            return (self.place(m.vertex, m.angle, p[0], m.own.radius + pull), m.own.clone());
        }
        let y = self.height(m, up);
        let mut skin = m.own.clone();
        skin.add(1.0, &self.at(m, y));
        skin.add(-1.0, &m.here);
        skin.radius += loose(up, y);
        skin.radius += pull + ease;
        (self.place(m.vertex, m.angle, y, skin.radius), skin)
    }

    /// What a vertex is of.
    fn part(&self, i: usize) -> Part {
        let ([u, v], y) = (self.uv[i], self.places[i][0]);
        if self.lace(i) || (y > -0.41 && u > 0.66 && v > -0.2) {
            // (In the coarsest level the lace begins lower on the texture.)
            Part::Lace
        } else if y > -0.39 && v > 0.9 {
            Part::Cap
        } else {
            Part::Leg
        }
    }

    /// The hem of a band that goes down, for one leg.
    fn hem(&self, side: usize, g: &Goal) -> Hem {
        let lace: Vec<usize> = self.moving().iter().filter(|m| m.side == side && self.part(m.vertex) == Part::Lace).map(|m| m.vertex).collect();
        // The title's: where leg and lace meet.
        let leg = self.legs()[side].iter().filter(|l| l.1 > HEM && self.shares[l.2][1] == 0.0);
        let mut was: Vec<(f64, f64)> = leg.filter(|l| lace.iter().any(|i| self.meet(*i, l.2))).map(|l| (l.0, l.1)).collect();
        was.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        was.dedup_by(|a, b| (a.0 - b.0).abs() < 0.03);
        Hem { was: Ring(was), goal: *g }
    }

    /// By how much the leg stands out between a column of the band and the next
    /// ones: the band's way from one to the other is straight.
    fn bulge(&self, side: usize, angle: f64, y: f64) -> f64 {
        let at = |a: f64| self.surface(&self.outer()[side], angle + a, y).radius;
        let own = at(0.0);
        let over = |way: f64| at(way * HALF) - (own + at(way * 2.0 * HALF)) / 2.0 * HALF.cos();
        over(1.0).max(over(-1.0)).clamp(0.0, 0.004)
    }

    fn meet(&self, i: usize, j: usize) -> bool {
        (0..3).all(|k| (self.places[i][k] - self.places[j][k]).abs() < SAME)
    }

    /// The vertices of the leg's own part of the texture, by leg.
    fn legs(&self) -> &[Vec<(f64, f64, usize)>; 2] {
        self.legs.get_or_init(|| {
            let mut all = [Vec::new(), Vec::new()];
            for (i, p) in self.places.iter().enumerate().filter(|(i, p)| p[0] > -0.97 && self.part(*i) == Part::Leg) {
                all[usize::from(p[1] > 0.0)].push((self.around(i).0, p[0], i));
            }
            all
        })
    }

    /// The place on the texture that the leg has at an angle and a height, for a
    /// vertex that is at `u` there now. (Where the texture meets itself, that
    /// tells on which side the vertex is.)
    fn cloth(&self, side: usize, angle: f64, y: f64, u: f64) -> Option<[f64; 2]> {
        let of: Vec<_> = self.legs()[side].iter().copied().filter(|l| (self.uv[l.2][0] - u).abs() < 0.3).collect();
        let near = piece(&of, angle, y);
        (!near.is_empty()).then(|| near.iter().fold([0.0; 2], |[a, b], (by, i)| [a + by * self.uv[*i][0], b + by * self.uv[*i][1]]))
    }

    /// Where everything goes when the band goes down: each vertex that does,
    /// its place, what it has there, and its place on the texture.
    fn down(&self, shape: Shape, g: &Goal, hems: &[Hem; 2], ease: &[f64]) -> Vec<(usize, [f64; 3], Skin, [f64; 2])> {
        let mut all = Vec::new();
        for (side, of) in self.legs().iter().enumerate() {
            let hem = &hems[side];
            for &(angle, y, i) in of {
                if let Some((to, mut skin, folded)) = self.with_hem((angle, y, i), side, hem) {
                    skin.radius += ease[i];
                    let uv = if folded { self.cloth(side, angle, to, self.uv[i][0]) } else { None };
                    all.push((i, self.place(i, angle, to, skin.radius), skin, uv.unwrap_or(self.uv[i])));
                }
            }
        }
        for m in self.moving().iter().filter(|m| self.part(m.vertex) != Part::Leg) {
            let (i, hem, share) = (m.vertex, &hems[m.side], self.shares[m.vertex][1]);
            let y = self.places[i][0];
            let mut uv = self.uv[i];
            if self.part(i) == Part::Lace {
                let (from, rest) = (f64::from(crate::nylon::LACE_V), f64::from(crate::nylon::LACE_REST));
                uv[1] = from + (uv[1] - from) * (f64::from(g.repeats) + rest) / (1.0 + rest);
            }
            // The hem itself goes with the leg's edge.
            if share == 0.0 && self.legs()[m.side].iter().any(|l| self.meet(i, l.2)) {
                let up = hem.up(m.angle);
                let (to, mut skin) = if up > 0.0 {
                    let to = limited(y + self.shares[i][0] * up, m.angle).max(y);
                    let mut skin = m.own.clone();
                    skin.add(1.0, &self.at(m, to));
                    skin.add(-1.0, &m.here);
                    skin.radius += loose(up, to);
                    (to, skin)
                } else {
                    let to = y + up - LAP.0 * (-up / 0.01).min(1.0);
                    (to, self.at(m, to))
                };
                if up < 0.0 {
                    skin.radius += LAP.1 * (-up / 0.01).min(1.0) + self.bulge(m.side, m.angle, to) * (-up / 0.05).min(1.0);
                }
                skin.radius += ease[i];
                all.push((i, self.place(i, m.angle, to, skin.radius), skin, uv));
                continue;
            }
            let loose = y + g.hem_up + share * (g.edge_up - g.hem_up);
            // (Its rows by the texture: that begins a little below where the
            // band is made taller from.)
            let u = if share > 0.0 { BAND.0 + share * (BAND.1 - BAND.0) } else { self.uv[i][0].clamp(LOWER, BAND.0) };
            let part = if self.part(i) == Part::Cap { 0.0 } else { (u - LOWER) / (BAND.1 - LOWER) };
            let level = g.hem + part * (g.edge - g.hem);
            let to = loose + (level - loose) * g.level;
            let to = if to > y { limited(to, m.angle).max(y) } else { to };
            let there = self.at(m, to);
            // Farther away nothing is left of the thigh's own weights, or a bent
            // knee would pull on it.
            let kept = 1.0 - smooth(0.0, 0.05, (to - y).abs());
            let mut skin = there.clone();
            for (k, b) in skin.bones.iter_mut().enumerate() {
                *b += kept * (m.own.bones[k] - m.here.bones[k]);
            }
            for (k, n) in skin.normal.iter_mut().enumerate() {
                *n += m.own.normal[k] - m.here.normal[k];
            }
            // (An inner layer keeps its share of the way to the middle: the
            // ankle is half as thick as the thigh.)
            let loose = LOOSE.0 * ((to - y).abs() / 0.01).min(1.0) * (4.0 * share).min(1.0);
            let loose = if to < y && m.own.radius > 0.94 * m.here.radius { loose + self.bulge(m.side, m.angle, to) * ((y - to) / 0.05).min(1.0) } else { loose };
            skin.radius = m.own.radius * there.radius / m.here.radius.max(1e-3) + loose + self.pull(m, shape) - self.sink(m, shape);
            all.push((i, self.place(i, m.angle, to, skin.radius), skin, uv));
        }
        all
    }

    /// Vertex `i` at a height and a distance from the leg's middle.
    fn place(&self, i: usize, angle: f64, y: f64, radius: f64) -> [f64; 3] {
        let p = self.places[i];
        let (c, (s, k)) = (middle(y), angle.sin_cos());
        let across = (c[0] + radius * k).max(p[1].abs().min(BETWEEN));
        [y, side(p) * across, c[1] + radius * s]
    }

    /// The blob with its vertices so; `own` is the title's.
    pub fn made(&self, own: &[u8], shape: impl Into<Shape>) -> Vec<u8> {
        let shape = shape.into();
        let mut b = own.to_vec();
        if shape.own() {
            return b;
        }
        let base: [f32; 3] = std::array::from_fn(|k| (f64::from(self.base[k]) - GROWN[k][0]) as f32);
        let step: [f32; 3] = std::array::from_fn(|k| {
            let wide = f64::from(self.step[k]) * f64::from(MOST[k]) + GROWN[k][0] + GROWN[k][1];
            (wide / f64::from(MOST[k])) as f32
        });
        for k in 0..3 {
            b[0x60 + 4 * k..][..4].copy_from_slice(&base[k].to_le_bytes());
            b[0x70 + 4 * k..][..4].copy_from_slice(&step[k].to_le_bytes());
        }
        let mut places = self.places.clone();
        let g = goal(shape.fit);
        let hems = [0, 1].map(|side| self.hem(side, &g));
        let ease = if g.hem_up == 0.0 && !g.low { vec![0.0; places.len()] } else { self.ease(&hems) };
        let all = if g.low {
            self.down(shape, &g, &hems, &ease)
        } else {
            self.moving().iter().map(|m| (m, self.go(m, shape, ease[m.vertex]))).map(|(m, (p, skin))| (m.vertex, p, skin, self.uv[m.vertex])).collect()
        };
        // (Many repeats are more than the texture's places reach to: then all of
        // them are stored in coarser steps, at the most in half texels.)
        let far = all.iter().map(|a| a.3[1].abs()).fold(0.0, f64::max);
        let mut wide = self.wide;
        while wide < far {
            wide *= 2.0;
        }
        let stored = |uv: [f64; 2]| uv.map(|x| (x / wide * 32767.0).round() as i16 as u16);
        if wide != self.wide {
            b[0x7C..0x80].copy_from_slice(&(wide as f32).to_bits().to_le_bytes());
            for (i, uv) in self.uv.iter().enumerate() {
                let [u, v] = stored(*uv);
                b[self.parts.uv + 4 * i..][..4].copy_from_slice(&(u32::from(u) | u32::from(v) << 16).to_le_bytes());
            }
        }
        for (i, p, mut skin, uv) in all {
            if uv != self.uv[i] {
                let [u, v] = stored(uv);
                b[self.parts.uv + 4 * i..][..4].copy_from_slice(&(u32::from(u) | u32::from(v) << 16).to_le_bytes());
            }
            if p == places[i] && skin.bones == self.skins[i].bones {
                continue;
            }
            places[i] = p;
            skin.normal[1] *= side(p);
            let at = self.parts.normals + 4 * i;
            let was = word(&b, at).unwrap_or_default();
            b[at..at + 4].copy_from_slice(&(was & !0xF_FFFF | packed(skin.normal)).to_le_bytes());
            for (k, (bone, w)) in shared_out(&skin.bones, self.most).into_iter().enumerate() {
                b[self.parts.weights[k / 4] + 4 * i + k % 4] = w;
                b[self.parts.bones[k / 4] + 4 * i + k % 4] = bone;
            }
        }
        for (i, p) in places.iter().enumerate() {
            let [x, y, z]: [u32; 3] =
                std::array::from_fn(|k| ((p[k] - f64::from(base[k])) / f64::from(step[k])).round().clamp(0.0, f64::from(MOST[k])) as u32);
            let to = &mut b[self.at + i * self.stride..][..8];
            to[..4].copy_from_slice(&(x << 8 | y & 0xFF).to_le_bytes());
            to[4..].copy_from_slice(&(y >> 8 | z << 16).to_le_bytes());
        }
        b
    }
}

#[cfg(test)]
mod tests;
