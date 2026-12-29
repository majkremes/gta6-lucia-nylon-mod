//! The foot's and the band's shift, vertex by vertex. The title's mesh
//! programs are not here: `LUCIA_NYLON_PROGRAMS` may name a folder with them.

use super::super::foot::{self, FROM, HEM, NEAREST, Shape, TILL, head, lift};
use super::*;
use crate::nylon::{FOOT_MAX, Shifts};

fn a_mesh() -> Shape {
    Shape {
        at: 50,
        word: 0xF800_08CF,
        position: [46, 47, 48, 49],
        u: Some(34),
        v: 35,
        table: 16,
        offset: 22,
        heap: 23,
        kept: [105, 104, 93],
        tables: 96,
        heaps: 94,
        eight: 80,
        quad: 88,
        pair: 98,
        single: 92,
        vector: 60,
    }
}

/// The near plane, and the depth of a distance: reversed, without an end.
const NEAR: f32 = 0.05;

fn made(shifts: Shifts, look: Option<Look>, lace: Option<[u8; 3]>) -> Vec<Vec<u8>> {
    let maps = combfix::Maps::new(&combfix::Wanted { look, lace, shifts, ..Default::default() });
    (0..8).map(|l| combfix::tests::mask_alpha(&maps, l)).collect()
}

fn foot(mm: f32) -> Shifts {
    Shifts::new([mm, 0.0], [0.0; PLACES], 426, 1)
}

/// The band `mm` nearer all around.
fn band(foot: f32, mm: f32) -> Shifts {
    Shifts::new([foot, 0.0], [mm; PLACES], 426, 1)
}

/// The position a vertex of the leg exports.
fn exported(levels: &[Vec<u8>], v: f32, distance: f32) -> [f32; 4] {
    exported_by(&a_mesh(), levels, 0.3, v, distance)
}

fn exported_by(s: &Shape, levels: &[Vec<u8>], u: f32, v: f32, distance: f32) -> [f32; 4] {
    run(s, &lift(s, 100), levels, u, v, distance)
}

/// Runs the code whatever is in the registers it has for itself: the title's
/// program leaves anything there, so nothing may hang on it.
fn run(s: &Shape, code: &[u32], levels: &[Vec<u8>], u: f32, v: f32, distance: f32) -> [f32; 4] {
    let lines = text(code);
    let all = [f32::NAN, 0.0, 1e9, -1e9, 0.25].map(|left| run_with(s, &lines, levels, [u, v, distance], left));
    assert!(all.iter().all(|a| a.map(f32::to_bits) == all[0].map(f32::to_bits)), "it hangs on what was left in a register: {all:?}");
    all[0]
}

fn run_with(s: &Shape, lines: &[(usize, String)], levels: &[Vec<u8>], [u, v, distance]: [f32; 3], left: f32) -> [f32; 4] {
    let mut l = lane([0; 16], 0, EYE, EYE, [1.0; 3], [0.0; 2], 0);
    l.levels = levels.to_vec();
    l.v[s.vector as usize..].fill(left);
    if let Some(r) = s.u {
        l.v[r as usize] = u;
    }
    l.v[s.v as usize] = v;
    for (r, x) in s.position.into_iter().zip([0.3, -0.7, NEAR / distance, distance]) {
        l.v[r as usize] = x;
    }
    let before = l.v;
    let mut moved = Vec::new();
    let many = |at: u32, n: u32| format!("s[{at}:{}]", at + n - 1);
    for (_, line) in lines {
        match line.split_once(' ').map(|(name, rest)| (name, rest.trim())) {
            // The material: its buffer, its first word, that descriptor.
            Some(("s_load_dwordx4", of)) => assert_eq!(of, format!("{}, {}, 0x000ac0", many(s.quad, 4), many(s.tables, 2))),
            Some(("s_buffer_load_dword", of)) => {
                assert!(of.starts_with(&format!("s{}, {}", s.single, many(s.quad, 4))) && of.contains(&format!("s{}", s.kept[2])), "{of}");
            }
            Some(("s_lshl_b32", of)) => assert_eq!(of, format!("s{0}, s{0}, 5", s.single)),
            Some(("s_load_dwordx8", of)) => {
                assert!(of.starts_with(&format!("{}, {}", many(s.eight, 8), many(s.heaps, 2))) && of.contains(&format!("s{}", s.single)), "{of}");
            }
            Some(("v_rcp_f32", of)) => {
                let r: Vec<usize> = of.split(", ").map(|r| r[1..].parse().unwrap()).collect();
                if l.exec {
                    l.v[r[0]] = l.v[r[1]].recip();
                }
            }
            Some(("s_mov_b32", of)) => moved.push(of.to_string()),
            Some(("exp", of)) => l.step(&format!("exp {}", of.trim_end_matches(" done"))),
            _ => l.step(line),
        }
    }
    let [a, b, _] = s.kept;
    assert_eq!(moved, [format!("s{}, s{a}", s.tables), format!("s{}, 0", s.tables + 1), format!("s{}, s{b}", s.heaps), format!("s{}, 0", s.heaps + 1)]);
    assert!(l.exec, "all vertices are exported");
    let own = s.vector as usize;
    assert_eq!(l.v[..own], before[..own], "the title's registers stay");
    l.exported.try_into().unwrap()
}

