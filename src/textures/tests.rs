//! Without the title's data: what needs its textures is not here (README, "Tests").

use super::*;
use crate::nylon::band::tests::{alpha_file, height_file};

fn den40() -> Look {
    crate::settings::parse(crate::settings::SHIPPED).0.profile("den40").unwrap().unwrap()
}

#[test]
fn a_level_is_found_whatever_its_pitch() {
    let (row, rows) = Kind::Bc7.shape(16);
    assert_eq!((row, rows), (64, 4));
    let own: Vec<u8> = (0..row * rows).map(|i| (i * 7) as u8).collect();
    let known = [Known { texture: Texture::Mask, level: 5, kind: Kind::Bc7, side: 16, row: hash(START, &own[..row]), all: hash(START, &own) }];
    for pitch in [row, 256, 320] {
        let mut memory = vec![0xEE; pitch * rows];
        for (y, r) in own.chunks_exact(row).enumerate() {
            memory[y * pitch..][..row].copy_from_slice(r);
        }
        // SAFETY: the buffer has all rows.
        unsafe {
            assert_eq!(find(&known, memory.as_ptr(), pitch, 16, Kind::Bc7), Some((0, own.clone())));
            assert_eq!(find(&known, memory.as_ptr(), pitch, 16, Kind::Bc3), None);
            assert_eq!(find(&known, memory.as_ptr(), row - 1, 16, Kind::Bc7), None);
            // The first row alone is not enough.
            memory[pitch] ^= 1;
            assert_eq!(find(&known, memory.as_ptr(), pitch, 16, Kind::Bc7), None);
            assert_eq!(search(&known, memory.as_ptr(), pitch, 16, Kind::Bc7), Err(Some(0)));
            memory[0] ^= 1;
            assert_eq!(search(&known, memory.as_ptr(), pitch, 16, Kind::Bc7), Err(None));
        }
    }
}

#[test]
fn small_levels_count_only_behind_their_finer_one() {
    let seen = Seen::default();
    let k = |level: u32| KNOWN.iter().find(|k| (k.texture, k.level) == (Texture::Sheen, level)).unwrap();
    assert!(!seen.admits(1, k(5)));
    // 256 128 64 32 | 16 8 4
    for level in 3..7 {
        assert!(seen.admits(1, k(level)), "level {level}");
    }
    assert!(!seen.admits(2, k(4)));
    assert!(!seen.admits(1, k(4)), "one level twice, but not backwards");
}

#[test]
fn a_key_tells_what_a_look_changes() {
    let look = Look::default();
    let of = |look, follow| Textures::new(Garment::Combfix, Shown { look, follow, ..Default::default() });
    let base = of(Some(look), false);
    let keys = |t: &Textures| [Texture::Mask, Texture::Diffuse, Texture::Sheen, Texture::Normal].map(|x| t.key(x));
    let same = |other: Textures| keys(&base).iter().zip(keys(&other)).map(|(a, b)| *a == b).collect::<Vec<_>>();
    assert_eq!(same(of(Some(look), false)), [true; 4]);
    assert_eq!(same(of(Some(look), true)), [false, true, true, true]);
    assert_eq!(same(of(Some(Look { sheen: 0.9, ..look }), false)), [true, true, false, true]);
    assert_eq!(same(of(Some(Look { glitter: 0.5, ..look }), false)), [false, true, false, true]);
    assert_eq!(same(of(Some(Look { film: 0.5, ..look }), false)), [false, true, false, true]);
    assert_eq!(same(of(None, false)), [false; 4]);
    assert!(keys(&base).iter().all(|k| *k != 0));
}

/// Smoothing is in the masks and in the shine alone, and off is as without it.
#[test]
fn smoothing_is_in_the_mask_and_the_shine() {
    let keys = |g: Garment, look, smooth| {
        let way = Way { smooth, ..Way::default() };
        let t = Textures::new(g, Shown { look, way, ..Default::default() });
        Texture::ALL.map(|x| t.key(x))
    };
    let on = |fill, skin| Some(crate::nylon::Smooth { fill, skin, blend: crate::smoothing::BLEND });
    for g in Garment::ALL {
        let off = keys(g, Some(den40()), None);
        let some = keys(g, Some(den40()), on(0.6, [1, 2, 3]));
        for t in Texture::ALL.into_iter().filter(|t| t.garment() == g) {
            let touched = matches!(t, Texture::NetMask | Texture::Mask | Texture::NetSheen | Texture::Sheen);
            assert_eq!(off[t as usize] != some[t as usize], touched, "{t:?}");
        }
        assert_ne!(some, keys(g, Some(den40()), on(0.4, [1, 2, 3])));
        assert_ne!(some, keys(g, Some(den40()), on(0.6, [1, 2, 4])));
        let other = on(0.6, [1, 2, 3]).map(|s| crate::nylon::Smooth { blend: 2.0, ..s });
        assert_ne!(some, keys(g, Some(den40()), other));
        assert_eq!(keys(g, None, None), keys(g, None, on(0.6, [1, 2, 3])), "the game's own look");
    }
}

