//! What lies where on the panel, in units of the design (1080 to the window's
//! height), from the panel's upper left corner.

use super::canvas::{Colour, Face, Rect, Style, rgb, style, white};
use super::values::{Part, STOPS, Slide, nearest};
use super::{Ask, Health, Hot, Menu, Overlay, View};
use crate::control::{hex, shipped, title};
use crate::hotkey;
use crate::nylon::Look;
use crate::nylon::band::Edge;
use crate::settings::{Fix, ORIGINAL, is_original};
use crate::smoothing::Smoothing;
use crate::textures::Garment;

pub const WIDTH: f32 = 640.0;
/// The panel's place in the window.
pub const LEFT: f32 = 28.0;
pub const TOP: f32 = 22.0;
pub const RADIUS: f32 = 28.0;

pub const TEXT: Colour = rgb(0xf4f7fa);
pub const DARK: Colour = rgb(0x0d141c);
pub const SOFT: Colour = rgb(0xb9c5cf);
pub const ACCENT: Colour = rgb(0x7cc8f5);

const INNER: f32 = 19.0; // the border and the padding
const GAP: f32 = 9.0;
/// A card's own border and padding.
const PAD: f32 = 19.0;
/// The line below the choice of smoothing.
const NOTE: f32 = 16.0;
/// From row to row in *Advanced*: no more, or the panel is higher than 1080 lines.
const ROW: f32 = 47.5;
/// The lines of text at 13, 14 and 15.
const LINE13: f32 = 16.0;
const LINE14: f32 = 17.0;
const LINE15: f32 = 19.0;
/// The strip with the lengths.
const STRIP: f32 = 42.0;
/// The room for a word beside a slider in a line.
pub const WORDS: f32 = 50.0;
const SLIDE: f32 = LINE14 + 4.0 + 20.0 + 4.0 + LINE13;

pub const HEAD: Style = style(Face::SemiBold, 15.0);
pub const NAME: Style = style(Face::Medium, 14.0);
pub const SMALL: Style = style(Face::Regular, 13.0);
pub const FIGURES: Style = Style { figures: true, ..NAME };

/// The colours to pick from, by name.
pub const SWATCHES: [(&str, [u8; 3]); 7] = [
    ("Black", [0x0b, 0x0b, 0x0d]),
    ("Brown", [0x4a, 0x2a, 0x16]),
    ("Nude", [0xb9, 0x83, 0x63]),
    ("Burgundy", [0x5a, 0x10, 0x24]),
    ("Navy", [0x16, 0x23, 0x3f]),
    ("Gray", [0x6b, 0x6d, 0x70]),
    ("White", [0xec, 0xea, 0xe6]),
];
/// The dither steps there are to choose.
pub const STEPS: [u8; 4] = [4, 8, 16, 32];

