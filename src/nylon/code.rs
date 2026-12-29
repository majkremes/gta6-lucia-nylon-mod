//! The nylon's part of the title's ped cut-out programs.
//!
//! A pixel program named `*DeferredPedTextured_AlphaClip*` samples its mask,
//! compares it with a threshold and exports a G-buffer. [`patched`] gives the
//! container of such a program with code of ours at three places, before the
//! translator sees it:
//!
//! 1. behind the mask's sample: reads the last level of the mask. Only a mask
//!    of ours has [`super::MAGIC`] there, or [`combfix::NOTE`] and the magic
//!    in the third level from the last; every pixel of any other draw leaves
//!    here with [`Regs::gate`] 0, and so does the combfix's lace. For ours:
//!    the coverage from the angle between the normal and the view, against
//!    the title's own noise that changes every frame (over as many frames as
//!    the mask says, 1: still);
//! 2. at the discard: the gated pixels go by our comparison, all others by
//!    the title's;
//! 3. at the exports of the albedo and of the specular colour: the thread's
//!    colour and the sparkles, for gated pixels alone.
//!
//! 4. before the title smooths its highlights by how far the normals of a quad
//!    part, and then packs the normal ([`relief`]): on a wet film
//!    ([`super::Look::film`]) the normal is the leg's own, without any relief;
//!    and at the export of the smoothness, which is held down there to what a
//!    pixel can show without flicker.
//!
//! The code of 1, 2 and 4 goes behind the program's end, reached and left by
//! `s_branch`, in registers the program does not use; that of 3 fits in the
//! room the title leaves at its exports, as the end of 4 does (a branch there would part them, and
//! the translator lets killed lanes go on with their quad only where they
//! stand together). Nothing of the title's moves. The
//! container's bytes change, so its translation has its own place in the
//! shader cache. A program that is not of the shape looked for is left alone.

use larp_shader::gfx10::decode;
use larp_shader::native::{ResourceType, RootType, StageIo};
use larp_shader::{Container, FourCC, HwStage, NativeProgram};

use super::{LACE_REST, LACE_V, MAGIC, PLACES, combfix, mark, right_half};

/// What the name of a program has that may be patched.
pub(super) const NAMED: &str = "DeferredPedTextured_AlphaClip";
/// The view's constants (`b0` of the root parameter 1): in them the rows of
/// the view-projection matrix for x, y and w.
const VIEW_ROWS: [u32; 3] = [352, 368, 400];
/// The frame's constants (`b13` of the root parameter 0): in them the number
/// of the frame.
const FRAME_REGISTER: u32 = 13;
const FRAME: u32 = 0x5F0;

const S_NOP: u32 = 0xBF80_0000;
/// Source operands: inline constants (128 + n is the integer n) and EXEC.
const HALF: u32 = 240;
const ONE: u32 = 242;
const MINUS_ONE: u32 = 243;
const TWO: u32 = 244;
const FOUR: u32 = 246;
const MINUS_TWO: u32 = 245;
const ZERO: u32 = 128;
/// The source is another lane of the quad: which, is in the word behind.
const DPP: u32 = 250;
/// The lane beside this one, and the one above or below; read whether it is on
/// or not.
const BESIDE: [u32; 2] = [0xB1, 0x4E];
const EXEC: u32 = 126;
/// The literal behind the instruction.
const LITERAL: u32 = 255;

// ---- an assembler of what is needed ------------------------------------

/// A vector register as a source operand.
const fn v(r: u32) -> u32 {
    256 + r
}

#[derive(Clone, Copy)]
enum Op1 {
    Mov = 0x01,
    CvtF32U32 = 0x06,
    CvtU32F32 = 0x07,
    Fract = 0x20,
    Floor = 0x24,
    Exp = 0x25,
    Log = 0x27,
    Rcp = 0x2A,
    Rsq = 0x2E,
    Sqrt = 0x33,
}

#[derive(Clone, Copy)]
enum Op2 {
    Add = 0x03,
    Sub = 0x04,
    Mul = 0x08,
    Min = 0x0F,
    Max = 0x10,
    /// `src1 >> src0`
    Shr = 0x16,
    And = 0x1B,
    AddU = 0x25,
    Fmac = 0x2B,
}

const CMP_LT: u32 = 0x01;
const CMP_GT: u32 = 0x04;
const CMP_LG: u32 = 0x05;

#[derive(Default)]
struct Asm(Vec<u32>);

impl Asm {
    fn op1(&mut self, op: Op1, dst: u32, src: u32) {
        self.0.push(0x7E00_0000 | dst << 17 | (op as u32) << 9 | src);
    }
    /// `dst` = a constant.
    fn set(&mut self, dst: u32, value: f32) {
        self.op1(Op1::Mov, dst, LITERAL);
        self.0.push(value.to_bits());
    }
    /// `dst = src0 op src1`; `src1` is a vector register's number.
    fn op2(&mut self, op: Op2, dst: u32, src0: u32, src1: u32) {
        // (An operand of the other kind would go into the bits of `dst`, or be lost.)
        assert!(dst < 256 && src1 < 256 && src0 < 512, "not a register");
        self.0.push((op as u32) << 25 | dst << 17 | src1 << 9 | src0);
    }
    fn lit(&mut self, op: Op2, dst: u32, value: f32, src1: u32) {
        self.op2(op, dst, LITERAL, src1);
        self.0.push(value.to_bits());
    }
    /// `dst = |src0| op src1`, clamped to 0..1 if `clamp`.
    fn abs(&mut self, op: Op2, dst: u32, src0: u32, src1: u32, clamp: bool) {
        self.0.push(0xD500_0000 | (op as u32) << 16 | u32::from(clamp) << 15 | 1 << 8 | dst);
        self.0.push(src0 | src1 << 9);
    }
    /// `dst = src0 op src1`, clamped to 0..1.
    fn clamped(&mut self, op: Op2, dst: u32, src0: u32, src1: u32) {
        self.0.push(0xD500_0000 | (op as u32) << 16 | 1 << 15 | dst);
        self.0.push(src0 | src1 << 9);
    }
    /// The pair `to` = `src0 op src1`, a bit for each lane.
    fn cmp(&mut self, op: u32, to: u32, src0: u32, src1: u32) {
        self.0.extend([0xD400_0000 | op << 16 | to, src0 | src1 << 9]);
    }
    /// `dst` = `yes` where the bit of the pair `mask` is set, else `no`.
    fn pick(&mut self, dst: u32, no: u32, yes: u32, mask: u32) {
        self.0.extend([0xD501_0000 | dst, no | yes << 9 | mask << 18]);
    }
    /// `dst` = `src` of the quad's lane `of` (of [`BESIDE`]) `- own`.
    fn apart(&mut self, dst: u32, src: u32, own: u32, of: u32) {
        self.op2(Op2::Sub, dst, DPP, own);
        // (All rows and banks; bound_ctrl and fetch_inactive.)
        self.0.push(0xFF0C_0000 | of << 8 | src);
    }
    fn mov64(&mut self, dst: u32, src: u32) {
        self.0.push(0xBE80_0400 | dst << 16 | src);
    }
    /// The four dwords of a buffer's descriptor from the table at `base`.
    fn descriptor(&mut self, dst: u32, base: u32, offset: u32) {
        self.0.extend([0xF408_0000 | dst << 6 | base >> 1, 0xFA00_0000 | offset, 0xBF8C_0000]);
    }
    /// The vector register `dst` = a dword of `buffer`, by way of `through`.
    fn constant(&mut self, dst: u32, through: u32, buffer: u32, offset: u32) {
        self.0.extend([0xF420_0000 | through << 6 | buffer >> 1, 0xFA00_0000 | offset, 0xBF8C_0000]);
        self.op1(Op1::Mov, dst, through);
    }
    fn interp(&mut self, dst: u32, attr: u32, channel: u32, [i, j]: [u32; 2]) {
        let word = 0xC800_0000 | dst << 18 | attr << 10 | channel << 8;
        self.0.extend([word | i, word | 1 << 16 | j]);
    }
    /// `dst = a . b`
    fn dot(&mut self, dst: u32, a: [u32; 3], b: [u32; 3]) {
        self.op2(Op2::Mul, dst, v(a[0]), b[0]);
        self.op2(Op2::Fmac, dst, v(a[1]), b[1]);
        self.op2(Op2::Fmac, dst, v(a[2]), b[2]);
    }
    /// `dst = a * b - c * d`; `dst` is none of `c` and `d`.
    fn minor(&mut self, dst: u32, [a, b, c, d]: [u32; 4]) {
        self.op2(Op2::Mul, dst, v(a), b);
        // v_fma_f32 dst, -c, d, dst
        self.0.extend([0xD54B_0000 | dst, v(c) | v(d) << 9 | v(dst) << 18 | 1 << 29]);
    }
    /// A branch from the end of this code, which starts at dword `start` of
    /// the program, to dword `to`.
    fn branch(&mut self, start: usize, to: usize) {
        let from = start + self.0.len();
        self.0.push(branch(from, to));
    }
}

fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | u32::from((to as i64 - from as i64 - 1) as i16 as u16)
}

// ---- the program's shape -----------------------------------------------

/// The registers of `kind` (`s` or `v`) that assembly text names.
fn named(text: &str, kind: char) -> Vec<std::ops::RangeInclusive<u32>> {
    let number = |s: &str| {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        s[..end].parse::<u32>().ok()
    };
    let mut found = Vec::new();
    for (at, _) in text.match_indices(kind) {
        if text[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &text[at + 1..];
        if let Some((a, b)) = rest.strip_prefix('[').and_then(|r| r.split_once(':')) {
            if let (Some(a), Some(b)) = (number(a), number(b)) {
                found.push(a..=b);
            }
        } else if let Some(n) = number(rest) {
            found.push(n..=n);
        }
    }
    found
}

/// Those a line writes: of its first operand.
fn written(text: &str, kind: char) -> Vec<std::ops::RangeInclusive<u32>> {
    let first = text.split_once(' ').map_or("", |(_, r)| r);
    named(&first[..first.find(", ").unwrap_or(first.len())], kind)
}

struct Line {
    at: usize,
    words: Vec<u32>,
    name: &'static str,
    text: String,
}

/// An export patched: the registers, its first word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Out {
    from: [u32; 4],
    word: u32,
}

/// Where a program is patched, and with what.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shape {
    /// The mask's sample and the discard's compare: dword and length.
    sample: (usize, usize),
    compare: (usize, usize),
    sample_words: Vec<u32>,
    /// `threshold > value` discards: a source operand, a vector register.
    threshold: u32,
    value: u32,
    /// The sampled value, its place, the texture and the sampler.
    alpha: u32,
    uv: [u32; 2],
    texture: u32,
    sampler: u32,
    /// The attribute with the position in the world.
    position: u32,
    /// The pairs with the tables of the root parameters 1 and 0, and the
    /// constants' byte offsets in them.
    view_table: u32,
    view: u32,
    frame_table: u32,
    frame: u32,
    /// Free scalar registers.
    quad: u32,
    pair: u32,
    single: u32,
    /// The first free vector register.
    vector: u32,
    /// The exports of the albedo and the specular colour.
    exports: [Out; 2],
    /// Where the normal is done, and the export of the smoothness. (None: a wet
    /// film is only the smoother and brighter there.)
    done: Option<Done>,
    smoothness: Option<Out>,
}

/// The place at which the world's normal is whole, ahead of all that is made
/// of it: an instruction every lane comes by.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Done {
    at: usize,
    words: Vec<u32>,
    /// x, y and z.
    normal: [u32; 3],
}

/// Finds it. The title packs a normal by |x| + |y| + |z|, y first; x goes to the
/// lower 12 bits of the number, which is looked up here. Ahead of it the normal
/// is compared within the quad, unless a constant says no.
fn done(lines: &[Line]) -> Option<Done> {
    let regs = |l: &Line| named(&l.text, 'v').into_iter().map(|r| *r.start()).collect::<Vec<_>>();
    let sum = lines.iter().rposition(|l| l.name == "v_add_f32" && l.text.matches("abs(").count() == 2)?;
    let [all, y, x] = regs(&lines[sum])[..] else { return None };
    let last = lines[sum + 1..].iter().take(40).find(|l| l.name == "v_add_f32" && l.text.contains("abs(") && regs(l).get(1..).is_some_and(|r| r.contains(&all)))?;
    let z = regs(last)[1..].iter().copied().find(|r| *r != all)?;
    // What the packed number's lower part is made of: x and not y.
    let pack = sum + lines[sum..].iter().position(|l| l.name == "v_lshl_or_b32" && l.text.contains(", 12, "))?;
    let from = |r: u32| {
        let (mut to_see, mut seen, mut found) = (vec![(r, pack)], Vec::new(), Vec::new());
        while let Some((r, before)) = to_see.pop() {
            match (sum + 1..before).rev().find(|&i| written(&lines[i].text, 'v').iter().any(|w| w.contains(&r))) {
                None => found.push(r),
                Some(i) if seen.contains(&i) => {}
                Some(i) => {
                    seen.push(i);
                    if ["v_cvt_u32", "v_fma", "v_mul", "v_add"].iter().any(|n| lines[i].name.starts_with(n)) {
                        to_see.extend(regs(&lines[i])[1..].iter().map(|r| (*r, i)));
                    }
                }
            }
        }
        [x, y].map(|r| found.contains(&r))
    };
    let packed = regs(&lines[pack]);
    if from(*packed.get(2)?) != [true, false] || from(*packed.get(1)?) != [false, true] {
        return None;
    }
    let normal = [x, y, z];
    // The nine reads within the quad, and the compare ahead of the branch
    // around them.
    let reads: Vec<usize> = lines[..sum].iter().enumerate().filter(|(_, l)| l.name == "ds_swizzle_b32" && normal.contains(&regs(l)[1])).map(|(i, _)| i).collect();
    let at = match reads.len() {
        0 => sum,
        9 => {
            let ahead = &lines[..reads[0]];
            if !ahead.last()?.name.starts_with("s_cbranch_vcc") {
                return None;
            }
            let near = ahead.len().saturating_sub(24);
            near + ahead[near..].iter().rposition(|l| l.name == "v_cmp_le_f32" && l.text.ends_with(", 0"))?
        }
        _ => return None,
    };
    // (Nobody writes it any more from there on.)
    if reads.first().is_some_and(|r| lines[at..r - 1].iter().any(|l| l.name.starts_with("s_cbranch") || l.name == "s_branch")) {
        return None;
    }
    let still = lines[at..=sum].iter().all(|l| !written(&l.text, 'v').iter().any(|w| normal.iter().any(|r| w.contains(r))) || l.name.starts_with("v_cmp"));
    (still && !normal[..2].contains(&z) && x != y).then(|| Done { at: lines[at].at, words: lines[at].words.clone(), normal })
}

/// The dwords free ahead of an export.
const ROOM: usize = 4;

/// `i` and `j` at the pixel's centre, `x` and `y` of the pixel.
const IJ: [u32; 2] = [0, 1];
const PIXEL: [u32; 2] = [2, 3];

/// The row of `TEXCOORD<index>` in the input signature.
fn texcoord_row(c: &Container, index: u32) -> Option<u8> {
    row_in(c.part(FourCC::ISG1)?.data, index)
}

/// The row of `TEXCOORD<index>` in a signature.
fn row_in(d: &[u8], index: u32) -> Option<u8> {
    (0..get32(d, 0)?.min(64) as usize).find_map(|i| {
        let at = 8 + 32 * i;
        let name = d.get(get32(d, at + 4)? as usize..)?;
        (name.starts_with(b"TEXCOORD\0") && get32(d, at + 8)? == index).then_some(get32(d, at + 20)? as u8)
    })
}

