//! The menu: what it shows and what its controls do. It knows nothing of the
//! game: events come in, the picture and changes of the [`Control`] go out.
//! [`crate::hooks::input`] gives it the mouse and keys, [`crate::hooks::present`]
//! puts it on the screen.

pub mod canvas;
pub mod draw;
pub mod glass;
pub mod page;
pub mod values;

use std::time::{Duration, Instant};

use crate::control::{Control, bad_name, hex, shipped};
use crate::hotkey::{self, Hotkey};
use crate::nylon::colour;
use crate::settings::{File, Fix, is_original};
use crate::textures::Garment;
use page::{Id, OWN_ROWS, PRESET_ROWS, Page, SWATCHES, WIDTH};
use values::{Part, Slide, from_hsv, hsv};

/// What the Status card says: whether each is fine, and what it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Health {
    pub lines: Vec<(bool, String)>,
}

/// What a page is made of besides the menu's own state.
pub struct View<'a> {
    pub control: &'a Control,
    pub laces: &'a [String],
    pub health: &'a Health,
}

/// A question to be answered first.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Save { profile: String, shipped: bool, other: Option<&'static str> },
    Delete(String),
    Restore,
}

/// What lies over the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Overlay {
    Picker {
        lace: bool,
        hsv: [f32; 3],
        /// The hex field while one types in it.
        typed: Option<String>,
    },
    Ask(Ask),
    Name { rename: Option<String>, typed: String, touched: bool },
    Hotkeys,
}

/// The two keys there are to set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hot {
    Menu,
    Next,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// In units of the design, from the panel's corner.
    Move(f32, f32),
    Down(f32, f32),
    Up,
    /// Notches, up is more.
    Wheel(f32),
    /// A virtual key; whether Shift is down.
    Key(i32, bool),
    /// A key with those held, while [`Menu::waits_for_key`].
    Chord(Hotkey),
    Letter(char),
}

pub mod vk {
    pub const BACK: i32 = 8;
    pub const TAB: i32 = 9;
    pub const ENTER: i32 = 13;
    pub const ESC: i32 = 27;
    pub const SPACE: i32 = 32;
    pub const LEFT: i32 = 37;
    pub const UP: i32 = 38;
    pub const RIGHT: i32 = 39;
    pub const DOWN: i32 = 40;
}

pub struct Menu {
    pub tab: Garment,
    pub advanced: bool,
    pub overlay: Option<Overlay>,
    pub hover: Option<Id>,
    /// The mouse went down on it and is not up yet.
    pub held: Option<Id>,
    pub focus: Option<Id>,
    /// The keyboard is in use: the focus shows.
    pub keys: bool,
    pub preset_row: usize,
    pub own_row: usize,
    /// The next key pressed is to be this one.
    pub waits_for_key: Option<Hot>,
    pub notice: Option<(String, Instant)>,
    /// *Copy report* was pressed: whoever has the menu takes it from here.
    pub wants_report: bool,
    mouse: (f32, f32),
    /// While a slider is dragged: where the mouse was, and the exact percent.
    drag: (f32, f32),
    shift: bool,
    /// Parts of a notch.
    wheel: f32,
}

impl Default for Menu {
    fn default() -> Menu {
        Menu {
            tab: Garment::Combfix,
            advanced: false,
            overlay: None,
            hover: None,
            held: None,
            focus: None,
            keys: false,
            preset_row: 0,
            own_row: 0,
            waits_for_key: None,
            notice: None,
            wants_report: false,
            mouse: (-1.0, -1.0),
            drag: (0.0, 0.0),
            shift: false,
            wheel: 0.0,
        }
    }
}

/// What the menu works on.
pub struct Desk<'a> {
    pub control: &'a mut Control,
    pub file: &'a mut File,
    pub health: &'a Health,
}

impl Desk<'_> {
    fn page(&mut self, menu: &Menu) -> Page {
        let laces = self.control.laces.names().to_vec();
        page::page(menu, &View { control: self.control, laces: &laces, health: self.health })
    }
}

impl Menu {
    /// Opens on the garment that is on the card, if it is one of them.
    pub fn open(&mut self, on_card: [bool; 2], control: &Control) {
        match on_card {
            [true, false] => self.tab = Garment::Combfix,
            [false, true] => self.tab = Garment::Fishnet,
            _ => {}
        }
        (self.advanced, self.overlay, self.held, self.hover, self.focus) = (false, None, None, None, None);
        (self.waits_for_key, self.keys, self.notice, self.wheel) = (None, false, None, 0.0);
        self.show_chosen(control);
    }

