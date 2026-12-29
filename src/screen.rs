//! The menu in the game: opens and closes it, hands it what comes from the
//! mouse and the keyboard, and its picture to the presenting thread.
//!
//! What goes wrong here switches the menu off and nothing else.

use std::time::{Duration, Instant};

use crate::control::Control;
use crate::hooks::{self, input, keys::Key, present};
use crate::hotkey::Hotkey;
use crate::live;
use crate::menu::canvas::Canvas;
use crate::menu::{Desk, Event, Health, Menu, View, draw, page, scale, vk};
use crate::settings::File;

/// The panel is drawn by as many threads.
const PARTS: usize = 4;

pub struct Screen {
    menu: Menu,
    open: bool,
    /// Why there is no menu any more.
    off: Option<String>,
    since: Instant,
    /// Its own key and Escape, read apart from the window's messages: they
    /// work with another overlay's menu open too.
    key: Key,
    esc: Key,
    parts: Vec<Canvas>,
    /// The picture handed over last: its rows, width and scale.
    last: (Vec<[u8; 4]>, usize, f32),
    button: bool,
    changed: bool,
    said: bool,
    rested: bool,
}

impl Screen {
    /// Sets the hooks the menu needs, unless there is to be none.
    pub fn new(wanted: bool) -> Screen {
        let hooks = || {
            // (The input has its hooks only while the menu is open.)
            present::install()
        };
        let off = match wanted {
            true => hooks::guarded("the menu's hooks", || Some(hooks())).unwrap_or(Err("its hooks failed".into())).err(),
            false => Some("switched off in the ini".into()),
        };
        if let Some(e) = off.as_ref().filter(|_| wanted) {
            crate::say!("ERROR menu: {e}: no menu, the nylon and its key stay");
        }
        Screen {
            menu: Menu::default(),
            open: false,
            off,
            since: Instant::now(),
            key: Key::default(),
            esc: Key::default(),
            parts: (0..PARTS).map(|i| Canvas::part(i, PARTS)).collect(),
            last: (Vec::new(), 0, 0.0),
            button: false,
            changed: false,
            said: false,
            rested: true,
        }
    }

    pub fn off(&self) -> Option<&str> {
        self.off.as_deref()
    }

    /// Whether the game's keys are not the game's now.
    pub fn has_keys(&self) -> bool {
        self.open || !input::closed()
    }

    pub fn dragging(&self) -> bool {
        self.open && self.menu.dragging()
    }

    /// Waits a moment, less while something happens in the menu, and takes a
    /// turn.
    pub fn turn(&mut self, control: &mut Control, file: &mut File, health: impl FnOnce(&Control) -> Health) {
        if self.off.is_some() {
            std::thread::sleep(Duration::from_millis(15));
            return;
        }
        let came = input::wait(Duration::from_millis(if self.open { 8 } else { 15 }));
        let done = hooks::guarded("the menu", || Some(self.step(came, control, file, health)));
        if done.is_none() || present::failed() {
            self.off = Some("an error, see LuciaNylon.log".into());
            crate::say!("ERROR menu: off for this run, the nylon and its key stay");
            self.open = false;
            present::show(false);
            input::close();
            input::drained(true);
        }
    }

    fn step(&mut self, came: Vec<input::Input>, control: &mut Control, file: &mut File, health: impl FnOnce(&Control) -> Health) {
        let key = self.key.pressed(control.settings.menu, control.settings.key);
        // (Asked for only while it means something to us.)
        let esc = self.open && self.esc.pressed(Some(Hotkey::plain(vk::ESC)), None);
        if !self.open {
            // (Two seconds at most: a key may be stuck, or held on purpose.)
            input::drained(self.since.elapsed() > Duration::from_secs(2));
            if key && input::closed() {
                self.start(control);
            } else if !self.rested && self.since.elapsed() > Duration::from_secs(10) {
                self.rested = true;
                self.last = (Vec::new(), 0, 0.0);
                present::rest();
            }
            if !self.open {
                return;
            }
        } else if key && self.menu.waits_for_key.is_none() && !(self.menu.types() && control.settings.menu.is_some_and(Hotkey::types)) {
            return self.stop(control, file);
        }
        // Without pictures nobody sees it: then the game must have its input.
        if present::since() > 3000 {
            crate::say!("menu: closed, the game presents nothing now");
            return self.stop(control, file);
        }
        let Some(size) = present::size() else { return self.stop(control, file) };
        let health = health(control);
        let mut events: Vec<Event> = came.into_iter().filter_map(|i| self.meant(i, size, control.settings.menu)).collect();
        if esc {
            events.push(Event::Key(vk::ESC, false));
        }
        // The button may have gone up over another window.
        if self.button && !input::down(1) && !input::down(2) && !events.contains(&Event::Up) {
            events.push(Event::Up);
        }
        let mut again = std::mem::take(&mut self.changed) | self.menu.tick();
        for e in events {
            match e {
                Event::Down(..) => self.button = true,
                Event::Up => self.button = false,
                _ => {}
            }
            again = true;
            if self.menu.take(e, &mut Desk { control: &mut *control, file: &mut *file, health: &health }) {
                return self.stop(control, file);
            }
        }
        if std::mem::take(&mut self.menu.wants_report) {
            let window = present::WINDOW.load(std::sync::atomic::Ordering::Acquire);
            self.menu.copied(crate::about::copy(&crate::report(&health), window));
        }
        if again || self.last.2 != scale(size.0, size.1) {
            self.draw(control, &health, size);
            present::show(true);
        }
    }