fn shape(c: &Container, p: &NativeProgram) -> Result<Shape, &'static str> {
    let StageIo::Ps { inputs, input_addr, patches, .. } = &p.io else { return Err("not a pixel program") };
    if !p.wave64 {
        return Err("a program of 32 lanes");
    }
    // ([`IJ`] and [`PIXEL`]: these inputs are on, none before or between.)
    if input_addr & 0x3FF != 0x302 {
        return Err("other inputs");
    }
    let lines: Vec<Line> = decode(&p.code)
        .map_err(|_| "not decoded")?
        .into_iter()
        .map(|i| Line { at: i.offset / 4, name: i.name().unwrap_or(""), text: i.text(true), words: i.words })
        .collect();
    let sample = lines
        .iter()
        .position(|l| l.name == "image_sample" && l.words[0] >> 8 & 0xF == 8)
        .ok_or("no sample of a mask")?;
    let compare = sample + lines[sample..].iter().position(|l| l.name == "v_cmpx_gt_f32").ok_or("no discard")?;
    if lines[..compare].iter().any(|l| l.name.contains("branch") || l.name == "s_endpgm") {
        return Err("a branch ahead of the discard");
    }
    if lines.get(compare + 1).is_none_or(|l| l.name != "s_andn2_b64") {
        return Err("the first compare discards nothing");
    }
    let s = &lines[sample];
    let word = s.words[1];
    let first = word & 0xFF;
    let uv = match (s.words[0] >> 1 & 3, s.words.get(2)) {
        (0, _) => [first, first + 1],
        (1, Some(more)) => [first, more & 0xFF],
        _ => return Err("a sample of another form"),
    };
    let alpha = word >> 8 & 0xFF;
    // (2D, and its place is still there behind it.)
    if s.words[0] >> 3 & 7 != 1 || uv.contains(&alpha) {
        return Err("a sample of another form");
    }
    let l = &lines[compare];
    // (No literal, no lane tricks: one word.)
    let (threshold, value) = (l.words[0] & 0x1FF, l.words[0] >> 9 & 0xFF);
    if l.words.len() != 1 {
        return Err("a compare of another form");
    }

    // The tables' addresses come in s8 and s9. s9 moves to a pair of its own
    // and becomes the other half of s8's; each half is written once.
    let ahead = &lines[..sample];
    let view_table = ahead
        .iter()
        .find(|l| l.name == "s_mov_b32" && l.words[0] & 0xFF == 9)
        .map(|l| l.words[0] >> 16 & 0x7F)
        .ok_or("the view's table is not found")?;
    let zeroed = |r: u32| ahead.iter().any(|l| l.words[0] == 0xBE80_0300 | r << 16 | ZERO);
    let writes = |lines: &[Line], kind, r: u32| {
        lines.iter().filter(|l| written(&l.text, kind).iter().any(|w| w.contains(&r))).count()
    };
    let once = [view_table, view_table + 1, 9].iter().all(|&r| writes(ahead, 's', r) == 1);
    if !view_table.is_multiple_of(2) || !zeroed(view_table + 1) || !zeroed(9) || !once || writes(ahead, 's', 8) != 0 {
        return Err("the tables are not found");
    }
    // (Our own interpolation needs m0 set, as the mask's place did.)
    if (0..4).any(|r| writes(ahead, 'v', r) != 0) || !ahead.iter().any(|l| l.name.starts_with("v_interp_p1")) {
        return Err("the pixel's place is not kept");
    }
    let place = |slot: u8, user: u8, register: u32| {
        let mut of = p.layout.iter().filter(|r| (r.root, r.slot, r.base_register) == (RootType::Table, slot, register));
        of.next().filter(|r| of.next().is_none() && r.user_data == user).map(|r| r.table_offset_dwords * 4)
    };
    let view = place(1, 9, 0).ok_or("the view's constants are not in the table")?;
    let frame = place(0, 8, FRAME_REGISTER).ok_or("the frame's constants are not in the table")?;

    let attribute = |index: u32| {
        let row = texcoord_row(c, index)?;
        inputs.iter().find(|i| i.row == row && !i.flat && !i.fp16 && !i.pack2).map(|i| u32::from(i.attr))
    };
    if attribute(1) != Some(1) {
        return Err("no normal");
    }
    let position = attribute(4).ok_or("no position in the world")?;

    // Scalar registers no instruction names. The first 32 may hold what comes
    // with the draw.
    let mut used = [false; 106];
    used[..32].fill(true);
    for r in lines.iter().flat_map(|l| named(&l.text, 's')).flatten() {
        if let Some(u) = used.get_mut(r as usize) {
            *u = true;
        }
    }
    let mut take = |n: usize| {
        let at = (0..=106 - n).rev().find(|&at| at.is_multiple_of(n) && !used[at..at + n].contains(&true));
        let at = at.ok_or("too few free registers")?;
        used[at..at + n].fill(true);
        Ok::<_, &'static str>(at as u32)
    };
    let (quad, pair, single) = (take(4)?, take(2)?, take(1)?);
    let vector = u32::from(p.vgprs);
    if vector < 4 || vector + Regs::COUNT > 256 {
        return Err("too few free registers");
    }

    // (The code in the exports' own places is another format's: replaced.)
    let in_a_patch = |at: usize| patches.iter().any(|p| (p.offset as usize..p.offset as usize + p.code.len()).contains(&at));
    let export = |mrt: u8| {
        let p = patches.iter().find(|p| p.mrt == mrt)?;
        let (from, rest) = p.code.split_last()?;
        let (word, nops) = rest.split_last()?;
        let plain = nops == [S_NOP; ROOM] && *word == 0xF800_000F | u32::from(mrt) << 4;
        let from = from.to_le_bytes().map(u32::from);
        // Its first three registers are changed ahead of it: nobody else may
        // read them (or VCC) from there on.
        let behind = || lines.iter().filter(|l| l.at >= p.offset as usize && !in_a_patch(l.at));
        let other = |r: &u32| {
            let exported = |o: &larp_shader::native::ExportPatch| {
                o.mrt != mrt && o.offset > p.offset && o.code.last().is_some_and(|w| w.to_le_bytes().contains(&(*r as u8)))
            };
            patches.iter().any(exported)
                || behind().any(|l| named(&l.text, 'v').iter().any(|n| n.contains(r)))
        };
        let own = from[..3].iter().enumerate().all(|(i, r)| !from[..i].contains(r) && *r != from[3]);
        let vcc = behind().any(|l| l.text.contains("vcc"));
        (plain && own && !vcc && !from[..3].iter().any(other)).then_some(Out { from, word: *word })
    };
    let (Some(albedo), Some(specular)) = (export(0), export(2)) else { return Err("other exports") };
    let done = done(&lines).filter(|d| d.at > l.at);
    let smoothness = export(1).filter(|_| done.is_some());
    Ok(Shape {
        sample: (s.at, s.words.len()),
        compare: (l.at, 1),
        sample_words: s.words.clone(),
        threshold,
        value,
        alpha,
        uv,
        texture: (word >> 16 & 0x1F) * 4,
        sampler: (word >> 21 & 0x1F) * 4,
        position,
        view_table,
        view,
        frame_table: 8,
        frame,
        quad,
        pair,
        single,
        vector,
        exports: [albedo, specular],
        done,
        smoothness,
    })
}

// ---- the code ----------------------------------------------------------

/// Our vector registers. Those named here stay from the mask's sample to the
/// exports.
struct Regs {
    /// 1 for a pixel whose colour is ours, -1 for one of a mask of ours that
    /// keeps the title's, else 0.
    gate: u32,
    /// What the threshold is compared with: 2 stays, -1 goes; 0: the title's
    /// own value counts.
    keep: u32,
    /// The albedo, linear.
    colour: [u32; 3],
    /// The root of the sparkle's specular colour; below everything for a
    /// pixel that is not ours.
    sparkle: u32,
    /// How much of a wet film the pixel has; 0 for one that is not ours.
    wet: u32,
    /// The normal of the mesh itself.
    normal: [u32; 3],
    /// The most smoothness it may have; above everything if that is not ours
    /// to say.
    cap: u32,
    /// The first for use in between.
    rest: u32,
}

