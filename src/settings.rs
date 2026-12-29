//! `LuciaNylon.ini`: the profiles, and which one each garment starts with.
//! What is shown is [`crate::control`]'s; how the text is changed, [`crate::ini`]'s.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::fit::{Fit, HEIGHT, LENGTH};
use crate::hotkey::{self, Hotkey};
use crate::ini::Ini;
use crate::lmb::Parts;
use crate::nylon::band::{CUTS, DRAWN, Edge};
use crate::smoothing::{EARLIER, SKIN, Smoothing};
use crate::nylon::{FOOT_MAX, Look, STEPS, colour};
use crate::textures::Garment;

/// The file a new player gets: written at the first start, so that an update
/// never brings one over the player's own.
pub const SHIPPED: &str = include_str!("../LuciaNylon.ini");
/// The profile of the game's own look. It has no section.
pub const ORIGINAL: &str = "original";
/// The one of 1.6.0. An older ini has no section of it, and its `profiles` line
/// does not name it: it is there all the same, without a word in the file.
pub const WET_LOOK: &str = "oil_wet_look";
/// What a garment starts with if the file does not say.
const FIRST: &str = "den40";

/// A garment's own section.
#[derive(Debug, Clone, PartialEq)]
pub struct Worn {
    pub profile: String,
    /// `leg_follows_lace`: the leg keeps the game's colour, as the lace does.
    pub follow: bool,
}

/// The thigh-highs' lace.
#[derive(Debug, Clone, PartialEq)]
pub struct Lace {
    /// `lace`: the name of a pattern file; [`OWN`]: the game's.
    pub pattern: String,
    /// `lace_color`; none: the game's, of the variant worn.
    pub colour: Option<[u8; 3]>,
}

/// What a preset may have of the thigh-highs too.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub lace: Lace,
    pub follow: bool,
    pub fit: Fit,
    pub edge: Edge,
}

/// One setting of a [`Band`].
#[derive(Debug, Clone, PartialEq)]
pub enum One {
    Follow(bool),
    Pattern(String),
    Colour(Option<[u8; 3]>),
    Edge(Edge),
    Length(f32),
    Height(f32),
}

impl One {
    /// The line `raw` of the key `BAND[i]`; what is wrong with it.
    fn read(i: usize, raw: &str) -> Result<One, String> {
        let line = raw.split(['#', ';']).next().unwrap_or("").trim();
        let (name, value) = line.split_once('=').map_or((BAND[i], ""), |(n, v)| (n.trim(), v.trim()));
        let cm = |(least, most): (f32, f32)| match value.replace(',', ".").parse::<f32>() {
            Ok(n) if (least..=most).contains(&n) => Ok(n),
            _ => Err(format!("{name} = {value}: {least} to {most}")),
        };
        match i {
            0 => yes(value).map(One::Follow).ok_or_else(|| format!("{name} = {value}: true or false")),
            1 => Ok(One::Pattern(if is_original(value) { OWN.into() } else { value.to_string() })),
            2 => {
                // (A colour begins with a `#`, as a comment does.)
                let whole = raw.split_once('=').map_or("", |(_, v)| v);
                match colour(whole) {
                    Some(c) => Ok(One::Colour(Some(c))),
                    None if is_original(value) && !whole.trim_start().starts_with('#') => Ok(One::Colour(None)),
                    None => Err(format!("{name}: neither original nor a colour #rrggbb: {}", whole.trim())),
                }
            }
            3 => Edge::named(value).map(One::Edge).ok_or_else(|| format!("{name} = {value}: natural, straight or scalloped")),
            4 => cm(LENGTH).map(One::Length),
            _ => cm(HEIGHT).map(One::Height),
        }
    }

    /// As the ini has it.
    pub fn text(&self) -> String {
        match self {
            One::Follow(on) => on.to_string(),
            One::Pattern(name) => name.clone(),
            One::Colour(c) => c.map_or(OWN.into(), crate::control::hex),
            One::Edge(e) => e.name().to_lowercase(),
            One::Length(cm) | One::Height(cm) => cm.to_string(),
        }
    }
}

/// The keys of a [`Band`], in `[combfix]` and in a preset's section.
pub const BAND: [&str; 6] = ["leg_follows_lace", "lace", "lace_color", "lace_edge", "length_cm", "lace_height_cm"];

fn band_key(name: &str) -> Option<usize> {
    let name = if name.eq_ignore_ascii_case("lace_colour") { BAND[2] } else { name };
    BAND.iter().position(|k| k.eq_ignore_ascii_case(name))
}

/// Some settings of a [`Band`], by [`BAND`]; none: nothing is said of that one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept(pub [Option<One>; 6]);

impl Kept {
    pub fn all(b: &Band) -> Kept {
        Kept([
            Some(One::Follow(b.follow)),
            Some(One::Pattern(b.lace.pattern.clone())),
            Some(One::Colour(b.lace.colour)),
            Some(One::Edge(b.edge)),
            Some(One::Length(b.fit.length)),
            Some(One::Height(b.fit.height)),
        ])
    }

    /// What is in `now` otherwise than in `was`.
    pub fn changed(now: &Band, was: &Band) -> Kept {
        let (mut now, was) = (Kept::all(now), Kept::all(was));
        for (n, w) in now.0.iter_mut().zip(was.0) {
            n.take_if(|n| Some(&*n) == w.as_ref());
        }
        now
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    /// Without the settings `other` has.
    pub fn without(mut self, other: &Kept) -> Kept {
        for (one, o) in self.0.iter_mut().zip(&other.0) {
            one.take_if(|_| o.is_some());
        }
        self
    }

    /// Those of `other` count over these.
    pub fn over(&mut self, other: &Kept) {
        for (one, o) in self.0.iter_mut().zip(&other.0).filter(|(_, o)| o.is_some()) {
            one.clone_from(o);
        }
    }

    pub fn put(&self, b: &mut Band) {
        for one in self.0.iter().flatten().cloned() {
            match one {
                One::Follow(on) => b.follow = on,
                One::Pattern(name) => b.lace.pattern = name,
                One::Colour(c) => b.lace.colour = c,
                One::Edge(e) => b.edge = e,
                One::Length(cm) => b.fit.length = cm,
                One::Height(cm) => b.fit.height = cm,
            }
        }
    }

    /// Its lines in the ini.
    pub fn lines(&self) -> impl Iterator<Item = (&'static str, String)> {
        BAND.into_iter().zip(&self.0).filter_map(|(key, one)| Some((key, one.as_ref()?.text())))
    }
}

const RELIEF_MAX: f32 = 3.0;
/// By [`Fix`], where the file does not say.
const FIXES: [f32; 4] = [4.0, 4.0, 6.0, 4.0];
/// `back_fix_mm` and `back_out_mm`, the same, and the most of each.
const BACK: [f32; 2] = [12.0, 3.0];
const BACK_MAX: [f32; 2] = [FOOT_MAX, 12.0];
/// The most of `debug_shift_mm`.
const DEBUG_MAX: f32 = 200.0;

/// Where skin may come through, and what helps, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// From the ankle down the cloth is drawn nearer to the camera.
    Ankle,
    /// The top edge is drawn in to the thigh.
    Edge,
    /// The lace is drawn nearer to the camera.
    Top,
    /// The leg between ankle and lace is.
    Leg,
}