    /// To be drawn anew: something outside changed.
    pub fn changed(&mut self) {
        self.changed = true;
    }

    fn start(&mut self, control: &Control) {
        let window = present::WINDOW.load(std::sync::atomic::Ordering::Acquire);
        if window == 0 || present::since() > 1000 {
            if !std::mem::replace(&mut self.said, true) {
                crate::say!("WARN  menu: the key was pressed, but no picture of the game's comes by: {}", present::seen());
            }
            return;
        }
        if let Err(e) = input::open(window) {
            crate::say!("ERROR menu: {e}: it stays closed");
            return;
        }
        self.menu.open(live::sweep(), control);
        self.menu.shift(false);
        // (Held already: that is no press for the menu.)
        self.esc = Key::default();
        self.esc.pressed(Some(Hotkey::plain(vk::ESC)), None);
        (self.open, self.changed, self.button, self.rested, self.since) = (true, true, false, false, Instant::now());
        crate::say!("menu: open");
    }

    fn stop(&mut self, control: &mut Control, file: &mut File) {
        (self.open, self.since) = (false, Instant::now());
        present::show(false);
        input::close();
        if let Err(e) = control.remember(file) {
            crate::say!("ERROR menu: {e}");
        }
        crate::say!("menu: closed");
    }

    /// An event in the design's units, from the panel's corner.
    fn meant(&mut self, i: input::Input, (w, h): (u32, u32), menu_key: Option<Hotkey>) -> Option<Event> {
        let s = scale(w, h);
        let at = |x: f32, y: f32| (x * w as f32 / s - page::LEFT, y * h as f32 / s - page::TOP);
        Some(match i {
            input::Input::Move(x, y) => {
                let (x, y) = at(x, y);
                Event::Move(x, y)
            }
            input::Input::Down(x, y) => {
                let (x, y) = at(x, y);
                Event::Down(x, y)
            }
            input::Input::Up => Event::Up,
            input::Input::Wheel(n) => Event::Wheel(n),
            // (Those two are read by themselves.)
            input::Input::Key(vk::ESC, _) => return None,
            input::Input::Key(vk, mods) if self.menu.waits_for_key.is_some() => Event::Chord(Hotkey { vk, mods }),
            input::Input::Key(vk, mods) if menu_key == Some(Hotkey { vk, mods }) => return None,
            input::Input::Key(vk, mods) => Event::Key(vk, mods.shift),
            input::Input::Letter(c) => Event::Letter(c),
            input::Input::Shift(down) => {
                self.menu.shift(down);
                return None;
            }
        })
    }

    fn draw(&mut self, control: &mut Control, health: &Health, (w, h): (u32, u32)) {
        let s = scale(w, h);
        let laces = control.laces.names().to_vec();
        draw::draw_in_parts(&mut self.parts, &self.menu, &View { control, laces: &laces, health }, s, true);
        let (width, height) = (self.parts[0].width, self.parts[0].height);
        let new: Vec<[u8; 4]> = self.parts.iter().flat_map(|p| p.px.iter().copied()).collect();
        let at = ((page::LEFT * s).round() as i32, (page::TOP * s).round() as i32);
        let same = self.last.1 == width && self.last.2 == s && self.last.0.len() == new.len();
        let differs = |y: &usize| !same || new[y * width..][..width] != self.last.0[y * width..][..width];
        if let Some(first) = (0..height).find(differs) {
            let end = (first..height).rev().find(differs).map_or(height, |y| y + 1);
            let mut p = present::PICTURE.lock().unwrap_or_else(|e| e.into_inner());
            if (p.width, p.height) == (width, height) && same {
                p.px[first * width..end * width].copy_from_slice(&new[first * width..end * width]);
                let old = p.fresh.clone();
                p.fresh = if old.is_empty() { first..end } else { old.start.min(first)..old.end.max(end) };
            } else {
                p.px.clone_from(&new);
                p.fresh = 0..height;
            }
            (p.width, p.height, p.at, p.scale) = (width, height, at, s);
        }
        self.last = (new, width, s);
    }
}
