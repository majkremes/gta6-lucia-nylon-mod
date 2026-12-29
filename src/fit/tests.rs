use super::*;

/// A mesh laid out as the title's: a leg and its band of `rows` by 24, with a
/// second vertex where two parts of the texture meet, for both legs. The weights
/// go over from bone 5 at -0.7 to bone 9 at -0.26, evenly.
fn wide(h: f64) -> f64 {
    0.066 + 0.2 * (h + 0.38).max(-0.1)
}

fn second(h: f64) -> f64 {
    ((h + 0.7) / 0.44).clamp(0.0, 1.0) * 255.0
}

fn blob() -> Vec<u8> {
    let mut v: Vec<([f64; 3], [f64; 2])> = Vec::new();
    for side in [-1.0, 1.0] {
        let mut ring = |h: f64, u: f64| {
            for k in 0..24 {
                let (s, c) = (f64::from(k) / 24.0 * std::f64::consts::TAU).sin_cos();
                let r = wide(h);
                v.push(([h, side * (0.112 + r * c), -0.005 + r * s], [u, f64::from(k) / 24.0]));
            }
        };
        for i in 0..=62 {
            ring(-1.0 + f64::from(i) * 0.01, 0.3); // (the leg, up to the hem)
        }
        for i in 0..=12 {
            ring(-0.38 + f64::from(i) * 0.01, 0.732 + f64::from(i) * 0.0213); // (the band)
        }
        // The band's seam: the same places, elsewhere on the texture.
        let start = v.len() - 13 * 24;
        for i in 0..=12 {
            let (p, [u, _]) = v[start + i * 24];
            v.push((p, [u + 0.02, 0.0]));
        }
    }
    let low: [f64; 3] = std::array::from_fn(|k| v.iter().map(|x| x.0[k]).fold(f64::MAX, f64::min));
    let high: [f64; 3] = std::array::from_fn(|k| v.iter().map(|x| x.0[k]).fold(f64::MIN, f64::max));
    let step: [f32; 3] = std::array::from_fn(|k| ((high[k] - low[k]) / f64::from(MOST[k])) as f32);
    let n = v.len();
    let mut b = vec![0u8; HEAD + n * 32];
    let word = |b: &mut Vec<u8>, at: usize, w: u32| b[at..at + 4].copy_from_slice(&w.to_le_bytes());
    let attribute = |at: usize, stride: usize, kind: u32| (at as u32) << 7 | (stride as u32) << 3 | kind;
    word(&mut b, 0, attribute(HEAD, 8, 2));
    word(&mut b, 8, attribute(HEAD + n * 8, 4, 1));
    word(&mut b, 12, attribute(HEAD + n * 12, 4, 8));
    let more = |i: usize| HEAD + n * (16 + 4 * i);
    for (i, (part, kind)) in [(6, 6), (7, 6), (8, 5), (9, 5)].into_iter().enumerate() {
        word(&mut b, 4 * part, attribute(more(i), 4, kind));
    }
    for k in 0..3 {
        word(&mut b, 0x60 + 4 * k, (low[k] as f32).to_bits());
        word(&mut b, 0x70 + 4 * k, step[k].to_bits());
    }
    word(&mut b, 0x6C, 1);
    word(&mut b, 0x7C, 4f32.to_bits());
    for (i, (p, uv)) in v.iter().enumerate() {
        let q: [u32; 3] = std::array::from_fn(|k| (((p[k] - low[k]) / f64::from(step[k])).round() as u32).min(MOST[k]));
        word(&mut b, HEAD + 8 * i, q[0] << 8 | q[1] & 0xFF);
        word(&mut b, HEAD + 8 * i + 4, q[1] >> 8 | q[2] << 16);
        let a = (p[2] + 0.005).atan2(p[1].abs() - 0.112);
        word(&mut b, HEAD + n * 8 + 4 * i, 0xABC0_0000 | packed([0.0, side(*p) * a.cos(), a.sin()]));
        let w = second(p[0]).round() as u8;
        let (weights, bones) = if w > 127 { ([w, 255 - w, 0, 0], [9, 5, 0, 0]) } else { ([255 - w, w, 0, 0], [5, 9, 0, 0]) };
        let bones = if weights[1] == 0 { [bones[0], 0, 0, 0] } else { bones };
        word(&mut b, more(0) + 4 * i, u32::from_le_bytes(weights));
        word(&mut b, more(2) + 4 * i, u32::from_le_bytes(bones));
        let [s, t] = uv.map(|x| (x / 4.0 * 32767.0).round() as i16 as u16);
        word(&mut b, HEAD + n * 12 + 4 * i, u32::from(s) | u32::from(t) << 16);
    }
    b
}

