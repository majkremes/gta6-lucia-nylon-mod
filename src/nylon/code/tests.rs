//! Our code run pixel by pixel, as the decoder reads it. The title's programs are
//! not here.

use std::collections::HashMap;

use super::super::{Look, Way, fishnet, linear, marks, scattered};
use super::*;

/// The marks that show the coverage itself.
fn watched(look: &Look) -> [u8; 16] {
    let mut m = marks(look, Way::default());
    m[MAGIC.len() + mark::FLAGS] += 1 << mark::DEBUG_BIT;
    m
}

/// The alpha of the combfix's mask, by level, over a lace of 60.
fn masks(look: &Look, watched: bool) -> Vec<Vec<u8>> {
    let maps = combfix::Maps::new(&combfix::Wanted { look: Some(*look), ..Default::default() });
    let mut levels: Vec<Vec<u8>> = (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect();
    if watched {
        let at = MAGIC.len() + mark::FLAGS;
        for i in 0..16 {
            levels[5][(at / 4 * 4 + i / 4) * 16 + at % 4 * 4 + i % 4] += 1 << mark::DEBUG_BIT;
        }
    }
    levels
}

/// The mean of the four texels around a place, between two levels.
fn sampled(levels: &[Vec<u8>], uv: [f32; 2], lod: f32) -> f32 {
    let of = |l: usize| {
        let (t, side) = (&levels[l], levels[l].len().isqrt());
        let [x, y] = uv.map(|c| (c - c.floor()) * side as f32 - 0.5);
        let texel = |x: f32, y: f32| f32::from(t[(y as i32).rem_euclid(side as i32) as usize * side + (x as i32).rem_euclid(side as i32) as usize]);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let row = |y: f32| texel(x0, y) * (1.0 - fx) + texel(x0 + 1.0, y) * fx;
        (row(y0) * (1.0 - fy) + row(y0 + 1.0) * fy) / 255.0
    };
    let lod = lod.clamp(0.0, levels.len() as f32 - 1.0);
    let (l, f) = (lod as usize, lod.fract());
    if f == 0.0 { of(l) } else { of(l) * (1.0 - f) + of(l + 1) * f }
}

/// The lines of code of ours that starts at dword 100 of a program of nops.
fn text(words: &[u32]) -> Vec<(usize, String)> {
    let words = [&[S_NOP; 100], words, &[0xBF81_0000]].concat();
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    decode(&bytes).unwrap().iter().skip(100).map(|i| (i.offset / 4, i.text(true))).collect()
}

fn a_shape() -> Shape {
    Shape {
        sample: (10, 2),
        compare: (20, 1),
        sample_words: vec![0xF080_0808, 0x0022_0400],
        threshold: HALF,
        value: 4,
        alpha: 4,
        uv: [0, 1],
        texture: 8,
        sampler: 4,
        position: 3,
        view_table: 40,
        view: 192,
        frame_table: 8,
        frame: 0x6E0,
        quad: 96,
        pair: 100,
        single: 102,
        vector: 20,
        exports: [Out { from: [5, 6, 7, 8], word: 0xF800_000F }, Out { from: [9, 10, 11, 12], word: 0xF800_002F }],
        done: Some(Done { at: 60, words: vec![S_NOP], normal: [13, 14, 15] }),
        smoothness: Some(Out { from: [16, 17, 18, 19], word: 0xF800_001F }),
    }
}

/// One pixel, for our code as the translator's decoder reads it.
struct Lane {
    v: [f32; 256],
    exec: bool,
    masks: HashMap<String, bool>,
    scalar: f32,
    /// What the attributes 1 and 3 are, the view's rows by byte offset, the
    /// frame's number.
    normal: [f32; 3],
    position: [f32; 3],
    rows: [[f32; 4]; 3],
    frame: u32,
    /// The alpha of the mask's levels, and the level the title's sample takes.
    levels: Vec<Vec<u8>>,
    lod: f32,
    exported: Vec<f32>,
    /// The mesh's normal in the quad's lane beside and in the one below.
    beside: [[f32; 3]; 2],
}

impl Lane {
    fn read(&self, s: &str) -> f32 {
        let s = s.trim();
        if let Some(x) = s.strip_prefix("abs(") {
            return self.read(x.trim_end_matches(')')).abs();
        }
        if let Some(x) = s.strip_prefix("-v") {
            return -self.read(&format!("v{x}"));
        }
        if let Some(x) = s.strip_prefix("lit(0x") {
            return f32::from_bits(u32::from_str_radix(x.trim_end_matches(')'), 16).unwrap());
        }
        match s.strip_prefix('v') {
            Some(n) => self.v[n.parse::<usize>().unwrap()],
            None if s.contains('.') => s.parse().unwrap(),
            None if s.starts_with('s') => self.scalar,
            None => f32::from_bits(s.parse().unwrap()),
        }
    }

    fn step(&mut self, line: &str) {
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        let clamp = rest.ends_with(" clamp");
        let o: Vec<&str> = rest.trim_end_matches(" clamp").split(", ").collect();
        let a = |i: usize| self.read(o[i]);
        let bits = |i: usize| a(i).to_bits();
        let x = match name {
            _ if name.starts_with("s_cbranch") => return,
            "s_waitcnt" | "s_nop" | "s_endpgm" | "s_branch" => return,
            "s_load_dwordx4" => {
                let table = if o[2] == "0x0006e0" { "s[8:9]" } else { "s[40:41]" };
                assert_eq!((o[0], o[1]), ("s[96:99]", table));
                self.masks.insert("frame".into(), table == "s[8:9]");
                return;
            }
            "s_buffer_load_dword" => {
                let at = usize::from_str_radix(o[2].trim_start_matches("0x"), 16).unwrap();
                self.scalar = if self.masks["frame"] {
                    assert_eq!(at, 0x5F0);
                    f32::from_bits(self.frame)
                } else {
                    let row = VIEW_ROWS.iter().position(|r| (0..16).contains(&(at as i64 - i64::from(*r)))).unwrap();
                    self.rows[row][(at - VIEW_ROWS[row] as usize) / 4]
                };
                return;
            }
            "s_mov_b64" => {
                match o[0] {
                    "exec" => self.exec = self.masks[o[1]],
                    to => drop(self.masks.insert(to.into(), self.exec)),
                }
                return;
            }
            "v_cmpx_lt_f32" => {
                self.exec &= a(1) < a(2);
                return;
            }
            "v_cmpx_gt_f32" => {
                self.exec &= a(1) > a(2);
                return;
            }
            "v_cmp_gt_f32" | "v_cmp_lt_f32" | "v_cmp_lg_f32" => {
                let is = match name {
                    "v_cmp_gt_f32" => a(1) > a(2),
                    "v_cmp_lt_f32" => a(1) < a(2),
                    _ => a(1) != a(2),
                };
                self.masks.insert(o[0].into(), is && self.exec);
                return;
            }
            "exp" => {
                self.exported = (1..5).map(a).collect();
                return;
            }
            // (The title's own sample: `alpha` is there already.)
            "image_sample" => return,
            "image_sample_l" => {
                let at = o[1].trim_start_matches("v[").split(':').next().unwrap().parse::<usize>().unwrap();
                let [x, y, level] = [0, 1, 2].map(|i| self.v[at + i]);
                let l = &self.levels[(level as usize).min(self.levels.len() - 1)];
                let side = l.len().isqrt();
                let at = |c: f32| ((c - c.floor()) * side as f32) as usize;
                f32::from(l[at(y) * side + at(x)]) / 255.0
            }
            "image_load_mip" => {
                let at = o[1].trim_start_matches("v[").split(':').next().unwrap().parse::<usize>().unwrap();
                let [x, y, level] = [0, 1, 2].map(|i| self.v[at + i].to_bits() as usize);
                let texel = |l: &Vec<u8>| l.get(y * l.len().isqrt() + x).copied();
                f32::from(self.levels.get(level).and_then(texel).unwrap_or(0)) / 255.0
            }
            "image_get_resinfo" => f32::from_bits(self.levels.len() as u32),
            "image_get_lod" => self.lod,
            "v_interp_p1_f32" => return,
            "v_interp_p2_f32" => {
                let (attr, channel) = o[2].split_once('.').unwrap();
                let of = if attr == "attr1" { &self.normal } else { &self.position };
                of["xyz".find(channel).unwrap()]
            }
            "v_mov_b32" => a(1),
            "v_cvt_f32_u32" => bits(1) as f32,
            "v_cvt_u32_f32" => f32::from_bits(a(1) as u32),
            "v_fract_f32" => a(1) - a(1).floor(),
            "v_floor_f32" => a(1).floor(),
            "v_exp_f32" => a(1).exp2(),
            "v_log_f32" => a(1).log2(),
            "v_rsq_f32" => a(1).sqrt().recip(),
            "v_sqrt_f32" => a(1).sqrt(),
            "v_rcp_f32" => a(1).recip(),
            "v_add_f32" => a(1) + a(2),
            "v_sub_f32" if rest.contains("quad_perm") => {
                assert!(rest.ends_with("bound_ctrl:1 fi:1"));
                let which = ["quad_perm:[1,0,3,2]", "quad_perm:[2,3,0,1]"].iter().position(|p| rest.contains(p)).unwrap();
                let first = Regs::of(&a_shape()).normal[0] as usize;
                self.beside[which][o[1][1..].parse::<usize>().unwrap() - first] - self.read(o[2].split(' ').next().unwrap())
            }
            "v_sub_f32" => a(1) - a(2),
            "v_mul_f32" => a(1) * a(2),
            "v_max_f32" => a(1).max(a(2)),
            "v_min_f32" => a(1).min(a(2)),
            "v_and_b32" => f32::from_bits(bits(1) & bits(2)),
            // (As the card does it: the low five bits count.)
            "v_lshrrev_b32" => f32::from_bits(bits(2).wrapping_shr(bits(1))),
            "v_add_nc_u32" => f32::from_bits(bits(1).wrapping_add(bits(2))),
            "v_fmac_f32" => a(1).mul_add(a(2), a(0)),
            "v_fma_f32" => a(1).mul_add(a(2), a(3)),
            "v_cndmask_b32" => {
                if self.masks[*o.get(3).unwrap_or(&"vcc")] {
                    a(2)
                } else {
                    a(1)
                }
            }
            _ => panic!("{line}"),
        };
        if self.exec {
            let to: usize = o[0][1..].split(':').next().unwrap().parse().unwrap();
            self.v[to] = if clamp { x.clamp(0.0, 1.0) } else { x };
        }
    }

    /// Runs `words`; the title's branches back are not followed.
    fn run(&mut self, words: &[u32]) {
        for (_, line) in text(words) {
            self.step(&line);
        }
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// A camera at `eye` that looks along `forward`, and what it sees at `at`
/// with the normal `normal`.
fn lane(last: [u8; 16], mask: u8, eye: [f32; 3], at: [f32; 3], normal: [f32; 3], pixel: [f32; 2], frame: u32) -> Lane {
    let (right, up, forward) = ([0.8, 0.6, 0.0], [-0.36, 0.48, 0.8], [0.48, -0.64, 0.6]);
    let row = |of: [f32; 3], scale: f32| [of[0] * scale, of[1] * scale, of[2] * scale, -dot(of, eye) * scale];
    let mut l = Lane {
        v: [0.25; 256],
        exec: true,
        masks: HashMap::new(),
        scalar: 0.0,
        normal,
        position: at,
        rows: [row(right, 1.3), row(up, 2.1), row(forward, 1.0)],
        frame,
        // (Streamed: the coarsest three levels.)
        levels: vec![vec![mark::BODY; 256], vec![mark::BODY; 64], last.to_vec()],
        lod: 0.0,
        exported: Vec::new(),
        beside: [normal; 2],
    };
    l.v[2] = pixel[0];
    l.v[3] = pixel[1];
    l.v[4] = f32::from(mask) / 255.0;
    for i in 5..13 {
        l.v[i] = i as f32 / 100.0;
    }
    l
}

/// What the pixel's coverage should be.
fn wanted(look: &Look, mask: u8, eye: [f32; 3], at: [f32; 3], normal: [f32; 3]) -> f32 {
    let view = [0, 1, 2].map(|i| eye[i] - at[i]);
    let facing = (dot(view, normal) / (dot(view, view) * dot(normal, normal)).sqrt()).abs();
    let cover = look.centre + (look.edge - look.centre) * (1.0 - facing).powf(look.power);
    if mask == mark::BODY { cover } else { cover.max(look.toe) }
}

const EYE: [f32; 3] = [-1204.0, 733.0, 41.5];

#[test]
fn the_coverage_goes_by_the_angle() {
    let s = a_shape();
    let (cover, discard) = (cover(&s, 100), discard(&s, 100));
    let look = Look { centre: 0.3, edge: 0.9, power: 2.5, toe: 0.8, colour: [0x40, 0x81, 0xC3], ..Look::default() };
    let at = [EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4];
    for mask in [mark::BODY, mark::TOE] {
        for turn in 0..12 {
            let (sin, cos) = (turn as f32 * 0.5).sin_cos();
            let normal = [1.4 * cos, 1.4 * sin, 0.3];
            let want = wanted(&look, mask, EYE, at, normal);
            // The view of the coverage shows it whole.
            let mut l = lane(watched(&look), mask, EYE, at, normal, [100.5, 200.5], 7);
            l.run(&cover);
            assert_eq!((l.v[20], l.v[25]), (1.0, 0.0));
            assert!((l.v[22] - want).abs() < 0.01, "{} for {want}", l.v[22]);
            l.run(&discard);
            assert!(!l.exec, "kept");

            // Over many pixels and frames that share stays, in its colour.
            let mut kept = 0;
            for i in 0..400u32 {
                let pixel = [(i % 20) as f32 + 900.5, (i / 20) as f32 + 500.5];
                let mut l = lane(marks(&look, Way::default()), mask, EYE, at, normal, pixel, i * 7 % 64);
                l.run(&cover);
                for (c, want) in [22, 23, 24].into_iter().zip(look.colour) {
                    assert!((l.v[c] - linear(want)).abs() < 0.004);
                }
                l.run(&discard);
                kept += u32::from(!l.exec);
            }
            assert!((kept as f32 / 400.0 - want).abs() < 0.06, "{kept} of 400 for {want}");
        }
    }
}

#[test]
fn a_mask_of_the_titles_changes_nothing() {
    let s = a_shape();
    let mut near = marks(&Look::default(), Way::default());
    near[1] += 1;
    for last in [[0; 16], [255; 16], [128; 16], near] {
        for (mask, goes) in [(60, true), (200, false)] {
            let before = lane(last, mask, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [3.5, 4.5], 9);
            let mut l = lane(last, mask, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [3.5, 4.5], 9);
            l.run(&cover(&s, 100));
            assert!(l.exec);
            for which in 0..2 {
                l.run(&export(&s, which));
                assert_eq!(l.exported, before.v[s.exports[which].from[0] as usize..][..4]);
            }
            l.run(&discard(&s, 100));
            assert_eq!(l.v[..20], before.v[..20]);
            assert_eq!(l.exec, goes);
        }
    }
}

/// The combfix's marks count on its leg alone, whatever levels there are.
#[test]
fn the_combfix_is_a_nylon_up_to_its_lace() {
    let s = a_shape();
    let look = Look { centre: 0.3, edge: 0.9, toe: 1.0, colour: [0x40, 0x81, 0xC3], ..Look::default() };
    let levels = masks(&look, true);
    let (at, normal) = ([EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4], [0.7, -1.2, 0.3]);
    let on = |first: usize, u: f32, lod: f32, alpha: u8| {
        let mut l = lane([0; 16], alpha, EYE, at, normal, [100.5, 200.5], 7);
        (l.levels, l.lod, l.v[0], l.v[1]) = (levels[first..].to_vec(), lod, u, 0.4);
        l.run(&cover(&s, 100));
        assert!(l.exec);
        l
    };
    for first in 0..=5 {
        for u in [0.01, 0.5, 0.717, 3.2, -0.6] {
            let l = on(first, u, 0.0, mark::BODY);
            assert_eq!(l.v[20], 1.0, "level {first} on, u {u}");
            let want = wanted(&look, mark::BODY, EYE, at, normal);
            assert!((l.v[22] - want).abs() < 0.01, "{} for {want}", l.v[22]);
        }
        for u in [0.7195, 0.9, 1.72, -0.1] {
            let l = on(first, u, 0.0, 60);
            assert_eq!(l.v[20], 0.0, "level {first} on, u {u}");
            // (With the marks as the finest level there is no lace to see:
            // whole cloth.)
            assert!(if first < 5 { l.v[4] == 60.0 / 255.0 } else { l.v[4] > 0.5 }, "level {first} on, u {u}: {}", l.v[4]);
        }
    }
    // Where the title's sample took the marks, the level before counts.
    let l = on(0, 0.9, 4.6, 201);
    assert_eq!(l.v[4], f32::from(levels[4][12 * 32 + 28]) / 255.0);
    assert_eq!(on(0, 0.9, 3.9, 201).v[4], 201.0 / 255.0);
    let l = on(0, 0.3, 6.0, 201);
    assert_eq!((l.v[20], l.v[4]), (1.0, f32::from(mark::BODY) / 255.0));
    // The note alone is not enough.
    let mut l = lane([combfix::NOTE; 16], 60, EYE, at, normal, [3.5, 4.5], 9);
    l.run(&cover(&s, 100));
    assert_eq!((l.v[20], l.v[4]), (0.0, 60.0 / 255.0));
}

#[test]
fn a_nylon_exports_its_colour_and_sparkles() {
    let s = a_shape();
    let look = Look { glitter: 0.8, twinkle: 0.0, ..Look::default() };
    for (mask, sparkle) in [(mark::BODY, 0.0f32), (mark::SPECK, 0.8)] {
        let mut l = lane(marks(&look, Way::default()), mask, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [3.5, 4.5], 9);
        l.run(&cover(&s, 100));
        l.run(&export(&s, 0));
        assert!((l.exported[0] - linear(0x0B)).abs() < 0.001 && l.exported[3] == 0.08, "{:?}", l.exported);
        l.run(&export(&s, 1));
        assert!((l.exported[0] - sparkle.sqrt().max(0.09)).abs() < 0.01 && l.exported[3] == 0.12, "{:?}", l.exported);
    }
}

/// From the finest level to a coarse one a leg's pixels export sparkles, one
/// phase to a sparkle, and the fishnet's cells stay as they are.
#[test]
fn the_combfix_sparkles_at_every_level() {
    let s = a_shape();
    let look = Look { glitter: 1.0, density: 600.0, twinkle: 0.8, ..Look::default() };
    let levels = masks(&look, false);
    let (at, normal) = ([EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4], [0.7, -1.2, 0.3]);
    let (code, out) = (cover(&s, 100), export(&s, 1));
    let shown = |uv: [f32; 2], lod: f32| {
        let mut l = lane([0; 16], 0, EYE, at, normal, [100.5, 200.5], 7);
        (l.levels, l.lod, l.v[0], l.v[1]) = (levels.clone(), lod, uv[0], uv[1]);
        l.v[4] = sampled(&levels, uv, lod);
        l.run(&code);
        assert_eq!(l.v[20], 1.0);
        l.run(&out);
        l.exported[0]
    };
    for lod in [-0.7, 0.0, 0.5, 1.0, 1.6, 2.0, 2.5, 3.0, 3.6] {
        let n = 24;
        let bright = (0..n * n).filter(|i| shown([(i % n) as f32 * 0.0291 + 0.003, (i / n) as f32 * 0.0407 + 0.002], lod) > 0.4);
        let share = bright.count() as f32 / (n * n) as f32;
        println!("level {lod}: {share:.3} of the pixels sparkle");
        // (15% of the cloth is sparkle; some are dark at this angle.)
        assert!(share > 0.08, "level {lod}: {share}");
    }
    // One texel of a coarse level is one cell.
    for lod in [1usize, 2, 3] {
        let side = 512 >> lod;
        let speck = (0..side * side).find(|i| i % side < 300 >> lod && levels[lod][*i] == mark::SPECK).unwrap();
        let near = |d: f32| shown([((speck % side) as f32 + d) / side as f32, ((speck / side) as f32 + d) / side as f32], lod as f32);
        assert!((near(0.45) - near(0.55)).abs() < 0.02, "level {lod}: {} {}", near(0.45), near(0.55));
    }
}

/// With `leg_follows_lace` the thread is there as before, in the colour the
/// title gives it.
#[test]
fn a_leg_that_follows_keeps_the_titles_colour() {
    let s = a_shape();
    let look = Look { glitter: 0.8, twinkle: 0.0, ..Look::default() };
    let mut follow = marks(&look, Way::default());
    follow[MAGIC.len() + mark::FLAGS] += 1 << mark::FOLLOW_BIT;
    for mask in [mark::BODY, mark::SPECK] {
        for frame in 0..8 {
            let run = |last| {
                let mut l = lane(last, mask, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [3.5, 4.5], frame);
                l.run(&cover(&s, 100));
                let gate = l.v[20];
                // (In the program's order.)
                l.run(&discard(&s, 100));
                let kept = !l.exec;
                l.exec = true;
                let out = [0, 1].map(|which| {
                    l.run(&export(&s, which));
                    l.exported.clone()
                });
                (gate, kept, out)
            };
            let (plain, own) = (run(marks(&look, Way::default())), run(follow));
            assert_eq!((plain.0, own.0), (1.0, -1.0));
            assert_eq!(plain.1, own.1, "the same pixels stay");
            assert_eq!(own.2[0], [0.05, 0.06, 0.07, 0.08], "the title's colour");
            assert_ne!(plain.2[0], own.2[0]);
            assert_eq!(plain.2[1], own.2[1], "the same sparkles");
        }
    }
}

/// A chosen lace colour: on the lace alone, as light as its thread is there,
/// at every level; a light one comes out light. The leg is as without it.
#[test]
fn the_lace_takes_a_colour_and_the_leg_does_not() {
    let s = a_shape();
    let (code, out, goes) = (cover(&s, 100), [export(&s, 0), export(&s, 1)], discard(&s, 100));
    let look = Look { glitter: 0.8, density: 300.0, colour: [0x40, 0x81, 0xC3], ..Look::default() };
    let (at, normal) = ([EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4], [0.7, -1.2, 0.3]);
    let made = |look: Option<Look>, lace| {
        let maps = combfix::Maps::new(&combfix::Wanted { look, lace, ..Default::default() });
        (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect::<Vec<_>>()
    };
    let run = |levels: &[Vec<u8>], uv: [f32; 2], lod: f32, alpha: f32| {
        let mut l = lane([0; 16], 0, EYE, at, normal, [100.5, 200.5], 7);
        (l.levels, l.lod, l.v[0], l.v[1], l.v[4]) = (levels.to_vec(), lod, uv[0], uv[1], alpha);
        // (The lane's green is its alpha: the thread's light here.)
        l.run(&code);
        let taken = l.v[4];
        l.run(&goes);
        let gone = l.exec;
        l.exec = true;
        let shown = out.each_ref().map(|o| {
            l.run(o);
            l.exported.clone()
        });
        (taken, gone, shown)
    };
    for colour in [[0xEC, 0xEA, 0xE6], [0xB9, 0x83, 0x63], [0, 0, 0], [0x5A, 0x10, 0x25]] {
        let (own, ours) = (made(Some(look), None), made(Some(look), Some(colour)));
        let plain = made(None, Some(colour));
        for first in 0..5 {
            for i in 0..60 {
                let uv = [(i as f32 * 0.618).fract() * 0.719, (i as f32 * 0.414).fract()];
                let lod = (i % 4) as f32 * 0.7;
                let on = |levels: &[Vec<u8>]| run(&levels[first..], uv, lod, sampled(&levels[first..], uv, lod));
                assert_eq!(on(&own), on(&ours), "the leg, level {first} on, {uv:?}");
            }
            for (u, alpha) in [(0.7215, 0.9), (0.9, 0.9), (0.9, 0.2), (1.72, 0.9), (-0.1, 0.4)] {
                let uv = [u, 0.4];
                let title = run(&own[first..], uv, 0.0, alpha);
                assert_eq!(title.2[0], [0.05, 0.06, 0.07, 0.08], "the title's own colour");
                for levels in [&ours, &plain] {
                    let l = run(&levels[first..], uv, 0.0, alpha);
                    assert_eq!((l.0, l.1, &l.2[1]), (title.0, title.1, &title.2[1]), "holes and gloss stay");
                    // (The lace of the tests has 60 where the thread's light is read.)
                    let light = 60.0 / f32::from(mark::LACE_GREEN);
                    for c in 0..3 {
                        let want = (linear(colour[c]) * light).min(1.0);
                        assert!((l.2[0][c] - want).abs() < 0.004, "{colour:?} {c}: {} for {want}", l.2[0][c]);
                    }
                    assert_eq!(l.2[0][3], 0.08);
                }
            }
            // The game's own leg: nothing of ours.
            for u in [0.01, 0.5, 0.717] {
                for alpha in [0.1, 0.45, 0.9] {
                    let l = run(&plain[first..], [u, 0.4], 0.0, alpha);
                    assert_eq!((l.0, l.1), (alpha, alpha < 0.5));
                    assert_eq!(l.2[0], [0.05, 0.06, 0.07, 0.08]);
                    assert_eq!(l.2[1], [0.09, 0.10, 0.11, 0.12]);
                }
            }
        }
    }
}

#[test]
fn what_is_no_ped_program_is_left() {
    for bytes in [&b""[..], &[0; 256], b"DXBC PS_Sky_Wrapped", b"DeferredPedTextured_AlphaClip"] {
        assert!(super::super::patched(bytes).is_none());
    }
    // Named as one, but no container.
    assert_eq!(super::super::patched(b"\0PS_DeferredPedTextured_AlphaClip_1_Wrapped"), Some(Err("not a container")));
}

mod foot;

/// What 1.4.2's code gave for these inputs (this very test, run on its source),
/// and its textures: without smoothing nothing may be another.
#[test]
fn without_smoothing_all_is_as_in_1_4_2() {
    let s = a_shape();
    let (code, goes, outs) = (cover(&s, 100), discard(&s, 100), [export(&s, 0), export(&s, 1)]);
    let shipped = crate::settings::parse(crate::settings::SHIPPED).0.profiles;
    let mut all = blake3::Hasher::new();
    let mut textures = blake3::Hasher::new();
    let mut n = 0;
    for (name, look) in &shipped {
        let Some(look) = look.as_ref().filter(|l| l.film == 0.0) else { continue };
        for steps in [1u8, 8, 64] {
            for coverage in [false, true] {
                let way = Way { steps, coverage, ..Way::default() };
                let mut net = fishnet::mask(look, way);
                net.iter().for_each(|l| { textures.update(l); });
                let own = net.split_off(5);
                let wanted = combfix::Wanted { look: Some(*look), way, lace: (steps == 8).then_some([0xe0, 0x11, 0x11]), follow: coverage, ..Default::default() };
                let maps = combfix::Maps::new(&wanted);
                let legs: Vec<Vec<u8>> = (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect();
                legs.iter().for_each(|l| { textures.update(l); });
                for level in 0..5u32 {
                    let blank = [&[64][..], &[0; 15]].concat().repeat((64usize >> level).pow(2));
                    textures.update(&maps.level(combfix::Map::Sheen, level, &blank).unwrap());
                }
                for (which, levels) in [own, legs].into_iter().enumerate() {
                    for i in 0..30u32 {
                        let r = |k: u32| scattered(u64::from(i * 16 + k)) as f32 / u64::MAX as f32;
                        let at = [EYE[0] + 1.0 + r(0), EYE[1] - 2.0 * r(1), EYE[2] + 1.4];
                        let normal = [r(2) - 0.5, r(3) - 0.5, 0.3];
                        let alpha = [mark::BODY, mark::TOE, mark::SPECK, 60, 236][i as usize % 5];
                        let mut l = lane([0; 16], alpha, EYE, at, normal, [(r(4) * 3840.0).floor() + 0.5, (r(5) * 2160.0).floor() + 0.5], i * 977);
                        (l.levels, l.lod, l.v[0], l.v[1]) = (levels.clone(), r(6) * 5.0, r(7) * 1.4, r(8));
                        l.run(&code);
                        let mut out: Vec<f32> = l.v[20..26].to_vec();
                        out.push(l.v[4]);
                        l.run(&goes);
                        out.push(f32::from(u8::from(l.exec)));
                        l.exec = true;
                        for o in &outs {
                            l.run(o);
                            out.extend(&l.exported);
                        }
                        out.iter().for_each(|v| { all.update(&v.to_bits().to_le_bytes()); });
                        n += 1;
                        assert!(out.iter().any(|v| *v != 0.0), "{name} {which}");
                    }
                }
            }
        }
    }
    let of = |h: blake3::Hasher| h.finalize().to_hex()[..16].to_string();
    assert_eq!((n, of(all).as_str(), of(textures).as_str()), (2880, "282be4ae88f0d395", "ffe7398f6bf67a1e"));
}

/// The smooth pattern, as the picture of it in `preview-smoothing` has it too.
fn smooth_noise([x, y]: [f32; 2], frame: u32, fill: f32) -> f32 {
    let fract = |v: f32| v - v.floor();
    let [a, b, c] = if fill > 0.75 { [0.919_21, 0.318_44, 0.264_77] } else { [0.671_043_6, 0.549_700_5, 0.819_172_5] };
    fract(a * x + b * y + c * ((frame + 9) & 63) as f32)
}

/// Smoothing keeps what cloth and holes come to together: the cover it says,
/// and the colour of both (blended as the upscaler does), whatever the fill, on either garment, at the leg
/// and at the reinforced toe, however many levels the card has.
#[test]
fn smoothing_keeps_the_mean_colour() {
    let s = a_shape();
    let [code, goes] = [cover(&s, 100), discard(&s, 100)].map(|c| text(&c));
    let at = [EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4];
    let skin = crate::smoothing::SKIN;
    let mut worst = (0.0f32, 0.0f32);
    for (fill, look) in [0.0, 0.4, 0.93, 1.0].into_iter().flat_map(|f| {
        [("den20", f), ("den40", f), ("den80", f), ("satin", f)].map(|(n, f)| (f, crate::settings::parse(crate::settings::SHIPPED).0.profile(n).unwrap().unwrap()))
    }) {
        let blend = if fill == 0.4 { 1.0 } else { crate::smoothing::BLEND };
        let less = (100.0 / blend).round() / 100.0;
        let smooth = super::super::Smooth { fill, skin, blend };
        let way = Way { smooth: Some(smooth), ..Way::default() };
        let net = fishnet::mask(&look, way);
        let maps = combfix::Maps::new(&combfix::Wanted { look: Some(look), way, lace: Some([0xe0, 0x11, 0x11]), ..Default::default() });
        let legs: Vec<Vec<u8>> = (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect();
        for (levels, mask, first) in [(&net, mark::BODY, 0), (&net, mark::TOE, 0), (&net, mark::BODY, 5), (&legs, mark::BODY, 0), (&legs, mark::BODY, 4)] {
            for turn in 0..3 {
                let (sin, cos) = (turn as f32 * 0.7).sin_cos();
                let normal = [1.4 * cos, 1.4 * sin, 0.3];
                let old = wanted(&look, mask, EYE, at, normal);
                let new = old + fill * (1.0 - old);
                let (mut kept, mut ink) = (0, [0.0; 3]);
                const N: u32 = 512;
                let mut l = lane([0; 16], mask, EYE, at, normal, [0.0; 2], 0);
                l.levels = levels[first..].to_vec();
                let fresh = l.v;
                for i in 0..N {
                    let (pixel, frame) = ([(i % 16) as f32 + 900.5, (i / 16 % 16) as f32 + 500.5], i / 256 + 60);
                    (l.v, l.exec, l.frame) = (fresh, true, frame);
                    (l.v[0], l.v[1], l.v[2], l.v[3]) = (0.3, 0.4, pixel[0], pixel[1]);
                    code.iter().for_each(|(_, line)| l.step(line));
                    assert_eq!(l.v[20], 1.0);
                    ink = [l.v[22], l.v[23], l.v[24]];
                    goes.iter().for_each(|(_, line)| l.step(line));
                    let noise = smooth_noise(pixel, frame, fill);
                    assert!((new - noise).abs() < 0.012 || l.exec == (noise >= new), "{pixel:?} {frame}: {noise} for {new}");
                    kept += u32::from(!l.exec);
                }
                assert!(fill < 1.0 || kept == N, "{} holes are left", N - kept);
                let share = kept as f32 / N as f32;
                worst.0 = worst.0.max((share - new).abs());
                for c in 0..3 {
                    let (thread, bare) = (linear(look.colour[c]).max(1e-6).powf(less), linear(skin[c]).powf(less));
                    let (is, was) = (share * ink[c].powf(less) + (1.0 - share) * bare, old * thread + (1.0 - old) * bare);
                    worst.1 = worst.1.max((is - was).abs() / bare);
                }
            }
        }
    }
    println!("the cover is off by {:.4}, the colour by {:.4} of the skin's, at most", worst.0, worst.1);
    assert!(worst.0 < 0.015 && worst.1 < 0.02, "{worst:?}");
}

/// With all holes filled not one is left on the leg, at any level, cover and
/// angle; the lace, what is cut off above it and what a pattern leaves open
/// are as without smoothing.
#[test]
fn a_full_fill_closes_the_cloth_and_nothing_else() {
    let s = a_shape();
    let (code, goes) = (cover(&s, 100), discard(&s, 100));
    let at = [EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4];
    let smooth = |fill| Way { smooth: Some(super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
    let gone = |levels: &[Vec<u8>], uv: [f32; 2], normal, pixel, frame| {
        let mut l = lane([0; 16], 0, EYE, at, normal, pixel, frame);
        (l.levels, l.v[0], l.v[1]) = (levels.to_vec(), uv[0], uv[1]);
        l.v[4] = sampled(levels, uv, 0.0);
        l.run(&code);
        l.run(&goes);
        l.exec
    };
    let (mut open, mut some) = (0, 0);
    for cut in [None, Some(crate::nylon::band::Cut { top: 440, arches: false }), Some(crate::nylon::band::Cut { top: 440, arches: true })] {
        for (centre, edge) in [(0.0, 0.3), (0.3, 0.5), (0.9, 0.62), (0.97, 0.99)] {
            let look = Look { centre, edge, toe: 0.7, ..Look::default() };
            let made = |way| {
                let maps = combfix::Maps::new(&combfix::Wanted { look: Some(look), way, cut, ..Default::default() });
                (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect::<Vec<_>>()
            };
            let [off, part, full] = [made(Way::default()), made(smooth(0.93)), made(smooth(1.0))];
            for i in 0..240u32 {
                let r = |n: u32| ((i * 7 + n) as f32 * 0.618_034).fract();
                let first = (i % 4) as usize;
                let (normal, pixel, frame) = ([r(1) - 0.5, r(2) - 0.5, r(3)], [(i * 37 % 1920) as f32 + 0.5, (i * 61 % 1080) as f32 + 0.5], i);
                let leg = [r(4) * 0.717, r(5)];
                assert!(!gone(&full[first..], leg, normal, pixel, frame), "a hole at {leg:?}");
                some += u32::from(gone(&part[first..], leg, normal, pixel, frame));
                let lace = [0.7215 + r(4) * 0.277, r(5)];
                let was = gone(&off[first..], lace, normal, pixel, frame);
                assert_eq!(gone(&full[first..], lace, normal, pixel, frame), was, "the lace at {lace:?}");
                // (Above the cut nothing is there; the arches dip below it.)
                if cut.is_some() && lace[0] > 0.9 && first == 0 {
                    assert!(was, "{lace:?} is cut off");
                    open += 1;
                }
            }
        }
    }
    assert!(open > 40 && some > 40, "{open} {some}");
}

/// As much sparkle on the whole, and a leg in the title's own colour keeps it.
#[test]
fn smoothing_keeps_the_sparkles_and_the_titles_colour() {
    let s = a_shape();
    let look = Look { glitter: 0.6, twinkle: 0.0, ..Look::default() };
    let shown = |fill: Option<f32>, mask: u8, follow: bool| {
        let way = Way { smooth: fill.map(|fill| super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
        let mut levels = fishnet::mask(&look, way);
        levels[7][MAGIC.len() + mark::FLAGS] += u8::from(follow) << mark::FOLLOW_BIT;
        let mut l = lane([0; 16], mask, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [3.5, 4.5], 9);
        l.levels = levels;
        l.run(&cover(&s, 100));
        l
    };
    let old = wanted(&look, mark::BODY, EYE, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0]).max(0.6);
    let (was, is) = (shown(None, mark::SPECK, false), shown(Some(0.5), mark::SPECK, false));
    let old = if (was.v[25].powi(2) - 0.6).abs() < 0.01 { old.max(look.toe) } else { panic!("{}", was.v[25]) };
    let new = old + 0.5 * (1.0 - old);
    assert!((is.v[25].powi(2) * new - was.v[25].powi(2) * old).abs() < 0.01, "{} {}", is.v[25], was.v[25]);
    let mut l = shown(Some(0.0), mark::BODY, true);
    assert_eq!(l.v[20], -1.0);
    l.run(&export(&s, 0));
    assert_eq!(l.exported, [0.05, 0.06, 0.07, 0.08], "the title's colour");
}

/// One that is to stand still does, and the others go through 64 turns.
#[test]
fn the_smooth_pattern_takes_its_turns() {
    let smooth = Some(super::super::Smooth { fill: 0.5, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND });
    let turns = |steps| marks(&Look::default(), Way { steps, smooth, ..Way::default() })[MAGIC.len() + mark::VARIANTS] - 128;
    assert_eq!((turns(1), turns(8), turns(64)), (64, 127, 127));
}

/// What 1.5.0 gave for these inputs (this very test, run on its source), with
/// each way of smoothing and each kind of lace: without a wet film nothing may be
/// another.
#[test]
fn without_a_film_all_is_as_in_1_5_0() {
    let s = a_shape();
    let (code, goes, outs) = (text(&cover(&s, 100)), text(&discard(&s, 100)), [text(&export(&s, 0)), text(&export(&s, 1))]);
    let shipped = crate::settings::parse(crate::settings::SHIPPED).0.profiles;
    let (alpha, relief) = (include_bytes!("../../../lace/Plain satin.dds"), include_bytes!("../../../lace/Plain satin.height.dds"));
    let satin = super::super::band::Pattern::parse(alpha).unwrap().raised(relief).unwrap();
    let laces = [None, Some(satin.clone()), Some(satin.smooth())];
    let (mut all, mut textures, mut n) = (blake3::Hasher::new(), blake3::Hasher::new(), 0);
    for (name, look) in &shipped {
        let Some(look) = look.as_ref().filter(|_| name != "oil_wet_look") else { continue };
        for (k, fill) in [None, Some(0.0), Some(0.4), Some(0.93), Some(1.0)].into_iter().enumerate() {
            // (At full Shine as well.)
            let look = &if k % 2 == 1 { Look { sheen: 1.0, ..*look } } else { *look };
            let way = Way { smooth: fill.map(|fill| super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
            let mut net = fishnet::mask(look, way);
            net.iter().chain(&fishnet::sheen(look, way)).chain(&fishnet::normal()).for_each(|l| { textures.update(l); });
            let own = net.split_off(5);
            let wanted = combfix::Wanted { look: Some(*look), way, lace: (k % 2 == 0).then_some([0xe0, 0x11, 0x11]), pattern: laces[k % 3].clone(), relief: 1.0, ..Default::default() };
            let maps = combfix::Maps::new(&wanted);
            let legs: Vec<Vec<u8>> = (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect();
            legs.iter().for_each(|l| { textures.update(l); });
            for level in 0..5u32 {
                let blank = [&[64][..], &[0; 15]].concat().repeat((64usize >> level).pow(2));
                textures.update(&maps.level(combfix::Map::Sheen, level, &blank).unwrap());
                let blank = [&[64][..], &[0; 15]].concat().repeat((128usize >> level).pow(2));
                textures.update(&maps.level(combfix::Map::Normal, level, &blank).unwrap_or_default());
            }
            for (which, levels) in [own, legs].into_iter().enumerate() {
                for i in 0..40u32 {
                    let r = |k: u32| scattered(u64::from(i * 16 + k)) as f32 / u64::MAX as f32;
                    let at = [EYE[0] + 1.0 + r(0), EYE[1] - 2.0 * r(1), EYE[2] + 1.4];
                    let normal = [r(2) - 0.5, r(3) - 0.5, 0.3];
                    let alpha = [mark::BODY, mark::TOE, mark::SPECK, 60, 236][i as usize % 5];
                    let mut l = lane([0; 16], alpha, EYE, at, normal, [(r(4) * 1920.0).floor() + 0.5, (r(5) * 1080.0).floor() + 0.5], i * 977);
                    (l.levels, l.lod, l.v[0], l.v[1]) = (levels.clone(), r(6) * 5.0, r(7) * 1.4, r(8));
                    code.iter().for_each(|(_, t)| l.step(t));
                    let mut out: Vec<f32> = l.v[20..26].to_vec();
                    out.push(l.v[4]);
                    goes.iter().for_each(|(_, t)| l.step(t));
                    out.push(f32::from(u8::from(l.exec)));
                    l.exec = true;
                    for o in &outs {
                        o.iter().for_each(|(_, t)| l.step(t));
                        out.extend(&l.exported);
                    }
                    out.iter().for_each(|v| { all.update(&v.to_bits().to_le_bytes()); });
                    n += 1;
                    assert!(out.iter().any(|v| *v != 0.0), "{name} {which}");
                }
            }
        }
    }
    let of = |h: blake3::Hasher| h.finalize().to_hex()[..16].to_string();
    assert_eq!((n, of(all).as_str(), of(textures).as_str()), (3200, "868cd837bb946c25", "c731d44c1e494595"));
}

/// The levels of either garment in a look, and the lace that is on.
fn garments(look: &Look, way: Way, lace: Option<super::super::band::Pattern>) -> [Vec<Vec<u8>>; 2] {
    let maps = combfix::Maps::new(&combfix::Wanted { look: Some(*look), way, pattern: lace, lace: Some([9; 3]), relief: 1.0, ..Default::default() });
    [fishnet::mask(look, way).split_off(5), (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect()]
}

fn a_satin() -> super::super::band::Pattern {
    let (alpha, relief) = (include_bytes!("../../../lace/Plain satin.dds"), include_bytes!("../../../lace/Plain satin.height.dds"));
    super::super::band::Pattern::parse(alpha).unwrap().raised(relief).unwrap()
}

/// What the accepted 1.6.0-test1 gave: every shipped preset with a film of 0, 60 and
/// 100%, on both garments, with each way of smoothing. Nothing of it may move.
#[test]
fn the_wet_film_is_as_it_was_accepted() {
    let s = a_shape();
    let d = s.done.clone().unwrap();
    let (code, goes, wet) = (text(&cover(&s, 100)), text(&discard(&s, 100)), text(&relief(&s, &d, 100)));
    let outs = [text(&export(&s, 0)), text(&export(&s, 1)), text(&smoothness(&s, s.smoothness.unwrap()))];
    let shipped = crate::settings::parse(crate::settings::SHIPPED).0.profiles;
    let laces = [None, Some(a_satin()), Some(a_satin().smooth())];
    let of = |h: blake3::Hasher| h.finalize().to_hex()[..16].to_string();
    let mut digests = Vec::new();
    for film in [0.0f32, 0.6, 1.0] {
        let (mut all, mut n) = (blake3::Hasher::new(), 0);
        for (_, look) in &shipped {
            let Some(look) = look.as_ref() else { continue };
            let look = Look { film, ..*look };
            for (k, fill) in [None, Some(0.0), Some(0.4), Some(0.93), Some(1.0)].into_iter().enumerate() {
                let way = Way { smooth: fill.map(|fill| super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
                fishnet::mask(&look, way).iter().chain(&fishnet::sheen(&look, way)).for_each(|l| { all.update(l); });
                let pattern = laces[k % 3].clone();
                let maps = combfix::Maps::new(&combfix::Wanted { look: Some(look), way, pattern: pattern.clone(), lace: Some([9; 3]), relief: 1.0, ..Default::default() });
                for level in 0..5u32 {
                    let blank = [&[64][..], &[0; 15]].concat().repeat((64usize >> level).pow(2));
                    all.update(&maps.level(combfix::Map::Sheen, level, &blank).unwrap());
                    let blank = [&[64][..], &[0; 15]].concat().repeat((128usize >> level).pow(2));
                    all.update(&maps.level(combfix::Map::Normal, level, &blank).unwrap_or_default());
                }
                for levels in garments(&look, way, pattern) {
                    levels.iter().for_each(|l| { all.update(l); });
                    for i in 0..40u32 {
                        let r = |k: u32| scattered(u64::from(i * 16 + k)) as f32 / u64::MAX as f32;
                        let at = [EYE[0] + 1.0 + r(0), EYE[1] - 2.0 * r(1), EYE[2] + 1.4];
                        let normal = [r(2) - 0.5, r(3) - 0.5, 0.3];
                        let alpha = [mark::BODY, mark::TOE, mark::SPECK, 60, 236][i as usize % 5];
                        let mut l = lane([0; 16], alpha, EYE, at, normal, [(r(4) * 1920.0).floor() + 0.5, (r(5) * 1080.0).floor() + 0.5], i * 977);
                        (l.levels, l.lod, l.v[0], l.v[1]) = (levels.clone(), r(6) * 5.0, r(7) * 1.4, r(8));
                        (l.v[13], l.v[14], l.v[15], l.v[16]) = (0.6, 0.0, 0.8, 0.88);
                        l.beside = [[normal[0] + 0.1 * r(9), normal[1], normal[2]], normal];
                        code.iter().chain(&wet).for_each(|(_, t)| l.step(t));
                        let mut out: Vec<f32> = l.v[13..17].to_vec();
                        out.extend(&l.v[20..26]);
                        goes.iter().for_each(|(_, t)| l.step(t));
                        out.push(f32::from(u8::from(l.exec)));
                        l.exec = true;
                        for o in &outs {
                            o.iter().for_each(|(_, t)| l.step(t));
                            out.extend(&l.exported);
                        }
                        out.iter().for_each(|v| { all.update(&v.to_bits().to_le_bytes()); });
                        n += 1;
                    }
                }
            }
        }
        digests.push((n, of(all)));
    }
    let want = [(3600, "eee85796c9b65047"), (3600, "43156a78879f3432"), (3600, "221c871280b8e4cd")].map(|(n, d): (i32, &str)| (n, d.to_string()));
    assert_eq!(digests, want);
}

/// By the film the light is brighter and sharper and the relief goes; colour
/// and cover stay what they were, so black stays black.
#[test]
fn a_film_is_in_the_light_alone() {
    let s = a_shape();
    let d = s.done.clone().unwrap();
    let r = Regs::of(&s);
    let [code, goes, relief, albedo, specular, gloss] =
        [cover(&s, 100), discard(&s, 100), relief(&s, &d, 100), export(&s, 0), export(&s, 1), smoothness(&s, s.smoothness.unwrap())].map(|c| text(&c));
    let at = [EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4];
    let normal = [0.4f32, -1.2, 0.5];
    let unit = |n: [f32; 3]| n.map(|c| c / dot(n, n).sqrt());
    let run = |look: &Look, way: Way, which: usize, bent: f32, pixel: u32| {
        let mut l = lane([0; 16], mark::BODY, EYE, at, normal, [(pixel % 40) as f32 + 0.5, (pixel / 40) as f32 + 0.5], pixel);
        (l.levels, l.v[0], l.v[1]) = (garments(look, way, None)[which].clone(), 0.3, 0.4);
        // The title's normal has a relief; the smoothness it would export.
        let title = unit([0.3, -1.0, 0.9]);
        (0..3).for_each(|i| l.v[13 + i] = title[i]);
        l.v[16] = 0.88;
        l.beside = [[normal[0] + bent, normal[1], normal[2]], normal];
        code.iter().for_each(|(_, t)| l.step(t));
        relief.iter().for_each(|(_, t)| l.step(t));
        assert!(l.exec);
        let mut out = Vec::new();
        for o in [&albedo, &specular, &gloss] {
            o.iter().for_each(|(_, t)| l.step(t));
            out.push(l.exported.clone());
        }
        goes.iter().for_each(|(_, t)| l.step(t));
        (out, [l.v[13], l.v[14], l.v[15]], l.exec, title, l.v[r.wet as usize])
    };
    let dry = Look { sheen: 1.0, colour: [0x0b, 0x0b, 0x0d], ..Look::default() };
    for which in 0..2 {
        let (plain, n, kept, title, wet) = run(&dry, Way::default(), which, 0.0, 77);
        assert_eq!((n, wet), (title, 0.0), "without a film the title's normal stays");
        assert_eq!((plain[1][..3].to_vec(), plain[2][0]), (vec![0.09, 0.1, 0.11], 0.88), "and all of its light");
        let mut last = 0.0;
        for film in [0.01f32, 0.1, 0.25, 0.5, 0.8, 1.0] {
            let look = Look { film, ..dry };
            let (out, n, goes, ..) = run(&look, Way::default(), which, 0.0, 77);
            assert_eq!((out[0].clone(), goes), (plain[0].clone(), kept), "the colour and the cover");
            let light = (out[1][0], (film * FILM_ROOT).max(0.09));
            assert!((light.0 - light.1).abs() < 0.002 && light.0 >= last, "{film}: {light:?}");
            last = light.0;
            assert_eq!(out[2][0], 0.88, "nothing flickers on a flat place");
            // Between the title's normal and the mesh's, all of it from half on.
            let off = |a: [f32; 3]| dot(a, unit(normal));
            assert!(off(n) > off(title) && (dot(n, n) - 1.0).abs() < 1e-5);
            assert!(film < 0.5 || off(n) > 0.999_99, "{film}");
            // Where the leg bends within a pixel it is less sharp.
            let bent = run(&look, Way::default(), which, 0.1, 77).0[2][0];
            assert!((0.5..0.8).contains(&bent), "{bent}");
        }
        // Solid is solid, and in the thread's colour alone, with every way of smoothing.
        let look = crate::settings::parse(crate::settings::SHIPPED).0.profile("oil_wet_look").unwrap().unwrap();
        for fill in [None, Some(0.5), Some(1.0)] {
            let way = Way { smooth: fill.map(|fill| super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
            for pixel in 0..200 {
                let (out, _, goes, ..) = run(&look, way, which, 0.0, pixel * 7);
                // (The lanes that stay on are the ones the title discards.)
                assert!(!goes, "a hole");
                for (c, want) in out[0].iter().zip(look.colour) {
                    assert!((c - linear(want)).abs() < 0.002, "{c} for {want}");
                }
            }
        }
    }
}

/// The lace keeps the light it has, but satin; and a film is nothing to what is not
/// the garment.
#[test]
fn a_film_leaves_the_lace_and_the_rest() {
    let s = a_shape();
    let (code, wet, root) = (text(&cover(&s, 100)), Regs::of(&s).wet as usize, Regs::of(&s).sparkle as usize);
    let at = [EYE[0] + 2.0, EYE[1] - 2.1, EYE[2] + 1.4];
    let run = |levels: Vec<Vec<u8>>, alpha: u8, u: f32| {
        let mut l = lane([0; 16], alpha, EYE, at, [0.0, 1.0, 0.3], [3.5, 4.5], 9);
        (l.levels, l.v[0], l.v[1]) = (levels, u, 0.4);
        code.iter().for_each(|(_, t)| l.step(t));
        (l.v[wet], l.v[root])
    };
    let look = Look { film: 1.0, ..Look::default() };
    for (lace, gloss) in [(None, 0.0), (Some(a_satin()), 0.0), (Some(a_satin().smooth()), FILM_ROOT)] {
        let [_, legs] = garments(&look, Way::default(), lace.clone());
        let (w, r) = run(legs, 236, 0.88);
        assert!(w == 0.0 && (r.max(0.0) - gloss).abs() < 1e-6, "{w} {r} for {gloss}");
        let [_, legs] = garments(&look, Way::default(), lace.clone());
        assert!(run(legs, mark::BODY, 0.3).0 == 1.0);
        // Without the film no lace has it.
        let [_, legs] = garments(&Look { film: 0.0, ..look }, Way::default(), lace);
        assert!(run(legs, 236, 0.88).1 <= 0.0);
    }
    assert_eq!(run(vec![vec![mark::BODY; 256], vec![mark::BODY; 64], vec![200; 16]], 200, 0.3).0, 0.0);
}

/// How rough the garments' own maps say it is, by the film.
#[test]
fn a_film_is_smooth() {
    let of = |film: f32, fill: Option<f32>| {
        let way = Way { smooth: fill.map(|fill| super::super::Smooth { fill, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND }), ..Way::default() };
        super::super::sheens(&Look { sheen: 1.0, film, ..Look::default() }, way)[0][1]
    };
    assert_eq!(of(0.0, None), 77);
    for fill in [None, Some(1.0)] {
        let all: Vec<u8> = (0..=20).map(|i| of(i as f32 / 20.0, fill)).collect();
        assert!(all.windows(2).all(|w| w[1] < w[0]) && all[20] == 46, "{all:?}");
    }
}
