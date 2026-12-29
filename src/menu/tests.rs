//! The panel by itself. `LUCIA_NYLON_PREVIEW` (with `--ignored`): a folder that
//! gets its pictures, as raw RGBA.

use super::canvas::Canvas;
use super::page::{Item, Kind, LEFT, STEPS, TOP};
use super::*;
use crate::laces::Laces;
use crate::nylon::band::{Cut, Edge};
use crate::settings::SHIPPED;

pub(crate) struct Room {
    pub dir: std::path::PathBuf,
    pub file: File,
    pub control: Control,
    pub health: Health,
    pub menu: Menu,
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Room {
    pub fn new(name: &str) -> Room {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("lucia-nylon-menu-{name}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("LuciaNylon.ini"), SHIPPED).unwrap();
        let mut file = File::new(&dir);
        let control = Control::new(file.load(), Laces::new(&dir));
        let line = |fine, text: &str| (fine, text.to_string());
        let health = Health {
            lines: vec![
                line(true, &format!("Version {}", crate::VERSION)),
                line(true, "Game hooks: fine, 69 programs patched"),
                line(true, "Textures: fine, thigh-highs on the card"),
                // (The longest it gets.)
                line(true, "Picture 3840x2160. Smoothing Strong: 100% filled"),
                line(true, "Menu: fine, F1 opens it. A controller still reaches the game."),
            ],
        };
        Room { dir, file, control, health, menu: Menu::default() }
    }

    pub fn take(&mut self, e: Event) -> bool {
        self.menu.take(e, &mut Desk { control: &mut self.control, file: &mut self.file, health: &self.health })
    }

    pub fn page(&mut self) -> Page {
        Desk { control: &mut self.control, file: &mut self.file, health: &self.health }.page(&self.menu)
    }

    pub fn click(&mut self, id: Id) -> bool {
        let (x, y) = self.page().find(id).unwrap_or_else(|| panic!("no {id:?}")).rect.centre();
        self.take(Event::Move(x, y));
        self.take(Event::Down(x, y));
        self.take(Event::Up)
    }

    pub fn draw(&mut self, canvas: &mut Canvas, scale: f32) -> Page {
        let laces = self.control.laces.names().to_vec();
        draw::draw(canvas, &self.menu, &View { control: &self.control, laces: &laces, health: &self.health }, scale, true)
    }

    fn write(&mut self, letters: &str) {
        for c in letters.chars() {
            self.take(Event::Letter(c));
        }
    }

    /// Presets of one's own.
    pub fn more(&mut self, names: &[&str]) {
        for n in names {
            self.control.save(&mut self.file, Garment::Combfix, Some(n)).unwrap();
        }
    }
}

/// All that the page with *Advanced* open says.
pub fn words(r: &mut Room) -> Vec<String> {
    r.menu.advanced = true;
    r.page().items.into_iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text) } else { None }).collect()
}