fn fits() -> Vec<Fit> {
    let mut all = Vec::new();
    for length in [0.0, 0.1, 1.5, 3.0, 4.5, 6.0] {
        for height in [0.0, 0.1, 1.0, 2.0, 3.0, 4.0] {
            all.push(Fit { length, height });
        }
    }
    all
}

/// What must hold for the title's mesh as for the made one.
fn check(own: &[u8]) {
    let mesh = Mesh::read(own).unwrap();
    let n = mesh.places.len();
    assert!(mesh.made(own, Fit::default()) == own, "0 and 0: the title's bytes");
    let near = |a: [f64; 3], b: [f64; 3], by: f64| (0..3).all(|k| (a[k] - b[k]).abs() <= by);
    let top: Vec<usize> = (0..n).filter(|&i| mesh.places[i][0] > HEM).collect();
    let pairs: Vec<(usize, usize)> =
        top.iter().flat_map(|&i| top.iter().map(move |&j| (i, j))).filter(|&(i, j)| i < j && near(mesh.places[i], mesh.places[j], SAME)).collect();
    assert!(pairs.iter().any(|&(i, j)| mesh.lace(i) != mesh.lace(j)), "the hem has vertices of both");
    for fit in fits().into_iter().filter(|f| !f.own()) {
        let made = mesh.made(own, fit);
        let new = Mesh::read(&made).unwrap();
        let g = goal(fit);
        let ease = if fit.length == 0.0 { vec![0.0; n] } else { mesh.ease(&[0, 1].map(|side| mesh.hem(side, &g))) };
        // Nothing but the box, the positions, the normals and the weights changed.
        let end = mesh.at + n * mesh.stride;
        let mut rest = made.clone();
        let parts = [&[mesh.parts.normals][..], &mesh.parts.weights, &mesh.parts.bones].concat();
        parts.iter().for_each(|&at| rest[at..at + 4 * n].copy_from_slice(&own[at..at + 4 * n]));
        let goes: std::collections::HashMap<usize, [f64; 3]> = mesh.moving().iter().map(|m| (m.vertex, mesh.go(m, fit.into(), ease[m.vertex]).0)).collect();
        assert!(made.len() == own.len() && made[..0x60] == own[..0x60] && made[0x6C..0x70] == own[0x6C..0x70]);
        assert!(rest[0x7C..mesh.at] == own[0x7C..mesh.at] && rest[end..] == own[end..]);
        let (length, height) = (f64::from(fit.length) / 100.0, f64::from(fit.height) / 100.0);
        for i in 0..n {
            let (was, is) = (mesh.places[i], new.places[i]);
            assert!(near(is, goes.get(&i).copied().unwrap_or(was), 4e-6), "{fit:?}: vertex {i} is cut off or not where it should be");
            let up = is[0] - was[0];
            let weights: Vec<u8> = (0..8).map(|k| made[mesh.parts.weights[k / 4] + 4 * i + k % 4]).collect();
            assert!(weights.iter().map(|w| u32::from(*w)).sum::<u32>() == 255 && (up.abs() < 4e-6 || weights.is_sorted_by(|a, b| a >= b)), "{fit:?}: {weights:?}");
            assert!(weights.iter().filter(|w| **w > 0).count() <= mesh.most);
            if was[0] <= KNEE {
                assert!(near(is, was, 4e-6), "{fit:?}: below the knee");
                assert!(parts.iter().all(|at| made[at + 4 * i..][..4] == own[at + 4 * i..][..4]), "{fit:?}: below the knee");
            }
            assert!(up > -1e-6 && up < length + height * 1.4 + 1e-6);
            // The right number of millimetres: at the hem, and at the straight edge.
            if was[0] >= HEM && !mesh.lace(i) {
                assert!((up - length).abs() < 1e-6, "{fit:?}: the leg's top went {up}");
            }
            let u = mesh.uv[i][0];
            if mesh.lace(i) && u <= BAND.0 && !pairs.iter().any(|&(a, b)| a == i || b == i) {
                assert!((up - length).abs() < 1e-6, "{fit:?}: the hem went {up}");
            }
            // The two legs go alike, away from each other.
            assert!(is[1].signum() == was[1].signum() && is[1].abs() > was[1].abs().min(BETWEEN) - 1e-6);
        }
        // What was one point still is: no gap at the hem or in the band.
        for &(i, j) in &pairs {
            assert!(near(new.places[i], new.places[j], 2.0 * SAME), "{fit:?}: {i} and {j} came apart");
            let bones = |i: usize| mesh.parts.weights.iter().chain(&mesh.parts.bones).map(|at| made[at + 4 * i..][..4].to_vec()).collect::<Vec<_>>();
            let same = |a: usize, b: usize| new.skins[a].bones.iter().zip(&new.skins[b].bones).all(|(a, b)| (a - b).abs() <= 2.0);
            assert!(same(i, j), "{fit:?}: {i} and {j} hang on other bones: {:?} {:?}", bones(i), bones(j));
        }
        // Up the leg nothing turns over: who was higher by 2 mm still is.
        let mut leg: Vec<usize> = (0..n).filter(|&i| !mesh.lace(i)).collect();
        leg.sort_by(|&a, &b| mesh.places[a][0].total_cmp(&mesh.places[b][0]));
        assert!(leg.windows(2).all(|w| new.places[w[1]][0] >= new.places[w[0]][0] - 4e-6));
    }
}