/// By how many millimetres a vertex 3 m away is nearer.
fn nearer(s: &Shape, levels: &[Vec<u8>], u: f32, v: f32) -> f32 {
    (3.0 - NEAR / exported_by(s, levels, u, v, 3.0)[2]) * 1000.0
}

#[test]
fn the_foot_is_so_many_millimetres_nearer() {
    let look = Some(Look::default());
    for mm in [0.25, 0.5, 2.0, 4.0, 7.5, 15.0] {
        let levels = made(foot(mm), look, None);
        for distance in [0.5, 1.0, 3.0, 10.0, 30.0f32] {
            let [x, y, z, w] = exported(&levels, 1.2, distance);
            // The place in the picture is the same.
            assert_eq!((x, y, w), (0.3, -0.7, distance));
            let nearer = (f64::from(distance) - f64::from(NEAR) / f64::from(z)) * 1000.0;
            // (A float's step at 10 m is a thousandth of a millimetre or so.)
            let most = 0.002 * f64::from(mm) + f64::from(distance) * 0.0005;
            assert!((nearer - f64::from(mm)).abs() < most, "{mm} mm at {distance} m: {nearer}");
        }
    }
    // With a lace of one's own, and with all of it the title's; the fade between.
    for lace in [Some([1, 2, 3]), None] {
        let levels = made(foot(4.0), None, lace);
        for (v, want) in [(FROM, 0.0), ((FROM + TILL) / 2.0, 2.0), (TILL, 4.0), (1.4, 4.0)] {
            let is = nearer(&a_mesh(), &levels, 0.3, v);
            assert!((is - want).abs() < 0.01, "V {v}: {is}");
        }
    }
}

/// Bit for bit: the thigh and the lace, 0 mm, whatever is right at the
/// camera, and every mask that is not the thigh-highs' in our look.
#[test]
fn nothing_else_is_moved() {
    let look = Some(Look::default());
    let same = |levels: &[Vec<u8>], v: f32, distance: f32| {
        let z = exported(levels, v, distance)[2];
        assert_eq!(z.to_bits(), (NEAR / distance).to_bits(), "V {v} at {distance}");
    };
    let most = made(band(FOOT_MAX, 200.0), look, None);
    for v in [-3.0, 0.0, 0.17, 0.5, 0.938, 0.99, FROM] {
        same(&most, v, 1.0);
    }
    for distance in [0.06, 0.2, NEAREST] {
        same(&most, 1.3, distance);
    }
    let mut spoilt = most.clone();
    spoilt[5][0] += 2;
    let note = [combfix::NOTE; 16].to_vec();
    let net = marks(&Look::default(), Way::default()).to_vec();
    let others = [
        made(foot(0.0), look, None),
        made(foot(0.0), None, Some([1, 2, 3])),
        spoilt,
        vec![note.clone()],
        vec![vec![200; 256], vec![200; 64], note],
        vec![vec![mark::BODY; 256], vec![mark::BODY; 64], net],
        vec![vec![0; 256], vec![0; 64], vec![0; 16]],
        vec![vec![255; 256], vec![255; 64], vec![255; 16]],
        // (No texture at all there.)
        vec![],
    ];
    for levels in &others {
        for v in [0.5, 1.1, 1.3, 7.0] {
            same(levels, v, 2.0);
            for u in [0.8, 0.9, 0.99] {
                assert_eq!(exported_by(&a_mesh(), levels, u, v, 2.0)[2].to_bits(), (NEAR / 2.0).to_bits());
            }
        }
    }
    // Only the last four levels are on the card: still the thigh-highs.
    assert!(exported(&most[4..], 1.3, 2.0)[2] > NEAR / 2.0);
    assert!(exported_by(&a_mesh(), &most[4..], 0.9, 0.5, 2.0)[2] > NEAR / 2.0);
}