/// Every state of the panel there is, by name.
pub(crate) fn states() -> Vec<(&'static str, Room)> {
    let mut all = Vec::new();
    let mut add = |name: &'static str, f: fn(&mut Room)| {
        let mut r = Room::new(name);
        f(&mut r);
        all.push((name, r));
    };
    add("thigh-highs", |_| {});
    add("design", |r| {
        r.control.edit_band(|b| b.lace.colour = Some(SWATCHES[3].1));
        let look = r.control.look(Garment::Combfix).unwrap();
        assert_eq!(look.colour, SWATCHES[0].1);
        let band = r.control.band();
        r.control.settings.lace = band.lace;
        r.control.reset(Garment::Combfix);
    });
    add("fit", |r| {
        std::fs::create_dir_all(r.dir.join("lace")).unwrap();
        std::fs::write(r.dir.join("lace").join("Dense lace.dds"), b"").unwrap();
        r.control.settings.fit = crate::fit::Fit { length: 3.0, height: 2.0 };
        r.control.settings.lace = crate::settings::Lace { pattern: "Dense lace".into(), colour: Some(SWATCHES[0].1) };
    });
    add("fit-most", |r| {
        r.control.choose(Garment::Combfix, "original");
        r.control.edit_band(|b| b.fit = crate::fit::Fit { length: -56.0, height: 4.0 });
    });
    add("ankle", |r| {
        std::fs::create_dir_all(r.dir.join("lace")).unwrap();
        std::fs::write(r.dir.join("lace").join("Plain satin.dds"), b"").unwrap();
        r.control.settings.lace = crate::settings::Lace { pattern: "Plain satin".into(), colour: Some(SWATCHES[0].1) };
        r.control.settings.fit = values::stop(4);
    });
    add("tights", |r| r.menu.tab = Garment::Fishnet);
    add("original", |r| r.control.choose(Garment::Combfix, "original"));
    add("tights-original", |r| {
        r.menu.tab = Garment::Fishnet;
        r.control.choose(Garment::Fishnet, "original");
    });
    add("matched", |r| {
        std::fs::create_dir_all(r.dir.join("lace")).unwrap();
        std::fs::write(r.dir.join("lace").join("A pattern with a very long file name.dds"), b"").unwrap();
        r.control.edit_band(|b| {
            b.follow = true;
            b.lace.pattern = "A pattern with a very long file name".into();
            b.lace.colour = Some([0x12, 0x99, 0x55]);
        });
    });
    let many = |r: &mut Room| r.more(&["őszi", "Wwwwwwwwwwwwwwwwwwwwwwww", "Party", "Téli matt 2", "Winter", "Sheer nude"]);
    add("many", many);
    add("advanced", |r| r.menu.advanced = true);
    add("advanced-many", move |r| {
        r.more(&["őszi", "Wwwwwwwwwwwwwwwwwwwwwwww", "Party", "Téli matt 2", "Winter", "Sheer nude"]);
        r.menu.advanced = true;
    });
    add("smoothing-4k", |r| {
        r.menu.advanced = true;
        r.control.settings.smoothing = crate::smoothing::Smoothing::Strong;
        r.control.auto.see(Some((3840, 2160)), std::time::Instant::now());
    });
    add("hotkeys", |r| {
        r.menu.advanced = true;
        assert!(!r.click(Id::Hotkeys));
    });
    add("hotkeys-waits", |r| {
        // The longest names there are, and a warning.
        let k = |t: &str| crate::hotkey::Hotkey::parse(t).unwrap();
        (r.control.settings.menu, r.control.settings.key) = (k("Ctrl+Shift+Alt+PAGEDOWN"), k("K"));
        r.menu.advanced = true;
        r.click(Id::Hotkeys);
        r.click(Id::Hot(Hot::Menu));
        assert_eq!(r.menu.waits_for_key, Some(Hot::Menu));
    });
    add("hotkeys-long", |r| {
        let k = |t: &str| crate::hotkey::Hotkey::parse(t).unwrap();
        (r.control.settings.menu, r.control.settings.key) = (k("Ctrl+Shift+Alt+PAGEDOWN"), k("Ctrl+Shift+Alt+PAGEUP"));
        r.menu.advanced = true;
    });
    add("picker", |r| assert!(!r.click(Id::Custom)));
    add("lace-picker", |r| assert!(!r.click(Id::LaceCustom)));
    add("ask", |r| {
        r.control.edit(Garment::Combfix, |l| l.centre = 0.3);
        r.click(Id::Save);
    });
    add("name", |r| {
        r.click(Id::SaveAs);
        r.write("Őszi este");
    });
    add("states", |r| {
        r.control.edit(Garment::Combfix, |l| l.sheen = 0.8);
        r.menu.focus = Some(Id::Slide(Slide::Side));
        r.menu.keys = true;
        r.menu.hover = Some(Id::Preset(2));
    });
    all
}

/// In every state all is within the panel, the controls lie apart, and every
/// text has room: at 1080p, 1440p, 4K and on wide windows.
#[test]
fn nothing_overlaps_or_is_cut() {
    for (name, mut r) in states() {
        let p = r.page();
        let whole = canvas::Rect::new(0.0, 0.0, WIDTH, p.height);
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440), (2560, 1080), (5120, 1440), (1280, 720), (1024, 768), (1600, 1200)] {
            let s = scale(w, h);
            assert!((LEFT + WIDTH) * s <= w as f32 && (TOP + p.height) * s <= h as f32 - 8.0 * s, "{name} at {w}x{h}: {} high", p.height);
        }
        // (By layer: what lies over the page covers it.)
        for items in [&p.items[..p.top], &p.items[p.top..]] {
            let widgets: Vec<_> = items.iter().filter_map(|i| if let Item::Widget(w) = i { Some(w) } else { None }).collect();
            for (i, a) in widgets.iter().enumerate() {
                assert!(a.rect.within(&whole), "{name}: {:?} is outside", a.id);
                for b in &widgets[i + 1..] {
                    assert!(!a.rect.overlaps(&b.rect), "{name}: {:?} lies on {:?}", a.id, b.id);
                }
            }
            let mut texts = Vec::new();
            for i in items {
                if let Item::Text { text, x, y, side, style, .. } = i {
                    let w = style.width(text);
                    let x = match side { page::Side::Left => *x, page::Side::Middle => x - w / 2.0, page::Side::Right => x - w };
                    texts.push((text, canvas::Rect::new(x, y - style.size / 2.0, w, style.size)));
                }
            }
            for (i, (text, t)) in texts.iter().enumerate() {
                assert!(t.within(&whole.inset(18.0)), "{name}: {text:?} is outside");
                assert!(!widgets.iter().any(|w| w.rect.overlaps(t)), "{name}: {text:?} lies on a control");
                assert!(!texts[i + 1..].iter().any(|(_, o)| o.overlaps(t)), "{name}: {text:?} lies on another text");
                let boxes = items.iter().filter_map(|i| if let Item::Card(r) | Item::Dialog(r) = i { Some(r) } else { None });
                for b in boxes {
                    assert!(!b.overlaps(t) || t.within(&b.inset(10.0)), "{name}: {text:?} leaves its card");
                }
            }
            for w in &widgets {
                // The words of a control fit.
                let (st, room) = match &w.kind {
                    Kind::Tab { .. } => (page::HEAD, w.rect.w - 8.0),
                    Kind::Slide { big, says, .. } => (if *big { page::HEAD } else { page::NAME }, w.rect.w - page::FIGURES.width("100%").max(page::FIGURES.width(says)) - 8.0),
                    Kind::Line { says, end, .. } => {
                        let aside = if end.is_some() { page::WORDS } else { 0.0 };
                        assert!(end.iter().flatten().all(|e| page::SMALL.width(e) + 8.0 <= page::WORDS));
                        assert!(aside + page::FIGURES.width(says) + 14.0 + 8.0 <= w.rect.right() - page::track(w).right(), "{name}: {says}");
                        (page::NAME, page::track(w).x - aside - w.rect.x - 15.0 - 8.0)
                    }
                    Kind::Switch { .. } => (page::NAME, w.rect.w - 15.0 - 57.0 - 6.0),
                    Kind::Button { .. } | Kind::Small { .. } | Kind::Stop { .. } => (canvas::style(canvas::Face::SemiBold, 14.0), w.rect.w - 8.0),
                    Kind::Preset { .. } if !w.text.starts_with("Www") => (canvas::style(canvas::Face::Medium, 13.5), w.rect.w - 45.0),
                    _ => continue,
                };
                assert!(st.width(&w.text) <= room, "{name}: {:?} is cut: {} of {room}", w.text, st.width(&w.text));
                if let Kind::Slide { end, .. } = &w.kind {
                    assert!(page::SMALL.width(end[0]) + page::SMALL.width(end[1]) + 8.0 <= w.rect.w, "{name}: {end:?}");
                }
            }
        }
    }
}

