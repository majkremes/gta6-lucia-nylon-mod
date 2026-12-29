//! `smoothing`: how the nylon's holes are kept from showing as dots.
//!
//! The cloth is seen through because pixels of it are left out, and the
//! upscaler blends them over a few frames. With few lines the pixels are too
//! large for that. Then another pattern takes turns, and part of the holes is
//! filled in the colour that skin and thread have together ([`Smooth`]).
//!
//! Less than all of them left dots at 1080 lines in the game: 85% many, 93% a thin
//! grid on shins and feet. How much it is at 1440 is from an offline model of a
//! temporal upscaler (not DLSS itself).

use std::time::{Duration, Instant};

use crate::nylon::Smooth;

/// The setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Smoothing {
    /// By the size of the picture.
    #[default]
    Auto,
    /// As 1.4.2 has it.
    Off,
    Strong,
}

impl Smoothing {
    pub const ALL: [Smoothing; 3] = [Smoothing::Auto, Smoothing::Off, Smoothing::Strong];

    pub fn name(self) -> &'static str {
        ["Auto", "Off", "Strong"][self as usize]
    }

    pub fn parse(text: &str) -> Option<Smoothing> {
        Self::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(text.trim()))
    }
}

/// Lucia's skin, sRGB, without light, and the power [`Smooth::blend`]: worked out
/// together from pictures of the game (thigh, knee and shin, with a known cover
/// and shine, off and filled at 85% and 93%), so that the leg stays as light and in the colour
/// it has without a fill. The one goes with the other.
pub const SKIN: [u8; 3] = [0xa8, 0x76, 0x5c];
pub const BLEND: f32 = 1.6;
/// What `skin_tone` was in the ini of the test versions before, for another way
/// of mixing: nobody's choice.
pub const EARLIER: [[u8; 3]; 2] = [[0x8f, 0x66, 0x50], [0x8a, 0x67, 0x58]];

/// The share of the holes that *Strong* fills.
const STRONG: f32 = 1.0;
/// Up to so many lines *Auto* fills such a share; with more it does nothing.
const STEPS: [(u32, f32); 2] = [(1260, STRONG), (1800, 0.4)];
/// A picture this near to a limit stays on the side it is on.
const MARGIN: f32 = 0.04;
/// Another size counts once it has stayed so long.
const REST: Duration = Duration::from_secs(1);

/// The step of a picture; `STEPS.len()`: none is needed.
fn step(lines: u32) -> usize {
    STEPS.iter().position(|(most, _)| lines <= *most).unwrap_or(STEPS.len())
}

/// Follows the size of the picture without going to and fro.
#[derive(Debug, Clone, Copy, Default)]
pub struct Auto {
    size: Option<(u32, u32)>,
    step: Option<usize>,
    waits: Option<(usize, Instant)>,
}

impl Auto {
    /// Takes the size the picture has now; whether another step counts.
    pub fn see(&mut self, size: Option<(u32, u32)>, now: Instant) -> bool {
        let Some((w, h)) = size.filter(|(w, h)| *w > 0 && *h > 0) else { return false };
        self.size = Some((w, h));
        let to = step(h);
        let Some(at) = self.step else {
            self.step = Some(to);
            return true;
        };
        // (The limit that lies next to where it is.)
        let limit = STEPS[if to > at { at } else { at.saturating_sub(1) }].0 as f32;
        let near = (h as f32 - limit).abs() <= limit * MARGIN;
        if to == at || (to.abs_diff(at) == 1 && near) {
            self.waits = None;
            return false;
        }
        match self.waits {
            Some((step, since)) if step == to => {
                if now.duration_since(since) < REST {
                    return false;
                }
                (self.step, self.waits) = (Some(to), None);
                true
            }
            _ => {
                self.waits = Some((to, now));
                false
            }
        }
    }

    /// Whether it is so many lines that nothing is needed, and whether so few
    /// that *Auto* is as *Strong*.
    pub fn ends(&self) -> (bool, bool) {
        (self.step == Some(STEPS.len()), self.step == Some(0))
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        self.size
    }

    /// What `mode` comes to at this size; none: the cloth is as in 1.4.2. (So
    /// it is as long as the size is not known.)
    pub fn smooth(&self, mode: Smoothing, skin: [u8; 3]) -> Option<Smooth> {
        let fill = match mode {
            Smoothing::Off => return None,
            Smoothing::Strong => STRONG,
            Smoothing::Auto => STEPS.get(self.step?)?.1,
        };
        Some(Smooth { fill, skin, blend: BLEND })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_goes_by_the_lines() {
        let now = Instant::now();
        for (size, fill) in [((1280, 720), Some(1.0)), ((1600, 900), Some(1.0)), ((1920, 1080), Some(1.0)), ((1920, 1200), Some(1.0)), ((2560, 1080), Some(1.0)), ((2560, 1440), Some(0.4)), ((3840, 2160), None), ((3840, 1600), Some(0.4)), ((5120, 2880), None)] {
            let mut a = Auto::default();
            assert_eq!(a.smooth(Smoothing::Auto, SKIN), None, "not known yet");
            assert!(a.see(Some(size), now) && !a.see(Some(size), now));
            assert_eq!(a.smooth(Smoothing::Auto, SKIN).map(|s| s.fill), fill, "{size:?}");
            assert_eq!((a.smooth(Smoothing::Off, SKIN), a.smooth(Smoothing::Strong, SKIN).map(|s| s.fill)), (None, Some(STRONG)));
        }
    }

    #[test]
    fn it_follows_and_does_not_flicker() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut a = Auto::default();
        a.see(Some((3840, 2160)), start);
        // Another size for a moment, or none, is nothing.
        assert!(!a.see(Some((1920, 1080)), at(100)) && !a.see(None, at(200)) && !a.see(Some((3840, 2160)), at(900)) && !a.see(Some((1920, 1080)), at(1200)));
        assert!(!a.see(Some((1920, 1080)), at(2100)) && a.see(Some((1920, 1080)), at(2300)));
        assert_eq!(a.smooth(Smoothing::Auto, SKIN).unwrap().fill, STRONG);
        // To and fro at a limit: it stays.
        for i in 0..40 {
            assert!(!a.see(Some((2240, 1255 + i % 2 * 12)), at(3000 + 2000 * u64::from(i))));
        }
        let mut b = Auto::default();
        b.see(Some((2240, 1267)), start);
        assert!((0..40).all(|i| !b.see(Some((2240, 1267 - i % 2 * 12)), at(3000 + 2000 * u64::from(i)))));
        // Far past it, it goes, both ways.
        assert!(!a.see(Some((2560, 1440)), at(100_000)) && a.see(Some((2560, 1440)), at(101_100)));
        assert!(!a.see(Some((1280, 720)), at(102_000)) && a.see(Some((1280, 720)), at(103_100)));
    }

    #[test]
    fn its_names_go_there_and_back() {
        for s in Smoothing::ALL {
            assert_eq!(Smoothing::parse(&s.name().to_lowercase()), Some(s));
        }
        assert_eq!((Smoothing::parse("on"), Smoothing::default()), (None, Smoothing::Auto));
    }
}