impl Fix {
    /// In the order of the menu.
    pub const ALL: [Fix; 4] = [Fix::Edge, Fix::Top, Fix::Leg, Fix::Ankle];

    pub fn key(self) -> &'static str {
        ["foot_fix_mm", "edge_fit_mm", "top_fix_mm", "leg_fix_mm"][self as usize]
    }

    /// In the menu.
    pub fn name(self) -> &'static str {
        ["Ankle skin fix", "Top edge fit", "Top edge skin fix", "Leg skin fix"][self as usize]
    }

    /// What the ends of its slider mean, where that is not plain.
    pub fn ends(self) -> Option<[&'static str; 2]> {
        (self == Fix::Edge).then_some(["Loose", "Tight"])
    }

    /// The most the ini may have.
    fn limit(self) -> f32 {
        match self {
            Fix::Edge => 12.0,
            Fix::Leg => 10.0,
            _ => FOOT_MAX,
        }
    }

    /// The end of its slider. (With more than about 10 mm of shift the lace
    /// begins to show at the edges of a finger that lies on it.)
    pub fn most(self) -> f32 {
        if self == Fix::Top { 10.0 } else { self.limit() }
    }
}

/// The game's own lace, in the ini.
pub const OWN: &str = "original";

/// The shipped profiles' names before the first release, and those of now. The
/// old ones are read for good.
const RENAMED: [(&str, &str); 6] = [
    ("eredeti", ORIGINAL),
    ("nejlon_matt", "sheer_matte"),
    ("nejlon_szat\u{e9}n", "satin"),
    ("nejlon_szaten", "satin"),
    ("nejlon_glitter", "black_glitter"),
    ("ezust_glitter", "silver_glitter"),
];

/// A profile's name as it is now.
pub fn english(name: &str) -> &str {
    RENAMED.iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new)
}

/// A section's name as it is now.
pub fn section(name: &str) -> Cow<'_, str> {
    match name.strip_prefix("profile.") {
        Some(profile) if english(profile) != profile => format!("profile.{}", english(profile)).into(),
        _ if name.eq_ignore_ascii_case("harisnya") => "general".into(),
        _ => name.into(),
    }
}

pub fn is_original(name: &str) -> bool {
    ["", OWN, RENAMED[0].0].iter().any(|n| name.trim().eq_ignore_ascii_case(n))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// `next_preset_key` (before 1.4.2 `profile_key`): goes to the next profile.
    pub key: Option<Hotkey>,
    /// `menu_key`: opens the menu.
    pub menu: Option<Hotkey>,
    /// `dither_steps`: how many noises take turns.
    pub steps: u8,
    /// `smoothing`, and `skin_tone`: the skin it mixes in.
    pub smoothing: Smoothing,
    pub skin: [u8; 3],
    pub lace: Lace,
    /// `lace_edge`, `lace_top`: how the lace ends at the top, and at which
    /// column of 512. (Before 1.2.0 `lace_straight`, true or false.)
    pub edge: Edge,
    pub top: u32,
    /// `lace_relief`: 1 as the patterns were drawn.
    pub relief: f32,
    /// By [`Fix`].
    pub fixes: [f32; 4],
    /// `back_fix_mm`, `back_out_mm`: below the buttock the lace's shift, and how
    /// far the edge is let out.
    pub back: [f32; 2],
    /// `debug_shift_mm`: the whole band by so much, to see that it works.
    pub debug: f32,
    /// `length_cm`, `lace_height_cm`.
    pub fit: Fit,
    /// The profiles in the order of the key; none has a look: the game's own.
    pub profiles: Vec<(String, Option<Look>)>,
    /// What the profiles have of the thigh-highs' own settings, those that have any.
    pub kept: Vec<(String, Kept)>,
    /// By [`Garment`].
    pub worn: [Worn; 2],
    /// `lmb_shader`, `lmb_textures`, `lmb_menu`: read at the start alone.
    pub lmb: Parts,
}

impl Settings {
    pub fn profile(&self, name: &str) -> Option<&Option<Look>> {
        self.profiles.iter().find(|(n, _)| n == name).map(|(_, look)| look)
    }

    /// What `profile` has of the thigh-highs' own settings, as the file says it.
    pub fn kept(&self, profile: &str) -> Kept {
        self.kept.iter().find(|(n, _)| n == profile).map(|(_, k)| k.clone()).unwrap_or_default()
    }

    /// What `[combfix]` says.
    pub fn band(&self) -> Band {
        Band { lace: self.lace.clone(), follow: self.worn[Garment::Combfix as usize].follow, fit: self.fit, edge: self.edge }
    }
}

/// The text of an ini, which an editor may have saved as UTF-8, UTF-16 or in
/// a Windows code page.
fn read(path: &Path) -> std::io::Result<String> {
    Ok(Ini::read(path)?.text())
}

fn yes(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" | "igen" => Some(true),
        "false" | "0" | "off" | "no" | "nem" => Some(false),
        _ => None,
    }
}

/// The settings a text gives, and what is wrong in it.
pub fn parse(text: &str) -> (Settings, Vec<String>) {
    read_as(text, false)
}

/// As [`parse`], with [`WET_LOOK`] if the file has none and does not say no.
fn parse_offering(text: &str) -> (Settings, Vec<String>) {
    read_as(text, true)
}