/// The Status says all of it: no line is cut short.
#[test]
fn the_status_is_not_cut() {
    let mut r = Room::new("status");
    r.menu.advanced = true;
    let lines: Vec<String> = r.health.lines.iter().map(|l| l.1.clone()).collect();
    let p = r.page();
    for l in lines {
        assert!(p.items.iter().any(|i| matches!(i, Item::Text { text, .. } if *text == l)), "{l:?} is cut");
    }
}

#[test]
fn equal_things_are_equal_and_in_line() {
    let mut r = Room::new("equal");
    let p = r.page();
    let of = |f: fn(&Id) -> bool| p.widgets().filter(|w| f(&w.id)).map(|w| w.rect).collect::<Vec<_>>();
    let presets = of(|i| matches!(i, Id::Preset(_)));
    assert_eq!(presets.len(), 8);
    for (i, a) in presets.iter().enumerate() {
        assert_eq!((a.w, a.h, a.y), (presets[0].w, 43.0, presets[i / 4 * 4].y));
        assert_eq!(a.x, presets[i % 4].x);
    }
    let foot = of(|i| matches!(i, Id::Advanced | Id::Reset | Id::Save | Id::SaveAs));
    assert!(foot.iter().all(|b| (b.h, b.y) == (46.0, foot[0].y)));
    assert!(foot.windows(2).all(|w| (w[1].x - w[0].right() - 8.0).abs() < 0.01));
    // The lace's colours stand under the leg's, one place on.
    let (leg, lace) = (of(|i| matches!(i, Id::Swatch(_))), of(|i| matches!(i, Id::LaceSwatch(_))));
    assert!(leg.iter().zip(&lace).all(|(a, b)| a.x == b.x) && lace.len() == 8);
    assert_eq!(p.find(Id::Custom).unwrap().rect.x, p.find(Id::LaceCustom).unwrap().rect.x);
    let cards: Vec<_> = p.items.iter().filter_map(|i| if let Item::Card(r) = i { Some(*r) } else { None }).collect();
    assert!(cards.windows(2).all(|w| w[1].y - w[0].bottom() == 9.0));
    // As high as the design: from 22 to 1053 of 1080.
    assert_eq!(p.height, 1031.0);
    let stops = of(|i| matches!(i, Id::Stop(_)));
    assert!(stops.len() == 5 && stops.iter().all(|s| (s.w - stops[0].w).abs() < 0.01 && (s.h, s.y) == (34.0, stops[0].y)));
}

#[test]
fn a_slider_follows_the_mouse_and_the_keys() {
    let mut r = Room::new("slider");
    let g = Garment::Combfix;
    let id = Id::Slide(Slide::Front);
    let front = |r: &Room| Slide::Front.percent(&r.control.look(g).unwrap());
    let t = page::track(r.page().find(id).unwrap());
    let x = |p: f32| t.x + 10.0 + (t.w - 20.0) * p / 100.0;
    // On the knob nothing jumps.
    r.take(Event::Down(x(55.0) + 6.0, t.centre().1));
    assert_eq!((front(&r), r.control.edited(g)), (55, false));
    r.take(Event::Move(x(75.0) + 6.0, t.centre().1 + 300.0));
    assert_eq!(front(&r), 75);
    assert!(r.menu.dragging());
    r.menu.shift(true);
    r.take(Event::Move(x(85.0) + 6.0, 0.0));
    assert_eq!(front(&r), 77);
    r.menu.shift(false);
    r.take(Event::Move(9999.0, 0.0));
    assert_eq!(front(&r), 100);
    r.take(Event::Up);
    assert!(!r.menu.dragging());
    r.take(Event::Move(x(20.0), t.centre().1));
    assert_eq!(front(&r), 100, "not held any more");
    r.take(Event::Down(x(20.0), t.centre().1));
    r.take(Event::Up);
    assert_eq!(front(&r), 20);
    r.take(Event::Wheel(1.0));
    r.take(Event::Wheel(0.5));
    r.take(Event::Wheel(0.5));
    assert_eq!(front(&r), 22);
    r.take(Event::Key(vk::LEFT, false));
    r.take(Event::Key(vk::RIGHT, true));
    assert_eq!(front(&r), 18);
    assert_eq!(r.control.look(Garment::Fishnet).unwrap().centre, 0.55, "the other garment's stays");
    r.click(Id::Reset);
    assert_eq!((front(&r), r.control.edited(g)), (55, false));
    // The game's own look has no sliders.
    r.click(Id::Preset(0));
    r.take(Event::Down(x(20.0), t.centre().1));
    assert!(!r.menu.dragging() && r.control.look(g).is_none());
}

