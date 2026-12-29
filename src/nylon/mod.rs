//! The nylon itself, no hooks: a [`Look`], what the masks tell the programs
//! ([`marks`]), the fishnet's textures ([`fishnet`]), the thigh-highs'
//! ([`combfix`]) and our code in the title's programs ([`code`]).
//!
//! From texmod v9 (`crates/larp-gpu/src/texmod/nylon.rs`): the numbers are the
//! same, and `code.rs` is that file but for the flag [`mark::FOLLOW_BIT`].

pub mod band;
mod code;
pub mod combfix;
pub mod fishnet;

/// The first texels of a mask of ours in its last level (4x4).
const MAGIC: [u8; 3] = [201, 147, 231];

/// How many noises take turns, one a frame (texmod's `temporal_variants`),
/// unless the ini says otherwise. A power of two, at most 64.
pub const STEPS: u8 = 8;

/// What the mask tells the programs: the settings behind [`MAGIC`], each a
/// texel of 128 to 255 for 0..1 (so that a pass without our code, which cuts at
/// half, sees whole cloth), and what a value of the other levels means.
mod mark {
    pub(super) const CENTRE: usize = 0;
    pub(super) const EDGE: usize = 1;
    pub(super) const POWER: usize = 2;
    pub(super) const TOE_COVER: usize = 3;
    /// The roots of the linear red, green and blue, their upper 7 bits; the
    /// lowest are the flags' bits 0 to 2.
    pub(super) const COLOUR: usize = 4;
    pub(super) const FLAGS: usize = 7;
    pub(super) const GLITTER: usize = 8;
    pub(super) const TWINKLE: usize = 9;
    /// How many noises take turns, less one (a texel of 128 + n).
    pub(super) const VARIANTS: usize = 10;
    /// On top of them: the smooth pattern, and [`SMOOTH`] counts.
    pub(super) const SMOOTH_BIT: u8 = 64;
    /// Where the title's lace begins, in 128ths of the side; 0: nowhere.
    pub(super) const LACE: usize = 11;
    /// Behind them the fishnet has the wet film; the combfix has it for
    /// [`TOE_COVER`], which it does not need.
    pub(super) const COUNT: usize = 12;

    pub(super) const DEBUG_BIT: u32 = 3;
    /// The thread keeps the colour the title gives it (with its tint).
    pub(super) const FOLLOW_BIT: u32 = 4;
    /// The lace has a colour of ours: [`LACE_COLOUR`].
    pub(super) const LACE_BIT: u32 = 5;
    /// The leg is the title's own: only the lace's colour is ours.
    pub(super) const PLAIN_BIT: u32 = 6;

    /// The combfix's marks are blocks, each of two values: those above in the
    /// left half, these in the right one. The lace's colour as [`COLOUR`],
    /// then the lowest bits of its roots.
    pub(super) const LACE_COLOUR: usize = 0;
    pub(super) const LACE_LOW: usize = 3;
    /// The foot's shift towards the camera, in the right half too: 128 and so
    /// many steps, at most [`FOOT_MOST`]. None: the left half's value, which
    /// is above all of them.
    pub(super) const FOOT: usize = LACE;
    pub(super) const FOOT_MOST: u8 = 60;
    /// A step, in millimetres.
    pub(super) const FOOT_STEP: f32 = 0.25;
    /// How many times that a step is, in the right half. (Counted from the first
    /// block on, as the next one.)
    pub(super) const SCALE: usize = 13;
    /// The leg's shift, as the foot's, above the ankle.
    pub(super) const LEG: usize = 4;
    /// The band's shift: in the left half the column from which on it is whole,
    /// from [`FULL_FROM`] on; in the right half how many whole times the
    /// pattern goes around the leg. The steps themselves, by the place around
    /// the leg, are the texels of the level after this one ([`super::Shifts`]).
    pub(super) const BAND: usize = 15;
    pub(super) const FULL_FROM: u32 = 380;
    /// With [`SMOOTH_BIT`] alone: the share of the holes that is filled, and the
    /// roots of the skin's linear red, green and blue, 128 and so many
    /// [`SMOOTH_STEPS`] and [`SKIN_STEPS`]; then 1 / [`super::Smooth::blend`]. On the combfix blocks of the right half (counted from
    /// the first one on), on the fishnet the texel at half such a block's place
    /// in the level before the last.
    pub(super) const SMOOTH: usize = 5;
    /// A wet film on the lace, in the right half too; it counts where the leg has
    /// one.
    pub(super) const LACE_FILM: usize = 12;
    /// (So that none is a value of the toe or a sparkle.)
    pub(super) const SMOOTH_STEPS: f32 = 100.0;
    /// (Finer: a step is a change of the colour that can be seen. No skin's
    /// root is above 0.8, sRGB 209, and more is cut to that.)
    pub(super) const SKIN_STEPS: f32 = 125.0;
    pub(super) const SKIN_MOST: f32 = 0.8;
    /// The green under the lace's mask is how light the thread is; its mean.
    pub(super) const LACE_GREEN: u8 = 115;