    /// Scrolls to the preset chosen.
    fn show_chosen(&mut self, control: &Control) {
        let all = &control.settings.profiles;
        if let Some(i) = all.iter().position(|(n, _)| n == control.profile(self.tab)) {
            let row = i / 4;
            self.preset_row = self.preset_row.clamp((row + 1).saturating_sub(PRESET_ROWS), row).min(all.len().div_ceil(4).saturating_sub(PRESET_ROWS));
        }
    }

    pub fn dragging(&self) -> bool {
        matches!(self.held, Some(Id::Slide(_) | Id::Fit(_) | Id::Fix(_) | Id::Shades | Id::Hue))
    }

    /// Whether a letter typed goes into a field.
    pub fn types(&self) -> bool {
        matches!(self.focus, Some(Id::Field | Id::Hex))
    }

    fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// What came of *Copy report*.
    pub fn copied(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.say("Report copied"),
            Err(e) => {
                crate::say!("WARN  the report was not copied: {e}");
                self.say("Not copied, please try again");
            }
        }
    }

    /// What a change of the file came to.
    fn told(&mut self, result: Result<(), String>, done: &str) -> bool {
        match result {
            Ok(()) => {
                self.say(done);
                true
            }
            Err(e) => {
                crate::say!("ERROR menu: {e}");
                self.say(format!("Not saved: {e}"));
                false
            }
        }
    }

    /// Lets an old notice go; whether one went.
    pub fn tick(&mut self) -> bool {
        let old = self.notice.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4));
        if old {
            self.notice = None;
        }
        old
    }

    /// Takes an event; true: the menu is to be closed.
    pub fn take(&mut self, event: Event, desk: &mut Desk) -> bool {
        let page = desk.page(self);
        match event {
            Event::Move(x, y) => {
                let was = std::mem::replace(&mut self.mouse, (x, y));
                if self.held.is_some() {
                    self.drag_to(was, (x, y), &page, desk);
                }
                self.hover = at(&page, x, y);
            }
            Event::Down(x, y) => {
                self.mouse = (x, y);
                self.keys = false;
                self.waits_for_key = None;
                self.hover = at(&page, x, y);
                let Some(id) = self.hover else {
                    // (Beside the picker: done with it.)
                    if matches!(self.overlay, Some(Overlay::Picker { .. })) && !page.items[page.top..].iter().any(|i| matches!(i, page::Item::Dialog(r) if r.has(x, y))) {
                        self.leave();
                    }
                    return false;
                };
                (self.held, self.focus) = (Some(id), Some(id));
                self.grab((x, y), &page, desk);
            }
            Event::Up => {
                let held = self.held.take();
                if let Some(Id::Fix(f)) = held {
                    self.save_fix(f, desk);
                }
                let (x, y) = self.mouse;
                self.hover = at(&page, x, y);
                if let Some(id) = held.filter(|h| self.hover == Some(*h)) {
                    return self.press(id, desk);
                }
            }
            Event::Wheel(n) => self.roll(n, &page, desk),
            Event::Letter(c) => self.letter(c, desk),
            Event::Chord(k) => self.chord(k, desk),
            Event::Key(key, shift) => {
                self.shift = shift;
                return self.key(key, shift, &page, desk);
            }
        }
        false
    }

    pub fn shift(&mut self, down: bool) {
        self.shift = down;
    }

    /// The mouse goes down: what follows it starts there.
    fn grab(&mut self, (x, y): (f32, f32), page: &Page, desk: &mut Desk) {
        let Some(id) = self.held else { return };
        let Some(w) = page.find(id) else { return };
        match id {
            Id::Slide(_) | Id::Fit(_) | Id::Fix(_) => {
                let t = page::track(w);
                // (Beside the track nothing is held.)
                if y < t.y - 3.0 || y > t.bottom() + 3.0 {
                    self.held = None;
                    return;
                }
                let now = match id {
                    Id::Slide(s) => desk.control.look(self.tab).map_or(0, |l| s.percent(&l)) as f32,
                    Id::Fit(p) => p.at(desk.control.fit()) * 100.0,
                    Id::Fix(f) => (desk.control.fix(f) / f.most() * 100.0).min(100.0),
                    _ => 0.0,
                };
                let knob = t.x + 10.0 + (t.w - 20.0) * now / 100.0;
                // (On the knob: from where it is, so that it does not jump.)
                let to = if (x - knob).abs() <= 11.0 { now } else { ((x - t.x - 10.0) / (t.w - 20.0) * 100.0).clamp(0.0, 100.0) };
                self.drag = (x, to);
                if to != now {
                    self.slide_to(id, to, desk);
                }
            }
            Id::Shades | Id::Hue | Id::PresetBar | Id::OwnBar => self.drag_to((x, y), (x, y), page, desk),
            _ => {}
        }
    }

    fn drag_to(&mut self, was: (f32, f32), (x, y): (f32, f32), page: &Page, desk: &mut Desk) {
        let Some(id) = self.held else { return };
        let Some(w) = page.find(id) else { return };
        let r = w.rect;
        match (id, &w.kind) {
            (Id::Slide(_) | Id::Fit(_) | Id::Fix(_), _) => {
                let wide = page::track(w).w;
                let fine = if self.shift { 0.2 } else { 1.0 };
                let to = self.drag.1 + (x - was.0) / (wide - 20.0) * 100.0 * fine;
                // (Past an end the knob waits for the mouse to come back.)
                self.drag = (x, to);
                self.slide_to(id, to.clamp(0.0, 100.0), desk);
            }
            (Id::Shades, _) => {
                let to = [((x - r.x) / r.w).clamp(0.0, 1.0), 1.0 - ((y - r.y) / r.h).clamp(0.0, 1.0)];
                self.pick(|c| [c[0], to[0], to[1]], desk);
            }
            (Id::Hue, _) => {
                let to = ((x - r.x - 10.0) / (r.w - 20.0)).clamp(0.0, 1.0);
                self.pick(|c| [to, c[1], c[2]], desk);
            }
            (Id::PresetBar | Id::OwnBar, page::Kind::Bar { rows, shown, .. }) => {
                let row = ((y - r.y) / r.h * *rows as f32 - *shown as f32 / 2.0).round().max(0.0) as usize;
                let row = row.min(rows - shown);
                if id == Id::PresetBar { self.preset_row = row } else { self.own_row = row }
            }
            _ => {}
        }
    }

    /// A slider goes to a place in percent of its track.
    fn slide_to(&mut self, id: Id, to: f32, desk: &mut Desk) {
        match id {
            Id::Slide(s) => self.slide(s, to.round() as i32, desk),
            Id::Fit(p) => self.fit(p, p.there(to / 100.0), desk),
            Id::Fix(f) => self.fix(f, to / 100.0 * f.most(), desk),
            _ => {}
        }
    }

    /// The length or the band's height, by whole millimetres.
    fn fit(&mut self, part: Part, cm: f32, desk: &mut Desk) {
        let mut fit = desk.control.fit();
        part.set(&mut fit, cm);
        if fit != desk.control.fit() {
            desk.control.edit_band(|b| b.fit = fit);
            self.notice = None;
        }
    }

    fn step_fit(&mut self, part: Part, by: i32, desk: &mut Desk) {
        self.fit(part, part.of(desk.control.fit()) + by as f32 / 10.0, desk);
    }

    /// What helps against skin at the ankle or the top, by half millimetres.
    fn fix(&mut self, f: Fix, mm: f32, desk: &mut Desk) {
        desk.control.try_fix(f, (mm * 2.0).round().clamp(0.0, f.most() * 2.0) / 2.0);
        self.notice = None;
    }

    /// (Not while it is dragged: the file is written once.)
    fn save_fix(&mut self, f: Fix, desk: &mut Desk) {
        if let Some(result) = desk.control.save_fix(desk.file, f) {
            let (name, mm) = (f.name(), desk.control.fix(f));
            self.told(result, &if mm == 0.0 { format!("{name}: off") } else { format!("{name}: {mm} mm") });
        }
    }

    /// By the wheel or a key: `by` half millimetres.
    fn step_fix(&mut self, f: Fix, by: i32, desk: &mut Desk) {
        self.fix(f, desk.control.fix(f) + by as f32 / 2.0, desk);
        self.save_fix(f, desk);
    }

    fn slide(&mut self, s: Slide, percent: i32, desk: &mut Desk) {
        let g = self.tab;
        // (The same percent leaves the exact value as it was.)
        if desk.control.look(g).is_some_and(|l| s.percent(&l) != percent.clamp(0, 100)) {
            desk.control.edit(g, |l| s.set(l, percent));
            self.notice = None;
        }
    }

    fn pick(&mut self, change: impl FnOnce([f32; 3]) -> [f32; 3], desk: &mut Desk) {
        let Some(Overlay::Picker { lace, hsv, typed }) = &mut self.overlay else { return };
        (*hsv, *typed) = (change(*hsv), None);
        let (lace, to) = (*lace, from_hsv(*hsv));
        self.colour(lace, Some(to), desk);
    }

    fn colour(&mut self, lace: bool, to: Option<[u8; 3]>, desk: &mut Desk) {
        if lace {
            desk.control.edit_band(|b| b.lace.colour = to);
        } else if let Some(to) = to {
            desk.control.edit(self.tab, |l| l.colour = to);
        }
        self.notice = None;
    }

    fn roll(&mut self, notches: f32, page: &Page, desk: &mut Desk) {
        self.wheel += notches;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        let n = whole as i32;
        if n == 0 || self.held.is_some() {
            return;
        }
        let row = |row: usize, most: usize| (row as i32 - n).clamp(0, most as i32) as usize;
        match self.hover {
            Some(Id::Slide(s)) => self.step(s, n, desk),
            Some(Id::Fit(p)) => self.step_fit(p, n, desk),
            Some(Id::Fix(f)) => self.step_fix(f, n, desk),
            Some(Id::Preset(_) | Id::PresetBar) => {
                self.preset_row = row(self.preset_row, desk.control.settings.profiles.len().div_ceil(4).saturating_sub(PRESET_ROWS));
            }
            Some(Id::Rename(_) | Id::Delete(_) | Id::OwnBar) => {
                let mine = desk.control.settings.profiles.iter().filter(|(n, l)| l.is_some() && !shipped(n)).count();
                self.own_row = row(self.own_row, mine.saturating_sub(OWN_ROWS));
            }
            _ => return,
        }
        let _ = page;
    }

    fn step(&mut self, s: Slide, by: i32, desk: &mut Desk) {
        if let Some(l) = desk.control.look(self.tab) {
            self.slide(s, s.percent(&l) + by, desk);
        }
    }

    fn letter(&mut self, c: char, desk: &mut Desk) {
        if c.is_control() {
            return;
        }
        match (&mut self.overlay, self.focus) {
            (Some(Overlay::Name { typed, touched, .. }), Some(Id::Field)) if typed.chars().count() < 24 && canvas::Face::Medium.has(c) => {
                typed.push(c);
                *touched = true;
            }
            (Some(Overlay::Picker { hsv: now, typed, .. }), Some(Id::Hex)) if c.is_ascii_hexdigit() || c == '#' => {
                // (The first letter starts anew, as in a field that is marked whole.)
                let t = typed.get_or_insert_with(|| "#".into());
                let _ = now;
                if t.len() < 7 && (c != '#' || t.is_empty()) {
                    t.push(c.to_ascii_lowercase());
                }
                self.typed_colour(desk);
            }
            _ => {}
        }
    }

    /// Six figures in the hex field are a colour.
    fn typed_colour(&mut self, desk: &mut Desk) {
        let Some(Overlay::Picker { lace, hsv: now, typed: Some(t) }) = &mut self.overlay else { return };
        let Some(c) = colour(t).filter(|_| t.trim_start_matches('#').len() == 6) else { return };
        *now = hsv(c);
        let lace = *lace;
        self.colour(lace, Some(c), desk);
    }

    fn key(&mut self, key: i32, shift: bool, page: &Page, desk: &mut Desk) -> bool {
        // (Only Esc comes this way then: it leaves the key as it is.)
        if self.waits_for_key.take().is_some() {
            return false;
        }
        match key {
            vk::ESC => {
                if self.overlay.is_none() {
                    return true;
                }
                self.leave();
            }
            vk::BACK if self.types() => {
                match &mut self.overlay {
                    Some(Overlay::Name { typed, touched, .. }) => {
                        typed.pop();
                        *touched = true;
                    }
                    Some(Overlay::Picker { hsv, typed, .. }) => {
                        let t = typed.get_or_insert_with(|| hex(from_hsv(*hsv)));
                        if t.len() > 1 {
                            t.pop();
                        }
                    }
                    _ => {}
                }
                self.typed_colour(desk);
            }
            vk::TAB => {
                self.keys = true;
                let all: Vec<Id> = page.usable().map(|w| w.id).filter(|i| !matches!(i, Id::PresetBar | Id::OwnBar)).collect();
                let n = all.len();
                if n > 0 {
                    let now = all.iter().position(|i| Some(*i) == self.focus);
                    let to = now.map_or(if shift { n - 1 } else { 0 }, |i| if shift { (i + n - 1) % n } else { (i + 1) % n });
                    self.focus = Some(all[to]);
                }
            }
            vk::ENTER if self.focus == Some(Id::Field) => return self.press(Id::Yes, desk),
            vk::ENTER if self.focus == Some(Id::Hex) => return self.press(Id::Done, desk),
            vk::ENTER | vk::SPACE if !self.types() => {
                self.keys = true;
                if let Some(id) = self.focus.filter(|f| page.usable().any(|w| w.id == *f)) {
                    return self.press(id, desk);
                }
            }
            vk::LEFT | vk::RIGHT | vk::UP | vk::DOWN if !self.types() => {
                self.keys = true;
                let way = if matches!(key, vk::LEFT | vk::DOWN) { -1 } else { 1 };
                let by = way * if shift { 1 } else { 5 };
                let across = matches!(key, vk::LEFT | vk::RIGHT);
                match self.focus {
                    Some(Id::Slide(s)) if across && page.usable().any(|w| w.id == Id::Slide(s)) => self.step(s, by, desk),
                    Some(Id::Fit(p)) if across && page.usable().any(|w| w.id == Id::Fit(p)) => self.step_fit(p, by, desk),
                    Some(Id::Fix(f)) if across && page.usable().any(|w| w.id == Id::Fix(f)) => self.step_fix(f, way * if shift { 1 } else { 2 }, desk),
                    Some(Id::Hue) if across => self.pick(|c| [(c[0] + by as f32 / 200.0).clamp(0.0, 1.0), c[1], c[2]], desk),
                    Some(Id::Shades) => {
                        let by = by as f32 / 100.0;
                        self.pick(|c| if across { [c[0], (c[1] + by).clamp(0.0, 1.0), c[2]] } else { [c[0], c[1], (c[2] + by).clamp(0.0, 1.0)] }, desk);
                    }
                    _ => self.go(key, page, desk),
                }
            }
            _ => {}
        }
        false
    }

    /// The key that was waited for.
    fn chord(&mut self, key: Hotkey, desk: &mut Desk) {
        // (Ctrl, Shift and Alt wait for the key they are held for.)
        if hotkey::is_modifier(key.vk) {
            return;
        }
        let Some(which) = self.waits_for_key.take() else { return };
        let mut both = [desk.control.settings.menu, desk.control.settings.key];
        if !key.allowed() {
            self.say("Not possible: F1-F24, letters, digits, Insert, Home...");
        } else if both[1 - which as usize] == Some(key) {
            self.say(["The next preset has that key", "That key opens this menu"][which as usize]);
        } else {
            both[which as usize] = Some(key);
            let result = desk.control.set_keys(desk.file, both);
            self.told(result, &format!("{}: {key}", ["Menu key", "Next preset key"][which as usize]));
        }
    }

    /// The focus goes to the nearest control that way.
    fn go(&mut self, key: i32, page: &Page, desk: &Desk) {
        let Some(from) = self.focus.and_then(|f| page.usable().find(|w| w.id == f)).map(|w| w.rect) else {
            self.focus = page.usable().next().map(|w| w.id);
            return;
        };
        // A row of presets that is scrolled away.
        if let Some(Id::Preset(i)) = self.focus {
            let all = desk.control.settings.profiles.len();
            let last = self.preset_row + PRESET_ROWS - 1;
            if key == vk::DOWN && i / 4 == last && (last + 1) * 4 < all {
                self.preset_row += 1;
                self.focus = Some(Id::Preset((i + 4).min(all - 1)));
                return;
            }
            if key == vk::UP && i / 4 == self.preset_row && self.preset_row > 0 {
                self.preset_row -= 1;
                self.focus = Some(Id::Preset(i - 4));
                return;
            }
        }
        let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
        let score = |to: &canvas::Rect| {
            let ahead = match key {
                vk::LEFT => from.x - to.right(),
                vk::RIGHT => to.x - from.right(),
                vk::UP => from.y - to.bottom(),
                _ => to.y - from.bottom(),
            };
            let across = matches!(key, vk::LEFT | vk::RIGHT);
            let aside = if across { gap(from.y, from.bottom(), to.y, to.bottom()) } else { gap(from.x, from.right(), to.x, to.right()) };
            let (a, b) = (from.centre(), to.centre());
            let skew = if across { (a.1 - b.1).abs() } else { (a.0 - b.0).abs() };
            (ahead > -1.0).then_some(ahead + 4.0 * aside + 0.05 * skew + if across && aside > 0.0 { 1000.0 } else { 0.0 })
        };
        let all = page.usable().filter(|w| !matches!(w.id, Id::PresetBar | Id::OwnBar));
        let best = all.filter_map(|w| Some((w.id, score(&w.rect)?))).filter(|s| s.1 < 1000.0).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = best {
            self.focus = Some(id);
        }
    }

    /// Closes what lies over the page; the focus goes back to where it was.
    fn leave(&mut self) {
        self.focus = match self.overlay.take() {
            Some(Overlay::Picker { lace, .. }) => Some(if lace { Id::LaceCustom } else { Id::Custom }),
            Some(Overlay::Ask(Ask::Save { .. })) => Some(Id::Save),
            Some(Overlay::Ask(Ask::Restore)) => Some(Id::Restore),
            Some(Overlay::Name { rename: None, .. }) => Some(Id::SaveAs),
            Some(Overlay::Hotkeys) => Some(Id::Hotkeys),
            _ => None,
        };
    }

    fn press(&mut self, id: Id, desk: &mut Desk) -> bool {
        let g = self.tab;
        match id {
            Id::Close => return true,
            Id::Tab(i) => {
                self.tab = Garment::ALL[i];
                self.notice = None;
                self.show_chosen(desk.control);
            }
            Id::Preset(i) => {
                if let Some(name) = desk.control.settings.profiles.get(i).map(|p| p.0.clone()) {
                    desk.control.choose_for_good(g, &name);
                    self.notice = None;
                }
            }
            Id::Stop(i) => {
                desk.control.edit_band(|b| b.fit = values::stop(i));
                self.notice = None;
            }
            Id::Swatch(i) => self.colour(false, Some(SWATCHES[i].1), desk),
            Id::LaceSwatch(i) => self.colour(true, i.checked_sub(1).map(|i| SWATCHES[i].1), desk),
            Id::Custom | Id::LaceCustom => {
                let lace = id == Id::LaceCustom;
                let now = if lace { desk.control.band().lace.colour } else { desk.control.look(g).map(|l| l.colour) };
                self.overlay = Some(Overlay::Picker { lace, hsv: hsv(now.unwrap_or([0x15, 0x12, 0x0f])), typed: None });
                self.focus = Some(Id::Shades);
            }
            Id::LaceBack | Id::LaceOn => {
                let names = desk.control.laces.names().to_vec();
                desk.control.edit_band(|b| {
                    // (0: the game's own.)
                    let n = names.len() + 1;
                    let now = names.iter().position(|x| *x == b.lace.pattern && !is_original(x)).map_or(0, |i| i + 1);
                    let to = if id == Id::LaceOn { (now + 1) % n } else { (now + n - 1) % n };
                    b.lace.pattern = to.checked_sub(1).map_or(crate::settings::OWN.into(), |i| names[i].clone());
                });
                self.notice = None;
            }
            Id::Match => {
                desk.control.edit_band(|b| b.follow = !b.follow);
                self.notice = None;
            }
            Id::Advanced | Id::Back => {
                self.advanced = id == Id::Advanced;
                (self.focus, self.notice, self.own_row) = (Some(if self.advanced { Id::Back } else { Id::Advanced }), None, 0);
            }
            Id::Reset => {
                let any = desk.control.edited(g);
                desk.control.reset(g);
                self.say(if any { "Back to the saved preset" } else { "Nothing to reset" });
            }
            Id::Save => {
                if !desk.control.edited(g) && !desk.control.lacks_band(g) {
                    self.say("Nothing to save");
                    return false;
                }
                let (shipped, both) = desk.control.warns(g);
                if shipped || both {
                    let other = both.then_some(["Tights", "Thigh-highs"][g as usize]);
                    self.ask(Ask::Save { profile: desk.control.profile(g).to_string(), shipped, other });
                } else {
                    let result = desk.control.save(desk.file, g, None);
                    self.told(result, "Saved");
                }
            }
            Id::SaveAs => {
                self.overlay = Some(Overlay::Name { rename: None, typed: String::new(), touched: false });
                self.focus = Some(Id::Field);
            }
            Id::Rename(i) => {
                if let Some((name, _)) = desk.control.settings.profiles.get(i) {
                    self.overlay = Some(Overlay::Name { rename: Some(name.clone()), typed: name.clone(), touched: false });
                    self.focus = Some(Id::Field);
                }
            }
            Id::Delete(i) => {
                if let Some((name, _)) = desk.control.settings.profiles.get(i) {
                    self.ask(Ask::Delete(name.clone()));
                }
            }
            Id::Restore => self.ask(Ask::Restore),
            Id::Copy => self.wants_report = true,
            Id::Hotkeys => {
                self.overlay = Some(Overlay::Hotkeys);
                self.focus = Some(Id::Hot(Hot::Menu));
            }
            Id::Hot(which) => {
                self.waits_for_key = Some(which);
                self.notice = None;
            }
            Id::HotReset => {
                let result = desk.control.set_keys(desk.file, [Some(hotkey::MENU), Some(hotkey::NEXT)]);
                self.told(result, &format!("Back to {} and {}", hotkey::MENU, hotkey::NEXT));
            }
            Id::Steps(n) => {
                let result = desk.control.set(desk.file, "general", "dither_steps", &n.to_string());
                self.told(result, &format!("Dither steps: {n}"));
            }
            Id::Smoothing(s) => {
                let result = desk.control.set_smoothing(desk.file, s);
                self.told(result, &format!("Smoothing: {}", s.name()));
            }
            Id::Edge(e) => {
                let result = desk.control.set_edge(desk.file, e);
                self.told(result, &format!("Top edge: {}", e.name()));
            }
            Id::Coverage => desk.control.coverage = !desk.control.coverage,
            Id::Done | Id::No => self.leave(),
            Id::Yes => self.answer(desk),
            Id::Slide(_) | Id::Fit(_) | Id::Fix(_) | Id::Shades | Id::Hue | Id::Hex | Id::Field | Id::PresetBar | Id::OwnBar => {}
        }
        false
    }

    fn ask(&mut self, ask: Ask) {
        self.overlay = Some(Overlay::Ask(ask));
        self.focus = Some(Id::No);
    }

    fn answer(&mut self, desk: &mut Desk) {
        let g = self.tab;
        let Some(overlay) = self.overlay.clone() else { return };
        let fine = match overlay {
            Overlay::Ask(Ask::Save { .. }) => {
                let result = desk.control.save(desk.file, g, None);
                self.told(result, "Saved")
            }
            Overlay::Ask(Ask::Delete(name)) => {
                let result = desk.control.delete(desk.file, &name);
                self.told(result, "Deleted")
            }
            Overlay::Ask(Ask::Restore) => {
                let result = desk.control.restore(desk.file);
                self.told(result, "Shipped presets restored")
            }
            Overlay::Name { rename, typed, .. } => {
                if bad_name(&desk.control.settings, &typed, rename.as_deref()).is_some() {
                    if let Some(Overlay::Name { touched, .. }) = &mut self.overlay {
                        *touched = true;
                    }
                    return;
                }
                let result = match &rename {
                    Some(old) if *old == typed => Ok(()),
                    Some(old) => desk.control.rename(desk.file, old, &typed),
                    None => desk.control.save(desk.file, g, Some(&typed)),
                };
                self.told(result, if rename.is_some() { "Renamed" } else { "Saved as a new preset" })
            }
            Overlay::Picker { .. } | Overlay::Hotkeys => true,
        };
        self.leave();
        if fine {
            self.show_chosen(desk.control);
        }
    }
}

/// The control at a place, if it can be used.
fn at(page: &Page, x: f32, y: f32) -> Option<Id> {
    page.usable().filter(|w| w.rect.has(x, y)).last().map(|w| w.id)
}

/// Pixels to a unit in a window of this size, so that the whole panel is in it.
pub fn scale(width: u32, height: u32) -> f32 {
    let (w, h) = (width as f32, height as f32);
    (h / 1080.0).min(w / (page::LEFT * 2.0 + WIDTH))
}

#[cfg(test)]
pub(crate) mod tests;