/// Length and band height belong to the garment: with every preset, in the
/// file when saved, back at what is saved with Reset.
#[test]
fn the_fit_is_the_garments() {
    use crate::fit::Fit;
    let mut r = Room::new("fit-slides");
    let (length, height) = (Id::Fit(Part::Length), Id::Fit(Part::Height));
    let says = |r: &mut Room, id| match r.page().find(id).unwrap().kind.clone() { Kind::Slide { says, .. } => says, _ => unreachable!() };
    let saved = |r: &Room| File::new(&r.dir).load().fit;
    assert_eq!((says(&mut r, length), says(&mut r, height)), ("0.0 cm".into(), "8.3 cm".into()));
    let t = page::track(r.page().find(length).unwrap());
    r.take(Event::Down(t.x + 10.0 + (t.w - 20.0) * 0.5, t.centre().1));
    assert!(r.menu.dragging());
    r.take(Event::Up);
    assert_eq!((says(&mut r, length).as_str(), r.control.fit(), saved(&r)), ("\u{2013}25.0 cm", Fit { length: -25.0, height: 0.0 }, Fit::default()));
    assert!(r.control.edited(Garment::Combfix) && !r.control.look_edited(Garment::Combfix));
    // A millimetre by the wheel or Shift and an arrow, five by an arrow.
    r.take(Event::Wheel(1.0));
    r.take(Event::Key(vk::RIGHT, true));
    r.take(Event::Key(vk::LEFT, false));
    assert_eq!(r.control.fit().length, -25.3);
    for (x, to) in [(9999.0, 4.0), (-9999.0, -6.8), (t.w * 0.0, -6.8)] {
        let t = page::track(r.page().find(height).unwrap());
        r.take(Event::Down(t.x + 12.0, t.centre().1));
        r.take(Event::Move(x, 0.0));
        r.take(Event::Up);
        assert_eq!(r.control.fit().height, to);
    }
    r.control.edit_band(|b| b.fit.height = 2.0);
    // Another preset, the game's own too, keeps them, and they can be moved there.
    r.click(Id::Preset(0));
    assert_eq!(r.control.fit(), Fit { length: -25.3, height: 2.0 });
    assert!(r.page().find(length).unwrap().enabled && !r.page().find(Id::Slide(Slide::Front)).unwrap().enabled);
    let before = std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    r.click(Id::Save);
    assert!(r.menu.overlay.is_none() && !r.control.edited(Garment::Combfix));
    assert_eq!(saved(&r), Fit { length: -25.3, height: 2.0 });
    let after = std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    let changed: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).map(|x| x.1).collect();
    assert_eq!((changed, before.lines().count()), (vec!["profile = original", "length_cm = -25.3", "lace_height_cm = 2"], after.lines().count()));
    r.control.edit_band(|b| b.fit = Fit { length: 6.0, height: 4.0 });
    r.click(Id::Reset);
    assert_eq!(r.control.fit(), Fit { length: -25.3, height: 2.0 });
    // The tights have none.
    r.click(Id::Tab(1));
    assert!(r.page().find(length).is_none() && r.page().find(Id::Stop(0)).is_none());
}

