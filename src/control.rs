//! What each garment is to look like now.
//!
//! The one place where that changes: the key, a saved ini and the menu all
//! work on the [`Control`], and the mod's thread makes the textures follow
//! whenever [`Control::shown`] is another than before.
//!
//! What the menu changes is shown at once but is an edit: it belongs to the
//! garment, lies over what the ini says, and is gone unless it is saved.
//!
//! The thigh-highs' lace, length and top edge ([`Band`]) are in `[combfix]`, and
//! a profile may have any of them too ([`Kept`]). What counts, the last first:
//! `[combfix]`, what profiles chosen before left, the profile chosen, edits.

use crate::fit::{Depth, Fit, Shape};
use crate::hotkey::{self, Hotkey};
use crate::ini::Ini;
use crate::laces::Laces;
use crate::nylon::band::{Cut, DRAWN, Edge};
use crate::nylon::{Look, Way};
pub use crate::settings::Band;
use crate::settings::{BAND, File, Fix, Kept, ORIGINAL, One, SHIPPED, Settings, WET_LOOK, english, is_original, parse};
use crate::smoothing::{Auto, Smoothing};
use crate::textures::{Garment, Shown};

const LEGS: usize = Garment::Combfix as usize;

pub struct Control {
    /// The profiles and switches of the ini.
    pub settings: Settings,
    /// The coverage itself is shown. Never saved.
    pub coverage: bool,
    /// The picture's size, for *Auto*.
    pub auto: Auto,
    pub laces: Laces,
    /// The profile each garment shows.
    chosen: [String; 2],
    /// Edits not saved: of the profile a garment shows, and of the band.
    edits: [Option<Look>; 2],
    band: Option<Band>,
    /// What the thigh-highs' profile has of the band, but no pattern that is missing.
    own: Kept,
    /// What the profiles before it had, and it has not.
    carried: Kept,
    /// By [`Fix`], while its slider is dragged: saved when it is let go.
    fixes: [Option<f32>; 4],
    /// The menu chose: that is remembered.
    remember: [bool; 2],
}

/// Why a name cannot be a new profile's.
pub fn bad_name(settings: &Settings, name: &str, but: Option<&str>) -> Option<&'static str> {
    let same = |a: &str| a.to_lowercase() == name.to_lowercase();
    if name.trim().is_empty() {
        return Some("Type a name");
    }
    if name.trim() != name || name.chars().count() > 24 || name.contains(['#', ';', ',', '=', '[', ']', '\u{fffd}']) || name.chars().any(char::is_control) {
        return Some("Not possible: # ; , = [ ]");
    }
    // (An old name is read as the new one.)
    if is_original(name) || english(name) != name || settings.profiles.iter().any(|(n, _)| Some(n.as_str()) != but && (same(n) || same(label(n)))) {
        return Some("This name is taken");
    }
    None
}

/// The shipped profiles' names in the menu; the user's own are their names.
pub fn label(profile: &str) -> &str {
    match profile {
        ORIGINAL => "Original",
        "sheer_matte" => "Sheer matte",
        "satin" => "Satin",
        "black_glitter" => "Black glitter",
        "den20" => "20 denier",
        "den40" => "40 denier",
        "den80" => "80 denier",
        "silver_glitter" => "Silver glitter",
        "black_red" => "Black & red",
        WET_LOOK => "Wet look",
        own => own,
    }
}

/// The same, but a shipped one that came later does not take the name of one the
/// user has had.
pub fn title<'a>(settings: &Settings, profile: &'a str) -> &'a str {
    let theirs = |n: &String| n != WET_LOOK && n.to_lowercase() == label(WET_LOOK).to_lowercase();
    if profile == WET_LOOK && settings.profiles.iter().any(|(n, _)| theirs(n)) { "Wet look (mod)" } else { label(profile) }
}

/// Whether the DLL came with this profile.
pub fn shipped(profile: &str) -> bool {
    label(profile) != profile
}

impl Control {
    pub fn new(settings: Settings, laces: Laces) -> Control {
        let chosen = settings.worn.clone().map(|w| w.profile);
        let (own, carried) = (Kept::default(), Kept::default());
        let mut c = Control { settings, coverage: false, auto: Auto::default(), laces, chosen, edits: [None; 2], band: None, own, carried, fixes: [None; 4], remember: [false; 2] };
        c.own = c.kept();
        c
    }

    /// What the thigh-highs' profile has of the band now.
    fn kept(&mut self) -> Kept {
        let profile = self.chosen[LEGS].clone();
        let mut kept = self.settings.kept(&profile);
        let pattern = &mut kept.0[1];
        if let Some(One::Pattern(name)) = pattern
            && let Some(why) = self.laces.missing(name)
        {
            crate::say!("WARN  preset {profile}: lace {name}: {why}: the lace stays as it is");
            *pattern = None;
        }
        kept
    }

    pub fn profile(&self, g: Garment) -> &str {
        &self.chosen[g as usize]
    }

    /// The look of `g` with its edits; none: the game's own.
    pub fn look(&self, g: Garment) -> Option<Look> {
        self.edits[g as usize].or_else(|| self.settings.profile(self.profile(g)).copied().flatten())
    }

    pub fn band(&self) -> Band {
        self.band.clone().unwrap_or_else(|| self.saved())
    }

    /// The band without its edits.
    fn saved(&self) -> Band {
        let mut band = self.settings.band();
        self.carried.put(&mut band);
        self.own.put(&mut band);
        band
    }

    /// The edits of the band alone.
    fn band_edits(&self) -> Kept {
        self.band.as_ref().map_or(Kept::default(), |b| Kept::changed(b, &self.saved()))
    }

    fn edit_again(&mut self, edits: &Kept) {
        self.band = None;
        self.edit_band(|b| edits.put(b));
    }

    /// Whether `g`'s profile is the user's own and lacks something of the band,
    /// so that saving it is of use without edits too.
    pub fn lacks_band(&self, g: Garment) -> bool {
        let profile = self.profile(g);
        g == Garment::Combfix && !shipped(profile) && self.settings.kept(profile).0.iter().any(Option::is_none)
    }