/// The top edge drawn in and let out, on top of any length.
fn check_edge(own: &[u8]) {
    let mesh = Mesh::read(own).unwrap();
    for (length, height) in [(0.0, 0.0), (3.5, 4.0), (6.0, 0.0), (-13.0, -1.8), (-32.0, -3.3), (-54.0, -5.8)] {
        let fit = Fit { length, height };
        let on = goal(fit).thigh;
        let (loose, plain) = (mesh.made(own, fit), Shape::from(fit));
        let was = Mesh::read(&loose).unwrap();
        for (edge, out) in [(4.0, 3.0), (12.0, 0.0), (0.0, 12.0)] {
            let made = mesh.made(own, Shape { edge, out, ..plain });
            assert!(on > 0.0 || made == loose, "{fit:?}: below the knee it does nothing");
            let new = Mesh::read(&made).unwrap();
            for m in mesh.moving() {
                let (i, share) = (m.vertex, mesh.shares[m.vertex][1].min(1.0));
                let (a, b) = (was.places[i], new.places[i]);
                assert!((a[0] - b[0]).abs() < 4e-6, "in and out, not up");
                assert!((0..BONES).all(|k| was.skins[i].bones[k] == new.skins[i].bones[k]), "the weights stay");
                let c = middle(a[0]);
                let far = |p: [f64; 3]| (p[1].abs() - c[0]).hypot(p[2] - c[1]);
                let want = share * on * (behind(m.angle) * f64::from(out) - drawn(m.angle) * f64::from(edge)) / 1000.0;
                // (Between the legs it stops short of the other.)
                assert!((far(b) - far(a) - want).abs() < 2e-5 || a[1].abs().min(b[1].abs()) < BETWEEN + 1e-5, "{fit:?} {edge} {out}: vertex {i} by {}, not {want}", far(b) - far(a));
            }
        }
    }
    for (degrees, most) in [(0.0, 1.0), (180.0, 1.0), (90.0, 0.0), (270.0, 1.0 / 3.0)] {
        assert!((drawn(f64::to_radians(degrees)) - most).abs() < 1e-9, "{degrees}");
    }
    let steps: Vec<f64> = (0..=360).map(|a| f64::from(a).to_radians()).map(drawn).collect();
    assert!(steps.windows(2).all(|w| (w[0] - w[1]).abs() < 0.04) && (steps[0] - steps[360]).abs() < 1e-9);
}