/// Two presets with a band each: the controls show the chosen one's at once.
#[test]
fn a_preset_brings_its_band() {
    let mut r = Room::new("bands");
    std::fs::create_dir_all(r.dir.join("lace")).unwrap();
    for name in ["Rose", "Gothic"] {
        std::fs::write(r.dir.join("lace").join(format!("{name}.dds")), crate::nylon::band::tests::alpha_file(|_, _| 200)).unwrap();
    }
    let seen = |r: &mut Room| {
        r.menu.notice = None;
        let p = r.page();
        let on = |f: fn(&Kind) -> bool| p.widgets().filter(|w| f(&w.kind)).map(|w| w.id).filter(|i| matches!(i, Id::Stop(_) | Id::LaceSwatch(_) | Id::Match)).collect::<Vec<_>>();
        let marked = on(|k| matches!(k, Kind::Stop { on: true } | Kind::Swatch { on: true, .. } | Kind::Switch { on: true }));
        let texts: Vec<String> = p.items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text.clone()) } else { None }).collect();
        let lace = ["Rose", "Gothic", "Dense lace"].into_iter().find(|n| texts.iter().any(|t| t == n)).unwrap();
        (lace, marked, texts.iter().any(|t| t == "Unsaved changes"))
    };
    let edge = |r: &mut Room| {
        r.click(Id::Advanced);
        let on = r.page().widgets().filter(|w| matches!(w.id, Id::Edge(_)) && w.kind == Kind::Small { on: true }).map(|w| w.id).collect::<Vec<_>>();
        r.click(Id::Back);
        on
    };
    let own = |r: &Room, name: &str| Id::Preset(r.control.settings.profiles.iter().position(|(n, _)| n == name).unwrap());
    // Original, Rose, Gothic: two on, one on.
    let save = |r: &mut Room, name: &str| {
        r.click(Id::SaveAs);
        r.write(name);
        r.take(Event::Key(vk::ENTER, false));
    };
    r.control.edit_band(|b| b.lace.pattern = "Rose".into());
    r.click(Id::LaceSwatch(3));
    r.click(Id::Stop(2));
    r.click(Id::Match);
    assert!(seen(&mut r).2);
    save(&mut r, "one");
    r.click(Id::LaceOn);
    r.click(Id::LaceSwatch(0));
    r.click(Id::Stop(4));
    r.click(Id::Match);
    r.click(Id::Advanced);
    r.click(Id::Edge(Edge::Straight));
    r.click(Id::Back);
    save(&mut r, "two");
    let one = ("Rose", vec![Id::Stop(2), Id::Match, Id::LaceSwatch(3)], false);
    let two = ("Gothic", vec![Id::Stop(4), Id::LaceSwatch(0)], false);
    for _ in 0..2 {
        for (name, want, e) in [("two", &two, Edge::Straight), ("one", &one, Edge::Scalloped)] {
            let id = own(&r, name);
            r.menu.show_chosen(&r.control);
            r.menu.preset_row = 2;
            r.click(id);
            assert_eq!((&seen(&mut r), edge(&mut r)), (want, vec![Id::Edge(e)]), "{name}");
        }
    }
    // One of the mod's own keeps what is seen; there is nothing to save in it.
    r.menu.preset_row = 0;
    r.click(Id::Preset(2));
    assert_eq!(seen(&mut r), one);
    r.click(Id::Save);
    assert_eq!(r.menu.notice.as_ref().unwrap().0, "Nothing to save");
    // One's own of before takes the band with Save, also if nothing was changed since.
    r.click(Id::Tab(1));
    save(&mut r, "old");
    r.click(Id::Tab(0));
    r.menu.preset_row = 2;
    let id = own(&r, "old");
    r.click(id);
    assert_eq!(seen(&mut r), one);
    r.click(Id::Save);
    assert_eq!(r.menu.notice.as_ref().unwrap().0, "Saved");
    assert_eq!(File::new(&r.dir).load().kept("old"), r.control.settings.kept("one"));
    r.click(Id::Save);
    assert_eq!(r.menu.notice.as_ref().unwrap().0, "Nothing to save");
}

/// The five lengths: each sets both, and the nearest is marked wherever the
/// slider is.
#[test]
fn the_lengths_have_buttons() {
    let mut r = Room::new("stops");
    let marked = |r: &mut Room| r.page().widgets().filter(|w| w.kind == Kind::Stop { on: true }).map(|w| w.id).collect::<Vec<_>>();
    let says = |r: &mut Room| [Part::Length, Part::Height].map(|p| match &r.page().find(Id::Fit(p)).unwrap().kind { Kind::Slide { says, .. } => says.clone(), _ => unreachable!() });
    assert_eq!(marked(&mut r), [Id::Stop(0)]);
    for (i, words) in [["0.0 cm", "8.3 cm"], ["\u{2013}13.0 cm", "6.5 cm"], ["\u{2013}32.0 cm", "5.0 cm"], ["\u{2013}42.0 cm", "4.0 cm"], ["\u{2013}54.0 cm", "2.5 cm"]].into_iter().enumerate().rev() {
        r.click(Id::Stop(i));
        assert_eq!((marked(&mut r), says(&mut r)), (vec![Id::Stop(i)], words.map(String::from)));
    }
    assert!(!r.control.edited(Garment::Combfix), "back at what is saved");
    r.click(Id::Stop(4));
    r.click(Id::Save);
    let text = std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    assert!(text.contains("length_cm = -54\n") && text.contains("lace_height_cm = -5.8\n"), "{text}");
    for (cm, i) in [(6.0, 0), (-6.0, 0), (-7.0, 1), (-22.0, 1), (-23.0, 2), (-38.0, 3), (-47.0, 3), (-49.0, 4), (-56.0, 4)] {
        r.control.edit_band(|b| b.fit.length = cm);
        assert_eq!(marked(&mut r), [Id::Stop(i)], "{cm}");
    }
}