impl Regs {
    const COUNT: u32 = 70;

    fn of(s: &Shape) -> Regs {
        let r = s.vector;
        Regs { gate: r, keep: r + 1, colour: [r + 2, r + 3, r + 4], sparkle: r + 5, wet: r + 6, normal: [r + 7, r + 8, r + 9], cap: r + 10, rest: r + 11 }
    }
}

/// The smooth patterns: the steps from pixel to pixel (x, y) and from frame to
/// frame. The first is the sequence that fills a cube the most evenly (R3: the
/// powers of the root of x^4 = x + 1), the best with some holes filled. With
/// more than [`FEW`] filled it is the second, searched for over many walks,
/// covers and sizes among those that keep the cover as well: the few holes of the first move on by a pixel every three
/// frames, and are seen as short upright lines.
const STEPS: [[f32; 3]; 2] = [[0.671_043_6, 0.549_700_5, 0.819_172_5], [0.919_21, 0.318_44, 0.264_77]];
const FEW: f32 = 0.75;

/// Behind the mask's sample.
fn cover(s: &Shape, start: usize) -> Vec<u32> {
    let mut a = Asm(s.sample_words.clone());
    let r = Regs::of(s);
    let mut next = r.rest;
    let mut some = |n: u32| {
        next += n;
        next - n
    };
    let place = some(3);
    let (far, t) = (some(1), some(1));
    let (note, other, cells) = (some(1), some(1), some(1));
    // The value of texel `i` of the last level.
    let texel = |a: &mut Asm, i: usize, to: u32| {
        a.set(place, (i % 4) as f32 / 4.0 + 0.125);
        a.set(place + 1, (i / 4) as f32 / 4.0 + 0.125);
        // image_sample_l dmask:8 dim:2d
        a.0.extend([0xF090_0808, s.sampler / 4 << 21 | s.texture / 4 << 16 | to << 8 | place, 0xBF8C_0000]);
    };
    a.op1(Op1::Mov, r.gate, ZERO);
    a.op1(Op1::Mov, r.keep, ZERO);
    a.set(r.sparkle, f32::NEG_INFINITY);
    a.op1(Op1::Mov, r.wet, ZERO);
    a.set(r.cap, f32::INFINITY);
    a.op1(Op1::Mov, far, ZERO);
    a.op1(Op1::Mov, note, ZERO);
    a.set(place + 2, 15.0);
    for (i, m) in MAGIC.iter().enumerate() {
        texel(&mut a, i, t);
        a.lit(Op2::Add, other, -f32::from(combfix::NOTE) / 255.0, t);
        a.abs(Op2::Max, note, v(other), v(note), false);
        a.lit(Op2::Add, t, -f32::from(*m) / 255.0, t);
        a.abs(Op2::Max, far, v(t), v(far), false);
    }
    a.mov64(s.pair, EXEC);
    // Goes on where `r` is as good as 0: v_cmpx_gt_f32 exec, 0.0015, r
    let mut skips = Vec::new();
    let mut only = |a: &mut Asm, r: u32| {
        a.0.extend([0x7C28_0000 | r << 9 | LITERAL, 0.0015f32.to_bits()]);
        skips.push(a.0.len());
        a.0.push(0);
    };
    a.op2(Op2::Min, t, v(far), note);
    only(&mut a, t);

    // The combfix: its marks are in the third level from the last.
    // image_get_resinfo dmask:8 dim:2d (the levels there are)
    a.op1(Op1::Mov, t, ZERO);
    a.0.extend([0xF038_0808, s.texture / 4 << 16 | other << 8 | t, 0xBF8C_0000]);
    a.op1(Op1::CvtF32U32, other, v(other));
    let mask = s.quad;
    a.cmp(CMP_LT, mask, v(note), v(far));
    // The level of the marks: the combfix's as a number too, for the
    // fishnet one past every level.
    let coarse = note;
    a.lit(Op2::Add, coarse, -3.0, other);
    a.op2(Op2::Add, place + 2, MINUS_ONE, other);
    a.pick(place + 2, v(place + 2), v(coarse), mask);
    a.op1(Op1::CvtU32F32, place + 2, v(place + 2));
    a.set(t, 15.0);
    // Where [`mark::SMOOTH`] is: its level, and by how many bits its places are
    // shifted. (`other` has how many levels there are.)
    let (soft, half) = (some(1), some(1));
    a.op2(Op2::Add, soft, MINUS_TWO, other);
    a.pick(soft, v(soft), v(coarse), mask);
    a.op1(Op1::CvtU32F32, soft, v(soft));
    a.pick(half, ZERO + 1, ZERO, mask);
    a.pick(coarse, v(t), v(coarse), mask);
    a.set(cells, mark::CELLS as f32);
    a.set(other, 2.0 * mark::CELLS as f32);
    a.pick(cells, v(cells), v(other), mask);
    // (The same for later on: 1 on the combfix, else 0.)
    let ours = some(1);
    a.pick(ours, ZERO, ONE, mask);
    // Mark `i`: a texel of the 4x4, or the first of a block of the 16x16.
    // Loaded, not sampled: the samplers' bias (upscaling adds to it) would
    // mix in the next level.
    let scale = other;
    a.pick(scale, ONE, FOUR, mask);
    let load = |a: &mut Asm, i: usize, to: u32| {
        for (k, n) in [i % 4, i / 4].into_iter().enumerate() {
            a.lit(Op2::Mul, place + k as u32, n as f32, scale);
            a.op1(Op1::CvtU32F32, place + k as u32, v(place + k as u32));
        }
        // image_load_mip dmask:8 dim:2d
        a.0.extend([0xF004_0808, s.texture / 4 << 16 | to << 8 | place, 0xBF8C_0000]);
    };
    a.op1(Op1::Mov, far, ZERO);
    for (i, m) in MAGIC.iter().enumerate() {
        load(&mut a, i, t);
        a.lit(Op2::Add, t, -f32::from(*m) / 255.0, t);
        a.abs(Op2::Max, far, v(t), v(far), false);
    }
    only(&mut a, far);
    // (Here, where the lace comes by as well: [`relief`] compares it within the
    // quad.)
    for (i, to) in r.normal.into_iter().enumerate() {
        a.interp(to, 1, i as u32, IJ);
    }

    // The settings, each 0..1.
    let mut settings = [0; mark::COUNT];
    for (i, to) in settings.iter_mut().enumerate() {
        *to = some(1);
        load(&mut a, MAGIC.len() + i, *to);
        a.lit(Op2::Mul, *to, 255.0 / 127.0, *to);
        a.lit(Op2::Add, *to, -128.0 / 127.0, *to);
    }
    // The wet film: on the fishnet the texel behind the settings; the combfix
    // has no toe, there it is the toe's. (128 is not quite 0 after the sum.)
    let film = some(1);
    load(&mut a, MAGIC.len() + mark::COUNT, film);
    a.lit(Op2::Mul, film, 255.0 / 127.0, film);
    a.lit(Op2::Add, film, -128.0 / 127.0, film);
    a.cmp(CMP_LT, mask, ZERO, v(ours));
    a.pick(film, v(film), v(settings[mark::TOE_COVER]), mask);
    a.lit(Op2::Add, t, -0.004, film);
    a.cmp(CMP_LT, mask, ZERO, v(t));
    a.pick(film, ZERO, v(film), mask);
    a.op2(Op2::Mul, t, v(film), ours);
    a.cmp(CMP_LT, mask, ZERO, v(t));
    a.pick(settings[mark::TOE_COVER], v(settings[mark::TOE_COVER]), ZERO, mask);
    // How the holes are filled, and the skin's colour. (Nonsense without
    // [`mark::SMOOTH_BIT`]: then it is not used.)
    let (fill, skin) = (some(1), some(3));
    for (i, to) in [fill, skin, skin + 1, skin + 2].into_iter().enumerate() {
        let (x, y) = right_half(mark::SMOOTH + i);
        for (k, n) in [x, y].into_iter().enumerate() {
            a.op1(Op1::Mov, place + k as u32, ZERO + n as u32);
            a.op2(Op2::Shr, place + k as u32, v(half), place + k as u32);
        }
        a.op1(Op1::Mov, place + 2, v(soft));
        // image_load_mip dmask:8 dim:2d
        a.0.extend([0xF004_0808, s.texture / 4 << 16 | to << 8 | place, 0xBF8C_0000]);
        let steps = if i == 0 { mark::SMOOTH_STEPS } else { mark::SKIN_STEPS };
        a.lit(Op2::Mul, to, 255.0 / steps, to);
        if i == 0 {
            // (All of the holes is 1 and not next to it: not one may be left.)
            a.set(t, 1e-5 - 128.0 / steps);
            a.clamped(Op2::Add, to, v(to), v(t));
        } else {
            a.lit(Op2::Add, to, -128.0 / steps, to);
            a.op2(Op2::Mul, to, v(to), to);
        }
    }
    // From the level of the marks on the mask is none: where the title's
    // sample reached it, the level before it is taken, for the lace too.
    for (i, uv) in s.uv.into_iter().enumerate() {
        a.op1(Op1::Mov, place + i as u32, v(uv));
    }
    // image_get_lod dmask:1 dim:2d
    a.0.extend([0xF180_0108, s.sampler / 4 << 21 | s.texture / 4 << 16 | t << 8 | place, 0xBF8C_0000]);
    let level = some(1);
    a.op2(Op2::Add, level, HALF, t);
    a.op2(Op2::Add, t, ONE, t);
    a.cmp(CMP_GT, mask, v(t), v(coarse));
    a.op2(Op2::Add, place + 2, MINUS_ONE, coarse);
    a.0.extend([0xF090_0808, s.sampler / 4 << 21 | s.texture / 4 << 16 | t << 8 | place, 0xBF8C_0000]);
    a.pick(s.alpha, v(s.alpha), v(t), mask);
    let flags = settings[mark::FLAGS];
    a.lit(Op2::Mul, flags, 127.0, flags);
    a.op2(Op2::Add, flags, HALF, flags);
    a.op1(Op1::CvtU32F32, flags, v(flags));
    // `to` = `one` if bit `bit` of `flags` is set, else 0.
    let bit_of = |a: &mut Asm, to: u32, flags: u32, bit: u32, one: f32| {
        // (Up to 64 it is an inline constant.)
        a.op2(Op2::And, to, ZERO + (1 << bit), flags);
        a.op1(Op1::CvtF32U32, to, v(to));
        a.lit(Op2::Mul, to, one / (1 << bit) as f32, to);
    };
    let flag = |a: &mut Asm, to: u32, bit: u32, one: f32| bit_of(a, to, flags, bit, one);

    // The lace is the title's but for its colour: only what lies before its
    // edge goes on.
    let edge = settings[mark::LACE];
    a.lit(Op2::Mul, edge, 127.0 / 128.0, edge);
    a.lit(Op2::Add, t, -0.004, edge);
    a.cmp(CMP_LT, mask, ZERO, v(t));
    a.pick(edge, TWO, v(edge), mask);
    // The lace's own colour, times how light its thread is there: the green
    // under the mask over its mean (else the title's palette goes by it).
    // Whether it counts is the gate's: past the edge, if the flag is set.
    a.op2(Op2::Min, place + 2, v(place + 2), level);
    // image_sample_l dmask:2 dim:2d
    let light = some(1);
    a.0.extend([0xF090_0208, s.sampler / 4 << 21 | s.texture / 4 << 16 | light << 8 | place, 0xBF8C_0000]);
    a.lit(Op2::Mul, light, 255.0 / f32::from(mark::LACE_GREEN), light);
    let right = |a: &mut Asm, i: usize, to: u32| {
        let (x, y) = right_half(i);
        for (k, n) in [x, y].into_iter().enumerate() {
            a.op1(Op1::Mov, place + k as u32, ZERO + n as u32);
        }
        a.op1(Op1::CvtU32F32, place + 2, v(coarse));
        // image_load_mip dmask:8 dim:2d
        a.0.extend([0xF004_0808, s.texture / 4 << 16 | to << 8 | place, 0xBF8C_0000]);
        a.lit(Op2::Mul, to, 255.0 / 127.0, to);
        a.lit(Op2::Add, to, -128.0 / 127.0, to);
    };
    let (low, part) = (some(1), some(1));
    right(&mut a, mark::LACE_LOW, low);
    a.lit(Op2::Mul, low, 127.0, low);
    a.op2(Op2::Add, low, HALF, low);
    a.op1(Op1::CvtU32F32, low, v(low));
    for (i, c) in r.colour.into_iter().enumerate() {
        right(&mut a, mark::LACE_COLOUR + i, part);
        bit_of(&mut a, c, low, i as u32, 1.0 / 255.0);
        a.lit(Op2::Fmac, c, 254.0 / 255.0, part);
        a.op2(Op2::Mul, c, v(c), c);
        a.clamped(Op2::Mul, c, v(light), v(c));
    }
    // A film on the lace itself: only its gloss is another.
    right(&mut a, mark::LACE_FILM, part);
    a.lit(Op2::Mul, part, FILM_ROOT, part);
    a.cmp(CMP_LT, mask, ZERO, v(film));
    a.pick(r.sparkle, v(r.sparkle), v(part), mask);
    a.op1(Op1::Fract, t, v(s.uv[0]));
    flag(&mut a, r.gate, mark::LACE_BIT, 1.0);
    a.cmp(CMP_GT, mask, v(edge), v(t));
    a.pick(r.gate, v(r.gate), ZERO, mask);
    // (The title's own leg: nothing lies before the edge.)
    flag(&mut a, part, mark::PLAIN_BIT, 1.0);
    a.cmp(CMP_LT, mask, ZERO, v(part));
    a.pick(edge, v(edge), ZERO, mask);
    a.op2(Op2::Add, place + 2, MINUS_ONE, coarse);
    for (i, uv) in s.uv.into_iter().enumerate() {
        a.op1(Op1::Mov, place + i as u32, v(uv));
    }
    // v_cmpx_gt_f32 exec, edge, t
    a.0.push(0x7C28_0000 | t << 9 | v(edge));
    a.op1(Op1::Mov, r.wet, v(film));

    // A sparkle of the combfix is a texel of any level. The title's sample is
    // a mean of many, which takes it below the least that counts as one: so
    // the texel itself is read, of the nearest level before the marks.
    a.op2(Op2::Max, level, ZERO, level);
    a.op1(Op1::Floor, level, v(level));
    a.op2(Op2::Min, level, v(place + 2), level);
    // (The level of the marks has 16 texels a side.)
    let side = scale;
    a.op2(Op2::Sub, side, v(coarse), level);
    a.op2(Op2::Add, side, FOUR, side);
    a.op1(Op1::Exp, side, v(side));
    for (i, uv) in s.uv.into_iter().enumerate() {
        a.op1(Op1::Fract, place + i as u32, v(uv));
        a.op2(Op2::Mul, place + i as u32, v(side), place + i as u32);
        a.op1(Op1::CvtU32F32, place + i as u32, v(place + i as u32));
    }
    a.op1(Op1::CvtU32F32, place + 2, v(level));
    a.0.extend([0xF004_0808, s.texture / 4 << 16 | t << 8 | place, 0xBF8C_0000]);
    a.cmp(CMP_LT, mask, ZERO, v(ours));
    a.pick(s.alpha, v(s.alpha), v(t), mask);
    // Its cells are no finer than that level's texels, or one sparkle would
    // have the phases of many.
    a.op2(Op2::Min, t, v(cells), side);
    a.pick(cells, v(cells), v(t), mask);

    for (i, c) in r.colour.into_iter().enumerate() {
        flag(&mut a, c, i as u32, 1.0 / 255.0);
        a.lit(Op2::Fmac, c, 254.0 / 255.0, settings[mark::COLOUR + i]);
        a.op2(Op2::Mul, c, v(c), c);
    }

    // |N.V|. The ray through the pixel is where the planes of its column and
    // its row of the screen meet: (X - x W) x (Y - y W), of the rows of the
    // view-projection matrix.
    let three = |at: u32| [at, at + 1, at + 2];
    let (normal, at) = (r.normal, three(some(3)));
    for i in 0..3 {
        a.interp(at[i], s.position, i as u32, IJ);
    }
    a.descriptor(s.quad, s.view_table, s.view);
    let (rows, clip) = ([three(some(3)), three(some(3)), three(some(3))], three(some(3)));
    for i in 0..3 {
        for (k, to) in rows[i].into_iter().chain([t]).enumerate() {
            a.constant(to, s.single, s.quad, VIEW_ROWS[i] + 4 * k as u32);
        }
        a.dot(clip[i], rows[i], at);
        a.op2(Op2::Add, clip[i], v(t), clip[i]);
    }
    let (column, line, ray) = (at, three(some(3)), rows[0]);
    for k in 0..3 {
        a.minor(column[k], [rows[0][k], clip[2], rows[2][k], clip[0]]);
        a.minor(line[k], [rows[1][k], clip[2], rows[2][k], clip[1]]);
    }
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        a.minor(ray[k], [column[i], line[j], column[j], line[i]]);
    }
    let [facing, cover, more] = clip;
    a.dot(facing, normal, ray);
    a.dot(cover, normal, normal);
    a.dot(more, ray, ray);
    a.op2(Op2::Mul, cover, v(more), cover);
    a.op1(Op1::Rsq, cover, v(cover));
    a.abs(Op2::Mul, facing, v(facing), v(cover), true);

    // centre + (edge - centre) (1 - |N.V|)^power
    a.op2(Op2::Sub, cover, ONE, facing);
    a.lit(Op2::Max, cover, 1e-6, cover);
    a.op1(Op1::Log, cover, v(cover));
    a.lit(Op2::Mul, t, mark::POWER_MAX, settings[mark::POWER]);
    a.op2(Op2::Mul, cover, v(t), cover);
    a.op1(Op1::Exp, cover, v(cover));
    let (centre, edge) = (settings[mark::CENTRE], settings[mark::EDGE]);
    a.op2(Op2::Sub, edge, v(edge), centre);
    a.op2(Op2::Mul, cover, v(edge), cover);
    a.op2(Op2::Add, cover, v(centre), cover);
    // `to` = how far the mask's value is on the way from `from` to `till`.
    let ramp = |a: &mut Asm, to: u32, from: u8, till: u8| {
        a.lit(Op2::Add, to, -f32::from(from) / 255.0, s.alpha);
        a.set(t, 255.0 / f32::from(till - from));
        a.clamped(Op2::Mul, to, v(to), v(t));
    };
    let share = edge;
    ramp(&mut a, share, mark::BODY, mark::TOE);
    a.op2(Op2::Max, more, v(cover), settings[mark::TOE_COVER]);
    a.op2(Op2::Sub, more, v(more), cover);
    a.op2(Op2::Fmac, cover, v(more), share);

    // The sparkles: each cell of the mask twinkles by the angle on its own.
    let speck = r.sparkle;
    ramp(&mut a, speck, mark::TOE, mark::SPECK);
    a.op2(Op2::Mul, speck, v(settings[mark::GLITTER]), speck);
    a.op2(Op2::Max, cover, v(speck), cover);
    let phase = share;
    a.op1(Op1::Mov, phase, ZERO);
    for (uv, step) in s.uv.into_iter().zip([0.754_877_7, 0.569_840_3]) {
        a.op2(Op2::Mul, t, v(cells), uv);
        a.op1(Op1::Floor, t, v(t));
        a.lit(Op2::Fmac, phase, step, t);
    }
    a.lit(Op2::Fmac, phase, 6.0, facing);
    a.op1(Op1::Fract, phase, v(phase));
    // speck (1 + twinkle ((2 phase - 1)^2 - 1))
    a.op2(Op2::Mul, phase, TWO, phase);
    a.op2(Op2::Add, phase, MINUS_ONE, phase);
    a.op2(Op2::Mul, phase, v(phase), phase);
    a.op2(Op2::Add, phase, MINUS_ONE, phase);
    a.op2(Op2::Mul, phase, v(settings[mark::TWINKLE]), phase);
    a.op2(Op2::Add, phase, ONE, phase);
    a.op2(Op2::Mul, speck, v(phase), speck);
    // (The title exports the specular colour's root.)
    a.op1(Op1::Sqrt, speck, v(speck));

    // The title's noise, which the frame's number moves.
    a.descriptor(s.quad, s.frame_table, s.frame);
    let (frame, noise, y) = (facing, more, share);
    a.constant(frame, s.single, s.quad, FRAME);
    a.op2(Op2::AddU, frame, ZERO + 9, frame);
    // How many noises take turns, less one: the mask says (a power of two).
    let turns = settings[mark::VARIANTS];
    a.lit(Op2::Mul, turns, 127.0, turns);
    a.op2(Op2::Add, turns, HALF, turns);
    a.op1(Op1::CvtU32F32, turns, v(turns));
    // (The constants are read: the four scalars are free for two masks.)
    let smooth = s.quad + 2;
    let [step, own, full] = line;
    a.op2(Op2::And, step, ZERO + u32::from(mark::SMOOTH_BIT), turns);
    a.op1(Op1::CvtF32U32, step, v(step));
    a.cmp(CMP_LT, smooth, ZERO, v(step));
    a.op2(Op2::And, turns, ZERO + 63, turns);
    a.op2(Op2::And, frame, v(turns), frame);
    a.op1(Op1::CvtF32U32, frame, v(frame));
    a.pick(step, v(frame), ZERO, smooth);
    a.op1(Op1::Mov, noise, v(PIXEL[0]));
    a.op1(Op1::Mov, y, v(PIXEL[1]));
    a.lit(Op2::Fmac, noise, 5.588_238, step);
    a.lit(Op2::Fmac, y, 5.588_238, step);
    a.lit(Op2::Mul, noise, 0.067_110_56, noise);
    a.lit(Op2::Fmac, noise, 0.005_837_15, y);
    a.op1(Op1::Fract, noise, v(noise));
    a.lit(Op2::Mul, noise, 52.982_92, noise);
    a.op1(Op1::Fract, noise, v(noise));
    // The smooth pattern: even over the pixels near each other, and at one
    // pixel over the frames, which the title's is not (its eight turns have
    // about five values).
    for (to, [x, y, turn]) in [own, full].into_iter().zip(STEPS) {
        a.lit(Op2::Mul, to, x, PIXEL[0]);
        a.lit(Op2::Fmac, to, y, PIXEL[1]);
        a.lit(Op2::Fmac, to, turn, frame);
        a.op1(Op1::Fract, to, v(to));
    }
    a.lit(Op2::Add, step, -FEW, fill);
    a.cmp(CMP_LT, mask, ZERO, v(step));
    a.pick(own, v(own), v(full), mask);
    a.pick(noise, v(noise), v(own), smooth);
    // Of the holes the share `fill` is cloth now, in a colour with so much skin
    // in it that cloth and holes together are as before: with the share `part`
    // of the old cover in the new one, skin + part (thread - skin), all to the
    // power of `less` (1 / [`super::Smooth::blend`]), as the upscaler blends them.
    let part = own;
    a.op2(Op2::Sub, step, ONE, cover);
    a.op1(Op1::Mov, full, v(cover));
    a.op2(Op2::Fmac, full, v(fill), step);
    a.lit(Op2::Max, part, 1e-6, full);
    a.op1(Op1::Rcp, part, v(part));
    a.op2(Op2::Mul, part, v(cover), part);
    // (The noise is done: its registers are free.)
    let (less, more) = (y, frame);
    let (x, row) = right_half(mark::SMOOTH + 4);
    for (k, n) in [x, row].into_iter().enumerate() {
        a.op1(Op1::Mov, place + k as u32, ZERO + n as u32);
        a.op2(Op2::Shr, place + k as u32, v(half), place + k as u32);
    }
    a.op1(Op1::Mov, place + 2, v(soft));
    a.0.extend([0xF004_0808, s.texture / 4 << 16 | less << 8 | place, 0xBF8C_0000]);
    a.lit(Op2::Mul, less, 255.0 / mark::SMOOTH_STEPS, less);
    a.lit(Op2::Add, less, -128.0 / mark::SMOOTH_STEPS, less);
    // (Without [`mark::SMOOTH_BIT`] it is nonsense, and not used.)
    a.lit(Op2::Max, less, 0.25, less);
    a.op1(Op1::Rcp, more, v(less));
    let power = |a: &mut Asm, to: u32, from: u32, by: u32| {
        a.lit(Op2::Max, to, 1e-6, from);
        a.op1(Op1::Log, to, v(to));
        a.op2(Op2::Mul, to, v(by), to);
        a.op1(Op1::Exp, to, v(to));
    };
    for (i, c) in r.colour.into_iter().enumerate() {
        let skin = skin + i as u32;
        power(&mut a, step, c, less);
        power(&mut a, skin, skin, less);
        a.op2(Op2::Sub, step, v(step), skin);
        a.op2(Op2::Fmac, skin, v(part), step);
        power(&mut a, skin, skin, more);
        a.pick(c, v(c), v(skin), smooth);
    }
    // (The sparkle's root: so much less on so many more pixels.)
    a.op1(Op1::Sqrt, part, v(part));
    a.op2(Op2::Mul, part, v(speck), part);
    a.pick(speck, v(speck), v(part), smooth);
    // The film reflects more than the title's dark cloth does: as a root too.
    a.lit(Op2::Mul, part, FILM_ROOT, film);
    a.op2(Op2::Max, speck, v(part), speck);
    a.pick(cover, v(cover), v(full), smooth);
    a.cmp(CMP_GT, mask, v(cover), v(noise));
    a.pick(r.keep, MINUS_ONE, TWO, mask);

    // The view of the coverage: nothing goes, and it is the colour.
    let debug = noise;
    flag(&mut a, debug, mark::DEBUG_BIT, 1.0);
    a.cmp(CMP_LT, mask, ZERO, v(debug));
    a.pick(r.keep, v(r.keep), TWO, mask);
    for c in r.colour {
        a.pick(c, v(c), v(cover), mask);
    }
    a.pick(speck, v(speck), ZERO, mask);
    // 1, or -1 where the colour stays the title's: the exports ask for more
    // than 0, the discard for other than 0.
    flag(&mut a, r.gate, mark::FOLLOW_BIT, -2.0);
    a.op2(Op2::Add, r.gate, ONE, r.gate);
    // s_cbranch_execz to here
    for skip in skips {
        a.0[skip] = 0xBF88_0000 | (a.0.len() - skip - 1) as u32;
    }
    a.mov64(EXEC, s.pair);
    a.branch(start, s.sample.0 + s.sample.1);
    assert!(some(0) <= s.vector + Regs::COUNT, "more registers than counted");
    a.0
}