/// The band's inner layer goes deeper than the band is drawn nearer, the outer
/// one and the hem stay.
fn check_sink(own: &[u8]) {
    let mesh = Mesh::read(own).unwrap();
    let depth = Depth { foot: 4.0, leg: 4.0, top: 6.0, back: 12.0, debug: 100.0 };
    for (length, height) in [(0.0, 0.0), (6.0, 4.0), (-13.0, -1.8), (-54.0, -5.8)] {
        let plain = Shape { fit: Fit { length, height }, edge: 4.0, out: 3.0, sink: 0.0 };
        let shape = plain.under(depth);
        assert!(shape.sink >= 3.0 && shape.sink <= DEEPEST);
        let (a, b) = (Mesh::read(&mesh.made(own, plain)).unwrap(), Mesh::read(&mesh.made(own, shape)).unwrap());
        let mut deeper = 0;
        for m in mesh.moving() {
            let (i, share) = (m.vertex, mesh.shares[m.vertex][1]);
            let u = BAND.0 + (BAND.1 - BAND.0) * share;
            let c = middle(a.places[i][0]);
            let far = |p: [f64; 3]| (p[1].abs() - c[0]).hypot(p[2] - c[1]);
            let by = (far(a.places[i]) - far(b.places[i])) * 1000.0;
            let inner = m.here.radius - m.own.radius;
            if inner < 0.0015 || share == 0.0 || u > RIM.1 || mesh.part(i) != Part::Lace {
                assert!(by.abs() < 0.01, "{length}: vertex {i} by {by}");
            } else if inner > 0.004 && share > 0.4 && u < RIM.0 {
                assert!(by > 1.4 * f64::from(shape.sink) || a.places[i][1].abs() < 0.03, "{length}: vertex {i} only by {by}");
                deeper += 1;
            }
        }
        assert!(deeper > 20, "{deeper}");
    }
}

