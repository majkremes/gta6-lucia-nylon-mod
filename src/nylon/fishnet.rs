//! The fishnet's textures: whole levels, nothing of the title's is kept.

use super::*;

const MASK_SIDE: u32 = 512;
const SHEEN_SIDE: u32 = 256;

/// The waistband's strip of the mask, and the print of the sole beside the
/// net: the toes are its upper end.
fn reinforced(x: u32, y: u32) -> f32 {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    if y < 224.0 {
        return if x > 490.0 { 1.0 } else { 0.0 };
    }
    let ramp = |v: f32, from: f32, till: f32| ((v - from) / (till - from)).clamp(0.0, 1.0);
    let sole = ramp(x, 404.0, 420.0) * ramp(y, 224.0, 236.0);
    sole * (1.0 - 0.65 * ramp(y, 290.0, 340.0))
}

/// Whether texel `x`, `y` of a square of two texels a cell is a sparkle's.
fn sparkles(look: &Look, x: u32, y: u32) -> bool {
    speck(look, y / 2 * mark::CELLS + x / 2) == Some((y & 1) * 2 + (x & 1))
}

/// The 8 levels of the mask (A8): whole cloth for the passes without our code.
pub fn mask(look: &Look, way: Way) -> Vec<Vec<u8>> {
    let side = MASK_SIDE as usize;
    let at = |i: usize| (i as u32 % MASK_SIDE, i as u32 / MASK_SIDE);
    let mut toe: Vec<f32> = (0..side * side).map(at).map(|(x, y)| reinforced(x, y)).collect();
    // (A texel of the sheen map is two of the mask's.)
    let mut specks: Vec<f32> = (0..side * side).map(at).map(|(x, y)| f32::from(u8::from(sparkles(look, x / 2, y / 2)))).collect();
    let mut levels = Vec::new();
    let mut s = side;
    while s > 4 {
        let texel = |(toe, speck): (&f32, &f32)| {
            // (Not a mean: between the two lies the reinforced cloth.)
            if *speck >= 0.5 { mark::SPECK } else { mark::BODY + (toe * f32::from(mark::TOE - mark::BODY)).round() as u8 }
        };
        levels.push(toe.iter().zip(&specks).map(texel).collect());
        (toe, specks) = (halved(&toe, s), halved(&specks, s));
        s /= 2;
    }
    if let (Some(smooth), Some(level)) = (way.smooth, levels.last_mut()) {
        let level: &mut Vec<u8> = level;
        for (i, texel) in smooth.texels().into_iter().enumerate() {
            let (x, y) = right_half(mark::SMOOTH + i);
            level[y / 2 * 8 + x / 2] = texel;
        }
    }
    levels.push(marks(look, way).to_vec());
    levels
}

/// The 7 levels of the map of the metalness and roughness (BC7).
pub fn sheen(look: &Look, way: Way) -> Vec<Vec<u8>> {
    let ends = sheens(look, way);
    let mut s = SHEEN_SIDE as usize;
    let at = |i: usize| (i as u32 % SHEEN_SIDE, i as u32 / SHEEN_SIDE);
    let mut shares: Vec<f32> = (0..s * s).map(at).map(|(x, y)| f32::from(u8::from(sparkles(look, x, y)))).collect();
    let mut levels = Vec::new();
    while s >= 4 {
        let block = |block: usize| {
            let first = block / (s / 4) * 4 * s + block % (s / 4) * 4;
            bc7(ends, std::array::from_fn(|i| shares[first + i / 4 * s + i % 4]))
        };
        levels.push((0..(s / 4) * (s / 4)).flat_map(block).collect());
        shares = halved(&shares, s);
        s /= 2;
    }
    levels
}

/// The 8 levels of a normal map (BC5) without the net's threads.
pub fn normal() -> Vec<Vec<u8>> {
    let block = [0x80, 0x80, 0, 0, 0, 0, 0, 0].repeat(2);
    (0..8).map(|m| block.repeat((MASK_SIDE >> m).div_ceil(4).pow(2) as usize)).collect()
}