    pub fn shown(&mut self, g: Garment) -> Shown {
        let mut look = self.look(g);
        let mut way = Way { steps: self.settings.steps, coverage: self.coverage, smooth: self.auto.smooth(self.smoothing(), self.settings.skin) };
        if g == Garment::Fishnet {
            return Shown { look, way, ..Default::default() };
        }
        let Band { lace, mut follow, .. } = self.band();
        // The leg takes the lace's colour: ours if it has one, else the title
        // gives both the same.
        if let (true, Some(colour), Some(look)) = (follow, lace.colour, &mut look) {
            (look.colour, follow) = (colour, false);
        }
        // (What colour the title gives the thread is not known where the skin
        // would be mixed in: then it is the pattern alone.)
        if let (true, Some(smooth)) = (follow, &mut way.smooth) {
            smooth.fill = 0.0;
        }
        let relief = self.settings.relief;
        let pattern = self.laces.pattern(&lace.pattern);
        let (cut, ends) = self.ends(pattern.as_ref().and_then(|p| p.edge));
        let shifts = self.shape().shifts(self.depth(), ends);
        Shown { look, way, follow, lace: lace.colour, pattern, cut, relief, shifts }
    }

    /// The way of smoothing that counts now.
    pub fn smoothing(&self) -> Smoothing {
        self.settings.smoothing
    }

    /// The menu's choice: saved at once.
    pub fn set_smoothing(&mut self, file: &mut File, to: Smoothing) -> Result<(), String> {
        self.set(file, "general", "smoothing", &to.name().to_lowercase())
    }