#[test]
fn saving_asks_and_names() {
    let mut r = Room::new("saving");
    let g = Garment::Combfix;
    r.click(Id::Save);
    assert_eq!(r.menu.overlay, None);
    r.click(Id::Swatch(6));
    r.click(Id::LaceSwatch(3));
    r.click(Id::Save);
    assert!(matches!(&r.menu.overlay, Some(Overlay::Ask(Ask::Save { shipped: true, other: Some("Tights"), .. }))));
    // Nothing below can be used now.
    let page = r.page();
    let (x, y) = page.find(Id::Preset(0)).unwrap().rect.centre();
    r.take(Event::Down(x, y));
    r.take(Event::Up);
    assert_eq!(r.control.profile(g), "den40");
    assert!(!r.take(Event::Key(vk::ESC, false)), "Esc closes the question first");
    assert!(r.menu.overlay.is_none() && r.control.edited(g));
    r.click(Id::SaveAs);
    r.write("den40");
    r.take(Event::Key(vk::ENTER, false));
    assert!(r.menu.overlay.is_some(), "the name is taken");
    for _ in 0..9 {
        r.take(Event::Key(vk::BACK, false));
    }
    r.write("Fehér ű");
    r.take(Event::Key(vk::ENTER, false));
    assert_eq!((r.control.profile(g), r.control.edited(g), &r.menu.overlay), ("Fehér ű", false, &None));
    let again = File::new(&r.dir).load();
    assert_eq!(again.profile("Fehér ű").unwrap().unwrap().colour, SWATCHES[6].1);
    assert_eq!((again.lace.colour, again.worn[0].profile.as_str()), (Some(SWATCHES[2].1), "Fehér ű"));
    r.click(Id::LaceSwatch(0));
    assert_eq!(r.control.shown(g).lace, None);
    // Advanced.
    r.click(Id::Advanced);
    r.click(Id::Steps(STEPS[2]));
    r.click(Id::Hotkeys);
    r.click(Id::Hot(Hot::Next));
    r.take(Event::Chord(hotkey::MENU));
    assert_eq!(r.control.settings.key, Some(hotkey::NEXT), "F1 is the menu's");
    r.click(Id::Hot(Hot::Next));
    r.take(Event::Chord(Hotkey::plain(0x76)));
    assert_eq!((r.control.settings.key, r.control.settings.steps), (Some(Hotkey::plain(0x76)), 16));
    r.click(Id::Done);
    r.click(Id::Coverage);
    assert!(r.control.shown(g).way.coverage);
    let before = std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    // The edge is saved at once, beside edits that are not.
    r.control.edit_band(|b| b.follow = true);
    assert_eq!(r.control.shown(g).cut, Some(Cut { top: 484, arches: true }), "what a new player has");
    r.click(Id::Edge(Edge::Natural));
    assert!(r.control.shown(g).cut.is_none() && r.control.edited(g));
    let again = File::new(&r.dir).load();
    assert!(again.edge == Edge::Natural && !again.worn[0].follow);
    r.click(Id::Edge(Edge::Straight));
    assert_eq!(r.control.shown(g).cut, Some(Cut::straight(484)));
    // An older ini gets the new line; the old one stays and no longer counts.
    let old = SHIPPED.replace("lace_edge = scalloped", "lace_straight = false");
    std::fs::write(r.dir.join("LuciaNylon.ini"), old).unwrap();
    r.control.reload(r.file.again().unwrap());
    assert_eq!(r.control.settings.edge, Edge::Natural);
    r.click(Id::Edge(Edge::Scalloped));
    let text = std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    assert!(text.contains("lace_straight = false") && File::new(&r.dir).load().edge == Edge::Scalloped);
    std::fs::write(r.dir.join("LuciaNylon.ini"), before).unwrap();
    r.control.reload(r.file.again().unwrap());
    r.click(Id::Delete(10));
    r.click(Id::Yes);
    assert_eq!((r.control.profile(g), r.control.settings.profiles.len()), ("den40", 10));
    assert!(r.take(Event::Key(vk::ESC, false)), "Esc closes");
}

#[test]
fn the_hotkeys_are_set_in_the_menu() {
    let mut r = Room::new("hotkeys");
    let ini = |r: &Room| std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap();
    let keys = |r: &Room| hotkey::both(r.control.settings.menu, r.control.settings.key);
    let of = |t: &str| Event::Chord(Hotkey::parse(t).unwrap().unwrap());
    r.click(Id::Advanced);
    r.click(Id::Hotkeys);
    let before = ini(&r);
    r.click(Id::Hot(Hot::Menu));
    // Esc leaves it, and the dialog stays; Ctrl alone is no key yet.
    r.take(Event::Chord(Hotkey::plain(0x11)));
    assert_eq!(r.menu.waits_for_key, Some(Hot::Menu));
    assert!(!r.take(Event::Key(vk::ESC, false)));
    assert_eq!((r.menu.waits_for_key, &r.menu.overlay), (None, &Some(Overlay::Hotkeys)));
    // Enter, Esc, a Windows key, a button of the mouse, and the other's key.
    for vk in [vk::ENTER, vk::ESC, 0x5B, 0x5C, 1, 2, 4, 0x7A] {
        r.click(Id::Hot(Hot::Menu));
        r.take(Event::Chord(Hotkey::plain(vk)));
        assert_eq!(r.menu.waits_for_key, None);
        assert!(r.menu.notice.is_some());
    }
    assert_eq!((keys(&r).as_str(), ini(&r)), ("menu F1, next preset F11", before.clone()));
    // A new one counts at once, is in the file, and is what the texts say.
    r.click(Id::Hot(Hot::Menu));
    r.take(of("Ctrl+Shift+F9"));
    r.click(Id::Hot(Hot::Next));
    r.take(of("F4"));
    assert_eq!(keys(&r), "menu Ctrl+Shift+F9, next preset F4");
    assert!(ini(&r).contains("menu_key = Ctrl+Shift+F9") && ini(&r).contains("next_preset_key = F4"));
    let texts = |r: &mut Room| r.page().items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text.clone()) } else { None }).collect::<Vec<_>>();
    assert!(texts(&mut r).iter().any(|t| t.contains("VISE")), "warned, and allowed");
    r.click(Id::Done);
    r.click(Id::Back);
    r.menu.notice = None;
    assert!(texts(&mut r).iter().any(|t| t == "Ctrl+Shift+F9 to close"));
    r.click(Id::Advanced);
    r.click(Id::Hotkeys);
    r.click(Id::HotReset);
    assert_eq!((keys(&r).as_str(), ini(&r)), ("menu F1, next preset F11", before));
}