/// At the discard.
fn discard(s: &Shape, start: usize) -> Vec<u32> {
    let mut a = Asm::default();
    let r = Regs::of(s);
    a.cmp(CMP_LG, s.pair, ZERO, v(r.keep));
    a.pick(r.rest, v(s.value), v(r.keep), s.pair);
    // v_cmpx_gt_f32 exec, threshold, rest
    a.0.push(0x7C28_0000 | r.rest << 9 | s.threshold);
    a.branch(start, s.compare.0 + s.compare.1);
    a.0
}

/// What a film of 1 reflects head on, as the title exports it: the root of
/// 1 - sqrt(1 - F0), of an F0 of 0.10.
const FILM_ROOT: f32 = 0.226_53;
/// From so much film on there is nothing left of the relief.
const FILM_FLAT: f32 = 0.5;
/// How rough a pixel is at least by how far the normals part within its quad:
/// the square of GGX's alpha for each of (sum of squares).
const FILM_SPREAD: f32 = 0.35;

/// Where the title's normal is done: a wet film's is the mesh's own, and the
/// most smoothness that does not flicker comes of how far it turns from pixel
/// to pixel.
fn relief(s: &Shape, d: &Done, start: usize) -> Vec<u32> {
    let mut a = Asm::default();
    let r = Regs::of(s);
    let [share, len, sum, t] = [r.rest, r.rest + 1, r.rest + 2, r.rest + 3];
    let own = [r.rest + 4, r.rest + 5, r.rest + 6];
    a.mov64(s.pair, EXEC);
    // v_cmpx_lt_f32 exec, 0, wet
    a.0.push(0x7C22_0000 | r.wet << 9 | ZERO);
    a.dot(len, r.normal, r.normal);
    a.lit(Op2::Max, len, 1e-12, len);
    a.op1(Op1::Rsq, len, v(len));
    a.op1(Op1::Mov, sum, ZERO);
    for of in BESIDE {
        for n in r.normal {
            a.apart(t, n, n, of);
            a.op2(Op2::Mul, t, v(len), t);
            a.op2(Op2::Fmac, sum, v(t), t);
        }
    }
    // (A lane beside the garment may hold anything.)
    a.lit(Op2::Min, sum, 0.5, sum);
    a.lit(Op2::Mul, sum, FILM_SPREAD, sum);
    a.op1(Op1::Sqrt, sum, v(sum));
    a.op1(Op1::Sqrt, sum, v(sum));
    a.op2(Op2::Sub, r.cap, ONE, sum);
    // The side the title's is on: it may turn the back's around.
    a.dot(t, d.normal, r.normal);
    a.cmp(CMP_GT, s.quad, ZERO, v(t));
    a.op2(Op2::Sub, t, ZERO, len);
    a.pick(len, v(len), v(t), s.quad);
    a.lit(Op2::Mul, share, 1.0 / FILM_FLAT, r.wet);
    a.op2(Op2::Min, share, ONE, share);
    for (to, (n, own)) in d.normal.into_iter().zip(r.normal.into_iter().zip(own)) {
        a.op2(Op2::Mul, own, v(len), n);
        a.op2(Op2::Sub, own, v(own), to);
        a.op2(Op2::Fmac, to, v(share), own);
    }
    a.dot(len, d.normal, d.normal);
    a.lit(Op2::Max, len, 1e-12, len);
    a.op1(Op1::Rsq, len, v(len));
    for n in d.normal {
        a.op2(Op2::Mul, n, v(len), n);
    }
    a.mov64(EXEC, s.pair);
    a.0.extend(&d.words);
    a.branch(start, d.at + d.words.len());
    a.0
}