/// The shifts are marks of the mask's sixth and seventh level, and change nothing else.
#[test]
fn the_shifts_are_marks() {
    let look = Some(Look::default());
    let (none, some) = (made(foot(0.0), look, None), made(band(4.0, 6.0), look, None));
    let i = MAGIC.len() + mark::FOOT;
    for l in 0..8 {
        for (at, (a, b)) in none[l].iter().zip(&some[l]).enumerate() {
            let (x, y) = (at % 16, at / 16);
            if l == 5 && (x / 2, y / 4) == (mark::LEG % 4 * 2 + 1, mark::LEG / 4) {
                assert!(*b == 128); // (the leg's: 0)
            } else if l == 5 && (x / 2, y / 4) == (i % 4 * 2 + 1, i / 4) {
                assert_eq!((a >= &(128 + mark::FOOT_MOST), *b), (true, 128 + 16));
            } else if l == 6 {
                assert_eq!((*a, *b), (128, 128 + 24));
            } else {
                assert_eq!(a, b, "level {l}, {at}");
            }
        }
    }
    // The title's own leg and lace are marked only for a shift.
    let plain = |shifts: Shifts| made(shifts, None, None);
    assert!(plain(foot(0.0))[7][0] != combfix::NOTE && plain(foot(4.0))[7][0] == combfix::NOTE && plain(band(0.0, 6.0))[7][0] == combfix::NOTE);
    assert_eq!(plain(foot(0.0))[..5], plain(band(4.0, 6.0))[..5]);
}

/// The band above its hem, by the place around the leg and the height.
fn the_band_moves(s: &Shape, run: &dyn Fn(&[Vec<u8>], f32, f32, f32) -> [f32; 4]) {
    let by = |levels: &[Vec<u8>], u: f32, v: f32| (3.0 - NEAR / run(levels, u, v, 3.0)[2]) * 1000.0;
    let looks = [Some(Look::default()), None];
    for look in looks {
        for (full, repeats) in [(426u32, 1u8), (392, 1), (437, 0), (426, 3)] {
            let whole = f32::from(repeats) + LACE_REST;
            let mm = |i: usize| 2.0 + (i as f32 / PLACES as f32 * std::f32::consts::TAU).sin().abs() * 12.0;
            let levels = made(Shifts::new([4.0, 0.0], std::array::from_fn(mm), full, repeats), look, None);
            let top = full as f32 / 512.0;
            for i in [0, 1, 5, 15, 16, 23, 32, 47, 48, 63] {
                let v = LACE_V + (i as f32 + 0.5) / PLACES as f32 * whole;
                for (u, share) in [(HEM, 0.0), ((HEM + top) / 2.0, 0.5), (top + 0.0001, 1.0), (0.945, 1.0), (1.02, 1.0)] {
                    let (is, want) = (by(&levels, u, v), mm(i) * share);
                    // (16 places share a block and its few steps.)
                    assert!((is - want).abs() < 0.9, "{look:?} {full} {repeats}: U {u} place {i}: {is}, not {want}");
                }
                for u in [0.0, 0.3, 0.7, HEM - 0.001] {
                    if v < FROM || u > foot::LACE {
                        assert_eq!(run(&levels, u, v, 1.0)[2].to_bits(), NEAR.to_bits(), "{u}");
                    }
                }
            }
            // The ankle beside it; and the lace is not the ankle, whatever its V.
            assert!((by(&levels, 0.3, 1.4) - 4.0).abs() < 0.03);
        }
        // `debug_shift_mm`: far past what the marks have at a quarter of a millimetre.
        for mm in [50.0, 100.0, 200.0] {
            let levels = made(band(4.0, mm), look, None);
            for v in [LACE_V + 0.01, 0.4, 1.2, 1.6] {
                let is = by(&levels, 0.92, v);
                assert!((is - mm).abs() < 0.02 * mm, "{mm}: {is}");
            }
        }
        let levels = made(band(0.0, 6.0), look, None);
        for u in [0.85, 0.92, 0.99] {
            for v in [-0.17, 0.4, 1.0, 1.6, 1.7] {
                assert!((by(&levels, u, v) - 6.0).abs() < 0.03, "{u} {v}: {}", by(&levels, u, v));
            }
        }
    }
    let _ = s;
}

