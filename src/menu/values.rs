//! What the sliders show, and what it is in the ini.

use crate::fit::{Fit, HEIGHT, LENGTH, TALL};
use crate::nylon::Look;

/// The sliders of the garment itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Length,
    Height,
}

impl Part {
    pub fn words(self) -> [&'static str; 3] {
        match self {
            Part::Length => ["Length", "Ankle", "Thigh"],
            Part::Height => ["Lace height", "Narrow", "Tall"],
        }
    }

    fn ends(self) -> (f32, f32) {
        [LENGTH, HEIGHT][self as usize]
    }

    /// Where on its slider a fit is, 0..1.
    pub fn at(self, fit: Fit) -> f32 {
        let (least, most) = self.ends();
        ((self.of(fit) - least) / (most - least)).clamp(0.0, 1.0)
    }

    /// The centimetres of a place on it.
    pub fn there(self, at: f32) -> f32 {
        let (least, most) = self.ends();
        least + at * (most - least)
    }

    pub fn of(self, fit: Fit) -> f32 {
        [fit.length, fit.height][self as usize]
    }

    /// Sets it, by whole millimetres.
    pub fn set(self, fit: &mut Fit, cm: f32) {
        let (least, most) = self.ends();
        // (Not -0.)
        let cm = (cm * 10.0).round().clamp(least * 10.0, most * 10.0) / 10.0 + 0.0;
        *[&mut fit.length, &mut fit.height][self as usize] = cm;
    }

    pub fn says(self, fit: Fit) -> String {
        match (self, self.of(fit)) {
            // (What one sees is the real height.)
            (Part::Height, cm) => format!("{:.1} cm", TALL + cm),
            (_, 0.0) => "0.0 cm".into(),
            // (The font has no minus sign; its en dash looks the same.)
            (_, cm) if cm < 0.0 => format!("\u{2013}{:.1} cm", -cm),
            (_, cm) => format!("+{cm:.1} cm"),
        }
    }
}

/// The lengths with a button: the name, and length and height in centimetres.
pub const STOPS: [(&str, Fit); 5] = [
    ("Thigh", Fit { length: 0.0, height: 0.0 }),
    ("Over-knee", Fit { length: -13.0, height: 6.5 - TALL }),
    ("Knee-high", Fit { length: -32.0, height: 5.0 - TALL }),
    ("Calf", Fit { length: -42.0, height: 4.0 - TALL }),
    ("Ankle", Fit { length: -54.0, height: 2.5 - TALL }),
];

/// What a button sets, by whole millimetres as the sliders do.
pub fn stop(i: usize) -> Fit {
    let mut fit = Fit::default();
    Part::Length.set(&mut fit, STOPS[i].1.length);
    Part::Height.set(&mut fit, STOPS[i].1.height);
    fit
}