    /// The power for a texel of 255.
    pub(super) const POWER_MAX: f32 = 8.0;

    /// Values of the cloth: plain, reinforced, a sparkle. In between: a share.
    pub(super) const BODY: u8 = 230;
    pub(super) const TOE: u8 = 242;
    pub(super) const SPECK: u8 = 255;
    /// Cells along the mask's side, each with one sparkle at most.
    pub(super) const CELLS: u32 = 128;
}

// ---- the look ----------------------------------------------------------

/// A nylon, as a section `[profile.<name>]` gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The share of thread where the cloth faces the viewer, and at its
    /// silhouette; how late the one goes over into the other.
    pub centre: f32,
    pub edge: f32,
    pub power: f32,
    /// The least share at the toe and the waistband.
    pub toe: f32,
    /// The thread, sRGB.
    pub colour: [u8; 3],
    /// 0 matt to 1 glossy.
    pub sheen: f32,
    /// The sparkles' strength, how many of 1000 cells have one, and how much
    /// they come and go with the angle.
    pub glitter: f32,
    pub density: f32,
    pub twinkle: f32,
    /// A film of oil on it, 0..1: past the glossiest `sheen` smoother still and
    /// brighter in the light, and the relief goes. 0: nothing of it.
    pub film: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            centre: 0.4,
            edge: 0.95,
            power: 2.0,
            toe: 0.85,
            colour: [0x0B, 0x0B, 0x0D],
            sheen: 0.35,
            glitter: 0.0,
            density: 20.0,
            twinkle: 0.8,
            film: 0.0,
        }
    }
}

/// `#rrggbb`, with or without the `#`, a comment behind it or not.
pub fn colour(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().trim_start_matches(['"', '#']);
    let digits = text.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(text.len());
    let value = u32::from_str_radix(&text[..digits], 16).ok().filter(|_| digits == 6)?;
    let [b, g, r, _] = value.to_le_bytes();
    Some([r, g, b])
}

impl Look {
    /// Takes the line `raw` of a section; what is wrong with it.
    pub fn take(&mut self, raw: &str) -> Result<(), String> {
        let line = raw.split(['#', ';']).next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else {
            return if line.is_empty() { Ok(()) } else { Err(format!("not a setting: {line}")) };
        };
        let key = key.trim().to_ascii_lowercase();
        if key == "color" || key == "colour" {
            let value = raw.split_once('=').map_or("", |(_, v)| v);
            self.colour = colour(value).ok_or_else(|| format!("{key}: not a colour #rrggbb: {}", value.trim()))?;
            return Ok(());
        }
        let (to, least, most) = match key.as_str() {
            "center_cov" | "centre_cov" => (&mut self.centre, 0.0, 1.0),
            "edge_cov" => (&mut self.edge, 0.0, 1.0),
            "edge_power" => (&mut self.power, 0.1, mark::POWER_MAX),
            "toe_cov" => (&mut self.toe, 0.0, 1.0),
            "sheen" => (&mut self.sheen, 0.0, 1.0),
            "glitter" => (&mut self.glitter, 0.0, 1.0),
            "glitter_density" => (&mut self.density, 0.0, 1000.0),
            "glitter_twinkle" => (&mut self.twinkle, 0.0, 1.0),
            "wet_film" => (&mut self.film, 0.0, 1.0),
            _ => return Err(format!("no setting is named {key}")),
        };
        // (A decimal comma is as good as a point.)
        let value: f32 = value.trim().replace(',', ".").parse().map_err(|_| format!("{key}: not a number: {}", value.trim()))?;
        if !value.is_finite() {
            return Err(format!("{key}: not a number"));
        }
        *to = value.clamp(least, most);
        if *to == value { Ok(()) } else { Err(format!("{key} = {value} is taken as {} ({least} to {most})", *to)) }
    }
}