/// Everything that can be pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    Close,
    Tab(usize),
    Preset(usize),
    PresetBar,
    Slide(Slide),
    Fit(Part),
    /// One of the lengths with a button.
    Stop(usize),
    Swatch(usize),
    Custom,
    LaceBack,
    LaceOn,
    Match,
    /// 0: the game's own.
    LaceSwatch(usize),
    LaceCustom,
    Advanced,
    Reset,
    Save,
    SaveAs,
    // The picker.
    Shades,
    Hue,
    Hex,
    Done,
    // A question.
    Field,
    Yes,
    No,
    // Advanced.
    Rename(usize),
    Delete(usize),
    OwnBar,
    Hotkeys,
    Hot(Hot),
    HotReset,
    Steps(u8),
    Smoothing(Smoothing),
    Coverage,
    Edge(Edge),
    Fix(Fix),
    Back,
    Restore,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Strong,
    Light,
    Danger,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Close,
    Tab { on: bool },
    Preset { dot: Colour, on: bool },
    /// 0..1, what it says, and what its ends mean.
    Slide { at: f32, says: String, end: [&'static str; 2], big: bool },
    /// A slider in a line of its own: 0..1, what it says, and what its ends mean.
    Line { at: f32, says: String, end: Option<[&'static str; 2]> },
    /// One of a strip of which one is chosen.
    Stop { on: bool },
    Swatch { colour: Option<Colour>, on: bool },
    Custom { colour: Colour },
    Arrow { left: bool },
    Switch { on: bool },
    Button { tone: Tone },
    /// One of a row of small ones.
    Small { on: bool },
    Shades { hue: f32, at: [f32; 2] },
    Hue { at: f32 },
    Field { bad: bool },
    /// The rows there are, the first shown and how many are.
    Bar { rows: usize, first: usize, shown: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    pub id: Id,
    pub rect: Rect,
    pub text: String,
    pub kind: Kind,
    /// Off: dimmed, and nothing happens.
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Card(Rect),
    /// A darker box within a card.
    Field(Rect),
    Text { text: String, x: f32, y: f32, side: Side, style: Style, colour: Colour, dim: bool },
    Dot { x: f32, y: f32, colour: Colour },
    /// What lies behind is not to be used.
    Veil,
    Dialog(Rect),
    Widget(Widget),
}

#[derive(Debug, Default)]
pub struct Page {
    pub items: Vec<Item>,
    /// Where the items of the layer on top begin; only those can be used.
    pub top: usize,
    pub height: f32,
}

impl Page {
    pub fn widgets(&self) -> impl Iterator<Item = &Widget> {
        self.items.iter().filter_map(|i| if let Item::Widget(w) = i { Some(w) } else { None })
    }
    /// Those that can be used now.
    pub fn usable(&self) -> impl Iterator<Item = &Widget> {
        self.items[self.top..].iter().filter_map(|i| if let Item::Widget(w) = i { Some(w).filter(|w| w.enabled) } else { None })
    }
    pub fn find(&self, id: Id) -> Option<&Widget> {
        self.widgets().find(|w| w.id == id)
    }

    fn text(&mut self, text: impl Into<String>, x: f32, y: f32, side: Side, style: Style, colour: Colour, dim: bool) {
        self.items.push(Item::Text { text: text.into(), x, y, side, style, colour, dim });
    }

    fn put(&mut self, id: Id, rect: Rect, text: impl Into<String>, kind: Kind, enabled: bool) {
        self.items.push(Item::Widget(Widget { id, rect, text: text.into(), kind, enabled }));
    }

    /// A card from `y` on, `inside` high within, `bottom` its lower padding;
    /// with its title. The place of what is in it, and the next card's `y`.
    fn card(&mut self, y: f32, title: &str, inside: f32, bottom: f32, dim: bool) -> (Rect, f32) {
        let head = if title.is_empty() { 0.0 } else { LINE15 + 10.0 };
        let r = Rect::new(INNER, y, WIDTH - 2.0 * INNER, 15.0 + head + inside + bottom + 1.0);
        self.items.push(Item::Card(r));
        if !title.is_empty() {
            self.text(title, r.x + PAD, y + 15.0 + LINE15 / 2.0, Side::Left, HEAD, TEXT, dim);
        }
        (Rect::new(r.x + PAD, y + 15.0 + head, r.w - 2.0 * PAD, inside), r.bottom() + GAP)
    }

    fn slide(&mut self, s: Slide, at: Rect, look: &Look, enabled: bool) {
        let [name, low, high] = s.words();
        let percent = s.percent(look);
        self.put(Id::Slide(s), at, name, Kind::Slide { at: percent as f32 / 100.0, says: format!("{percent}%"), end: [low, high], big: s == Slide::Toe }, enabled);
    }

    /// The seven swatches, from the `first`-th place on, and Custom.
    fn colours(&mut self, at: Rect, first: usize, lace: bool, now: Option<[u8; 3]>, enabled: bool) {
        for (i, (_, c)) in SWATCHES.into_iter().enumerate() {
            let id = if lace { Id::LaceSwatch(i + 1) } else { Id::Swatch(i) };
            let r = Rect::new(at.x + (first + i) as f32 * 52.0, at.y, 44.0, 44.0);
            self.put(id, r, "", Kind::Swatch { colour: Some(c.into()), on: now == Some(c) }, enabled);
        }
        let wide = custom_width();
        let id = if lace { Id::LaceCustom } else { Id::Custom };
        let shown = now.map_or(rgb(0x15120f), Colour::from);
        self.put(id, Rect::new(at.right() - wide, at.y, wide, 44.0), "Custom", Kind::Custom { colour: shown }, enabled);
    }

    /// The footer's buttons: `parts` of the width each.
    fn footer(&mut self, y: f32, buttons: &[(Id, &str, f32, Tone, bool)]) -> f32 {
        let all: f32 = buttons.iter().map(|b| b.2).sum();
        let wide = WIDTH - 2.0 * INNER - 8.0 * (buttons.len() - 1) as f32;
        let mut x = INNER;
        for (id, text, part, tone, enabled) in buttons {
            let w = wide * part / all;
            self.put(*id, Rect::new(x, y + 2.0, w, 46.0), *text, Kind::Button { tone: *tone }, *enabled);
            x += w + 8.0;
        }
        y + 48.0 + INNER
    }

    fn header(&mut self, title: &str, status: &str) -> f32 {
        let mid = INNER + 20.0;
        let st = Style { track: -0.01, ..style(Face::Bold, 22.0) };
        self.text(title, INNER + 4.0, mid, Side::Left, st, TEXT, false);
        let right = WIDTH - INNER - 4.0;
        let st = style(Face::Regular, 14.0);
        let most = right - 40.0 - 12.0 - (INNER + 4.0) - 130.0;
        self.text(st.fitted(status, most), right - 52.0, mid, Side::Right, st, rgb(0xc6d1da), false);
        self.put(Id::Close, Rect::new(right - 40.0, INNER, 40.0, 40.0), "", Kind::Close, true);
        INNER + 40.0 + GAP
    }
}

/// With *Original* chosen there is no nylon, and nothing is wrong.
pub const IS_ORIGINAL: &str = "Original is the game's own look. For nylon, choose another preset.";

pub fn custom_width() -> f32 {
    // (Its border, 8, the chip, 10, the word, 12.)
    (2.0 + 8.0 + 28.0 + 10.0 + NAME.width("Custom") + 12.0).ceil()
}

/// The dot of a preset.
fn dot(name: &str, look: &Option<Look>) -> Colour {
    match look {
        Some(l) => l.colour.into(),
        None if name == ORIGINAL => rgb(0x141414),
        None => rgb(0x000000),
    }
}

/// Presets of the user's own, by their place among all.
pub fn own(view: &View) -> Vec<usize> {
    view.control.settings.profiles.iter().enumerate().filter(|(_, (n, l))| l.is_some() && !shipped(n)).map(|(i, _)| i).collect()
}

pub const PRESET_ROWS: usize = 2;
pub const OWN_ROWS: usize = 3;

pub fn page(menu: &Menu, view: &View) -> Page {
    let mut p = Page::default();
    p.height = if menu.advanced { advanced(&mut p, menu, view) } else { main(&mut p, menu, view) };
    if let Some(o) = &menu.overlay {
        overlay(&mut p, o, menu, view);
    }
    p
}

fn main(p: &mut Page, menu: &Menu, view: &View) -> f32 {
    let (c, g) = (view.control, menu.tab);
    let status = match &menu.notice {
        Some((text, _)) => text.clone(),
        None if c.edited(g) => "Unsaved changes".into(),
        None => c.settings.menu.map_or("Esc to close".into(), |k| format!("{k} to close")),
    };
    let mut y = p.header("Lucia Nylon", &status);

    // The tabs lie on a dark strip.
    let strip = Rect::new(INNER, y, WIDTH - 2.0 * INNER, 54.0);
    p.items.push(Item::Field(strip));
    let w = (strip.w - 10.0 - 6.0) / 2.0;
    for (i, name) in ["Thigh-highs", "Tights"].into_iter().enumerate() {
        let r = Rect::new(strip.x + 5.0 + i as f32 * (w + 6.0), y + 5.0, w, 44.0);
        p.put(Id::Tab(i), r, name, Kind::Tab { on: g as usize == i }, true);
    }
    y = strip.bottom() + GAP;

    let profiles = &c.settings.profiles;
    let (r, next) = p.card(y, "Presets", 94.0, 16.0, false);
    if c.look(g).is_none() {
        p.text(IS_ORIGINAL, r.right(), r.y - 10.0 - LINE15 / 2.0, Side::Right, SMALL, SOFT, false);
    }
    let w = (r.w - 24.0) / 4.0;
    let rows = profiles.len().div_ceil(4);
    let first = menu.preset_row.min(rows.saturating_sub(PRESET_ROWS));
    for (i, (name, look)) in profiles.iter().enumerate().skip(first * 4).take(PRESET_ROWS * 4) {
        let k = i - first * 4;
        let at = Rect::new(r.x + (k % 4) as f32 * (w + 8.0), r.y + (k / 4) as f32 * 51.0, w, 43.0);
        p.put(Id::Preset(i), at, title(&c.settings, name), Kind::Preset { dot: dot(name, look), on: name == c.profile(g) }, true);
    }
    if rows > PRESET_ROWS {
        let bar = Rect::new(r.right() + 6.0, r.y, 8.0, r.h);
        p.put(Id::PresetBar, bar, "", Kind::Bar { rows, first, shown: PRESET_ROWS }, true);
    }
    y = next;

    // (The game's own look has no numbers: any stand there, dimmed.)
    let look = c.look(g);
    let live = look.is_some();
    let look = look.unwrap_or_default();
    let legs = g == Garment::Combfix;
    // (The fit is the garment's own: it is there with the game's look too.)
    let (r, next) = p.card(y, if legs { "Fabric and fit" } else { "Fabric" }, 2.0 * SLIDE + 16.0 + if legs { STRIP + 12.0 } else { 0.0 }, 12.0, !live && !legs);
    let r = if legs {
        let strip = Rect::new(r.x, r.y, r.w, STRIP);
        p.items.push(Item::Field(strip));
        let w = (strip.w - 8.0 - 4.0 * 4.0) / STOPS.len() as f32;
        for (i, (name, _)) in STOPS.into_iter().enumerate() {
            let at = Rect::new(strip.x + 4.0 + i as f32 * (w + 4.0), strip.y + 4.0, w, STRIP - 8.0);
            p.put(Id::Stop(i), at, name, Kind::Stop { on: nearest(c.fit()) == i }, true);
        }
        Rect::new(r.x, strip.bottom() + 12.0, r.w, r.h - STRIP - 12.0)
    } else {
        r
    };
    let (columns, gap) = if legs { (3, 24.0) } else { (2, 28.0) };
    let w = (r.w - gap * (columns - 1) as f32) / columns as f32;
    let at = |i: usize| Rect::new(r.x + (i % columns) as f32 * (w + gap), r.y + (i / columns) as f32 * (SLIDE + 16.0), w, SLIDE);
    for (i, s) in [Slide::Front, Slide::Side, Slide::Width, Slide::Shine].into_iter().enumerate() {
        p.slide(s, at(i), &look, live);
    }
    for (i, part) in [Part::Length, Part::Height].into_iter().enumerate().filter(|_| legs) {
        let ([name, low, high], fit) = (part.words(), c.fit());
        p.put(Id::Fit(part), at(4 + i), name, Kind::Slide { at: part.at(fit), says: part.says(fit), end: [low, high], big: false }, true);
    }
    y = next;

    let band = c.band();
    let free = live && !(legs && band.follow);
    let (r, next) = p.card(y, if legs { "Leg color" } else { "Color" }, 44.0, 16.0, !free);
    p.colours(r, 0, false, Some(look.colour), free);
    y = next;

    let (r, next) = p.card(y, "Glitter and wet film", SLIDE, 12.0, !live);
    let w = (r.w - 60.0) / 4.0;
    for (i, s) in [Slide::Brightness, Slide::Amount, Slide::Twinkle, Slide::Film].into_iter().enumerate() {
        p.slide(s, Rect::new(r.x + i as f32 * (w + 20.0), r.y, w, SLIDE), &look, live);
    }
    y = next;

    if legs {
        let (r, next) = p.card(y, "Lace band pattern and color", 100.0, 16.0, false);
        let w = (r.w - 12.0) / 2.0;
        let step = Rect::new(r.x, r.y, w, 44.0);
        p.items.push(Item::Field(step));
        let name = if is_original(&band.lace.pattern) { "Original" } else { &band.lace.pattern };
        let some = !view.laces.is_empty();
        p.put(Id::LaceBack, Rect::new(step.x + 1.0, step.y + 1.0, 44.0, 42.0), "", Kind::Arrow { left: true }, some);
        p.text(NAME.fitted(name, w - 100.0), step.centre().0, step.centre().1, Side::Middle, NAME, TEXT, false);
        p.put(Id::LaceOn, Rect::new(step.right() - 45.0, step.y + 1.0, 44.0, 42.0), "", Kind::Arrow { left: false }, some);
        let at = Rect::new(step.right() + 12.0, r.y, w, 44.0);
        // (The game's own leg has the game's own colour.)
        p.put(Id::Match, at, "Leg matches lace color", Kind::Switch { on: band.follow }, live);
        let at = Rect::new(r.x, r.y + 56.0, r.w, 44.0);
        let own = Rect::new(at.x, at.y, 44.0, 44.0);
        p.put(Id::LaceSwatch(0), own, "Orig.", Kind::Swatch { colour: None, on: band.lace.colour.is_none() }, true);
        p.colours(at, 1, true, band.lace.colour, true);
        y = next;
    } else {
        let (r, next) = p.card(y, "", LINE15 + 6.0 + 20.0 + 6.0 + LINE13, 12.0, false);
        p.slide(Slide::Toe, r, &look, live);
        y = next;
    }
    p.footer(
        y,
        &[
            (Id::Advanced, "Advanced", 1.0, Tone::Plain, true),
            (Id::Reset, "Reset", 1.0, Tone::Plain, true),
            (Id::Save, "Save changes", 1.4, Tone::Strong, true),
            (Id::SaveAs, "Save as new preset", 1.4, Tone::Light, live),
        ],
    )
}

fn advanced(p: &mut Page, menu: &Menu, view: &View) -> f32 {
    let c = view.control;
    let status = menu.notice.as_ref().map_or(String::new(), |n| n.0.clone());
    let mut y = p.header("Advanced", &status);

    let mine = own(view);
    let rows = mine.len().clamp(1, OWN_ROWS);
    let (r, next) = p.card(y, "Your presets", rows as f32 * 52.0 - 8.0, 16.0, false);
    if mine.is_empty() {
        p.text("Presets you save under a name of your own are listed here.", r.x, r.centre().1, Side::Left, SMALL, SOFT, false);
    }
    let first = menu.own_row.min(mine.len().saturating_sub(OWN_ROWS));
    for (row, i) in mine.iter().enumerate().skip(first).take(OWN_ROWS) {
        let (name, look) = &c.settings.profiles[*i];
        let at = Rect::new(r.x, r.y + (row - first) as f32 * 52.0, r.w, 44.0);
        p.items.push(Item::Field(at));
        let mid = at.centre().1;
        p.items.push(Item::Dot { x: at.x + 20.0, y: mid, colour: dot(name, look) });
        p.text(NAME.fitted(name, 300.0), at.x + 38.0, mid, Side::Left, NAME, TEXT, false);
        p.put(Id::Rename(*i), Rect::new(at.right() - 176.0, at.y + 5.0, 86.0, 34.0), "Rename", Kind::Small { on: false }, true);
        p.put(Id::Delete(*i), Rect::new(at.right() - 84.0, at.y + 5.0, 78.0, 34.0), "Delete", Kind::Small { on: false }, true);
    }
    if mine.len() > OWN_ROWS {
        let bar = Rect::new(r.right() + 6.0, r.y, 8.0, r.h);
        p.put(Id::OwnBar, bar, "", Kind::Bar { rows: mine.len(), first, shown: OWN_ROWS }, true);
    }
    y = next;

    let (r, next) = p.card(y, "In the game", if menu.tab == Garment::Combfix { 9.0 } else { 5.0 } * ROW - (ROW - 44.0) + NOTE, 16.0, false);
    // (Smoothing has a line below its name.)
    let line = |i: f32| Rect::new(r.x, r.y + i * ROW + if i > 2.0 { NOTE } else { 0.0 }, r.w, 44.0);
    let keys = hotkey::both(c.settings.menu, c.settings.key);
    for (i, (name, note)) in [("Hotkeys", keys.as_str()), ("Dither steps", "8 is what the fabric was tuned for"), ("Smoothing", "")].into_iter().enumerate() {
        let at = line(i as f32);
        p.items.push(Item::Field(Rect::new(at.x, at.y, at.w, at.h + if i == 2 { NOTE } else { 0.0 })));
        p.text(name, at.x + 14.0, at.centre().1, Side::Left, NAME, TEXT, false);
        let x = at.x + 14.0 + NAME.width(name) + 10.0;
        p.text(SMALL.fitted(note, at.right() - 116.0 - x), x, at.centre().1, Side::Left, SMALL, SOFT, false);
    }
    let at = line(0.0);
    p.put(Id::Hotkeys, Rect::new(at.right() - 108.0, at.y + 5.0, 102.0, 34.0), "Change", Kind::Small { on: false }, true);
    let at = line(1.0);
    for (i, n) in STEPS.into_iter().enumerate() {
        let r = Rect::new(at.right() - 6.0 - (STEPS.len() - i) as f32 * 46.0 + 4.0, at.y + 5.0, 42.0, 34.0);
        p.put(Id::Steps(n), r, n.to_string(), Kind::Small { on: c.settings.steps == n }, true);
    }
    let at = line(2.0);
    p.text(c.smoothing_note(), at.x + 14.0, at.bottom() + 3.0, Side::Left, SMALL, SOFT, false);
    for (i, s) in Smoothing::ALL.into_iter().enumerate() {
        let r = Rect::new(at.right() - 6.0 - (Smoothing::ALL.len() - i) as f32 * 70.0 + 4.0, at.y + 5.0, 66.0, 34.0);
        p.put(Id::Smoothing(s), r, s.name(), Kind::Small { on: c.smoothing() == s }, true);
    }
    p.put(Id::Coverage, line(3.0), "Show coverage (black = skin, white = solid)", Kind::Switch { on: c.coverage }, true);
    let at = line(4.0);
    p.items.push(Item::Field(at));
    p.text("Top edge", at.x + 14.0, at.centre().1, Side::Left, NAME, TEXT, false);
    for (i, e) in Edge::ALL.into_iter().enumerate() {
        let r = Rect::new(at.right() - 6.0 - (Edge::ALL.len() - i) as f32 * 94.0 + 4.0, at.y + 5.0, 90.0, 34.0);
        p.put(Id::Edge(e), r, e.name(), Kind::Small { on: c.band().edge == e }, true);
    }
    for (i, f) in Fix::ALL.into_iter().enumerate().filter(|_| menu.tab == Garment::Combfix) {
        let mm = c.fix(f);
        let says = if mm == 0.0 { "Off".into() } else { format!("{mm} mm") };
        p.put(Id::Fix(f), line(5.0 + i as f32), f.name(), Kind::Line { at: (mm / f.most()).min(1.0), says, end: f.ends() }, true);
    }
    y = next;

    let Health { lines } = view.health;
    let (r, next) = p.card(y, "Status", lines.len() as f32 * 24.0 - 4.0, 16.0, false);
    p.put(Id::Copy, Rect::new(r.right() - 112.0, r.y - LINE15 - 10.0 - 6.0, 112.0, 30.0), "Copy report", Kind::Small { on: false }, true);
    for (i, (fine, text)) in lines.iter().enumerate() {
        let mid = r.y + i as f32 * 24.0 + 10.0;
        let colour = if *fine { rgb(0x7fd6a0) } else { rgb(0xf2b45c) };
        p.items.push(Item::Dot { x: r.x + 6.0, y: mid, colour });
        p.text(SMALL.fitted(text, r.w - 24.0), r.x + 22.0, mid, Side::Left, SMALL, TEXT, false);
    }
    y = next;
    p.footer(y, &[(Id::Back, "Back", 1.0, Tone::Plain, true), (Id::Restore, "Restore shipped presets", 1.0, Tone::Strong, true)])
}

fn overlay(p: &mut Page, o: &Overlay, menu: &Menu, view: &View) {
    match o {
        Overlay::Picker { lace, hsv, typed } => {
            let by = p.find(if *lace { Id::LaceCustom } else { Id::Custom }).map_or(Rect::default(), |w| w.rect);
            p.top = p.items.len();
            let (w, h) = (300.0, 16.0 + 160.0 + 12.0 + 20.0 + 12.0 + 44.0 + 16.0);
            let r = Rect::new(by.right() - w, by.y - 10.0 - h, w, h);
            p.items.push(Item::Dialog(r));
            let inner = Rect::new(r.x + 16.0, r.y + 16.0, w - 32.0, 160.0);
            p.put(Id::Shades, inner, "", Kind::Shades { hue: hsv[0], at: [hsv[1], 1.0 - hsv[2]] }, true);
            let hue = Rect::new(inner.x, inner.bottom() + 12.0, inner.w, 20.0);
            p.put(Id::Hue, hue, "", Kind::Hue { at: hsv[0] }, true);
            let y = hue.bottom() + 12.0;
            let now = super::values::from_hsv(*hsv);
            p.items.push(Item::Dot { x: inner.x + 14.0, y: y + 22.0, colour: now.into() });
            let (text, bad) = match typed {
                Some(t) => (t.clone(), crate::nylon::colour(t).is_none()),
                None => (hex(now), false),
            };
            p.put(Id::Hex, Rect::new(inner.x + 36.0, y, 130.0, 44.0), text, Kind::Field { bad }, true);
            p.put(Id::Done, Rect::new(inner.right() - 90.0, y, 90.0, 44.0), "Done", Kind::Button { tone: Tone::Light }, true);
        }
        Overlay::Hotkeys => hotkeys(p, menu, view),
        Overlay::Ask(ask) => {
            let (title, lines, yes, tone) = match ask {
                Ask::Save { profile, shipped, other } => {
                    let name = title(&view.control.settings, profile);
                    let why = match (shipped, other) {
                        (true, Some(o)) => vec![format!("This preset came with the mod, and {o} uses it too."), "Both will change.".to_string()],
                        (true, None) => vec!["This preset came with the mod.".to_string(), "Restore shipped presets (Advanced) undoes it.".into()],
                        (false, o) => vec![format!("{} uses this preset too.", o.unwrap_or("The other garment")), "Both will change.".into()],
                    };
                    (format!("Save changes to {name}?"), why, "Save", Tone::Light)
                }
                Ask::Delete(name) => (format!("Delete {name}?"), vec!["This cannot be undone here.".to_string()], "Delete", Tone::Danger),
                Ask::Restore => {
                    ("Restore the shipped presets?".to_string(), vec!["Your changes to those ten are lost.".into(), "Presets of your own stay.".into()], "Restore", Tone::Light)
                }
            };
            dialog(p, &title, &lines, None, yes, tone, true);
        }
        Overlay::Name { rename, typed, touched } => {
            let wrong = crate::control::bad_name(&view.control.settings, typed, rename.as_deref());
            let title = rename.as_ref().map_or("Save as new preset".to_string(), |n| format!("Rename {n}"));
            let note = wrong.filter(|_| *touched).unwrap_or("Up to 24 letters");
            let yes = if rename.is_some() { "Rename" } else { "Save" };
            dialog(p, &title, &[note.to_string()], Some((typed, wrong.is_some() && *touched)), yes, Tone::Light, wrong.is_none());
        }
    }
}

/// The two keys. A click on one waits for the new key.
fn hotkeys(p: &mut Page, menu: &Menu, view: &View) {
    let (w, h) = (500.0, 22.0 + 20.0 + 14.0 + 2.0 * 52.0 + 4.0 + 20.0 + 18.0 + 46.0 + 22.0);
    let r = Rect::new((WIDTH - w) / 2.0, (p.height - h) / 2.0, w, h);
    p.top = p.items.len();
    p.items.push(Item::Veil);
    p.items.push(Item::Dialog(r));
    let x = r.x + 22.0;
    p.text("Hotkeys", x, r.y + 32.0, Side::Left, style(Face::SemiBold, 16.0), TEXT, false);
    let mut y = r.y + 56.0;
    let s = &view.control.settings;
    for (which, name, key) in [(Hot::Menu, "Menu", s.menu), (Hot::Next, "Next preset", s.key)] {
        let at = Rect::new(x, y, w - 44.0, 44.0);
        p.items.push(Item::Field(at));
        p.text(name, at.x + 14.0, at.centre().1, Side::Left, NAME, TEXT, false);
        let waits = menu.waits_for_key == Some(which);
        if let Some(note) = key.and_then(|k| k.warning()).filter(|_| !waits) {
            let from = at.x + 14.0 + NAME.width("Next preset") + 10.0;
            p.text(SMALL.fitted(note, at.right() - 196.0 - 8.0 - from), from, at.centre().1, Side::Left, SMALL, rgb(0xf2b45c), false);
        }
        let says = if waits { "Press a key".into() } else { key.map_or("None".into(), |k| k.to_string()) };
        p.put(Id::Hot(which), Rect::new(at.right() - 196.0, at.y + 5.0, 190.0, 34.0), says, Kind::Small { on: waits }, true);
        y += 52.0;
    }
    let soft = rgb(0xc6d1da);
    let line = match (&menu.notice, menu.waits_for_key) {
        (_, Some(_)) => "Press the new key, also with Ctrl, Shift or Alt. Esc cancels.".to_string(),
        (Some((text, _)), None) => text.clone(),
        _ => "Click a key to change it.".into(),
    };
    p.text(SMALL.fitted(&line, w - 44.0), x, y + 14.0, Side::Left, SMALL, soft, false);
    y += 42.0;
    let b = (w - 44.0 - 8.0) / 2.0;
    p.put(Id::HotReset, Rect::new(x, y, b, 46.0), "Reset", Kind::Button { tone: Tone::Plain }, true);
    p.put(Id::Done, Rect::new(x + b + 8.0, y, b, 46.0), "Done", Kind::Button { tone: Tone::Light }, true);
}

fn dialog(p: &mut Page, title: &str, lines: &[String], field: Option<(&String, bool)>, yes: &str, tone: Tone, can: bool) {
    let w = 440.0;
    let h = 22.0 + 20.0 + 10.0 + lines.len() as f32 * 20.0 + if field.is_some() { 54.0 } else { 0.0 } + 18.0 + 46.0 + 22.0;
    let r = Rect::new((WIDTH - w) / 2.0, (p.height - h) / 2.0, w, h);
    p.top = p.items.len();
    p.items.push(Item::Veil);
    p.items.push(Item::Dialog(r));
    let x = r.x + 22.0;
    let mut y = r.y + 22.0;
    let head = style(Face::SemiBold, 16.0);
    p.text(head.fitted(title, w - 44.0), x, y + 10.0, Side::Left, head, TEXT, false);
    y += 30.0;
    if let Some((text, bad)) = field {
        p.put(Id::Field, Rect::new(x, y, w - 44.0, 44.0), text.clone(), Kind::Field { bad }, true);
        y += 54.0;
    }
    for line in lines {
        p.text(line.clone(), x, y + 10.0, Side::Left, style(Face::Regular, 14.0), rgb(0xc6d1da), false);
        y += 20.0;
    }
    y += 18.0;
    let b = (w - 44.0 - 8.0) / 2.0;
    p.put(Id::No, Rect::new(x, y, b, 46.0), "Cancel", Kind::Button { tone: Tone::Plain }, true);
    p.put(Id::Yes, Rect::new(x + b + 8.0, y, b, 46.0), yes, Kind::Button { tone }, can);
}

/// The box of a slider in which its track lies.
pub fn track(w: &Widget) -> Rect {
    if let Kind::Line { end, .. } = &w.kind {
        // (The words of the ends stand beside it.)
        let aside = if end.is_some() { WORDS } else { 0.0 };
        return Rect::new(w.rect.x + 140.0 + aside, w.rect.y + 12.0, w.rect.w - 140.0 - 84.0 - 2.0 * aside, 20.0);
    }
    let big = matches!(w.kind, Kind::Slide { big: true, .. });
    let down = if big { LINE15 + 6.0 } else { LINE14 + 4.0 };
    Rect::new(w.rect.x, w.rect.y + down, w.rect.w, 20.0)
}

pub const DIM: f32 = 0.38;
pub const LINES: [f32; 2] = [LINE14, LINE13];
pub fn faint() -> Colour {
    white(0.14)
}