/// The export of the smoothness, and the room ahead of it.
fn smoothness(s: &Shape, Out { from, word }: Out) -> Vec<u32> {
    let mut a = Asm::default();
    a.op2(Op2::Min, from[0], v(Regs::of(s).cap), from[0]);
    a.0.resize(ROOM, S_NOP);
    a.0.extend([word, u32::from_le_bytes(from.map(|r| r as u8))]);
    a.0
}

/// The room ahead of an export and the export.
fn export(s: &Shape, which: usize) -> Vec<u32> {
    let mut a = Asm::default();
    let r = Regs::of(s);
    let Out { from, word } = s.exports[which];
    if which == 0 {
        // v_cmp_lt_f32 vcc, 0, gate; v_cndmask_b32 from, from, ours, vcc
        a.0.push(0x7C00_0000 | CMP_LT << 17 | r.gate << 9 | ZERO);
        a.0.extend((0..3).map(|i| 0x0200_0000 | from[i] << 17 | r.colour[i] << 9 | v(from[i])));
    } else {
        for from in &from[..3] {
            a.op2(Op2::Max, *from, v(r.sparkle), *from);
        }
        a.0.push(S_NOP);
    }
    assert_eq!(a.0.len(), ROOM);
    a.0.extend([word, u32::from_le_bytes(from.map(|r| r as u8))]);
    a.0
}