    /// What to know of the choice at this size of the picture, for the menu.
    pub fn smoothing_note(&self) -> &'static str {
        match (self.smoothing(), self.auto.ends()) {
            (Smoothing::Auto, (true, _)) => "Auto: off at 4K, not needed",
            (Smoothing::Strong, (true, _)) => "Strong is made for 1080p. At 4K it hides the tattoo and changes the color",
            // (Strong fills all of the holes at 1440p too.)
            (Smoothing::Auto, (_, true)) | (Smoothing::Strong, _) => "Hides the tattoo. Choose Off to see it",
            _ => "Against dots at low resolution",
        }
    }

    /// What smoothing does now, for the Status, the report and the log.
    pub fn smoothing_line(&self) -> String {
        let mode = self.smoothing().name();
        match self.auto.smooth(self.smoothing(), self.settings.skin) {
            _ if self.auto.size().is_none() && self.smoothing() == Smoothing::Auto => format!("Smoothing {mode}: waits for a picture"),
            None => format!("Smoothing {mode}: off, as before 1.5.0"),
            Some(s) => format!("Smoothing {mode}: {:.0}% filled", s.fill * 100.0),
        }
    }

    /// The cut, and the column at which one sees the cloth end, with a pattern
    /// that has this edge of its own.
    fn ends(&self, own: Option<u32>) -> (Option<Cut>, u32) {
        let (edge, top) = (self.band().edge, self.settings.top);
        match (own, edge) {
            (Some(own), _) => (None, own.clamp(400, DRAWN)),
            // (The wave's dips reach down to about there.)
            (_, Edge::Natural) => (None, DRAWN),
            // (At the end of the texture there is nothing to cut.)
            _ => ((top < 512).then_some(Cut { top, arches: edge == Edge::Scalloped }), top),
        }
    }

    /// What the mesh is to be.
    pub fn shape(&self) -> Shape {
        Shape { fit: self.fit(), edge: self.fix(Fix::Edge), out: self.settings.back[1], sink: 0.0 }.under(self.depth())
    }

    fn depth(&self) -> Depth {
        let [foot, leg, top] = [Fix::Ankle, Fix::Leg, Fix::Top].map(|f| self.fix(f));
        Depth { foot, leg, top, back: self.settings.back[0], debug: self.settings.debug }
    }

    /// How long the thigh-highs are, and how tall their band: with every
    /// profile, the game's own look too.
    pub fn fit(&self) -> Fit {
        self.band().fit
    }

    /// What helps against skin that comes through, in millimetres.
    pub fn fix(&self, f: Fix) -> f32 {
        self.fixes[f as usize].unwrap_or(self.settings.fixes[f as usize])
    }

    /// Shows one that is not saved yet.
    pub fn try_fix(&mut self, f: Fix, mm: f32) {
        self.fixes[f as usize] = Some(mm).filter(|mm| *mm != self.settings.fixes[f as usize]);
    }

    /// Saves the one shown; none: it is the file's.
    pub fn save_fix(&mut self, file: &mut File, f: Fix) -> Option<Result<(), String>> {
        let mm = self.fixes[f as usize].take()?;
        Some(self.set(file, "combfix", f.key(), &mm.to_string()))
    }

    /// Whether `g` has edits that are not saved.
    pub fn edited(&self, g: Garment) -> bool {
        self.edits[g as usize].is_some() || (g == Garment::Combfix && self.band.is_some())
    }

    /// The profile of `g` itself was edited, not only its band.
    pub fn look_edited(&self, g: Garment) -> bool {
        self.edits[g as usize].is_some()
    }

    /// Edits the look of `g`. (The game's own cannot be.)
    pub fn edit(&mut self, g: Garment, change: impl FnOnce(&mut Look)) {
        let Some(mut look) = self.look(g) else { return };
        change(&mut look);
        let saved = self.settings.profile(self.profile(g)).copied().flatten();
        self.edits[g as usize] = Some(look).filter(|l| Some(*l) != saved);
    }

    pub fn edit_band(&mut self, change: impl FnOnce(&mut Band)) {
        let mut band = self.band();
        change(&mut band);
        self.band = None;
        self.band = Some(band).filter(|b| *b != self.band());
    }

    /// Back to what is saved.
    pub fn reset(&mut self, g: Garment) {
        self.edits[g as usize] = None;
        if g == Garment::Combfix {
            self.band = None;
        }
    }

    /// (What the profile does not have of the band stays, edits too.)
    pub fn choose(&mut self, g: Garment, profile: &str) {
        if self.settings.profile(profile).is_some() {
            let edits = self.band_edits();
            self.chosen[g as usize] = profile.to_string();
            self.edits[g as usize] = None;
            if g == Garment::Combfix {
                self.carried.over(&self.own);
                self.own = self.kept();
                self.edit_again(&edits.without(&self.own));
            }
        }
    }

    /// As [`Control::choose`], for the next start too.
    pub fn choose_for_good(&mut self, g: Garment, profile: &str) {
        self.choose(g, profile);
        self.remember[g as usize] = true;
    }

    /// The next profile on each of `garments`.
    pub fn next(&mut self, garments: &[Garment]) {
        for &g in garments {
            let all = &self.settings.profiles;
            let at = all.iter().position(|(n, _)| n == self.profile(g)).map_or(0, |i| (i + 1) % all.len());
            let next = all[at].0.clone();
            self.choose(g, &next);
        }
    }

    /// Takes a saved ini over. A garment goes to the file's profile only if
    /// that line was changed (or its profile is gone): else saving another
    /// setting would undo what the key chose. Edits stay unless the file has
    /// something new for just that.
    ///
    /// Of the band a changed line of `[combfix]` shows at once; if the profile
    /// has that setting too, as an edit of it.
    pub fn reload(&mut self, new: Settings) {
        let (mut edits, profile) = (self.band_edits(), self.chosen[LEGS].clone());
        let moved = Kept::changed(&new.band(), &self.settings.band());
        let same = new.kept(&profile) == self.settings.kept(&profile);
        for i in 0..2 {
            let line = &new.worn[i].profile;
            let was = self.chosen[i].clone();
            if *line != self.settings.worn[i].profile || new.profile(&was).is_none() {
                self.chosen[i] = line.clone();
            }
            if self.chosen[i] != was || new.profile(&was) != self.settings.profile(&was) {
                self.edits[i] = None;
            }
        }
        self.settings = new;
        let stays = self.chosen[LEGS] == profile;
        if !stays {
            self.carried.over(&self.own);
        }
        if !moved.is_empty() || (stays && !same) {
            edits = if stays && same { moved.clone() } else { Kept::default() };
        }
        self.carried = std::mem::take(&mut self.carried).without(&moved);
        // (Else a missing pattern would be told of with every change.)
        if !stays || !same {
            self.own = self.kept();
        }
        if !stays {
            edits = edits.without(&self.own);
        }
        self.edit_again(&edits);
    }

    // ---- what the menu saves ---------------------------------------------

    /// Whether saving the edits of `g` changes more than one would think: the
    /// profile came with the DLL, or the other garment shows it too.
    pub fn warns(&self, g: Garment) -> (bool, bool) {
        let other = Garment::ALL[1 - g as usize];
        let edited = self.look_edited(g);
        (edited && shipped(self.profile(g)), edited && self.profile(g) == self.profile(other))
    }

    /// Changes the file, then takes it over. What is shown stays, whatever the
    /// file starts with; only edits of a look may be saved ones now.
    /// `renamed`: a profile's name before and after.
    fn change(&mut self, file: &mut File, renamed: Option<(&str, &str)>, change: impl FnOnce(&mut Ini)) -> Result<(), String> {
        let new = file.change(change)?;
        let (chosen, carried, edits) = (self.chosen.clone(), self.carried.clone(), self.band_edits());
        let moved = Kept::changed(&new.band(), &self.settings.band());
        self.reload(new);
        let legs = self.chosen[LEGS].clone();
        for (now, was) in self.chosen.iter_mut().zip(chosen) {
            let was = renamed.filter(|r| r.0 == was).map_or(was, |r| r.1.to_string());
            if self.settings.profile(&was).is_some() {
                *now = was;
            }
        }
        self.carried = carried.without(&moved);
        if self.chosen[LEGS] != legs {
            self.own = self.kept();
        }
        self.edit_again(&edits);
        Ok(())
    }

    /// The lines that give `[combfix]` this band, where it has another: so the
    /// next start has it, also with a profile that says nothing of it.
    fn combfix(&self, band: &Band) -> Vec<(&'static str, String)> {
        Kept::changed(band, &self.settings.band()).lines().collect()
    }

    /// The profiles chosen in the menu go into the ini.
    pub fn remember(&mut self, file: &mut File) -> Result<(), String> {
        let chose = std::mem::take(&mut self.remember);
        let new = Garment::ALL.into_iter().filter(|g| chose[*g as usize]);
        let new: Vec<_> = new.filter(|g| self.settings.worn[*g as usize].profile != self.profile(*g)).map(|g| (g, self.profile(g).to_string())).collect();
        let band = if chose[LEGS] { self.combfix(&self.saved()) } else { Vec::new() };
        if new.is_empty() && band.is_empty() {
            return Ok(());
        }
        let edits = self.edits;
        self.change(file, None, |ini| {
            for (g, profile) in &new {
                ini.set(g.name(), "profile", profile);
            }
            set_all(ini, "combfix", &band);
        })?;
        self.edits = edits;
        Ok(())
    }

    /// Saves the edits of `g` in its profile, or as profile `name`. The band goes
    /// there too, all of it, and into `[combfix]`. (The game's own look has no
    /// section: then only there.)
    pub fn save(&mut self, file: &mut File, g: Garment, name: Option<&str>) -> Result<(), String> {
        let look = self.edits[g as usize].or(if name.is_some() { self.look(g) } else { None });
        let band = (g == Garment::Combfix).then(|| self.band());
        let to = name.unwrap_or(self.profile(g)).to_string();
        let other = Garment::ALL[1 - g as usize];
        let kept = self.edits[other as usize];
        let saved = self.settings.profile(&to).copied().flatten();
        let combfix = band.as_ref().map_or(Vec::new(), |b| self.combfix(b));
        let mut own = band.as_ref().filter(|_| !is_original(&to)).map(Kept::all).unwrap_or_default();
        // (Only what is new here too.)
        for (one, was) in own.0.iter_mut().zip(self.settings.kept(&to).0) {
            one.take_if(|one| Some(&*one) == was.as_ref());
        }
        let own: Vec<_> = own.lines().collect();
        let order = self.order(|all| if name.is_some() { all.push(to.clone()) });
        let all_of_it = look.or(saved);
        self.change(file, None, |ini| {
            // ([`WET_LOOK`] may have no section yet: then it gets a whole one.)
            let new = name.is_some() || (to == WET_LOOK && !ini.has(&format!("profile.{to}")) && (look.is_some() || !own.is_empty()));
            if let Some(look) = look.or(all_of_it.filter(|_| new)) {
                if new {
                    ini.add(&format!("profile.{to}"), "profile.", &look.settings());
                    if let Some(order) = &order {
                        ini.set("general", "profiles", order);
                    }
                } else {
                    // (Only what is new: the rest stays as it was typed.)
                    let was = saved.map(|s| s.settings());
                    for (i, (key, value)) in look.settings().into_iter().enumerate() {
                        if was.as_ref().is_none_or(|w| w[i].1 != value) {
                            ini.set(&format!("profile.{to}"), key, &value);
                        }
                    }
                }
            }
            set_all(ini, &format!("profile.{to}"), &own);
            set_all(ini, "combfix", &combfix);
            ini.set(g.name(), "profile", &to);
        })?;
        self.chosen[g as usize] = to;
        if band.is_some() {
            (self.band, self.carried) = (None, Kept::default());
            self.own = self.kept();
        }
        self.remember[g as usize] = false;
        self.edits[g as usize] = None;
        self.edits[other as usize] = kept;
        Ok(())
    }

    /// The `profiles` line with a change; none if the file goes by the order
    /// of its sections anyway.
    fn order(&self, change: impl FnOnce(&mut Vec<String>)) -> Option<String> {
        let mut all: Vec<String> = self.settings.profiles.iter().map(|(n, _)| n.clone()).collect();
        change(&mut all);
        Some(all.join(","))
    }

    pub fn rename(&mut self, file: &mut File, old: &str, new: &str) -> Result<(), String> {
        let order = self.order(|all| all.iter_mut().filter(|n| *n == old).for_each(|n| *n = new.to_string()));
        let on = Garment::ALL.map(|g| self.settings.worn[g as usize].profile == old);
        let edits = self.edits;
        self.change(file, Some((old, new)), |ini| {
            ini.rename(&format!("profile.{old}"), &format!("profile.{new}"));
            if let Some(order) = &order {
                ini.set("general", "profiles", order);
            }
            for g in Garment::ALL.into_iter().filter(|g| on[*g as usize]) {
                ini.set(g.name(), "profile", new);
            }
        })?;
        self.edits = edits;
        Ok(())
    }

    /// A garment that shows it goes to `den40`, or the game's own look; the band
    /// stays where that has none.
    pub fn delete(&mut self, file: &mut File, name: &str) -> Result<(), String> {
        let order = self.order(|all| all.retain(|n| n != name));
        let instead = if self.settings.profile("den40").is_some() && name != "den40" { "den40" } else { ORIGINAL };
        let on = Garment::ALL.map(|g| self.settings.worn[g as usize].profile == name);
        let was = (self.chosen.clone(), self.edits, self.band.clone(), self.own.clone(), self.carried.clone());
        for g in Garment::ALL.into_iter().filter(|g| was.0[*g as usize] == name) {
            self.choose(g, instead);
        }
        let edits = self.edits;
        let band = if on[LEGS] { self.combfix(&self.saved()) } else { Vec::new() };
        let done = self.change(file, None, |ini| {
            set_all(ini, "combfix", &band);
            ini.remove(&format!("profile.{name}"));
            if let Some(order) = &order {
                ini.set("general", "profiles", order);
            }
            for g in Garment::ALL.into_iter().filter(|g| on[*g as usize]) {
                ini.set(g.name(), "profile", instead);
            }
        });
        match done {
            Ok(()) => self.edits = edits,
            Err(_) => (self.chosen, self.edits, self.band, self.own, self.carried) = was,
        }
        done
    }

    /// The profiles the DLL came with, as they were (so without a band, which
    /// stays as it is now); the user's own stay.
    pub fn restore(&mut self, file: &mut File) -> Result<(), String> {
        let theirs = parse(SHIPPED).0.profiles;
        let order = self.order(|all| {
            for (i, (name, _)) in theirs.iter().enumerate() {
                if !all.contains(name) {
                    all.insert(i.min(all.len()), name.clone());
                }
            }
        });
        let now = self.settings.clone();
        let band = if self.settings.worn[LEGS].profile == self.chosen[LEGS] { self.combfix(&self.saved()) } else { Vec::new() };
        self.carried.over(&self.own);
        self.change(file, None, |ini| {
            set_all(ini, "combfix", &band);
            for (name, look) in &theirs {
                let (Some(look), section) = (look, format!("profile.{name}")) else { continue };
                // (A profile not in the order is in the file all the same.)
                if now.profile(name).is_none() && !ini.has(&section) {
                    ini.add(&section, "profile.", &look.settings());
                } else if now.profile(name) != Some(&Some(*look)) {
                    for (key, value) in look.settings() {
                        ini.set(&section, key, &value);
                    }
                }
                if !now.kept(name).is_empty() {
                    BAND.into_iter().chain(["lace_colour"]).for_each(|key| ini.unset(&section, key));
                }
            }
            if let Some(order) = &order {
                ini.set("general", "profiles", order);
            }
        })
    }

    /// The top edge has no slider: it is saved in `[combfix]` at once, and is an
    /// edit where the profile has one of its own.
    pub fn set_edge(&mut self, file: &mut File, edge: Edge) -> Result<(), String> {
        let was = (self.band.clone(), self.carried.clone());
        self.edit_band(|b| b.edge = edge);
        let edits = self.band_edits();
        self.carried.0[3] = None;
        self.edit_again(&edits);
        let done = self.set(file, "combfix", "lace_edge", &One::Edge(edge).text());
        if done.is_err() {
            (self.band, self.carried) = was;
        }
        done
    }

    /// A setting that is no part of a profile or the band: saved at once.
    pub fn set(&mut self, file: &mut File, section: &str, key: &str, value: &str) -> Result<(), String> {
        let edits = self.edits;
        self.change(file, None, |ini| ini.set(section, key, value))?;
        self.edits = edits;
        Ok(())
    }

    /// The two keys, the menu's and the next preset's: saved at once.
    pub fn set_keys(&mut self, file: &mut File, [menu, next]: [Option<Hotkey>; 2]) -> Result<(), String> {
        let edits = self.edits;
        self.change(file, None, |ini| {
            ini.set("general", "menu_key", &hotkey::text(menu));
            ini.set("general", "next_preset_key", &hotkey::text(next));
            // (The older name: it counts no more, and would only mislead.)
            ini.unset("general", "profile_key");
        })?;
        self.edits = edits;
        Ok(())
    }
}