fn read_as(text: &str, offers: bool) -> (Settings, Vec<String>) {
    let mut offers = offers;
    let mut wrong = Vec::new();
    let (mut next, mut older, mut menu) = (None, None, Some(hotkey::MENU));
    let mut steps = STEPS;
    let (mut smoothing, mut skin) = (Smoothing::default(), SKIN);
    let mut band = Band { lace: Lace { pattern: OWN.into(), colour: None }, follow: false, fit: Fit::default(), edge: Edge::Natural };
    let (mut top, mut relief, mut fixes, mut back, mut debug) = (DRAWN, 1.0f32, FIXES, BACK, 0.0f32);
    let (mut edge, mut straight) = (None, true);
    let mut kept: Vec<(String, Kept)> = Vec::new();
    let mut order: Option<Vec<String>> = None;
    let mut looks: Vec<(String, Option<Look>)> = Vec::new();
    let mut worn: [Worn; 2] = std::array::from_fn(|_| Worn { profile: FIRST.into(), follow: false });
    let mut lmb = Parts::default();
    let mut section = String::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.split(['#', ';']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = self::section(name.trim()).into_owned();
            if let Some(profile) = section.strip_prefix("profile.") {
                if profile == ORIGINAL {
                    wrong.push(format!("[{section}]: this name is the game's own look, the section is not used"));
                } else if looks.iter().any(|(n, _)| n == profile) {
                    wrong.push(format!("[{section}] is there twice: the later lines count"));
                } else {
                    looks.push((profile.to_string(), Some(Look::default())));
                }
            }
            continue;
        }
        let mut bad = |e: String| wrong.push(format!("[{section}] {e}"));
        if let Some(profile) = section.strip_prefix("profile.") {
            let Some((_, Some(look))) = looks.iter_mut().find(|(n, _)| n == profile) else { continue };
            let Some(i) = line.split_once('=').and_then(|(name, _)| band_key(name.trim())) else {
                if let Err(e) = look.take(raw) {
                    bad(e);
                }
                continue;
            };
            match One::read(i, raw) {
                Ok(one) => {
                    let at = kept.iter().position(|(n, _)| n == profile).unwrap_or_else(|| {
                        kept.push((profile.to_string(), Kept::default()));
                        kept.len() - 1
                    });
                    kept[at].1.0[i] = Some(one);
                }
                Err(e) => bad(format!("{e}: that stays as it is")),
            }
            continue;
        }
        let Some((name, value)) = line.split_once('=').map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim())) else {
            bad(format!("not a setting: {line}"));
            continue;
        };
        let garment = Garment::ALL.into_iter().find(|g| section.eq_ignore_ascii_case(g.name()));
        match (garment, name.as_str()) {
            (Some(g), "profile") => worn[g as usize].profile = english(value).to_string(),
            (Some(Garment::Combfix), of) if band_key(of).is_some() => match One::read(band_key(of).unwrap_or(0), raw) {
                Ok(One::Edge(e)) => edge = Some(e),
                Ok(one) => {
                    let mut only = Kept::default();
                    only.0[0] = Some(one);
                    only.put(&mut band);
                }
                Err(e) => bad(e),
            },
            (Some(Garment::Combfix), "lace_straight") => match yes(value) {
                Some(on) => straight = on,
                None => bad(format!("{name} = {value}: true or false")),
            },
            // (Of 1.2.0; there is no such thing any more.)
            (Some(Garment::Combfix), "snug_top") => {}
            (Some(Garment::Combfix), "lace_top") => match value.parse::<u32>() {
                Ok(n) if CUTS.contains(&n) => top = n,
                _ => bad(format!("{name} = {value}: a whole number from {} to {}", CUTS.start(), CUTS.end())),
            },
            (Some(Garment::Combfix), "lace_relief") => match value.replace(',', ".").parse::<f32>() {
                Ok(n) if (0.0..=RELIEF_MAX).contains(&n) => relief = n,
                _ => bad(format!("{name} = {value}: 0 to {RELIEF_MAX}")),
            },
            (Some(Garment::Combfix), "back_fix_mm" | "back_out_mm" | "debug_shift_mm") => {
                let (to, (least, most)) = match name.as_str() {
                    "back_fix_mm" => (&mut back[0], (0.0, BACK_MAX[0])),
                    "back_out_mm" => (&mut back[1], (0.0, BACK_MAX[1])),
                    _ => (&mut debug, (0.0, DEBUG_MAX)),
                };
                match value.replace(',', ".").parse::<f32>() {
                    Ok(n) if (least..=most).contains(&n) => *to = n,
                    _ => bad(format!("{name} = {value}: {least} to {most}")),
                }
            }
            (Some(Garment::Combfix), of) if Fix::ALL.iter().any(|f| f.key() == of) => {
                for f in Fix::ALL.into_iter().filter(|f| f.key() == of) {
                    match value.replace(',', ".").parse::<f32>() {
                        Ok(n) if (0.0..=f.limit()).contains(&n) => fixes[f as usize] = n,
                        _ => bad(format!("{name} = {value}: 0 to {}", f.limit())),
                    }
                }
            }
            (None, "menu_key") if section == "general" => match Hotkey::parse(value) {
                Ok(k) => menu = k,
                Err(()) => bad(format!("{name} = {value}: not a key that can be used, {} instead", hotkey::MENU)),
            },
            (None, "lmb_shader" | "lmb_textures" | "lmb_menu") if section == "general" => {
                let part = match name.as_str() {
                    "lmb_shader" => &mut lmb.shader,
                    "lmb_textures" => &mut lmb.textures,
                    _ => &mut lmb.menu,
                };
                match yes(value) {
                    Some(on) => *part = on,
                    None => bad(format!("{name} = {value}: true or false")),
                }
            }
            (None, "smoothing") if section == "general" => match Smoothing::parse(value) {
                Some(s) => smoothing = s,
                None => bad(format!("{name} = {value}: auto, off or strong")),
            },
            (None, "skin_tone") if section == "general" => match colour(raw.split_once('=').map_or("", |(_, v)| v)) {
                Some(c) => skin = if EARLIER.contains(&c) { SKIN } else { c },
                None => bad(format!("{name}: not a colour #rrggbb")),
            },
            // (Of the test versions before 1.5.0: nothing any more.)
            (None, "skin_blend" | "debug_key") if section == "general" => {}
            (None, "wet_look_preset") if section == "general" => match yes(value) {
                Some(on) => offers &= on,
                None => bad(format!("{name} = {value}: true or false")),
            },
            (None, "dither_steps") if section == "general" => match value.parse::<u8>() {
                Ok(n) if n.is_power_of_two() && n <= 64 => steps = n,
                _ => bad(format!("{name} = {value}: one of 1, 2, 4, 8, 16, 32, 64")),
            },
            (None, "next_preset_key" | "profile_key") if section == "general" => {
                let to = if name == "profile_key" { &mut older } else { &mut next };
                *to = Some(Hotkey::parse(value).unwrap_or_else(|()| {
                    bad(format!("{name} = {value}: not a key that can be used, {} instead", hotkey::NEXT));
                    Some(hotkey::NEXT)
                }));
            }
            (None, "profiles") if section == "general" => {
                order = Some(value.split(',').map(|n| english(n.trim()).to_string()).filter(|n| !n.is_empty()).collect());
            }
            _ => bad(format!("no setting is named {name}")),
        }
    }
    offers &= !looks.iter().any(|(n, _)| n == WET_LOOK);
    if looks.is_empty() && text != SHIPPED {
        wrong.push("no [profile.<name>] section: those of the shipped file are used".into());
        looks = parse(SHIPPED).0.profiles.into_iter().filter(|(n, _)| n != ORIGINAL).collect();
    }
    if offers {
        let behind = |names: &[&str]| names.iter().rposition(|n| *n == ORIGINAL || crate::control::shipped(n)).map_or(0, |i| i + 1);
        if !looks.iter().any(|(n, _)| n == WET_LOOK) {
            let look = parse(SHIPPED).0.profile(WET_LOOK).copied().flatten();
            let at = behind(&looks.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>());
            looks.insert(at, (WET_LOOK.into(), look));
        }
        if let Some(order) = order.as_mut().filter(|o| !o.iter().any(|n| n == WET_LOOK)) {
            let at = behind(&order.iter().map(String::as_str).collect::<Vec<_>>());
            order.insert(at, WET_LOOK.into());
        }
    }
    looks.insert(0, (ORIGINAL.into(), None));
    worn[Garment::Combfix as usize].follow = band.follow;
    for w in worn.iter_mut().zip(Garment::ALL) {
        let (w, g) = w;
        if !looks.iter().any(|(n, _)| *n == w.profile) {
            let instead = looks.iter().find(|(n, _)| n == FIRST).unwrap_or(&looks[looks.len() - 1]).0.clone();
            wrong.push(format!("[{}] profile = {}: there is no such profile, {instead} instead", g.name(), w.profile));
            w.profile = instead;
        }
    }
    if let Some(order) = order {
        // Those not named stay, for a garment's own section, but at the end
        // they would come with the key: so they are kept only if worn.
        let mut sorted = Vec::new();
        for name in order {
            match looks.iter().find(|(n, _)| *n == name) {
                Some(p) if !sorted.contains(p) => sorted.push(p.clone()),
                Some(_) => {}
                None => wrong.push(format!("[general] profiles: there is no profile {name}")),
            }
        }
        let extra = looks.into_iter().filter(|p| !sorted.contains(p) && worn.iter().any(|w| w.profile == p.0));
        let extra: Vec<_> = extra.collect();
        sorted.extend(extra);
        looks = sorted;
    }
    // (The older name counts where the new one is not there.)
    let mut key = next.or(older).unwrap_or(Some(hotkey::NEXT));
    if key.is_some() && key == menu {
        key = [hotkey::NEXT, hotkey::MENU].into_iter().find(|k| Some(*k) != menu);
        wrong.push(format!("[general] both keys are {}: it opens the menu, the next preset has {}", hotkey::text(menu), hotkey::text(key)));
    }
    let edge = edge.unwrap_or(if straight { Edge::Straight } else { Edge::Natural });
    let Band { lace, fit, .. } = band;
    (Settings { key, menu, steps, smoothing, skin, lace, edge, top, relief, fixes, back, debug, fit, profiles: looks, kept, worn, lmb }, wrong)
}