/// The button nearest to a length.
pub fn nearest(fit: Fit) -> usize {
    let off = |i: &usize| (STOPS[*i].1.length - fit.length).abs();
    (0..STOPS.len()).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slide {
    Front,
    Side,
    Width,
    Shine,
    Brightness,
    Amount,
    Twinkle,
    Toe,
    Film,
}

impl Slide {
    pub const ALL: [Slide; 9] =
        [Slide::Front, Slide::Side, Slide::Width, Slide::Shine, Slide::Brightness, Slide::Amount, Slide::Twinkle, Slide::Toe, Slide::Film];

    /// Its name, and what its ends mean.
    pub fn words(self) -> [&'static str; 3] {
        match self {
            Slide::Front => ["Front coverage", "More skin", "Solid"],
            Slide::Side => ["Side coverage", "More skin", "Solid"],
            Slide::Width => ["Shading width", "Wide and soft", "Thin outline"],
            Slide::Shine => ["Shine", "Matte", "Glossy"],
            Slide::Brightness => ["Brightness", "Off", "Bright"],
            Slide::Amount => ["Amount", "Few", "Many"],
            Slide::Twinkle => ["Twinkle", "Steady", "Lively"],
            Slide::Toe => ["Reinforced toe, heel and waistband", "Sheer", "Solid"],
            Slide::Film => ["Wet film", "Dry", "Oily"],
        }
    }

    fn of(self, l: &mut Look) -> &mut f32 {
        match self {
            Slide::Front => &mut l.centre,
            Slide::Side => &mut l.edge,
            Slide::Width => &mut l.power,
            Slide::Shine => &mut l.sheen,
            Slide::Brightness => &mut l.glitter,
            Slide::Amount => &mut l.density,
            Slide::Twinkle => &mut l.twinkle,
            Slide::Toe => &mut l.toe,
            Slide::Film => &mut l.film,
        }
    }

    /// The whole percent that shows a look's value.
    pub fn percent(self, look: &Look) -> i32 {
        let v = *self.of(&mut look.clone());
        let p = match self {
            // `edge_power` 0.1..8, evenly; the least is 0.1, not 0.
            Slide::Width if v < 0.16 => (v - 0.1) / 0.03,
            Slide::Width => v * 12.5,
            // `glitter_density` 0..1000, by the root: 20 is 14%, 200 is 45%.
            Slide::Amount => (v / 1000.0).max(0.0).sqrt() * 100.0,
            _ => v * 100.0,
        };
        (p.round() as i32).clamp(0, 100)
    }

    /// Sets the value a percent stands for.
    pub fn set(self, look: &mut Look, percent: i32) {
        let p = percent.clamp(0, 100) as f32;
        *self.of(look) = match self {
            Slide::Width if p < 2.0 => 0.1 + 0.03 * p,
            Slide::Width => p / 12.5,
            Slide::Amount => p * p / 10.0,
            _ => p / 100.0,
        };
    }
}

/// Hue 0..1, saturation and value of a colour.
pub fn hsv([r, g, b]: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    let h = if d == 0.0 {
        0.0
    } else if most == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if most == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if most == 0.0 { 0.0 } else { d / most }, most]
}

pub fn from_hsv([h, s, v]: [f32; 3]) -> [u8; 3] {
    [5.0, 3.0, 1.0].map(|n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percent_is_one_value_and_back() {
        for s in Slide::ALL {
            let mut last = -1.0;
            for p in 0..=100 {
                let mut l = Look::default();
                s.set(&mut l, p);
                assert_eq!(s.percent(&l), p, "{s:?}");
                let v = *s.of(&mut l);
                assert!(v > last, "{s:?} {p}");
                last = v;
                // What is saved gives the same percent; and it is within the
                // ini's limits, which are said of otherwise.
                let mut again = Look::default();
                for (key, value) in l.settings() {
                    again.take(&format!("{key} = {value}")).unwrap();
                }
                assert_eq!(s.percent(&again), p, "{s:?}");
            }
        }
    }

    #[test]
    fn the_designs_numbers() {
        let look = |f: fn(&mut Look)| {
            let mut l = Look::default();
            f(&mut l);
            l
        };
        for (power, p) in [(2.0, 25), (2.5, 31), (6.65, 83), (7.35, 92), (8.0, 100), (0.1, 0)] {
            let mut l = look(|_| {});
            l.power = power;
            assert_eq!(Slide::Width.percent(&l), p);
        }
        for (density, p) in [(0.0, 0), (20.0, 14), (125.0, 35), (200.0, 45), (450.0, 67), (1000.0, 100)] {
            let mut l = look(|_| {});
            l.density = density;
            assert_eq!(Slide::Amount.percent(&l), p);
        }
        assert_eq!(Slide::Front.percent(&look(|l| l.centre = 0.55)), 55);
    }

    #[test]
    fn a_colour_comes_back() {
        for i in 0..4096u32 {
            let c = [(i & 15) as u8 * 17, (i >> 4 & 15) as u8 * 17, (i >> 8) as u8 * 17];
            assert_eq!(from_hsv(hsv(c)), c);
        }
    }
}