#[test]
fn the_skin_fixes_are_saved_when_let_go() {
    for (f, first, older) in [(Fix::Ankle, 4.0, 4.0), (Fix::Edge, 1.0, 4.0), (Fix::Top, 6.0, 6.0), (Fix::Leg, 4.0, 4.0)] {
        skin_fix(f, first, older);
    }
}

/// `first` for a new player, `older` where an ini has no such line.
fn skin_fix(fix: Fix, first: f32, older: f32) {
    let mut r = Room::new("skin-fix");
    let line = |l: &str| l.starts_with(fix.key());
    let g = Garment::Combfix;
    assert!(r.page().find(Id::Fix(fix)).is_none(), "the main panel stays");
    r.click(Id::Advanced);
    assert_eq!(r.control.fix(fix), first);
    // What the card gets: the marks, and for the lace the mesh as well (its
    // inner layer has to stay under the skin).
    let seen = |r: &mut Room| (r.control.shown(g).shifts, r.control.shape());
    let was = seen(&mut r);
    let t = page::track(r.page().find(Id::Fix(fix)).unwrap());
    let y = t.centre().1;
    let saved = |r: &Room| File::new(&r.dir).load().fixes[fix as usize];
    r.take(Event::Move(t.right() - 5.0, y));
    r.take(Event::Down(t.right() - 5.0, y));
    assert!(r.menu.dragging());
    // Seen at once, in the file when let go.
    let now = seen(&mut r);
    assert!(now.0 != was.0 && saved(&r) == first && (fix != Fix::Ankle || now.1 == was.1));
    for (shifts, shape) in [&was, &now] {
        assert!(shape.sink >= shifts.band_most() && shape.sink >= r.control.fix(Fix::Leg).min(4.0), "{fix:?}: {shape:?}");
    }
    assert!(fix != Fix::Leg || now.1.sink >= r.control.fix(Fix::Leg));
    r.take(Event::Up);
    assert_eq!((r.control.fix(fix), saved(&r)), (fix.most(), fix.most()));
    r.take(Event::Down(t.x + 2.0, y));
    r.take(Event::Up);
    assert_eq!((r.control.fix(fix), saved(&r)), (0.0, 0.0));
    let says = |r: &mut Room| match r.page().find(Id::Fix(fix)).unwrap().kind.clone() { Kind::Line { says, .. } => says, _ => unreachable!() };
    assert_eq!(says(&mut r), "Off");
    r.take(Event::Key(vk::RIGHT, false));
    r.take(Event::Key(vk::RIGHT, true));
    assert_eq!((says(&mut r).as_str(), saved(&r)), ("1.5 mm", 1.5));
    r.take(Event::Move(t.x + 50.0, y));
    r.take(Event::Wheel(-1.0));
    assert_eq!(saved(&r), 1.0);
    // An older ini has no such line: it gets one, and nothing else changes.
    let (own, at) = (std::env::var("LUCIA_NYLON_INI").ok(), r.dir.join("LuciaNylon.ini"));
    let own = own.map_or(SHIPPED.into(), |p| std::fs::read_to_string(p).unwrap());
    let old: String = own.split_inclusive('\n').filter(|l| !line(l)).collect();
    std::fs::write(&at, &old).unwrap();
    r.file = File::new(&r.dir);
    r.control = Control::new(r.file.load(), Laces::new(&r.dir));
    assert_eq!(r.control.fix(fix), older);
    r.take(Event::Wheel(1.0));
    let new = std::fs::read_to_string(&at).unwrap();
    let kept: String = new.split_inclusive('\n').filter(|l| !line(l)).collect();
    assert_eq!((kept, saved(&r)), (old, older + 0.5));
    // Edits and presets stay as they were; and the tights have none.
    assert!(!r.control.edited(g));
    r.click(Id::Back);
    r.click(Id::Tab(1));
    r.click(Id::Advanced);
    assert!(r.page().find(Id::Fix(fix)).is_none());
}

#[test]
fn a_colour_is_picked_and_typed() {
    let mut r = Room::new("picker");
    let g = Garment::Combfix;
    r.click(Id::LaceCustom);
    let s = r.page().find(Id::Shades).unwrap().rect;
    r.take(Event::Down(s.x, s.y));
    r.take(Event::Up);
    assert_eq!(r.control.shown(g).lace, Some([255, 255, 255]));
    r.click(Id::Hex);
    r.write("1f8Az0");
    assert_eq!(r.control.shown(g).lace, Some([255, 255, 255]));
    r.write("c");
    assert_eq!(r.control.shown(g).lace, Some([0x1f, 0x8a, 0x0c]));
    r.take(Event::Key(vk::ENTER, false));
    assert!(r.menu.overlay.is_none());
    // Beside it: closed as well.
    r.click(Id::Custom);
    r.take(Event::Down(5.0, 5.0));
    assert!(r.menu.overlay.is_none());
}

