//! The panel's picture, drawn by the CPU: rounded boxes, lines and Inter, all
//! with smooth edges, into premultiplied RGBA. Colours are mixed as sRGB
//! values, as browsers do, for the design was made in one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, GlyphId, point};

/// Red, green, blue and coverage, 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colour(pub f32, pub f32, pub f32, pub f32);

pub const fn rgb(hex: u32) -> Colour {
    Colour((hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0)
}

pub const fn white(a: f32) -> Colour {
    Colour(1.0, 1.0, 1.0, a)
}

pub const fn black(a: f32) -> Colour {
    Colour(0.0, 0.0, 0.0, a)
}

impl From<[u8; 3]> for Colour {
    fn from([r, g, b]: [u8; 3]) -> Colour {
        Colour(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    /// Smaller by `d` on each side.
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn within(&self, o: &Rect) -> bool {
        self.x >= o.x && self.y >= o.y && self.right() <= o.right() && self.bottom() <= o.bottom()
    }
}

/// The weights of Inter in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

struct Loaded {
    font: FontRef<'static>,
    /// By pair of letters, in thousandths of the size.
    kern: HashMap<(char, char), f32>,
}

static FACES: LazyLock<[Loaded; 4]> = LazyLock::new(|| {
    let files: [(&[u8], &[u8]); 4] = [
        (include_bytes!("../../font/Inter-Regular.ttf"), include_bytes!("../../font/Inter-Regular.kern")),
        (include_bytes!("../../font/Inter-Medium.ttf"), include_bytes!("../../font/Inter-Medium.kern")),
        (include_bytes!("../../font/Inter-SemiBold.ttf"), include_bytes!("../../font/Inter-SemiBold.kern")),
        (include_bytes!("../../font/Inter-Bold.ttf"), include_bytes!("../../font/Inter-Bold.kern")),
    ];
    files.map(|(font, kern)| {
        let letter = |a, b| char::from_u32(u32::from(u16::from_le_bytes([a, b]))).unwrap_or(' ');
        let pair = |p: &[u8]| ((letter(p[0], p[1]), letter(p[2], p[3])), f32::from(i16::from_le_bytes([p[4], p[5]])) / 1000.0);
        Loaded { font: FontRef::try_from_slice(font).expect("the font of the DLL"), kern: kern.chunks_exact(6).map(pair).collect() }
    })
});

impl Face {
    fn loaded(self) -> &'static Loaded {
        &FACES[self as usize]
    }

    pub fn has(self, c: char) -> bool {
        self.loaded().font.glyph_id(c).0 != 0
    }

    /// Where each letter begins, and the end, in sizes of the font. Figures are
    /// all as wide as a 0 if `figures`.
    fn places(self, text: &str, figures: bool) -> (Vec<(GlyphId, f32)>, f32) {
        let l = self.loaded();
        let em = l.font.units_per_em().unwrap_or(2048.0);
        let wide = |g| l.font.h_advance_unscaled(g) / em;
        let (mut at, mut last, mut out) = (0.0, None, Vec::new());
        for c in text.chars() {
            let g = l.font.glyph_id(c);
            if figures && c.is_ascii_digit() {
                let cell = wide(l.font.glyph_id('0'));
                out.push((g, at + (cell - wide(g)) / 2.0));
                at += cell;
                last = None;
                continue;
            }
            at += last.and_then(|a| l.kern.get(&(a, c))).copied().unwrap_or(0.0);
            out.push((g, at));
            at += wide(g);
            last = Some(c);
        }
        (out, at)
    }
}

/// How a text is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub face: Face,
    pub size: f32,
    pub figures: bool,
    /// Between letters, in sizes.
    pub track: f32,
}

pub const fn style(face: Face, size: f32) -> Style {
    Style { face, size, figures: false, track: 0.0 }
}

impl Style {
    pub fn width(&self, text: &str) -> f32 {
        (self.face.places(text, self.figures).1 + self.track * text.chars().count() as f32) * self.size
    }

    /// `text`, cut with `…` where it is wider than `most`.
    pub fn fitted(&self, text: &str, most: f32) -> String {
        if self.width(text) <= most {
            return text.to_string();
        }
        let mut cut: Vec<char> = text.chars().collect();
        while cut.pop().is_some() {
            let short = cut.iter().collect::<String>().trim_end().to_string() + "…";
            if self.width(&short) <= most {
                return short;
            }
        }
        String::new()
    }
}

/// A letter's coverage: its place by the pen, its size, a byte a pixel.
struct Letter {
    at: (i32, i32),
    size: (usize, usize),
    cover: Vec<f32>,
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Pixels to a unit of the design.
    pub scale: f32,
    /// What everything drawn is multiplied by: less for what is disabled.
    pub alpha: f32,
    /// The rows of the part, of `height`.
    pub px: Vec<[u8; 4]>,
    /// Which part of how many this canvas draws, from above, and its first row.
    part: (usize, usize),
    top: usize,
    letters: RefCell<HashMap<(Face, u32, u16, u8), Letter>>,
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas::part(0, 1)
    }

    /// One that draws only the `i`-th of `n` equal parts: each for a thread.
    pub fn part(i: usize, n: usize) -> Canvas {
        Canvas { width: 0, height: 0, scale: 1.0, alpha: 1.0, px: Vec::new(), part: (i, n), top: 0, letters: RefCell::default() }
    }

    fn rows(&self) -> std::ops::Range<usize> {
        self.top..self.top + self.px.len() / self.width.max(1)
    }

    /// `rows` as far as they are of this part.
    fn own(&self, rows: std::ops::Range<usize>) -> std::ops::Range<usize> {
        let own = self.rows();
        rows.start.max(own.start)..rows.end.min(own.end)
    }

    /// An empty picture of `w` x `h` units.
    pub fn start(&mut self, w: f32, h: f32, scale: f32) {
        if self.scale != scale {
            self.letters.borrow_mut().clear();
        }
        (self.width, self.height, self.scale, self.alpha) = ((w * scale).round() as usize, (h * scale).round() as usize, scale, 1.0);
        self.px.clear();
        let (i, n) = self.part;
        self.top = self.height * i / n;
        self.px.resize(self.width * (self.height * (i + 1) / n - self.top), [0; 4]);
    }

    fn put(px: &mut [u8; 4], c: Colour, cover: f32) {
        let a = c.3 * cover;
        if a <= 0.0 {
            return;
        }
        let rest = 1.0 - a;
        for (to, from) in px.iter_mut().zip([c.0, c.1, c.2, 1.0]) {
            *to = (from.min(1.0) * a * 255.0 + f32::from(*to) * rest + 0.5) as u8;
        }
    }

    /// (Edges on whole pixels: equal boxes look equal.)
    fn snapped(&self, r: Rect) -> Rect {
        let at = |v: f32| (v * self.scale).round();
        Rect::new(at(r.x), at(r.y), at(r.right()) - at(r.x), at(r.bottom()) - at(r.y))
    }

    /// Each pixel in the box of `r` (in pixels) grown by `more`, with its
    /// distance from the rounded box's edge: less than 0 inside. Those further
    /// inside than `deep` may be left out.
    fn near(&mut self, r: Rect, radius: f32, more: f32, deep: f32, mut f: impl FnMut(&mut [u8; 4], f32, f32, f32)) {
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let (cx, cy) = r.centre();
        let (hw, hh) = (r.w / 2.0 - radius, r.h / 2.0 - radius);
        let range = |from: f32, to: f32, most: usize| (from - more).floor().max(0.0) as usize..((to + more).ceil().max(0.0) as usize).min(most);
        let xs = range(r.x, r.right(), self.width);
        for y in self.own(range(r.y, r.bottom(), self.height)) {
            let py = y as f32 + 0.5;
            let dy = (py - cy).abs() - hh;
            // (On this row the columns from `a` to `b` are that deep inside.)
            let band = radius.max(deep) + 1.0;
            let (a, b) = if (py - cy).abs() < r.h / 2.0 - band { (r.x + band, r.right() - band) } else { (0.0, 0.0) };
            let (a, b) = (a.ceil().max(0.0) as usize, b.floor().max(0.0) as usize);
            let (left, right) = if b > a && a >= xs.start && b <= xs.end { (xs.start..a, b..xs.end) } else { (xs.clone(), 0..0) };
            for x in left.chain(right) {
                let px = x as f32 + 0.5;
                let dx = (px - cx).abs() - hw;
                let d = if dx > 0.0 && dy > 0.0 { (dx * dx + dy * dy).sqrt() } else { dx.max(dy) } - radius;
                f(&mut self.px[(y - self.top) * self.width + x], d, px, py);
            }
        }
    }

    pub fn fill(&mut self, r: Rect, radius: f32, c: Colour) {
        let (r, radius) = (self.snapped(r), radius * self.scale);
        let c = Colour(c.0, c.1, c.2, c.3 * self.alpha);
        self.near(r, radius, 0.0, 0.0, |px, d, _, _| Self::put(px, c, (0.5 - d).clamp(0.0, 1.0)));
        // What lies inside is one colour: whole rows.
        let band = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0) + 1.0;
        let (a, b) = ((r.x + band).ceil().max(0.0) as usize, (r.right() - band).floor().max(0.0) as usize);
        if b <= a || a < r.x.max(0.0) as usize || b > (r.right().ceil() as usize).min(self.width) {
            return;
        }
        let cy = r.centre().1;
        let part = (c.3 * 65536.0) as u32;
        let add = [c.0, c.1, c.2, 1.0].map(|v| (v.min(1.0) * c.3 * 255.0 * 65536.0) as u32 + 32768);
        for y in self.own(r.y.max(0.0) as usize..r.bottom() as usize) {
            if (y as f32 + 0.5 - cy).abs() >= r.h / 2.0 - band {
                continue;
            }
            for px in &mut self.px[(y - self.top) * self.width..][a..b] {
                for (to, add) in px.iter_mut().zip(add) {
                    *to = ((u32::from(*to) * (65536 - part) + add) >> 16) as u8;
                }
            }
        }
    }

    /// As [`Canvas::fill`], its colour by place: 0..1 across and down.
    pub fn fill_by(&mut self, r: Rect, radius: f32, c: impl Fn(f32, f32) -> Colour) {
        let (r, radius, alpha) = (self.snapped(r), radius * self.scale, self.alpha);
        self.near(r, radius, 0.0, f32::MAX, |px, d, x, y| {
            let c = c(((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
            Self::put(px, Colour(c.0, c.1, c.2, c.3 * alpha), (0.5 - d).clamp(0.0, 1.0));
        });
    }

    /// A line inside the box's edge, at least a pixel wide.
    pub fn border(&mut self, r: Rect, radius: f32, width: f32, c: Colour) {
        self.ring(r, radius, 0.0, width, c);
    }

    /// A line around the box, `gap` from it (a box-shadow without blur).
    pub fn ring(&mut self, r: Rect, radius: f32, gap: f32, width: f32, c: Colour) {
        let s = self.scale;
        let width = (width * s).round().max(1.0);
        let outer = if gap > 0.0 { (gap * s).round() + width } else { 0.0 };
        let r = self.snapped(r);
        let radius = radius * s;
        let c = Colour(c.0, c.1, c.2, c.3 * self.alpha);
        self.near(r, radius, outer, width - outer, |px, d, _, _| {
            let cover = (0.5 - (d - outer)).clamp(0.0, 1.0) - (0.5 - (d - outer + width)).clamp(0.0, 1.0);
            Self::put(px, c, cover);
        });
    }

    /// A soft shadow of a round box, `down` below it.
    pub fn shadow(&mut self, r: Rect, radius: f32, down: f32, blur: f32, c: Colour) {
        let r = self.snapped(Rect::new(r.x, r.y + down, r.w, r.h));
        let sigma = blur * self.scale / 2.0;
        let c = Colour(c.0, c.1, c.2, c.3 * self.alpha);
        self.near(r, radius * self.scale, 2.0 * sigma, f32::MAX, |px, d, _, _| {
            let t = (0.5 - d / (4.0 * sigma)).clamp(0.0, 1.0);
            Self::put(px, c, t * t * (3.0 - 2.0 * t));
        });
    }

    /// Lines with round ends and joints through `points`.
    pub fn line(&mut self, points: &[(f32, f32)], width: f32, c: Colour) {
        let s = self.scale;
        let half = width * s / 2.0;
        let p: Vec<(f32, f32)> = points.iter().map(|(x, y)| (x * s, y * s)).collect();
        let least = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(f32::MAX, f32::min);
        let most = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(f32::MIN, f32::max);
        let (x0, y0) = (least(|p| p.0), least(|p| p.1));
        let r = Rect::new(x0, y0, most(|p| p.0) - x0, most(|p| p.1) - y0);
        let c = Colour(c.0, c.1, c.2, c.3 * self.alpha);
        self.near(r, 0.0, half + 1.0, f32::MAX, |px, _, x, y| {
            let to = |a: (f32, f32), b: (f32, f32)| {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt()
            };
            let d = p.windows(2).map(|w| to(w[0], w[1])).fold(f32::MAX, f32::min);
            Self::put(px, c, (half - d + 0.5).clamp(0.0, 1.0));
        });
    }

    /// `text` from `x` on, the middle of its line at `y`; where it ends.
    pub fn text(&mut self, text: &str, x: f32, y: f32, st: Style, c: Colour) -> f32 {
        let (letters, wide) = st.face.places(text, st.figures);
        let size = st.size * self.scale;
        // (Inter's line is 1.21 sizes high, its baseline 0.969 down from its top.)
        let base = (y * self.scale + (0.968_75 - 1.21 / 2.0) * size).round() as i32;
        let c = Colour(c.0, c.1, c.2, c.3 * self.alpha);
        let own = self.rows();
        if base + size as i32 <= own.start as i32 || base - 2 * size as i32 >= own.end as i32 {
            return x + (wide + st.track * text.chars().count() as f32) * st.size;
        }
        let mut cache = self.letters.borrow_mut();
        for (i, (glyph, at)) in letters.into_iter().enumerate() {
            let pen = x * self.scale + (at + st.track * i as f32) * size;
            // (A quarter of a pixel is as fine as one sees.)
            let quarters = (pen * 4.0).round() as i32;
            let (whole, part) = (quarters.div_euclid(4), quarters.rem_euclid(4) as u8);
            let letter = cache.entry((st.face, size.to_bits(), glyph.0, part)).or_insert_with(|| drawn(st.face, size, glyph, part));
            for (k, cover) in letter.cover.iter().enumerate() {
                let (px, py) = (whole + letter.at.0 + (k % letter.size.0) as i32, base + letter.at.1 + (k / letter.size.0) as i32);
                if *cover > 0.0 && (0..self.width as i32).contains(&px) && (own.start as i32..own.end as i32).contains(&py) {
                    Self::put(&mut self.px[(py as usize - self.top) * self.width + px as usize], c, *cover);
                }
            }
        }
        x + (wide + st.track * text.chars().count() as f32) * st.size
    }
}

fn drawn(face: Face, size: f32, glyph: GlyphId, part: u8) -> Letter {
    let font = &face.loaded().font;
    // (`PxScale` is of the font's height, not its em.)
    let em = font.units_per_em().unwrap_or(2048.0);
    let glyph = glyph.with_scale_and_position(size * font.height_unscaled() / em, point(f32::from(part) / 4.0, 0.0));
    let Some(outline) = font.outline_glyph(glyph) else { return Letter { at: (0, 0), size: (1, 1), cover: vec![0.0] } };
    let b = outline.px_bounds();
    let (w, h) = (b.width() as usize, b.height() as usize);
    let mut cover = vec![0.0; (w * h).max(1)];
    outline.draw(|x, y, c| {
        if let Some(to) = cover.get_mut(y as usize * w + x as usize) {
            *to = c.min(1.0);
        }
    });
    Letter { at: (b.min.x as i32, b.min.y as i32), size: (w.max(1), h), cover }
}