impl Look {
    /// Its lines in the ini.
    pub fn settings(&self) -> [(&'static str, String); 10] {
        let [r, g, b] = self.colour;
        // (No more digits than one can want: 0.55, not 0.55000001.)
        let n = |v: f32| ((f64::from(v) * 10_000.0).round() / 10_000.0).to_string();
        [
            ("center_cov", n(self.centre)),
            ("edge_cov", n(self.edge)),
            ("edge_power", n(self.power)),
            ("toe_cov", n(self.toe)),
            ("color", format!("#{r:02x}{g:02x}{b:02x}")),
            ("sheen", n(self.sheen)),
            ("glitter", n(self.glitter)),
            ("glitter_density", n(self.density)),
            ("glitter_twinkle", n(self.twinkle)),
            ("wet_film", n(self.film)),
        ]
    }
}

impl std::fmt::Display for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b] = self.colour;
        write!(
            f,
            "center_cov={} edge_cov={} edge_power={} toe_cov={} color=#{r:02x}{g:02x}{b:02x} sheen={} glitter={} glitter_density={} glitter_twinkle={} wet_film={}",
            self.centre, self.edge, self.power, self.toe, self.sheen, self.glitter, self.density, self.twinkle, self.film
        )
    }
}

// ---- what the textures of both items share -----------------------------

/// Linear light of an sRGB value.
fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// What goes for a garment's cloth besides its look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// How many noises take turns.
    pub steps: u8,
    /// The coverage itself is shown, in greys.
    pub coverage: bool,
    /// None: the cloth's holes are those of 1.4.2.
    pub smooth: Option<Smooth>,
}

/// How the holes are kept from showing as dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smooth {
    /// The share of the holes that is filled, 0..1: the cloth's colour takes up
    /// so much of the skin's that the two together stay as they are.
    pub fill: f32,
    /// The skin, sRGB.
    pub skin: [u8; 3],
    /// The upscaler blends cloth and holes darker than light adds up: about as
    /// if it took the mean of the values to the power of 1 / `blend`, 1 to 4. So
    /// the fill is mixed that way too, which takes the more off, the denser the
    /// cloth is.
    pub blend: f32,
}

impl Smooth {
    /// The texels at [`mark::SMOOTH`].
    fn texels(&self) -> [u8; 5] {
        let texel = |v: f32, most: f32, steps: f32| 128 + (v.clamp(0.0, most) * steps).round() as u8;
        let [r, g, b] = self.skin.map(|c| texel(linear(c).sqrt(), mark::SKIN_MOST, mark::SKIN_STEPS));
        let [fill, blend] = [self.fill, 1.0 / self.blend.max(1.0)].map(|v| texel(v, 1.0, mark::SMOOTH_STEPS));
        [fill, r, g, b, blend]
    }

    /// What a cover of `c` becomes.
    fn filled(&self, c: f32) -> f32 {
        c + self.fill * (1.0 - c)
    }
}

/// The column and the row of block `i` of the combfix's marks, right half.
const fn right_half(i: usize) -> (usize, usize) {
    ((i % 4) * 4 + 2, i / 4 * 4)
}

impl Default for Way {
    fn default() -> Self {
        Way { steps: STEPS, coverage: false, smooth: None }
    }
}

/// The root of a colour's linear light: the upper 7 bits of each channel as
/// texels, and the lowest ones as bits 0 to 2.
fn roots(colour: [u8; 3]) -> ([u8; 3], u8) {
    let root = colour.map(|c| (linear(c).sqrt() * 255.0).round() as u8);
    (root.map(|r| 128 + (r >> 1)), root.iter().enumerate().map(|(i, r)| (r & 1) << i).sum())
}