fn set_all(ini: &mut Ini, section: &str, lines: &[(&'static str, String)]) {
    for (key, value) in lines {
        ini.set(section, key, value);
    }
}

pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The garments the key is for: the one on the card if it is the only one,
/// for then nobody wears the other. Which of two the player's character has on
/// cannot be told from here (others may wear them, and the runner keeps a
/// texture for a while after it was last worn): then both.
pub fn meant(on_card: [bool; 2]) -> &'static [Garment] {
    match on_card {
        [true, false] => &[Garment::Combfix],
        [false, true] => &[Garment::Fishnet],
        _ => &Garment::ALL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lace;

    fn control(text: &str) -> Control {
        Control::new(parse(text).0, Laces::new(std::path::Path::new("nowhere")))
    }

    /// A folder with an ini of this text.
    fn folder(name: &str, text: &str) -> (std::path::PathBuf, File, Control) {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-control-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("LuciaNylon.ini"), text).unwrap();
        let mut file = File::new(&dir);
        let control = Control::new(file.load(), Laces::new(&dir));
        (dir, file, control)
    }

    #[test]
    fn edits_show_and_are_saved_when_asked() {
        let (dir, mut file, mut c) = folder("edits", SHIPPED);
        let (legs, tights) = (Garment::Combfix, Garment::Fishnet);
        let before = c.shown(tights);
        c.edit(legs, |l| l.centre = 0.31);
        assert_eq!((c.shown(legs).look.unwrap().centre, c.edited(legs), c.edited(tights)), (0.31, true, false));
        assert_eq!(c.shown(tights), before);
        assert_eq!(c.warns(legs), (true, true));
        // Back to the saved value: no edit.
        c.edit(legs, |l| l.centre = 0.55);
        assert!(!c.edited(legs));
        c.edit(legs, |l| l.centre = 0.31);
        c.reset(legs);
        assert!(!c.edited(legs));
        // As a new one.
        c.edit(legs, |l| l.colour = [1, 2, 3]);
        c.edit_band(|b| b.lace.colour = Some([0xEC, 0xEA, 0xE6]));
        c.edit(tights, |l| l.sheen = 0.9);
        c.save(&mut file, legs, Some("saját őszi")).unwrap();
        assert_eq!((c.profile(legs), c.profile(tights)), ("saját őszi", "den40"));
        assert!(!c.edited(legs) && c.edited(tights), "the other's edits stay");
        assert_eq!(c.settings.lace.colour, Some([0xEC, 0xEA, 0xE6]));
        assert!(file.again().is_none(), "our own write is not news");
        let text = std::fs::read_to_string(dir.join("LuciaNylon.ini")).unwrap();
        assert!(text.contains("black_red,oil_wet_look,saját őszi\n") || text.contains("black_red,oil_wet_look,saját őszi\r\n"), "{text}");
        for l in SHIPPED.lines().filter(|l| l.starts_with(';')) {
            assert!(text.contains(l), "{l}");
        }
        // Into its own.
        c.edit(legs, |l| l.sheen = 0.7);
        assert_eq!(c.warns(legs), (false, false));
        c.save(&mut file, legs, None).unwrap();
        let again = File::new(&dir).load();
        assert_eq!(again.profile("saját őszi").unwrap().unwrap().sheen, 0.7);
        assert_eq!(again.profile("den40"), parse(SHIPPED).0.profile("den40"));
        // Renamed, then deleted.
        c.rename(&mut file, "saját őszi", "tél").unwrap();
        assert_eq!((c.profile(legs), c.look(legs).unwrap().sheen), ("tél", 0.7));
        c.delete(&mut file, "tél").unwrap();
        assert_eq!(c.profile(legs), "den40");
        assert_eq!(c.settings.profiles, parse(SHIPPED).0.profiles);
        // A shipped one changed, then restored.
        c.save(&mut file, tights, None).unwrap();
        assert_eq!(c.look(legs).unwrap().sheen, 0.9, "both show it");
        c.restore(&mut file).unwrap();
        assert_eq!(c.settings.profiles, parse(SHIPPED).0.profiles);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The band as the ini would have it, by [`BAND`].
    fn lines(c: &Control) -> Vec<String> {
        Kept::all(&c.band()).lines().map(|l| l.1).collect()
    }

    /// As [`folder`], with pattern files.
    fn with_laces(name: &str, text: &str) -> (std::path::PathBuf, File, Control) {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-control-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lace")).unwrap();
        for lace in ["Dense lace", "Rose", "Gothic"] {
            std::fs::write(dir.join("lace").join(format!("{lace}.dds")), crate::nylon::band::tests::alpha_file(|_, _| 200)).unwrap();
        }
        folder(name, text)
    }

    fn again(dir: &std::path::Path) -> Control {
        Control::new(File::new(dir).load(), Laces::new(dir))
    }

    const G: Garment = Garment::Combfix;
    const A: [&str; 6] = ["true", "Rose", "#0a141e", "natural", "-32.5", "-3.3"];
    const START: [&str; 6] = ["false", "Dense lace", "original", "scalloped", "0", "0"];

    fn dress(c: &mut Control) {
        c.edit_band(|b| {
            *b = Band { lace: Lace { pattern: "Rose".into(), colour: Some([10, 20, 30]) }, follow: true, fit: Fit { length: -32.5, height: -3.3 }, edge: Edge::Natural };
        });
    }

    #[test]
    fn a_preset_holds_the_band() {
        let (dir, mut file, mut c) = with_laces("band", SHIPPED);
        // An own one of before: no band.
        c.edit(Garment::Fishnet, |l| l.sheen = 0.9);
        c.save(&mut file, Garment::Fishnet, Some("old")).unwrap();
        let text = |dir: &std::path::Path| std::fs::read_to_string(dir.join("LuciaNylon.ini")).unwrap();
        assert!(c.settings.kept("old").is_empty(), "the tights write none");
        assert_eq!(lines(&c), START);
        dress(&mut c);
        assert!(c.edited(G));
        c.save(&mut file, G, Some("a")).unwrap();
        assert_eq!((lines(&c), c.edited(G)), (A.map(String::from).to_vec(), false));
        assert_eq!(c.settings.kept("a"), Kept::all(&c.band()));
        assert_eq!(c.settings.band(), c.band(), "[combfix] has it too");
        assert_eq!((lines(&again(&dir)), again(&dir).shown(G) == c.shown(G)), (A.map(String::from).to_vec(), true));
        // A second, with the game's own of all.
        c.edit_band(|b| *b = Band { lace: Lace { pattern: "original".into(), colour: None }, follow: false, fit: Fit::default(), edge: Edge::Straight });
        c.save(&mut file, G, Some("b")).unwrap();
        let b = ["false", "original", "original", "straight", "0", "0"];
        assert_eq!(lines(&c), b);
        // To and fro; one without a band leaves it, edits as well.
        c.choose(G, "a");
        assert_eq!((lines(&c), c.edited(G)), (A.map(String::from).to_vec(), false));
        for other in ["old", "den20", ORIGINAL] {
            c.choose(G, other);
            assert_eq!((lines(&c), c.edited(G)), (A.map(String::from).to_vec(), false), "{other}");
        }
        c.edit_band(|b| b.fit.length = 3.0);
        c.choose(G, "old");
        assert_eq!((lines(&c)[4].as_str(), c.edited(G)), ("3", true));
        c.reset(G);
        assert_eq!((lines(&c), c.edited(G)), (A.map(String::from).to_vec(), false));
        c.edit_band(|b| b.fit.length = 3.0);
        c.choose(G, "b");
        assert_eq!((lines(&c), c.edited(G)), (b.map(String::from).to_vec(), false));
        // By the key as well: from the last round to the first, and to a.
        c.choose(G, "old");
        assert_eq!(lines(&c), b);
        c.next(&[G]);
        assert_eq!((c.profile(G), lines(&c)), ("a", A.map(String::from).to_vec()));
        assert_eq!(c.shape().fit, Fit { length: -32.5, height: -3.3 });
        // Reset: back to the preset's.
        c.edit_band(|b| b.lace.colour = None);
        c.edit(G, |l| l.sheen = 0.1);
        c.reset(G);
        assert_eq!((lines(&c), c.edited(G)), (A.map(String::from).to_vec(), false));
        // Chosen in the menu one after the other: what is seen last is there after a restart.
        c.choose_for_good(G, "a");
        c.choose_for_good(G, "old");
        c.remember(&mut file).unwrap();
        let mut next = again(&dir);
        assert_eq!((next.profile(G), lines(&next)), ("old", A.map(String::from).to_vec()));
        assert!(next.shown(G) == c.shown(G) && next.shape() == c.shape());
        assert!(c.settings.kept("old").is_empty(), "nothing goes into it by itself");
        // The tights save a's look and leave its band.
        c.choose(Garment::Fishnet, "a");
        c.edit(Garment::Fishnet, |l| l.sheen = 0.33);
        let before = text(&dir);
        c.save(&mut file, Garment::Fishnet, None).unwrap();
        assert_eq!(Kept::all(&again(&dir).settings.band()).lines().map(|l| l.1).collect::<Vec<_>>(), A);
        assert_eq!(c.settings.kept("a").lines().map(|l| l.1).collect::<Vec<_>>(), A);
        let after = text(&dir);
        let changed: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).map(|x| x.1).collect();
        assert_eq!((changed, before.lines().count()), (vec!["profile = a", "sheen = 0.33"], after.lines().count()));
        // Renamed and deleted: the band seen stays.
        c.choose(G, "a");
        c.rename(&mut file, "a", "c").unwrap();
        assert_eq!((c.profile(G), lines(&c), c.edited(G)), ("c", A.map(String::from).to_vec(), false));
        c.save(&mut file, G, None).unwrap();
        c.delete(&mut file, "c").unwrap();
        assert_eq!((c.profile(G), lines(&c), lines(&again(&dir))), ("den40", A.map(String::from).to_vec(), A.map(String::from).to_vec()));
        // A shipped one that got a band loses it again when restored.
        c.edit_band(|b| b.fit.length = -13.0);
        c.save(&mut file, G, None).unwrap();
        assert!(!c.settings.kept("den40").is_empty());
        let seen = lines(&c);
        c.restore(&mut file).unwrap();
        assert!(c.settings.kept("den40").is_empty() && !c.settings.kept("b").is_empty());
        assert_eq!((lines(&c), lines(&again(&dir)), c.edited(G)), (seen.clone(), seen, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_is_the_presets_too() {
        let (dir, mut file, mut c) = with_laces("band-file", SHIPPED);
        dress(&mut c);
        c.save(&mut file, G, Some("a")).unwrap();
        let path = dir.join("LuciaNylon.ini");
        let saved = std::fs::read_to_string(&path).unwrap();
        let hand = |c: &mut Control, text: &str| {
            std::fs::write(&path, text).unwrap();
            c.reload(parse(text).0);
            assert_eq!(c.settings, File::new(&dir).load());
        };
        // In the preset's section: at once, and saved.
        let (head, own) = saved.split_once("[profile.a]").unwrap();
        let text = format!("{head}[profile.a]{}", own.replace("lace = Rose", "lace = Gothic").replace("length_cm = -32.5", "length_cm = -40"));
        hand(&mut c, &text);
        assert_eq!((lines(&c)[1].as_str(), lines(&c)[4].as_str(), c.edited(G)), ("Gothic", "-40", false));
        // In [combfix]: at once too, but the preset has another: an edit.
        let text = text.replacen("length_cm = -32.5", "length_cm = 2", 1);
        hand(&mut c, &text);
        assert_eq!((lines(&c)[4].as_str(), c.edited(G)), ("2", true));
        assert_eq!(lines(&again(&dir))[4], "-40", "the preset's counts at the start");
        c.reset(G);
        assert_eq!(lines(&c)[4], "-40");
        // A preset with some of the keys: the others stay. Bad values and a missing file as well.
        for (bad, warns) in [("lace = Gone", 0), ("lace_color = #12", 1), ("lace_edge = round\nlength_cm = 99\nlace_height_cm = x\nleg_follows_lace = maybe", 4)] {
            let text = format!("{saved}\n[profile.part]\n{bad}\n").replace("silver_glitter,black_red", "silver_glitter,black_red,part");
            assert_eq!(parse(&text).1.len(), warns, "{:?}", parse(&text).1);
            hand(&mut c, &text);
            c.choose(G, "a");
            let was = lines(&c);
            c.choose(G, "part");
            assert_eq!((lines(&c), c.edited(G)), (was, false), "{bad}");
            assert!(c.shown(G).pattern.is_some());
            assert_eq!(lines(&Control::new(parse(&text).0, Laces::new(&dir)))[1], "Rose", "at the start too");
        }
        // The edge's button saves in [combfix] at once; over a preset's own it is an edit.
        hand(&mut c, &saved);
        c.choose(G, "a");
        c.set_edge(&mut file, Edge::Scalloped).unwrap();
        assert_eq!((lines(&c)[3].as_str(), c.settings.edge, c.edited(G)), ("scalloped", Edge::Scalloped, true));
        c.save(&mut file, G, None).unwrap();
        assert_eq!((lines(&again(&dir))[3].as_str(), c.edited(G)), ("scalloped", false));
        c.choose(G, "den20");
        c.set_edge(&mut file, Edge::Straight).unwrap();
        assert_eq!((lines(&c)[3].as_str(), c.edited(G)), ("straight", false));
        c.choose(G, "a");
        c.choose(G, "den20");
        c.set_edge(&mut file, Edge::Straight).unwrap();
        assert_eq!((lines(&c)[3].as_str(), c.edited(G)), ("straight", false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Inis of before: nothing looks otherwise. `LUCIA_NYLON_INI`: one's own,
    /// which keeps all its lines when presets are saved into it.
    #[test]
    fn an_older_ini_is_as_it_was() {
        let old = SHIPPED.lines().filter(|l| !BAND[3..].iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join("\n");
        let own = std::env::var("LUCIA_NYLON_INI").ok().map(|p| std::fs::read_to_string(p).unwrap());
        for (i, text) in [Some(SHIPPED.to_string()), Some(old), own].into_iter().flatten().enumerate() {
            let (s, wrong) = parse(&text);
            assert!(wrong.is_empty() && s.kept.is_empty(), "{wrong:?}");
            let (dir, mut file, mut c) = with_laces(&format!("older-{i}"), &text);
            assert_eq!(c.band(), s.band());
            for (name, look) in &s.profiles {
                c.choose(G, name);
                assert_eq!((c.band(), c.look(G), c.edited(G)), (s.band(), *look, false));
            }
            c.choose_for_good(G, "den20");
            c.remember(&mut file).unwrap();
            dress(&mut c);
            c.save(&mut file, G, Some("új")).unwrap();
            let now = File::new(&dir).load();
            for (name, look) in &s.profiles {
                assert_eq!((now.profile(name), now.kept(name).is_empty()), (Some(look), true), "{name}");
            }
            assert_eq!((now.fixes, now.back, now.relief, now.top, now.key, now.menu, now.steps, &now.worn[1]), (s.fixes, s.back, s.relief, s.top, s.key, s.menu, s.steps, &s.worn[1]));
            // Every line is there but the band's own and the choice's.
            let after = std::fs::read_to_string(dir.join("LuciaNylon.ini")).unwrap();
            let after: Vec<&str> = after.lines().collect();
            for l in text.lines() {
                let of = l.split_once('=').map_or("", |(k, _)| k.trim());
                assert!(after.contains(&l) || BAND.contains(&of) || ["profile", "profiles"].contains(&of), "{l}");
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn what_the_menu_chose_is_remembered() {
        let (dir, mut file, mut c) = folder("chosen", SHIPPED);
        c.next(&[Garment::Fishnet]);
        c.choose_for_good(Garment::Combfix, "silver_glitter");
        c.edit_band(|b| b.follow = true);
        c.remember(&mut file).unwrap();
        assert!(c.edited(Garment::Combfix), "edits are no part of it");
        let s = File::new(&dir).load();
        assert_eq!((s.worn[0].profile.as_str(), s.worn[1].profile.as_str()), ("silver_glitter", "den40"));
        assert_eq!(c.profile(Garment::Fishnet), "den80", "the key's choice stays, but is not saved");
        std::fs::write(dir.join("LuciaNylon.ini"), SHIPPED.replace("next_preset_key = F11", "profile_key = F7")).unwrap();
        c.reload(file.again().unwrap());
        assert_eq!(c.settings.key, Some(Hotkey::plain(0x76)), "the older name");
        c.set_keys(&mut file, [Some(hotkey::MENU), Some(Hotkey::plain(0x76))]).unwrap();
        let text = std::fs::read_to_string(dir.join("LuciaNylon.ini")).unwrap();
        assert!(text.contains("next_preset_key = F7") && !text.contains("profile_key") && text.contains("menu_key = F1"));
        c.set(&mut file, "general", "dither_steps", "16").unwrap();
        assert_eq!((c.settings.key, c.settings.steps), (Some(Hotkey::plain(0x76)), 16));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_leg_takes_the_laces_colour() {
        let mut c = control(SHIPPED);
        let g = Garment::Combfix;
        c.edit_band(|b| b.follow = true);
        assert!(c.shown(g).follow && c.shown(g).lace.is_none());
        c.edit_band(|b| b.lace.colour = Some([9, 8, 7]));
        let s = c.shown(g);
        assert_eq!((s.follow, s.look.unwrap().colour, s.lace), (false, [9, 8, 7], Some([9, 8, 7])));
        // The game's own leg has a lace too.
        c.choose(g, ORIGINAL);
        assert_eq!((c.shown(g).look, c.shown(g).lace), (None, Some([9, 8, 7])));
        assert_eq!(c.shown(Garment::Fishnet), Shown { look: c.look(Garment::Fishnet), ..Default::default() });
        c.reset(g);
        assert_eq!(c.band(), Band { lace: Lace { pattern: "Dense lace".into(), colour: None }, follow: false, fit: Fit::default(), edge: Edge::Scalloped });
    }

    #[test]
    fn a_name_is_checked() {
        let s = parse(SHIPPED).0;
        for bad in ["", " a", "a;b", "DEN40", "40 Denier", "original", "Eredeti", "a,b", "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"] {
            assert!(bad_name(&s, bad, None).is_some(), "{bad}");
        }
        assert_eq!(bad_name(&s, "őszi 2", None), None);
        assert_eq!(bad_name(&s, "Den40", Some("den40")), None);
    }

    #[test]
    fn each_garment_has_its_own_profile() {
        let mut c = control(SHIPPED);
        assert_eq!(c.shown(Garment::Combfix).look, c.shown(Garment::Fishnet).look);
        c.next(meant([true, false]));
        assert_eq!((c.profile(Garment::Combfix), c.profile(Garment::Fishnet)), ("den80", "den40"));
        c.next(meant([false, true]));
        assert_eq!((c.profile(Garment::Combfix), c.profile(Garment::Fishnet)), ("den80", "den80"));
        // Both, round to the start: the game's own look is one of them.
        c.next(meant([true, true]));
        c.next(meant([true, true]));
        c.next(meant([false, false]));
        c.next(meant([true, true]));
        for g in Garment::ALL {
            assert_eq!(c.profile(g), "original");
            assert_eq!(c.shown(g).look, None);
        }
    }

    #[test]
    fn a_saved_file_leaves_what_the_key_chose() {
        let mut c = control(SHIPPED);
        c.next(&[Garment::Combfix]);
        // A slider's worth of change in the profile shown.
        let text = SHIPPED.replace("center_cov = 0.9\n", "center_cov = 0.7\n");
        c.reload(parse(&text).0);
        assert_eq!(c.profile(Garment::Combfix), "den80");
        assert_eq!(c.shown(Garment::Combfix).look.unwrap().centre, 0.7);
        // The switch is the combfix's alone.
        let text = text.replace("leg_follows_lace = false", "leg_follows_lace = true");
        c.reload(parse(&text).0);
        assert!(c.shown(Garment::Combfix).follow && !c.shown(Garment::Fishnet).follow);
        // The garment's own line changed.
        let text = text.replacen("profile = den40", "profile = den20", 1);
        c.reload(parse(&text).0);
        assert_eq!((c.profile(Garment::Combfix), c.profile(Garment::Fishnet)), ("den20", "den40"));
        // Its profile is gone.
        c.next(&[Garment::Fishnet]);
        c.reload(parse(&text.replace("[profile.den80]", "[profile.other]").replace("den80", "other")).0);
        assert_eq!(c.profile(Garment::Fishnet), "den40");
    }

    /// The menu's line follows the choice and the picture.
    #[test]
    fn the_smoothing_note_goes_by_the_picture() {
        let mut r = crate::menu::tests::Room::new("smoothing-note");
        let (off4k, strong4k, hides, plain) =
            ("Auto: off at 4K, not needed", "Strong is made for 1080p. At 4K it hides the tattoo and changes the color", "Hides the tattoo. Choose Off to see it", "Against dots at low resolution");
        assert_eq!(r.control.smoothing_note(), plain, "no picture yet");
        for (size, auto, strong) in [((1280, 720), hides, hides), ((1920, 1080), hides, hides), ((2560, 1440), plain, hides), ((3840, 2160), off4k, strong4k)] {
            r.control.auto = Auto::default();
            r.control.auto.see(Some(size), std::time::Instant::now());
            for (mode, note) in [(Smoothing::Auto, auto), (Smoothing::Off, plain), (Smoothing::Strong, strong)] {
                r.control.set_smoothing(&mut r.file, mode).unwrap();
                assert_eq!(r.control.smoothing_note(), note, "{size:?} {mode:?}");
                let all = crate::menu::tests::words(&mut r);
                assert!(all.iter().any(|t| t == note), "{size:?} {mode:?}: not whole in the menu");
            }
        }
        // Live: the window gets smaller while Auto is on.
        r.control.set_smoothing(&mut r.file, Smoothing::Auto).unwrap();
        let now = std::time::Instant::now();
        r.control.auto.see(Some((1920, 1080)), now);
        r.control.auto.see(Some((1920, 1080)), now + std::time::Duration::from_secs(2));
        assert_eq!(r.control.smoothing_note(), hides);
    }

    /// The menu's choice is saved; the picture's size decides for *Auto*.
    #[test]
    fn smoothing_by_menu_and_size() {
        let mut r = crate::menu::tests::Room::new("smoothing");
        let ini = |r: &crate::menu::tests::Room| std::fs::read_to_string(r.dir.join("LuciaNylon.ini")).unwrap_or_default();
        let fill = |c: &mut Control| Garment::ALL.map(|g| c.shown(g).way.smooth.map(|s| s.fill));
        let now = std::time::Instant::now();
        assert_eq!((r.control.smoothing(), fill(&mut r.control)), (Smoothing::Auto, [None; 2]), "no picture yet: as 1.4.2");
        r.control.auto.see(Some((3840, 2160)), now);
        assert_eq!(fill(&mut r.control), [None; 2], "4K: as 1.4.2");
        r.control.auto = Auto::default();
        r.control.auto.see(Some((1920, 1080)), now);
        assert_eq!(fill(&mut r.control), [Some(1.0); 2]);
        assert!(r.control.smoothing_line().contains("Auto: 100% filled"));
        r.control.set_smoothing(&mut r.file, Smoothing::Off).unwrap();
        assert_eq!((r.control.smoothing(), fill(&mut r.control)), (Smoothing::Off, [None; 2]));
        assert!(ini(&r).contains("smoothing = off"));
        // The leg in the title's colour: the pattern alone.
        r.control.set_smoothing(&mut r.file, Smoothing::Strong).unwrap();
        r.control.edit_band(|b| b.follow = true);
        assert_eq!(fill(&mut r.control), [Some(0.0), Some(1.0)]);
        r.control.edit_band(|b| b.lace.colour = Some([200, 20, 20]));
        assert_eq!(fill(&mut r.control), [Some(1.0); 2]);
        // An ini of before has none of the lines: the defaults.
        let (s, wrong) = parse("[general]\ndither_steps = 8\n[profile.den40]\n");
        assert_eq!((s.smoothing, s.skin, wrong.len()), (Smoothing::Auto, crate::smoothing::SKIN, 0), "{wrong:?}");
        // What only the test versions had is passed over, whatever it says.
        for left in ["skin_blend = 1,8", "skin_blend = 1.4", "skin_blend = 9", "skin_blend =", "debug_key = F3", "debug_key = none", "debug_key = ?"] {
            let (t, wrong) = parse(&format!("[general]\ndither_steps = 8\n{left}\n[profile.den40]\n"));
            assert!(t == s && wrong.is_empty(), "{left}: {wrong:?}");
        }
        assert_eq!(parse("[general]\nskin_tone = #8a6758\n[profile.den40]\n").0.skin, crate::smoothing::SKIN);
        let (s, wrong) = parse("[general]\nsmoothing = Strong\nskin_tone = #102030\n[profile.den40]\n");
        assert_eq!((s.smoothing, s.skin, wrong.len()), (Smoothing::Strong, [16, 32, 48], 0));
        let (s, wrong) = parse("[general]\nsmoothing = 3\nskin_tone = red\n[profile.den40]\n");
        assert_eq!((s.smoothing, s.skin, wrong.len()), (Smoothing::Auto, crate::smoothing::SKIN, 2));
    }
}