/// The band anywhere down the leg.
fn check_down(own: &[u8]) {
    let mesh = Mesh::read(own).unwrap();
    let n = mesh.places.len();
    let near = |a: [f64; 3], b: [f64; 3], by: f64| (0..3).all(|k| (a[k] - b[k]).abs() <= by);
    let same: Vec<(usize, usize)> = (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
        .filter(|&(i, j)| mesh.places[i][0] > -0.97 && mesh.meet(i, j))
        .collect();
    let fits = (0..=56).flat_map(|l| [-6.8, -3.3, 0.0, 4.0].map(|height| Fit { length: -l as f32, height })).filter(|f| goal(*f).low);
    for fit in fits {
        let made = mesh.made(own, Shape { fit, edge: 4.0, out: 3.0, sink: 12.0 });
        let (new, g) = (Mesh::read(&made).unwrap(), goal(fit));
        let hems = [0, 1].map(|side| mesh.hem(side, &g));
        for i in 0..n {
            let (was, is) = (mesh.places[i], new.places[i]);
            if was[0] < -0.96 {
                assert!(near(is, was, 4e-6));
                continue;
            }
            let hem = &hems[usize::from(was[1] > 0.0)];
            let angle = mesh.around(i).0;
            let up = hem.up(angle);
            let weights: u32 = (0..8).map(|k| u32::from(made[mesh.parts.weights[k / 4] + 4 * i + k % 4])).sum();
            assert_eq!(weights, 255);
            match mesh.part(i) {
                Part::Leg if up <= 0.0 && was[0] > hem.line(angle) => {
                    let far = (is[1].abs() - middle(is[0])[0]).hypot(is[2] - middle(is[0])[1]);
                    let cloth = mesh.surface(&mesh.outer()[usize::from(was[1] > 0.0)], angle, is[0]).radius;
                    assert!((is[0] - hem.line(angle)).abs() < 4e-6 && (-1e-5..EASE + 1e-5).contains(&(far - cloth)), "{fit:?}: vertex {i} at {is:?} is left over");
                }
                Part::Leg if up <= 0.0 => {
                    let parts = [&[mesh.parts.normals][..], &mesh.parts.weights, &mesh.parts.bones].concat();
                    assert!(near(is, was, 4e-6) && parts.iter().all(|at| made[at + 4 * i..][..4] == own[at + 4 * i..][..4]), "{fit:?}: below the hem all stays");
                    assert!((0..2).all(|k| (new.uv[i][k] - mesh.uv[i][k]).abs() <= new.wide / 65000.0 && (new.wide != mesh.wide || new.uv[i] == mesh.uv[i])));
                }
                Part::Lace => {
                    let share = mesh.shares[i][1];
                    let u = if share > 0.0 { BAND.0 + share * (BAND.1 - BAND.0) } else { mesh.uv[i][0].clamp(LOWER, BAND.0) };
                    let want = g.hem + (u - LOWER) / (BAND.1 - LOWER) * (g.edge - g.hem);
                    assert!(g.level < 1.0 || (is[0] - want).abs() < 3e-3 || (share == 0.0 && (is[0] - g.hem).abs() < LAP.0 + 1e-5), "{fit:?}: vertex {i} at {}, not {want}", is[0]);
                }
                _ => {}
            }
        }
        for &(i, j) in &same {
            // The hem is closed: the lace laps over the leg's edge and lies on it.
            if matches!((mesh.part(i), mesh.part(j)), (Part::Lace, Part::Leg) | (Part::Leg, Part::Lace)) {
                let (a, b) = if mesh.part(i) == Part::Lace { (new.places[i], new.places[j]) } else { (new.places[j], new.places[i]) };
                assert!((-1e-5..LAP.0 + 1e-5).contains(&(b[0] - a[0])) && near([0.0, a[1], a[2]], [0.0, b[1], b[2]], 4.5e-3), "{fit:?}: the hem is open: {a:?} {b:?}");
                continue;
            }
            assert!(near(new.places[i], new.places[j], 2.0 * SAME), "{fit:?}: {i} and {j} came apart: {:?} {:?}, {:?} {:?}, {:?} {:?} {:?} {:?}", new.places[i], new.places[j], mesh.part(i), mesh.part(j), mesh.places[i], mesh.places[j], mesh.shares[i], mesh.shares[j]);
        }
        // The motifs are as wide for their height as they were, but for whole repeats.
        let (rest, y) = (f64::from(crate::nylon::LACE_REST), (g.edge + g.hem) / 2.0);
        let radius = |y: f64| (0..24).map(|k| mesh.surface(&mesh.outer()[1], f64::from(k) * TAU / 24.0, y).radius).sum::<f64>() / 24.0;
        let best = (1.0 + rest) * radius(y) / radius(EDGE - 0.04) * 0.083 / (g.edge - g.hem);
        let is = f64::from(g.repeats) + rest;
        assert!((is / best).ln().abs() < 0.5, "{fit:?}: {is} repeats, not {best}");
    }
}

/// The hem's corners go by its height: from one to the next no part of the band jumps.
fn check_steps(own: &[u8]) {
    let mesh = Mesh::read(own).unwrap();
    let n = mesh.places.len();
    let mut last: Option<Mesh> = None;
    for step in 0..=560 {
        let fit = Fit { length: -step as f32 / 10.0, height: 0.0 };
        let new = Mesh::read(&mesh.made(own, fit)).unwrap();
        if let Some(last) = &last {
            for m in mesh.moving().iter().filter(|m| mesh.part(m.vertex) == Part::Lace) {
                let far = (0..3).map(|k| (new.places[m.vertex][k] - last.places[m.vertex][k]).powi(2)).sum::<f64>().sqrt();
                assert!(far < 0.006, "{fit:?}: vertex {} jumps by {far} of {n}: {:?}, {:?} to {:?}, {:?}", m.vertex, mesh.places[m.vertex], last.places[m.vertex], new.places[m.vertex], mesh.shares[m.vertex]);
            }
        }
        last = Some(new);
    }
}

#[test]
fn the_garment_goes_up_and_holds_together() {
    check(&blob());
}

#[test]
fn the_edge_is_drawn_in_and_let_out() {
    check_edge(&blob());
}

/// The shifts: what is drawn in, behind its own, less below the knee, and never
/// so much that the lace shows through a finger.
#[test]
fn what_is_drawn_in_is_drawn_nearer() {
    let depth = Depth { foot: 4.0, leg: 4.0, top: 6.0, back: 12.0, debug: 0.0 };
    let most = |length: f32, edge: f32, d: Depth| Shape { fit: Fit { length, height: 0.0 }, edge, out: 3.0, sink: 0.0 }.shifts(d, 484).band_most();
    assert_eq!((most(0.0, 4.0, depth), most(0.0, 12.0, depth), most(0.0, 0.0, Depth { back: 0.0, ..depth })), (12.0, DEEPEST, 6.0));
    assert_eq!((most(-54.0, 12.0, depth), most(-32.0, 12.0, depth)), (LOW, LOW));
    assert_eq!(most(-54.0, 4.0, Depth { top: 1.0, ..depth }), 1.0);
    for mm in [100.0, 200.0] {
        let debug = most(-54.0, 0.0, Depth { debug: mm, ..Depth::default() });
        assert!((debug - mm).abs() < 0.02 * mm, "{debug}");
    }
    assert!(Shape::default().shifts(Depth::default(), 484).none());
}

#[test]
fn it_slides_on_its_own_surface_with_the_weights_of_the_new_place() {
    let own = blob();
    let mesh = Mesh::read(&own).unwrap();
    for (length, height) in [(1.0, 0.0), (3.0, 2.0), (6.0, 0.0), (6.0, 4.0)] {
        let new = Mesh::read(&mesh.made(&own, Fit { length, height })).unwrap();
        for (i, p) in new.places.iter().enumerate().filter(|(_, p)| p[0] < TOP - 0.005) {
            let off = (p[1].abs() - 0.112).hypot(p[2] + 0.005) - wide(p[0]);
            // (The test's cone has a sharp bend at -0.48, which a smooth surface rounds off.)
            assert!((-5e-4..EASE + 0.8e-3).contains(&off), "{length} and {height}: vertex {i} at {p:?} is {off} off");
            assert!((new.skins[i].bones[9] - second(p[0])).abs() < 4.0, "{length} and {height}: vertex {i} at {p:?}: {}", new.skins[i].bones[9]);
        }
    }
}

#[test]
fn a_small_step_moves_little() {
    let own = blob();
    let mesh = Mesh::read(&own).unwrap();
    let steps: Vec<Mesh> = (0..=100).map(|i| Mesh::read(&mesh.made(&own, Fit { length: i as f32 * 0.06, height: i as f32 * 0.04 })).unwrap()).collect();
    for two in steps.windows(2) {
        let far = two[0].places.iter().zip(&two[1].places).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()).fold(0.0, f64::max);
        assert!(far < 0.0025, "a jump of {far}");
    }
}