/// The leg from the ankle to the hem, whatever its place on the texture, and
/// how it goes over into the foot's and the band's.
fn the_leg_moves(run: &dyn Fn(&[Vec<u8>], f32, f32, f32) -> [f32; 4]) {
    let by = |levels: &[Vec<u8>], u: f32, v: f32| (3.0 - NEAR / run(levels, u, v, 3.0)[2]) * 1000.0;
    for (look, lace) in [(Some(Look::default()), None), (None, None), (None, Some([9, 8, 7]))] {
        for (foot, leg, band) in [(4.0, 4.0, 6.0), (2.0, 4.0, 3.0), (0.0, 10.0, 12.0), (15.0, 1.5, 0.0), (0.0, 0.5, 0.0)] {
            let levels = made(Shifts::new([foot, leg], [band; PLACES], 426, 1), look, lace);
            for u in [0.0, 0.1, 0.35, 0.6, 0.7, foot::LACE] {
                for (v, want) in [(-1.5, leg), (0.0, leg), (0.5, leg), (0.938, leg), (FROM, leg), ((FROM + TILL) / 2.0, (foot + leg) / 2.0), (TILL, foot), (1.7, foot)] {
                    let is = by(&levels, u, v);
                    assert!((is - want).abs() < 0.03, "{foot} {leg} {band}: U {u} V {v}: {is}, not {want}");
                }
            }
            // Up the lace, wherever its V is: no step at the hem, and then its own.
            for v in [-0.17, 0.4, 1.02, 1.3, 1.6] {
                for (u, share) in [(foot::LACE + 0.001, 0.0), (HEM, 0.0), ((HEM + 426.0 / 512.0) / 2.0, 0.5), (0.8325, 1.0), (0.99, 1.0)] {
                    let (is, want) = (by(&levels, u, v), leg + (band - leg) * share);
                    assert!((is - want).abs() < 0.05, "{foot} {leg} {band}: lace U {u} V {v}: {is}, not {want}");
                }
            }
        }
    }
}

#[test]
fn the_band_is_so_many_millimetres_nearer() {
    // (Also with an odd number of registers: 1.2.0 went by one the title had left.)
    for vector in [60, 61] {
        let s = Shape { vector, ..a_mesh() };
        the_band_moves(&s, &|levels, u, v, far| exported_by(&s, levels, u, v, far));
        the_leg_moves(&|levels, u, v, far| exported_by(&s, levels, u, v, far));
    }
    // A program that does not hand on U: the ankle as before, the band not.
    let blind = Shape { u: None, ..a_mesh() };
    let both = made(band(4.0, 6.0), Some(Look::default()), None);
    assert!((nearer(&blind, &both, 0.3, 1.4) - 4.0).abs() < 0.03 && nearer(&blind, &both, 0.945, 0.5) == 0.0);
}

#[test]
fn what_is_kept_at_the_head() {
    let text: Vec<String> = text_of(&head(&a_mesh()));
    assert_eq!(text[..3], ["s_mov_b32 s105, s16", "s_mov_b32 s104, s23", "s_mov_b32 s93, s22"].map(String::from));
}