/// While smoothing does something, the setting of the dither steps changes no
/// byte (but for 1, which stands still); without it, it does.
#[test]
fn smoothing_is_the_same_with_all_dither_steps() {
    for g in Garment::ALL {
        let made = |steps, smooth| {
            let way = Way { steps, smooth, ..Way::default() };
            let t = Textures::new(g, Shown { look: Some(den40()), way, ..Default::default() });
            let of = KNOWN.iter().filter(|k| k.texture.garment() == g);
            of.map(|k| {
                let (row, rows) = k.kind.shape(k.side);
                t.level(k.texture, k.level, &vec![0; (row * rows) as usize])
            }).collect::<Vec<_>>()
        };
        let smooth = Some(crate::nylon::Smooth { fill: 0.85, skin: crate::smoothing::SKIN, blend: crate::smoothing::BLEND });
        let (on, off) = (made(8, smooth), made(8, None));
        assert!(on.iter().flatten().count() > 5 && on != off);
        for steps in [4, 16, 32] {
            assert!(made(steps, smooth) == on && made(steps, None) != off, "{g:?} {steps}");
        }
    }
}

/// What the keys tell apart: a map is written again only for what it shows.
#[test]
fn a_key_tells_what_the_band_changes() {
    let alpha = Pattern::parse(&alpha_file(|x, _| x as u8)).unwrap();
    let raised = alpha.clone().raised(&height_file(|x, _| x as f32 / 512.0)).unwrap();
    for look in [None, Some(Look::default())] {
        let keys = |pattern: Option<&Pattern>, cut: Option<u32>, relief: f32| {
            let t = Textures::new(Garment::Combfix, Shown { look, pattern: pattern.cloned(), cut: cut.map(Cut::straight), relief, ..Default::default() });
            [Texture::Mask, Texture::Diffuse, Texture::Sheen, Texture::Normal].map(|x| t.key(x))
        };
        let differ = |a: [u64; 4], b: [u64; 4]| std::array::from_fn(|i| a[i] != b[i]);
        let base = keys(None, None, 1.0);
        assert_eq!(differ(base, keys(None, None, 2.0)), [false; 4]);
        assert_eq!(differ(base, keys(None, Some(484), 1.0)), [true, true, false, true]);
        assert_eq!(differ(base, keys(Some(&alpha), None, 1.0)), [true; 4]);
        let on = keys(Some(&raised), Some(484), 1.0);
        assert_eq!(differ(on, keys(Some(&raised), Some(480), 1.0)), [true, true, false, true]);
        assert_eq!(differ(on, keys(Some(&raised), Some(484), 0.5)), [false, false, false, true]);
        assert_eq!(differ(on, keys(Some(&raised.clone().smooth()), Some(484), 1.0))[2], true);
    }
}

#[test]
fn the_foots_shift_is_in_the_mask_alone() {
    let keys = |g: Garment, look, mm: f32| {
        let shifts = Shifts::new([mm, mm], [mm; crate::nylon::PLACES], 426, 1);
        let t = Textures::new(g, Shown { look, shifts, ..Default::default() });
        Texture::ALL.map(|x| t.key(x))
    };
    let (none, four) = (keys(Garment::Combfix, Some(den40()), 0.0), keys(Garment::Combfix, Some(den40()), 4.0));
    for t in Texture::ALL.into_iter().filter(|t| t.garment() == Garment::Combfix) {
        assert_eq!(none[t as usize] != four[t as usize], t == Texture::Mask, "{t:?}");
    }
    // With the game's own look too: that needs the marks as well.
    let (none, four) = (keys(Garment::Combfix, None, 0.0), keys(Garment::Combfix, None, 4.0));
    assert!(none.iter().all(|k| *k == 1) && four[Texture::Mask as usize] != 1);
    assert_eq!(Texture::ALL.into_iter().filter(|t| four[*t as usize] != 1).count(), 1);
}