/// The last level of the fishnet's mask; the thigh-highs have it elsewhere.
fn marks(look: &Look, way: Way) -> [u8; 16] {
    let texel = |v: f32| 128 + (v.clamp(0.0, 1.0) * 127.0).round() as u8;
    let mut to = [128; 16];
    to[..3].copy_from_slice(&MAGIC);
    let set = &mut to[3..];
    set[mark::CENTRE] = texel(look.centre);
    set[mark::EDGE] = texel(look.edge);
    set[mark::POWER] = texel(look.power / mark::POWER_MAX);
    set[mark::TOE_COVER] = texel(look.toe);
    set[mark::GLITTER] = texel(look.glitter);
    set[mark::TWINKLE] = texel(look.twinkle);
    // (A power of two, so that the frame's number is masked by it.)
    let variants = usize::from(way.steps).clamp(1, 64).next_power_of_two();
    set[mark::VARIANTS] = 128 + (variants - 1) as u8;
    if way.smooth.is_some() {
        // (Its own pattern takes 64 turns; one that is to stand still does.)
        set[mark::VARIANTS] = 128 + mark::SMOOTH_BIT + if variants == 1 { 0 } else { 63 };
    }
    let (upper, low) = roots(look.colour);
    set[mark::COLOUR..][..3].copy_from_slice(&upper);
    set[mark::COUNT] = texel(look.film);
    set[mark::FLAGS] = 128 + low + (u8::from(way.coverage) << mark::DEBUG_BIT);
    to
}

/// (splitmix64: the same every time, no pattern to see.)
fn scattered(n: u64) -> u64 {
    let mut h = n.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ h >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ h >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ h >> 31
}

/// Which cells have a sparkle, and which quarter of the cell it is in.
fn speck(look: &Look, cell: u32) -> Option<u32> {
    if look.glitter <= 0.0 {
        return None;
    }
    let h = scattered(u64::from(cell));
    ((h >> 32) as f64 / 2f64.powi(32) < f64::from(look.density) / 1000.0).then_some(h as u32 & 3)
}

/// A square of `side` a level down: the mean of every four.
fn halved(texels: &[f32], side: usize) -> Vec<f32> {
    let half = side / 2;
    let mean = |i: usize| {
        let at = i / half * 2 * side + i % half * 2;
        (texels[at] + texels[at + 1] + texels[at + side] + texels[at + side + 1]) / 4.0
    };
    (0..half * half).map(mean).collect()
}

/// An estimate: the skin's own map is another draw's.
const SKIN_ROUGHNESS: f32 = 0.5;

/// How rough a whole wet film is: smoother still, and the streak the sun draws on a
/// leg gets too thin to be seen. (What it reflects: `code::FILM_ROOT`. The
/// title's cloth has 0.04 at most, and less the darker its own colour is.)
const FILM_ROUGHNESS: f32 = 0.18;
/// The same for the lace, whose ribs stay.
const LACE_FILM_ROUGHNESS: f32 = 0.3;

/// The red (metalness) and green (roughness) of the cloth and of a sparkle.
/// Blue and alpha are not read by these programs.
fn sheens(look: &Look, way: Way) -> [[u8; 4]; 2] {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut rough = 0.95 - 0.65 * look.sheen;
    if let Some(s) = way.smooth {
        // The filled holes shine as the skin in them did. (About: by the share
        // where the cloth faces the viewer, and a usual skin.)
        rough += (SKIN_ROUGHNESS - rough) * (1.0 - look.centre / s.filled(look.centre).max(1e-6));
    }
    if look.film > 0.0 {
        rough += (FILM_ROUGHNESS - rough) * look.film;
    }
    [[0, byte(rough), 178, 254], [byte(look.glitter), byte(0.2), 178, 254]]
}

/// A BC7 block of mode 6: from `ends[0]` to `ends[1]` by each texel's share.
/// The ends lose their lowest bit.
fn bc7(ends: [[u8; 4]; 2], shares: [f32; 16]) -> [u8; 16] {
    mode6(ends, [0, 0], shares)
}

/// [`bc7`] with `low` the lowest bit of all channels of each end.
fn mode6(ends: [[u8; 4]; 2], low: [u8; 2], shares: [f32; 16]) -> [u8; 16] {
    // The first texel's index has no upper bit: it is nearer the first end.
    let turn = shares[0] > 0.5;
    let (ends, low) = if turn { ([ends[1], ends[0]], [low[1], low[0]]) } else { (ends, low) };
    let mut bits = 1u128 << 6;
    let mut at = 7;
    let mut put = |value: u8, n: u32| {
        bits |= u128::from(value) << at;
        at += n;
    };
    for channel in 0..4 {
        for end in ends {
            put(end[channel] >> 1, 7);
        }
    }
    put(low[0] | low[1] << 1, 2);
    for (i, share) in shares.into_iter().enumerate() {
        let share = if turn { 1.0 - share } else { share };
        let index = (share * 15.0).round() as u8;
        if i == 0 { put(index.min(7), 3) } else { put(index, 4) }
    }
    bits.to_le_bytes()
}