#[test]
fn normals_and_weights_keep_their_form() {
    for w in (0..1u32 << 20).step_by(977) {
        let n = normal(w);
        assert!(normal(packed(n)).iter().zip(n).all(|(a, b)| (a - b).abs() < 5e-3), "{w:#x}");
    }
    let mut bones = [0.0; BONES];
    (bones[7], bones[3], bones[50], bones[1]) = (100.4, 100.4, 54.2, -3.0);
    assert_eq!(shared_out(&bones, 8)[..4], [(3, 101), (7, 100), (50, 54), (0, 0)]);
    assert_eq!(shared_out(&bones, 1)[..2], [(3, 255), (0, 0)]);
}

#[test]
fn the_edge_goes_up_by_the_height_too() {
    let own = blob();
    let mesh = Mesh::read(&own).unwrap();
    // (Between the rows at 0.92 and 0.96 lies the edge, at 0.945.)
    let at = |fit: Fit| {
        let new = Mesh::read(&mesh.made(&own, fit)).unwrap();
        let row = |u: f64| (0..new.places.len()).find(|&i| (new.uv[i][0] - u).abs() < 2e-4 && new.uv[i][1] > 0.01).unwrap();
        let (a, b) = (row(0.732 + 9.0 * 0.0213), row(0.732 + 10.0 * 0.0213));
        let t = (BAND.1 - new.uv[a][0]) / (new.uv[b][0] - new.uv[a][0]);
        new.places[a][0] + t * (new.places[b][0] - new.places[a][0])
    };
    let was = at(Fit::default());
    for (length, height) in [(3.0, 2.0), (6.0, 4.0), (0.0, 1.0)] {
        let up = at(Fit { length, height }) - was;
        assert!((up * 100.0 - f64::from(length + height)).abs() < 0.02, "{length} and {height}: {up}");
    }
}

#[test]
fn another_mesh_is_left_alone() {
    assert!(Mesh::read(&[0; 64]).is_none() && Mesh::read(&[0; 4096]).is_none());
    let mut b = blob();
    b[0x6C] = 2;
    assert!(Mesh::read(&b).is_none());
}