/// The program's code with ours behind it, and the exports' patches.
struct Patched {
    code: Vec<u8>,
    /// Of which target. (None in a mesh program.)
    exports: Vec<(usize, Vec<u32>)>,
    vgprs: u32,
}

fn patch(p: &NativeProgram, s: &Shape) -> Patched {
    let mut words: Vec<u32> = p.code.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
    for (which, (at, len)) in [s.sample, s.compare].into_iter().enumerate() {
        let start = words.len();
        words.extend(if which == 0 { cover(s, start) } else { discard(s, start) });
        words[at..at + len].fill(S_NOP);
        words[at] = branch(at, start);
    }
    if let Some(d) = &s.done {
        let start = words.len();
        words.extend(relief(s, d, start));
        words[d.at..d.at + d.words.len()].fill(S_NOP);
        words[d.at] = branch(d.at, start);
    }
    let mut exports = vec![(0, export(s, 0)), (2, export(s, 1))];
    exports.extend(s.smoothness.map(|out| (1, smoothness(s, out))));
    Patched { code: words.iter().flat_map(|w| w.to_le_bytes()).collect(), exports, vgprs: s.vector + Regs::COUNT }
}

// ---- the container -----------------------------------------------------

fn get32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn get64(b: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?)).ok()
}

fn put(b: &mut [u8], at: usize, bytes: &[u8]) -> Option<()> {
    b.get_mut(at..at + bytes.len())?.copy_from_slice(bytes);
    Some(())
}