/// The ini of a new player, with the settings and profiles of `old`, an ini of
/// before the first release (or an ini of now).
fn taken_over(old: &str) -> Ini {
    let (s, _) = parse(old);
    // (Without the order: also the profiles that are in the file only.)
    let ordered = |l: &str| l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("profiles"));
    let all = parse(&old.lines().filter(|l| !ordered(l)).collect::<Vec<_>>().join("\n")).0.profiles;
    let mut ini = Ini::parse(SHIPPED.as_bytes());
    ini.set("general", "menu_key", &hotkey::text(s.menu));
    ini.set("general", "next_preset_key", &hotkey::text(s.key));
    ini.set("general", "dither_steps", &s.steps.to_string());
    ini.set("general", "smoothing", &s.smoothing.name().to_lowercase());
    if s.skin != SKIN {
        ini.set("general", "skin_tone", &crate::control::hex(s.skin));
    }
    let [legs, net] = &s.worn;
    let colour = s.lace.colour.map_or(OWN.into(), crate::control::hex);
    for (key, value) in [
        ("profile", legs.profile.clone()),
        ("leg_follows_lace", legs.follow.to_string()),
        ("lace", s.lace.pattern.clone()),
        ("lace_color", colour),
        ("lace_relief", s.relief.to_string()),
        ("lace_edge", s.edge.name().to_lowercase()),
        ("lace_top", s.top.to_string()),
        ("foot_fix_mm", s.fixes[Fix::Ankle as usize].to_string()),
        ("edge_fit_mm", s.fixes[Fix::Edge as usize].to_string()),
        ("top_fix_mm", s.fixes[Fix::Top as usize].to_string()),
        ("leg_fix_mm", s.fixes[Fix::Leg as usize].to_string()),
        ("length_cm", s.fit.length.to_string()),
        ("lace_height_cm", s.fit.height.to_string()),
    ] {
        ini.set("combfix", key, &value);
    }
    ini.set("fishnet", "profile", &net.profile);
    let ours = parse(SHIPPED).0;
    for (name, look) in &all {
        let Some(look) = look else { continue };
        let section = format!("profile.{name}");
        match ours.profile(name) {
            Some(Some(known)) => {
                for ((key, value), (_, was)) in look.settings().iter().zip(known.settings()) {
                    if *value != was {
                        ini.set(&section, key, value);
                    }
                }
            }
            _ => ini.add(&section, "profile.", &look.settings()),
        }
    }
    // The old order, and behind the last of the shipped ones those that are new.
    let mut order: Vec<&str> = s.profiles.iter().map(|(n, _)| n.as_str()).collect();
    for (name, _) in &ours.profiles {
        if !all.iter().any(|(n, _)| n == name) {
            let at = order.iter().rposition(|n| ours.profile(n).is_some()).map_or(0, |i| i + 1);
            order.insert(at, name);
        }
    }
    ini.set("general", "profiles", &order.join(","));
    ini
}