/// The title's own, from a folder of the three blobs as `<length>.bin`. What
/// 1.1.1 made of them may lie beside them, as `<length>.<length>-<height>.ref`.
#[test]
#[ignore = "needs LUCIA_NYLON_MESHES: a folder with the garment's vertex buffers"]
fn the_titles_meshes() {
    let dir = std::path::PathBuf::from(std::env::var_os("LUCIA_NYLON_MESHES").unwrap());
    let one = |k: &Known| {
        let own = std::fs::read(dir.join(format!("{}.bin", k.len))).unwrap();
        assert_eq!((own.len(), hash(&own[..HEAD]), hash(&own)), (k.len, k.head, k.all));
        let mesh = Mesh::read(&own).unwrap();
        let mut same = 0;
        for fit in fits() {
            if let Ok(was) = std::fs::read(dir.join(format!("{}.{}-{}.ref", k.len, fit.length, fit.height))) {
                let is = mesh.made(&own, fit);
                assert!(is == was || fit.length > 0.0, "{fit:?}: not as 1.1.1 had it");
                // Since 1.3.1 a longer leg may lie further out; all else is as it was.
                let (a, b) = (Mesh::read(&was).unwrap(), Mesh::read(&is).unwrap());
                for i in 0..mesh.places.len() {
                    let (p, q) = (a.places[i], b.places[i]);
                    let c = middle(p[0]);
                    let out = (q[1].abs() - c[0]).hypot(q[2] - c[1]) - (p[1].abs() - c[0]).hypot(p[2] - c[1]);
                    let may = if mesh.shares[i][1] == 0.0 { EASE + 1e-5 } else { 1e-5 };
                    assert!((p[0] - q[0]).abs() < 1e-5 && out > -1e-5 && out < may && a.skins[i].bones == b.skins[i].bones, "{fit:?}: vertex {i}: {p:?} {q:?}");
                }
                same += 1;
            }
        }
        let checks: [fn(&[u8]); 5] = [check, check_edge, check_sink, check_down, check_steps];
        std::thread::scope(|s| checks.map(|c| { let own = &own; s.spawn(move || c(own)) }).into_iter().for_each(|t| t.join().unwrap()));
        let began = std::time::Instant::now();
        mesh.made(&own, Shape { fit: Fit { length: -54.0, height: -5.8 }, edge: 4.0, out: 3.0, sink: 12.0 });
        println!("{}: {} vertices, {same} fits as 1.1.1, an ankle sock made in {:?}", k.len, mesh.places.len(), began.elapsed());
        let Some(to) = std::env::var_os("LUCIA_NYLON_MESHES_TO").map(std::path::PathBuf::from) else { return };
        let mut all: Vec<Shape> = (-56..=6).map(|l| Shape { fit: Fit { length: l as f32, height: 0.0 }, edge: 4.0, out: 3.0, sink: 12.0 }).collect();
        all.extend((0..5).map(|i| Shape { fit: crate::menu::values::stop(i), edge: 4.0, out: 3.0, sink: 12.0 }));
        all.push(Shape { fit: Fit { length: 3.5, height: 4.0 }, edge: 4.0, out: 3.0, sink: 12.0 });
        // (The whole range, for the measurements against the bare leg.)
        for l in (-56..=6).step_by(4).chain([6, 4, 0]) {
            for tall in [12.3, 10.0, 8.7, 8.3, 7.0, 5.2, 3.0, 1.5] {
                let height = ((tall - TALL) * 10.0).round() / 10.0;
                all.push(Shape { fit: Fit { length: l as f32, height }, edge: 1.0, out: 3.0, sink: 12.0 });
            }
        }
        let depth = Depth { foot: 4.0, leg: 4.0, top: 6.0, back: 12.0, debug: 0.0 };
        for shape in all.into_iter().map(|s| s.under(depth)) {
            std::fs::write(to.join(format!("{}.{}_{}.out", k.len, shape.fit.length, shape.fit.height)), mesh.made(&own, shape)).unwrap();
            let shifts = shape.shifts(depth, 484);
            std::fs::write(to.join(format!("{}_{}.shift", shape.fit.length, shape.fit.height)), shifts.bytes()).unwrap();
        }
    };
    std::thread::scope(|s| KNOWN.iter().map(|k| s.spawn(|| one(k))).collect::<Vec<_>>().into_iter().for_each(|t| t.join().unwrap()));
}