#[test]
fn the_keyboard_reaches_everything() {
    let mut r = Room::new("keys");
    // (A bar scrolls what the focus scrolls by itself.)
    let all: Vec<Id> = r.page().usable().map(|w| w.id).filter(|i| *i != Id::PresetBar).collect();
    for way in [false, true] {
        let mut seen = Vec::new();
        for _ in 0..all.len() {
            r.take(Event::Key(vk::TAB, way));
            seen.push(r.menu.focus.unwrap());
        }
        assert!(all.iter().all(|i| seen.contains(i)));
    }
    r.menu.focus = Some(Id::Preset(5));
    for (key, to) in [(vk::RIGHT, Id::Preset(6)), (vk::UP, Id::Preset(2)), (vk::LEFT, Id::Preset(1)), (vk::UP, Id::Tab(0)), (vk::RIGHT, Id::Tab(1)), (vk::RIGHT, Id::Tab(1))] {
        r.take(Event::Key(key, false));
        assert_eq!(r.menu.focus, Some(to));
    }
    r.take(Event::Key(vk::ENTER, false));
    assert_eq!(r.menu.tab, Garment::Fishnet);
    // More presets than rows: the grid scrolls after the focus.
    r.more(&["a", "b", "c", "d", "e"]);
    r.menu.preset_row = 0;
    r.menu.focus = Some(Id::Preset(6));
    r.take(Event::Key(vk::DOWN, false));
    assert_eq!((r.menu.focus, r.menu.preset_row), (Some(Id::Preset(10)), 1));
    r.take(Event::Key(vk::DOWN, false));
    assert_eq!((r.menu.focus, r.menu.preset_row), (Some(Id::Preset(14)), 2));
}

/// Opens where the garment is.
#[test]
fn it_opens_on_what_is_worn() {
    let mut r = Room::new("open");
    for (on, tab) in [([false, true], Garment::Fishnet), ([true, true], Garment::Fishnet), ([true, false], Garment::Combfix), ([false; 2], Garment::Combfix)] {
        r.menu.open(on, &r.control);
        assert_eq!(r.menu.tab, tab);
    }
}

/// The font of the DLL has every letter the menu writes. (It has no minus sign,
/// and what it lacks is not drawn at all.)
#[test]
fn every_letter_is_in_the_font() {
    for (name, mut r) in states() {
        for i in 0..super::values::STOPS.len() {
            r.control.edit_band(|b| b.fit = super::values::stop(i));
            for item in &r.page().items {
                let mut all = Vec::new();
                match item {
                    Item::Text { text, .. } => all.push(text.clone()),
                    Item::Widget(w) => {
                        all.push(w.text.clone());
                        match &w.kind {
                            Kind::Line { says, end, .. } => {
                                all.push(says.clone());
                                all.extend(end.iter().flatten().map(|s| (*s).to_string()));
                            }
                            other => all.extend(format!("{other:?}").split('"').skip(1).step_by(2).map(String::from)),
                        }
                    }
                    _ => {}
                }
                for c in all.iter().flat_map(|t| t.chars()) {
                    for face in [canvas::Face::Regular, canvas::Face::Medium, canvas::Face::SemiBold, canvas::Face::Bold] {
                        assert!(face.has(c), "{name}: {c:?} of {all:?} is not in {face:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn parts_are_the_whole() {
    for (_, room) in states() {
        let mut room = room;
        let laces = room.control.laces.names().to_vec();
        let view = View { control: &room.control, laces: &laces, health: &room.health };
        let mut one = Canvas::new();
        draw::draw(&mut one, &room.menu, &view, 1.25, true);
        let mut parts: Vec<Canvas> = (0..5).map(|i| Canvas::part(i, 5)).collect();
        draw::draw_in_parts(&mut parts, &room.menu, &view, 1.25, true);
        assert!(one.px == parts.iter().flat_map(|p| p.px.iter().copied()).collect::<Vec<_>>());
    }
}

/// Who sees no nylon with *Original* is told so, and nothing is changed for that.
#[test]
fn original_is_said_to_be_the_games_own_look() {
    let mut room = Room::new("says-original");
    let said = |room: &mut Room| {
        let page = room.page();
        page.items.iter().any(|i| matches!(i, Item::Text { text, .. } if text == page::IS_ORIGINAL))
    };
    for g in Garment::ALL {
        room.menu.tab = g;
        room.control.choose(g, "den40");
        assert!(!said(&mut room));
        room.control.choose(g, crate::settings::ORIGINAL);
        assert!(said(&mut room));
        assert_eq!(room.control.profile(g), crate::settings::ORIGINAL);
    }
    // The Status has room for the longest of its lines.
    for worn in [&[Garment::Combfix][..], &[Garment::Fishnet], &Garment::ALL] {
        let text = crate::is_original(worn);
        room.health.lines = vec![(true, text.clone()); 4];
        room.menu.advanced = true;
        assert!(room.page().items.iter().any(|i| matches!(i, Item::Text { text: t, .. } if *t == text)), "{text}: cut");
    }
}