/// `LuciaNylon.ini`, and when it was last looked at.
/// Which parts work under LMB, before anything else is read: what the ini in
/// `dir` says, which is not touched here.
pub fn parts(dir: &Path) -> Parts {
    read(&dir.join("LuciaNylon.ini")).map(|text| parse(&text).0.lmb).unwrap_or_default()
}

/// The keys for the menu and the next profile, for the log's first line: what
/// the ini in `dir` says, which is not touched here.
pub fn keys(dir: &Path) -> [Option<Hotkey>; 2] {
    read(&dir.join("LuciaNylon.ini")).map(|text| parse(&text).0).map_or([Some(hotkey::MENU), Some(hotkey::NEXT)], |s| [s.menu, s.key])
}

pub struct File {
    path: PathBuf,
    seen: Option<(SystemTime, u64)>,
    /// What was wrong in it the last time: said once, not with every change.
    wrong: Vec<String>,
}

impl File {
    pub fn new(dir: &Path) -> File {
        File { path: dir.join("LuciaNylon.ini"), seen: None, wrong: Vec::new() }
    }

    fn stamp(&self) -> Option<(SystemTime, u64)> {
        let m = std::fs::metadata(&self.path).ok()?;
        Some((m.modified().ok()?, m.len()))
    }

    /// The settings to start with.
    pub fn load(&mut self) -> Settings {
        if !self.path.exists() {
            self.first();
        }
        self.seen = self.stamp();
        let text = read(&self.path).unwrap_or_else(|e| {
            crate::say!("WARN  {}: {e}: the built-in settings are used", crate::hooks::memory::shown(&self.path));
            SHIPPED.to_string()
        });
        self.told(parse_offering(&text))
    }

    fn told(&mut self, (settings, wrong): (Settings, Vec<String>)) -> Settings {
        for w in wrong.iter().filter(|w| !self.wrong.contains(w)).take(20) {
            crate::say!("WARN  LuciaNylon.ini: {w}");
        }
        self.wrong = wrong;
        settings
    }