/// A zlib stream of stored blocks.
fn stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let last = data.len().div_ceil(0xFFFF);
    for (i, block) in data.chunks(0xFFFF).enumerate() {
        let len = block.len() as u16;
        out.push(u8::from(i + 1 == last));
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend((b << 16 | a).to_be_bytes());
    out
}

// The layout `larp_shader::native` documents, in the unpacked blob.
const FSSM: usize = 0x10;
const PS_RECORD: usize = 0x30;
const MS_RECORD: usize = 0x48;
const RECORD: usize = 0x54;
const NATIVE: u32 = 0x0D;
const XBCH: usize = 0x18;

/// The unpacked blob with the program's record changed, which `slot` leads to.
fn rebuilt(fssm: &[u8], slot: usize, new: &Patched, extra: &[[u8; 20]]) -> Option<Vec<u8>> {
    let mut out = fssm.to_vec();
    let record = FSSM + get64(fssm, FSSM + slot)?;
    let append = |out: &mut Vec<u8>, bytes: &[u8]| {
        out.resize((out.len() - FSSM).next_multiple_of(256) + FSSM, 0);
        let at = out.len() - FSSM;
        out.extend(bytes);
        (at as u64).to_le_bytes()
    };
    let code = append(&mut out, &new.code);
    put(&mut out, record, &code)?;
    put(&mut out, record + 8, &(new.code.len() as u64).to_le_bytes())?;
    if !extra.is_empty() {
        let (at, count) = (FSSM + get64(fssm, record + 0x30)?, get32(fssm, record + 0x3C)?);
        let mut table = fssm.get(at..at + 20 * count as usize)?.to_vec();
        table.extend(extra.as_flattened());
        let table = append(&mut out, &table);
        put(&mut out, record + 0x30, &table)?;
        put(&mut out, record + 0x3C, &(count + extra.len() as u32).to_le_bytes())?;
    }
    let registers = get32(fssm, record + 0x50)? & !0x3FF | new.vgprs;
    put(&mut out, record + 0x50, &registers.to_le_bytes())?;
    for (mrt, patch) in &new.exports {
        // The code for the full 32-bit format of that target.
        let at = record + RECORD + 0x14C + mrt * 404 + 4 + 9 * 40;
        for (i, w) in patch.iter().enumerate() {
            put(&mut out, at + 4 * i, &w.to_le_bytes())?;
        }
    }
    let len = (out.len() - FSSM) as u64;
    put(&mut out, 8, &len.to_le_bytes())?;
    Some(out)
}

/// The container with the program of its part `DXIL` replaced.
fn repacked(bytes: &[u8], c: &Container, slot: usize, new: &Patched, extra: &[[u8; 20]]) -> Option<Vec<u8>> {
    let part = c.part(FourCC::DXIL)?;
    let (at, data) = (part.offset + 8, part.data);
    let entries = get32(data, 0x1C)?.min(64) as usize;
    let entry = (0..entries).map(|i| 0x24 + 12 * i).find(|&e| get32(data, e) == Some(NATIVE))?;
    let blob = data.get(get32(data, entry + 4)? as usize..)?;
    // (`larp_shader::native_programs` read it: the sizes are sound.)
    let (packed, len) = (get64(blob, 8)?, get64(blob, 16)?);
    let mut fssm = vec![0; len];
    let mut state = zlib_rs::Inflate::new(true, 15);
    state.decompress(blob.get(XBCH..XBCH + packed)?, &mut fssm, zlib_rs::InflateFlush::Finish).ok()?;
    let fssm = rebuilt(&fssm, slot, new, extra)?;
    let stream = stored(&fssm);
    let mut blob = blob.get(..XBCH)?.to_vec();
    put(&mut blob, 8, &(stream.len() as u64).to_le_bytes())?;
    put(&mut blob, 16, &(fssm.len() as u64).to_le_bytes())?;
    blob.extend(stream);
    blob.resize(blob.len().next_multiple_of(4), 0);

    // It goes to the part's end; what is behind the part moves.
    let start = data.len().next_multiple_of(4);
    let grown = start + blob.len() - data.len();
    let mut out = bytes.get(..at + data.len())?.to_vec();
    out.resize(at + start, 0);
    out.extend(&blob);
    out.extend(bytes.get(at + data.len()..c.size)?);
    put(&mut out, at + entry + 4, &(start as u32).to_le_bytes())?;
    put(&mut out, at + entry + 8, &(blob.len() as u32).to_le_bytes())?;
    put(&mut out, at - 4, &((data.len() + grown) as u32).to_le_bytes())?;
    put(&mut out, 0x18, &((c.size + grown) as u32).to_le_bytes())?;
    for i in 0..c.parts.len() {
        let offset = get32(bytes, 0x20 + 4 * i)?;
        if offset as usize > part.offset {
            put(&mut out, 0x20 + 4 * i, &(offset + grown as u32).to_le_bytes())?;
        }
    }
    Some(out)
}

/// The container of a ped cut-out pixel program with our code in it.
pub(super) fn patched(container: &[u8]) -> Result<Vec<u8>, &'static str> {
    let c = Container::parse(container).map_err(|_| "not a container")?;
    let part = c.part(FourCC::DXIL).ok_or("no program")?;
    let programs = larp_shader::native_programs(part.data).map_err(|_| "no native program")?;
    let [p] = &programs[..] else { return Err("not one program") };
    if p.stage != HwStage::Ps {
        return Err("not a pixel program");
    }
    let s = shape(&c, p)?;
    // The view's constants become a resource the program reads.
    let place = s.view / 4;
    let listed =
        p.used.iter().any(|u| (u.kind, u.root, u.slot, u.table_offset_dwords) == (ResourceType::Cbv, RootType::Table, 1, place));
    let mut entry = [0u8; 20];
    entry[..2].copy_from_slice(&[2, 3]); // a constant buffer of a table
    entry[4..8].copy_from_slice(&place.to_le_bytes());
    entry[16..19].copy_from_slice(&[4, 9, 1]); // four dwords; s9; root parameter 1
    repacked(container, &c, PS_RECORD, &patch(p, &s), if listed { &[] } else { std::slice::from_ref(&entry) }).ok_or("not of the layout known")
}

pub(super) mod foot;

#[cfg(test)]
mod tests;