// ---- the programs ------------------------------------------------------

/// The name of the program in a container, as the compiler left it.
pub fn entry_name(container: &[u8]) -> Option<&str> {
    const END: &[u8] = b"_Wrapped";
    let end = memchr::memmem::find(container, END)? + END.len();
    let start = container[..end].iter().rposition(|b| !(b.is_ascii_alphanumeric() || *b == b'_')).map_or(0, |i| i + 1);
    std::str::from_utf8(&container[start..end]).ok()
}

/// Whether the bytes hold the name of a program that may be patched at all: a
/// quick look, before [`entry_name`].
pub fn may_be_ours(container: &[u8]) -> bool {
    static NAME: std::sync::LazyLock<memchr::memmem::Finder<'static>> =
        std::sync::LazyLock::new(|| memchr::memmem::Finder::new(code::NAMED));
    NAME.find(container).is_some()
}

/// The container of a ped cut-out pixel program with our code in it: `None`
/// for any other program, else the new container or why it stays as it is.
pub fn patched(container: &[u8]) -> Option<Result<Vec<u8>, &'static str>> {
    entry_name(container).filter(|n| n.contains(code::NAMED))?;
    Some(code::patched(container))
}

/// The container of the mesh program that goes with such a pixel program,
/// with the code that moves the thigh-highs' foot and top edge ([`code::foot`]).
pub fn patched_mesh(container: &[u8]) -> Result<Vec<u8>, &'static str> {
    code::foot::patched(container)
}

/// The most millimetres the foot and the top edge may be moved.
pub const FOOT_MAX: f32 = mark::FOOT_MOST as f32 * mark::FOOT_STEP;

/// The places around the leg that have a shift of their own.
pub const PLACES: usize = 64;
/// The lace's V: where it begins, and what of a repeat of the pattern is left
/// over at the seam beside the whole ones ([`Shifts::repeats`]).
pub const LACE_V: f32 = -0.175_18;
pub const LACE_REST: f32 = 0.832_58;

/// How far the cloth is drawn nearer to the camera, as the marks have it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shifts {
    /// From the ankle down, in steps.
    foot: u8,
    /// Above it, up to the hem.
    leg: u8,
    /// The lace band, by the place around the leg, from V [`LACE_V`] on.
    band: [u8; PLACES],
    /// A step is so many times [`mark::FOOT_STEP`].
    scale: u8,
    /// The column of the mask from which on the band's is whole; it begins at
    /// the hem.
    full: u32,
    /// How many whole times the pattern goes around the leg.
    repeats: u8,
}

impl Default for Shifts {
    fn default() -> Shifts {
        Shifts { foot: 0, leg: 0, band: [0; PLACES], scale: 1, full: 426, repeats: 1 }
    }
}

impl Shifts {
    /// Of millimetres: the foot's and the leg's, the band's.
    pub fn new([foot, leg]: [f32; 2], band: [f32; PLACES], full: u32, repeats: u8) -> Shifts {
        let most = band.iter().copied().fold(0.0, f32::max);
        let scale = (most / (127.0 * mark::FOOT_STEP)).ceil().clamp(1.0, 100.0);
        let steps = |mm: f32, most: u8| (mm / (mark::FOOT_STEP * scale)).round().clamp(0.0, f32::from(most)) as u8;
        let full = full.clamp(mark::FULL_FROM + 8, 511.min(mark::FULL_FROM + 127));
        Shifts { foot: steps(foot, mark::FOOT_MOST), leg: steps(leg, mark::FOOT_MOST), band: band.map(|mm| steps(mm, 127)), scale: scale as u8, full, repeats: repeats.min(100) }
    }

    /// Nothing is moved.
    pub fn none(&self) -> bool {
        self.foot == 0 && self.leg == 0 && self.band == [0; PLACES]
    }

    /// The most of the band's, in millimetres.
    pub fn band_most(&self) -> f32 {
        f32::from(self.band.iter().copied().max().unwrap_or(0)) * f32::from(self.scale) * mark::FOOT_STEP
    }

    /// For [`crate::textures::Textures::key`].
    pub fn bytes(&self) -> Vec<u8> {
        let [a, b, ..] = self.full.to_le_bytes();
        [&[self.foot, self.leg, self.scale, a, b, self.repeats][..], &self.band].concat()
    }
}