    /// The first start: the settings of the earlier version's `mods\harisnya` if
    /// there are any, which stay as they are, else those of a new player.
    fn first(&self) {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let old = dir.with_file_name("harisnya");
        let (ini, whose) = match read(&old.join("harisnya.ini")) {
            Ok(text) if !text.trim().is_empty() => {
                // (Its lace may be a pattern of the player's own.)
                let laces = std::fs::read_dir(old.join("lace")).into_iter().flatten().flatten().map(|f| f.path());
                for from in laces.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds"))) {
                    let to = dir.join("lace").join(from.file_name().unwrap_or_default());
                    if !to.exists() {
                        let _ = std::fs::create_dir_all(dir.join("lace")).and_then(|()| std::fs::copy(&from, &to));
                    }
                }
                (taken_over(&text), "with the settings and presets of harisnya\\harisnya.ini, which stays as it is")
            }
            _ => (Ini::parse(SHIPPED.as_bytes()), "with the settings the mod comes with"),
        };
        match ini.windows_lines().write(&self.path) {
            Ok(()) => crate::say!("first start: LuciaNylon.ini written {whose}"),
            Err(e) => crate::say!("WARN  first start: LuciaNylon.ini: {e}"),
        }
    }

    /// The settings again if the file was saved since. (An editor may have
    /// emptied it to write it anew, or hold it: then later.)
    pub fn again(&mut self) -> Option<Settings> {
        let now = self.stamp()?;
        if self.seen == Some(now) {
            return None;
        }
        let text = read(&self.path).ok().filter(|t| !t.trim().is_empty())?;
        self.seen = Some(now);
        Some(self.told(parse_offering(&text)))
    }

    /// Changes the file as it is now, and the settings it then has. The write
    /// is not one [`File::again`] tells of.
    pub fn change(&mut self, change: impl FnOnce(&mut Ini)) -> Result<Settings, String> {
        let mut ini = match Ini::read(&self.path) {
            Ok(ini) => ini,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ini::parse(SHIPPED.as_bytes()).windows_lines(),
            Err(e) => return Err(format!("LuciaNylon.ini: {e}")),
        };
        // (No own profile there: those of the shipped file are in use, so they
        // are what is changed.)
        if !ini.text().lines().any(|l| l.trim_start().starts_with("[profile.")) {
            // ([`WET_LOOK`] is there without a section.)
            for (name, look) in parse(SHIPPED).0.profiles {
                if let Some(look) = look.filter(|_| name != WET_LOOK) {
                    ini.add(&format!("profile.{name}"), "profile.", &look.settings());
                }
            }
        }
        change(&mut ini);
        ini.write(&self.path)?;
        self.seen = self.stamp();
        Ok(self.told(parse_offering(&ini.text())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_under_lmb_are_on_unless_said() {
        assert_eq!(parse(SHIPPED).0.lmb, Parts { shader: true, textures: true, menu: true });
        let (s, wrong) = parse(&format!("{SHIPPED}\n[general]\nlmb_shader = false\nlmb_menu = 0\nlmb_textures = maybe\n"));
        assert_eq!(s.lmb, Parts { shader: false, textures: true, menu: false });
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert_eq!(parts(Path::new("no such folder")), Parts::default());
    }

    /// Of the shipped file: a new player's. (An older ini without a line gets [`FIXES`].)
    const NEW: [f32; 4] = [4.0, 1.0, 6.0, 4.0];

    #[test]
    fn the_shipped_file_starts_with_den40_on_both() {
        let (s, wrong) = parse(SHIPPED);
        assert!(wrong.is_empty(), "{wrong:?}");
        let den40 = Look {
            centre: 0.55,
            edge: 0.96,
            power: 2.0,
            toe: 0.88,
            colour: [0x0b, 0x0b, 0x0d],
            sheen: 0.4,
            glitter: 0.0,
            density: 20.0,
            twinkle: 0.8,
            film: 0.0,
        };
        for w in &s.worn {
            assert_eq!((w.profile.as_str(), w.follow), ("den40", false));
            assert_eq!(s.profile(&w.profile), Some(&Some(den40)));
        }
        assert_eq!(s.key, Some(hotkey::NEXT));
        let names: Vec<&str> = s.profiles.iter().map(|(n, _)| n.as_str()).collect();
        let all = ["original", "sheer_matte", "satin", "black_glitter", "den20", "den40", "den80", "silver_glitter", "black_red", WET_LOOK];
        assert_eq!(names, all);
        // What a new player starts with.
        assert_eq!((&s.lace, s.edge, s.top, s.fixes, s.back, s.debug, s.menu), (&Lace { pattern: "Dense lace".into(), colour: None }, Edge::Scalloped, 484, NEW, BACK, 0.0, Some(hotkey::MENU)));
        let red = s.profile("black_red").unwrap().unwrap();
        assert_eq!((red.centre, red.edge, red.power, red.toe, red.sheen, red.colour), (0.84, 0.21, 6.8, 0.7, 0.91, [0x0b, 0x0b, 0x0d]));
    }

    /// The names of before the first release, in every place they may be.
    #[test]
    fn old_names_are_read() {
        let mut old = SHIPPED.replace("[general]", "[harisnya]");
        for (was, now) in RENAMED.iter().filter(|(was, _)| *was != "nejlon_szaten") {
            old = old.replace(&format!("[profile.{now}]"), &format!("[profile.{was}]"));
            old = old.replace(&format!("{now},"), &format!("{was},"));
        }
        assert!(old.contains("nejlon_szat\u{e9}n,nejlon_glitter,") && old.contains("[profile.ezust_glitter]"));
        let (s, wrong) = parse(&old);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(s, parse(SHIPPED).0);
        let (s, _) = parse(&old.replace("profile = den40", "profile = nejlon_matt"));
        assert_eq!(s.worn[0].profile, "sheer_matte");
        // A change finds the old section.
        let mut ini = Ini::parse(old.as_bytes());
        ini.set("profile.satin", "sheen", "0.5");
        ini.set("general", "dither_steps", "16");
        let (s, wrong) = parse(&ini.text());
        assert!(wrong.is_empty() && ini.text().lines().count() == old.lines().count(), "{wrong:?}");
        assert_eq!((s.steps, s.profile("satin").unwrap().unwrap().sheen), (16, 0.5));
    }

    #[test]
    fn the_first_start_makes_the_file() {
        let mods = std::env::temp_dir().join(format!("lucia-nylon-first-{}", std::process::id()));
        let dir = mods.join("LuciaNylon");
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("LuciaNylon.ini");
        assert_eq!(File::new(&dir).load(), parse(SHIPPED).0);
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), SHIPPED.replace('\n', "\r\n"));
        // One that is there stays.
        std::fs::write(&ini, "[combfix]\nprofile = a\n[profile.a]\n").unwrap();
        assert_eq!(File::new(&dir).load().worn[0].profile, "a");
        std::fs::remove_file(&ini).unwrap();

        // With an earlier version's: its settings, its own profiles, ours that are new.
        let own = "[harisnya]\nmenu_key = F2\nprofile_key = none\nprofiles = eredeti,den40,nejlon_matt,\u{151}szi\ndither_steps = 16\n\
                   [combfix]\nprofile = \u{151}szi\nlace = Mine\nlace_color = #e01111\nlace_top = 480\n[fishnet]\nprofile = nejlon_matt\n\
                   [profile.den40]\ncenter_cov = 0.5\n[profile.nejlon_matt]\nsheen = 0.3\n[profile.\u{151}szi]\nsheen = 0.9\n[profile.hidden]\nsheen = 0.1\n";
        let old = mods.join("harisnya");
        std::fs::create_dir_all(old.join("lace")).unwrap();
        std::fs::write(old.join("harisnya.ini"), own).unwrap();
        std::fs::write(old.join("lace").join("Mine.dds"), b"x").unwrap();
        let (was, now) = (parse(own).0, File::new(&dir).load());
        for name in ["den40", "sheer_matte", "\u{151}szi"] {
            assert_eq!(now.profile(name), was.profile(name), "{name}");
        }
        assert_eq!((&now.worn, &now.lace, now.key, now.menu, now.steps, now.top, now.fixes, now.edge), (&was.worn, &was.lace, None, Some(Hotkey::plain(0x71)), 16, 480, FIXES, Edge::Straight));
        let names: Vec<&str> = now.profiles.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(names, ["original", "den40", "sheer_matte", "satin", "black_glitter", "den20", "den80", "silver_glitter", "black_red", WET_LOOK, "\u{151}szi"]);
        let text = std::fs::read_to_string(&ini).unwrap();
        assert!(text.contains("[profile.hidden]") && !text.contains("harisnya") && !text.contains("nejlon"));
        assert!(parse(&text).1.is_empty());
        assert_eq!(std::fs::read_to_string(old.join("harisnya.ini")).unwrap(), own);
        assert!(dir.join("lace").join("Mine.dds").exists());
        std::fs::remove_dir_all(&mods).unwrap();
    }

    #[test]
    fn the_file_of_the_first_version_still_counts() {
        let (s, wrong) = parse("[profile.den40]\ncenter_cov = 0.5\n");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(s.worn[0].profile, "den40");
        assert_eq!(s.profile("den40").unwrap().unwrap().centre, 0.5);
    }

    #[test]
    fn a_bad_line_leaves_the_rest() {
        let text = "[general]\nprofile_key = XX\nprofiles = b, nincs, a\n[combfix]\nprofile = a\nleg_follows_lace = igen\n\
                    [fishnet]\nprofile = c\n[profile.a]\ncenter_cov = x\nedge_cov = 0,5\n[profile.b]\n";
        let (s, wrong) = parse(text);
        assert_eq!(wrong.len(), 4, "{wrong:?}");
        assert_eq!(s.key, Some(hotkey::NEXT));
        assert_eq!((s.worn[0].profile.as_str(), s.worn[0].follow), ("a", true));
        assert_eq!(s.worn[1].profile, "b");
        assert_eq!(s.profile("a").unwrap().unwrap().edge, 0.5);
        assert_eq!(s.profiles.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    }

    #[test]
    fn the_two_keys() {
        let of = |t: &str| {
            let (s, wrong) = parse(&SHIPPED.replace("menu_key = F1\n", "").replace("next_preset_key = F11\n", &format!("{t}\n")));
            (hotkey::both(s.menu, s.key), wrong.len())
        };
        let is = |t: &str, want: &str, wrong: usize| assert_eq!(of(t), (want.to_string(), wrong), "{t}");
        // An ini of before: no such lines, or the older name.
        is("", "menu F1, next preset F11", 0);
        is("profile_key = F7", "menu F1, next preset F7", 0);
        is("profile_key = none", "menu F1, next preset none", 0);
        is("next_preset_key = F8\nprofile_key = F7", "menu F1, next preset F8", 0);
        is("menu_key = ctrl+shift+f9\nnext_preset_key = Alt+HOME", "menu Ctrl+Shift+F9, next preset Alt+HOME", 0);
        // Not to be used: the default and one line.
        is("menu_key = Esc", "menu F1, next preset F11", 1);
        is("menu_key = Banana", "menu F1, next preset F11", 1);
        is("next_preset_key = LButton", "menu F1, next preset F11", 1);
        // Never the same.
        is("menu_key = F5\nnext_preset_key = f5", "menu F5, next preset F11", 1);
        is("menu_key = F11", "menu F11, next preset F1", 1);
        is("menu_key = none\nnext_preset_key = none", "menu none, next preset none", 0);
        is("menu_key = F2\nnext_preset_key = Ctrl+F2", "menu F2, next preset Ctrl+F2", 0);
    }

    #[test]
    fn the_band_has_its_settings() {
        // (An older ini has none of them: straight, as it was then.)
        let old = SHIPPED.lines().filter(|l| !l.starts_with("lace_") && !l.starts_with("edge_fit") && !l.starts_with("top_fix") && !l.starts_with("leg_fix")).collect::<Vec<_>>().join("\n");
        for (text, edge, fixes) in [(SHIPPED.to_string(), Edge::Scalloped, NEW), (old.clone(), Edge::Straight, FIXES)] {
            let (s, wrong) = parse(&text);
            assert!(wrong.is_empty() && (s.edge, s.top, s.relief, s.fixes) == (edge, 484, 1.0, fixes), "{wrong:?}");
        }
        // The line of before 1.2.0; the new one counts, wherever it is.
        for (lines, edge, bad) in [
            ("lace_straight = true", Edge::Straight, 0),
            ("lace_straight = false", Edge::Natural, 0),
            ("lace_edge = Scalloped\nlace_straight = false", Edge::Scalloped, 0),
            ("lace_straight = true\nlace_edge = natural", Edge::Natural, 0),
            ("lace_edge = round\nlace_straight = false", Edge::Natural, 1),
        ] {
            let (s, wrong) = parse(&old.replacen("[combfix]", &format!("[combfix]\n{lines}"), 1));
            assert_eq!((s.edge, wrong.len()), (edge, bad), "{lines}: {wrong:?}");
        }
        let (s, wrong) = parse("[combfix]\nlace_straight = false\nlace_top = 480\nlace_relief = 0,5\n[profile.a]\n");
        assert_eq!((s.edge, s.top, s.relief), (Edge::Natural, 480, 0.5));
        assert_eq!(wrong.len(), 2, "{wrong:?}"); // (no den40 for either garment)
        let (s, wrong) = parse("[combfix]\nprofile = a\nlace_top = 20\nlace_relief = -1\n[fishnet]\nprofile = a\n[profile.a]\n");
        assert_eq!((s.top, s.relief, wrong.len()), (484, 1.0, 2));
    }

    #[test]
    fn the_foot_has_its_millimetres() {
        // (An older ini has no such line.)
        let old = SHIPPED.lines().filter(|l| !l.starts_with("foot_fix_mm")).collect::<Vec<_>>().join("\n");
        for (text, mm, bad) in [(SHIPPED.to_string(), 4.0, 0), (old, 4.0, 0)] {
            let (s, wrong) = parse(&text);
            assert_eq!((s.fixes[0], wrong.len()), (mm, bad), "{wrong:?}");
        }
        for (value, mm, bad) in [("0", 0.0, 0), ("2,5", 2.5, 0), ("15", 15.0, 0), ("16", 4.0, 1), ("-1", 4.0, 1), ("x", 4.0, 1)] {
            let (s, wrong) = parse(&SHIPPED.replace("foot_fix_mm = 4", &format!("foot_fix_mm = {value}")));
            assert_eq!((s.fixes[0], wrong.len()), (mm, bad), "{value}: {wrong:?}");
            let (s, wrong) = parse(&SHIPPED.replace("top_fix_mm = 6", &format!("top_fix_mm = {value}")));
            assert_eq!((s.fixes, wrong.len()), ([4.0, 1.0, if bad == 1 { 6.0 } else { mm }, 4.0], bad), "{value}: {wrong:?}");
        }
        for (value, mm, bad) in [("0", 0.0, 0), ("5,5", 5.5, 0), ("10", 10.0, 0), ("10.5", 4.0, 1), ("-1", 4.0, 1)] {
            let (s, wrong) = parse(&SHIPPED.replace("leg_fix_mm = 4", &format!("leg_fix_mm = {value}")));
            assert_eq!((s.fixes, wrong.len()), ([4.0, 1.0, 6.0, mm], bad), "{value}: {wrong:?}");
        }
        // The hidden ones, and 1.2.0's line, which is no error.
        let text = SHIPPED.replace("edge_fit_mm = 1", "edge_fit_mm = 7,5\nback_fix_mm = 9\nback_out_mm = 2\ndebug_shift_mm = 100\nsnug_top = maybe");
        let (s, wrong) = parse(&text);
        assert_eq!((s.fixes, s.back, s.debug, wrong.len()), ([4.0, 7.5, 6.0, 4.0], [9.0, 2.0], 100.0, 0), "{wrong:?}");
        let (s, wrong) = parse(&SHIPPED.replace("edge_fit_mm = 1", "edge_fit_mm = 13\nback_fix_mm = 16\nback_out_mm = -1\ndebug_shift_mm = 201"));
        assert_eq!((s.fixes, s.back, s.debug, wrong.len()), ([4.0, 4.0, 6.0, 4.0], BACK, 0.0, 4), "{wrong:?}");
    }

    #[test]
    fn the_fit_has_its_centimetres() {
        // (An older ini has neither line: as the game has it.)
        let old = SHIPPED.lines().filter(|l| !l.starts_with("length_cm") && !l.starts_with("lace_height_cm")).collect::<Vec<_>>().join("\n");
        for text in [SHIPPED.to_string(), old] {
            let (s, wrong) = parse(&text);
            assert!(s.fit.own() && wrong.is_empty(), "{wrong:?}");
        }
        for (length, height, to, bad) in [("3", "2,5", (3.0, 2.5), 0), ("6", "4", (6.0, 4.0), 0), ("6.1", "4.1", (0.0, 0.0), 2), ("-56", "-6.8", (-56.0, -6.8), 0), ("-57", "x", (0.0, 0.0), 2), ("NaN", "1", (0.0, 1.0), 1)] {
            let text = SHIPPED.replace("\nlength_cm = 0", &format!("\nlength_cm = {length}")).replace("\nlace_height_cm = 0", &format!("\nlace_height_cm = {height}"));
            let (s, wrong) = parse(&text);
            assert_eq!(((s.fit.length, s.fit.height), wrong.len()), (to, bad), "{wrong:?}");
        }
    }

    #[test]
    fn a_saved_file_is_read_once() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = File::new(&dir);
        std::fs::write(dir.join("LuciaNylon.ini"), "[combfix]\nprofile = a\n[profile.a]\n[profile.long]\n").unwrap();
        assert_eq!(f.load().worn[0].profile, "a");
        assert!(f.again().is_none());
        std::fs::write(dir.join("LuciaNylon.ini"), "").unwrap();
        assert!(f.again().is_none());
        std::fs::write(dir.join("LuciaNylon.ini"), "[combfix]\nprofile = long\n[profile.a]\n[profile.long]\n").unwrap();
        assert_eq!(f.again().unwrap().worn[0].profile, "long");
        assert!(f.again().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An ini of before 1.6.0: *Wet look* is there without a word written, behind
    /// the shipped ones; what is chosen, saved or named stays the player's.
    #[test]
    fn an_older_file_gets_the_wet_look() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-wet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("LuciaNylon.ini");
        // As 1.4.2 and 1.5.0 wrote it, with two presets of one's own.
        let at = SHIPPED.find("\n; black, solid and wet").unwrap();
        let drop = |l: &&str| !l.starts_with("wet_look_preset") && !l.starts_with("smoothing =");
        let old: String = SHIPPED[..at].replace(",oil_wet_look", ",mine,Wet look").lines().filter(drop).map(|l| format!("{l}\r\n")).collect();
        let old = format!("{old}\r\n[profile.mine]\r\nsheen = 0.9\r\n\r\n[profile.Wet look]\r\nsheen = 0.7\r\n");
        std::fs::write(&ini, &old).unwrap();
        let ours = parse(SHIPPED).0.profile(WET_LOOK).copied().unwrap().unwrap();
        assert_eq!((ours.film, ours.sheen, ours.centre, ours.edge, ours.glitter), (1.0, 1.0, 1.0, 1.0, 0.0));
        let mut f = File::new(&dir);
        let s = f.load();
        let names = |s: &Settings| s.profiles.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s)[8..], ["black_red", WET_LOOK, "mine", "Wet look"]);
        assert_eq!(s.profile(WET_LOOK), Some(&Some(ours)));
        assert!(f.wrong.is_empty(), "{:?}", f.wrong);
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), old, "nothing is written");
        // The rest is what it was, and without a film.
        let was = parse(&old).0;
        assert!(was.profiles.iter().all(|(n, l)| s.profile(n) == Some(l) && l.is_none_or(|l| l.film == 0.0)));
        assert_eq!(Settings { profiles: was.profiles.clone(), ..s.clone() }, was);
        assert_eq!((crate::control::title(&s, WET_LOOK), crate::control::title(&s, "Wet look")), ("Wet look (mod)", "Wet look"));
        assert_eq!(crate::control::title(&parse(SHIPPED).0, WET_LOOK), "Wet look");

        // Chosen, then edited and saved: a section of its own, whole, once.
        let g = Garment::Fishnet;
        let mut c = crate::control::Control::new(s, crate::laces::Laces::new(&dir));
        c.choose_for_good(g, WET_LOOK);
        c.remember(&mut f).unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert!(text.contains("profile = oil_wet_look") && !text.contains("[profile.oil_wet_look]"));
        assert_eq!(File::new(&dir).load().worn[g as usize].profile, WET_LOOK);
        c.edit(g, |l| l.film = 0.6);
        c.save(&mut f, g, None).unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert_eq!(text.matches("[profile.oil_wet_look]").count(), 1);
        let mut again = File::new(&dir);
        let s = again.load();
        assert_eq!((s.profile(WET_LOOK), names(&s).len()), (Some(&Some(Look { film: 0.6, ..ours })), 12));
        for n in ["mine", "Wet look", "den40"] {
            assert_eq!(s.profile(n), was.profile(n));
        }
        c.restore(&mut f).unwrap();
        let s = File::new(&dir).load();
        assert_eq!((s.profile(WET_LOOK), s.profile("Wet look")), (Some(&Some(ours)), was.profile("Wet look")));

        // The thigh-highs' lace saved with it, unedited, too.
        std::fs::write(&ini, &old).unwrap();
        let mut f = File::new(&dir);
        let mut c = crate::control::Control::new(f.load(), crate::laces::Laces::new(&dir));
        c.choose(Garment::Combfix, WET_LOOK);
        c.edit_band(|b| b.lace.colour = Some([1, 2, 3]));
        c.save(&mut f, Garment::Combfix, None).unwrap();
        let s = File::new(&dir).load();
        assert_eq!((s.profile(WET_LOOK), names(&s).len()), (Some(&Some(ours)), 12));
        assert_eq!(s.kept(WET_LOOK).0[2], Some(One::Colour(Some([1, 2, 3]))));

        // Who does not want it says so; and a file without any preset has it once.
        std::fs::write(&ini, old.replace("[general]", "[general]\r\nwet_look_preset = false")).unwrap();
        assert!(File::new(&dir).load().profile(WET_LOOK).is_none());
        std::fs::write(&ini, "[general]\nprofiles = original,den40\n[fishnet]\nprofile = den40\n").unwrap();
        let mut f = File::new(&dir);
        assert_eq!(names(&f.load()), ["original", "den40", WET_LOOK]);
        assert_eq!(names(&f.change(|i| i.set("general", "dither_steps", "4")).unwrap()), ["original", "den40", WET_LOOK]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