fn text_of(words: &[u32]) -> Vec<String> {
    let bytes: Vec<u8> = words.iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
    decode(&bytes).unwrap().iter().map(|i| i.text(true).split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// All of the title's mesh programs beside such pixel programs: only the head's
/// fill and the export of the position are other than they were.
/// The pixel programs too: how many are ours, and the registers they have then.
/// `LUCIA_NYLON_PIXELS`: a folder with them; `LUCIA_NYLON_PIXELS_TO`: one that
/// gets them patched.
#[test]
#[ignore = "needs the title's programs (LUCIA_NYLON_PIXELS)"]
fn pixel_programs_are_patched() {
    let data = std::path::PathBuf::from(std::env::var("LUCIA_NYLON_PIXELS").unwrap());
    let to = std::env::var_os("LUCIA_NYLON_PIXELS_TO").map(std::path::PathBuf::from);
    let (mut ours, mut left, mut most) = (0, std::collections::BTreeMap::new(), 0);
    for f in std::fs::read_dir(&data).unwrap() {
        let path = f.unwrap().path();
        match super::super::patched(&std::fs::read(&path).unwrap()) {
            Ok(new) => {
                let c = Container::parse(&new).unwrap();
                most = most.max(larp_shader::native_programs(c.part(FourCC::DXIL).unwrap().data).unwrap()[0].vgprs);
                ours += 1;
                if let Some(to) = &to {
                    std::fs::write(to.join(path.file_name().unwrap()), new).unwrap();
                }
            }
            Err(e) => *left.entry(e).or_insert(0) += 1,
        }
    }
    println!("{ours} pixel programs ours, left: {left:?}, at most {most} vector registers");
    assert!(ours > 0);
}

#[test]
#[ignore = "needs the title's programs (LUCIA_NYLON_PROGRAMS)"]
fn mesh_programs_are_patched() {
    let data = std::path::PathBuf::from(std::env::var("LUCIA_NYLON_PROGRAMS").unwrap());
    let all: Vec<_> = std::fs::read_dir(&data).unwrap().map(|f| f.unwrap().path()).collect();
    assert!(!all.is_empty());
    std::thread::scope(|scope| {
        for some in all.chunks(all.len().div_ceil(6)) {
            scope.spawn(move || some.iter().for_each(|path| program_is_patched(path)));
        }
    });
    println!("{} mesh programs patched", all.len());
}

fn program_is_patched(path: &std::path::Path) {
    let own = std::fs::read(path).unwrap();
    let new = foot::patched(&own).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let program = |b: &[u8]| larp_shader::native_programs(Container::parse(b).unwrap().part(FourCC::DXIL).unwrap().data).unwrap().remove(0);
    let (a, b) = (program(&own), program(&new));
    let s = foot::shape(&Container::parse(&own).unwrap(), &a).unwrap();
    for (i, (x, y)) in a.code.chunks(4).zip(b.code.chunks(4)).enumerate() {
        assert!(x == y || i < 6 || i == s.at || i == s.at + 1, "{}: dword {i}", path.display());
    }
    assert!(b.vgprs >= a.vgprs + 11);
    assert_eq!((format!("{:?}", a.io), &a.layout), (format!("{:?}", b.io), &b.layout));
    let extra: Vec<_> = b.used.iter().filter(|u| !a.used.contains(u)).collect();
    assert!(a.used.iter().all(|u| b.used.contains(u)) );
    // As the title writes them in the programs that have them.
    for e in extra {
        let of = (e.kind, e.root, e.table_offset_dwords, e.stride, e.dwords, e.user_data, e.slot);
        assert!(
            of == (ResourceType::Srv, RootType::Table, 688, 1, 4, 8, 0) && (32..=34).contains(&e.lower_bound)
                || of == (ResourceType::Cbv, RootType::Constants, 0, 0, 4, 13, 4) && e.lower_bound == 500,
            "{e:?}"
        );
    }
    if let Some(to) = std::env::var_os("LUCIA_NYLON_PROGRAMS_TO") {
        std::fs::write(std::path::PathBuf::from(to).join(path.file_name().unwrap()), &new).unwrap();
    }
    assert!(s.u.is_some(), "{}: U is not exported", path.display());
    // Our code as it stands in the container, with this program's registers.
    let words: Vec<u32> = b.code.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
    let ours = &words[a.code.len() / 4..];
    the_band_moves(&s, &|levels, u, v, far| run(&s, ours, levels, u, v, far));
    the_leg_moves(&|levels, u, v, far| run(&s, ours, levels, u, v, far));
    println!("{} moves leg and band: {} registers of its own", path.file_name().unwrap().display(), s.vector);
}
