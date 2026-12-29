//! The thigh-highs' foot, leg and top edge a few millimetres nearer to the camera, in the mesh
//! programs that go with the pixel programs of [`super`].
//!
//! The foot's mesh stands in front of the stocking's at the ankle: no mask can
//! hide that. The item has one draw from the camera, into the G-buffer, which
//! writes the depth itself (D32_FLOAT_S8X24, `GREATER_EQUAL`, cleared to 0: a
//! greater depth is nearer; no pass ahead of it, none that asks for an equal
//! depth). So the depth is moved there and nothing else has to follow. The
//! shadows' programs are others and stay.
//!
//! The depth is `near / distance`, so the exact depth of a vertex `d` nearer
//! is its own times `distance / (distance - d)`, and the distance is the clip
//! position's `w`. (With a far plane at `f` the shift is off by `w / f` of
//! itself: under 1% at 10 m.) `x`, `y` and `w` stay: the picture's place, the
//! shading and all that is interpolated are the title's.
//!
//! The skin at the lace bulges in a pose, and comes through at its edge: the
//! band is moved by the same code, by a number that goes by the place around
//! the leg (V) and grows from the hem up (U).
//!
//! The leg between them has a number too: at the ankle it goes over into the
//! foot's, from the hem up into the band's.
//!
//! Ahead of the export of the position our code looks at each vertex that is
//! not right at the camera; for those it reads the marks of the mask the draw's material
//! names. Only the thigh-highs' has [`combfix::NOTE`] and the magic, and with a
//! shift chosen its millimetres ([`mark::FOOT`], [`mark::LEG`], [`mark::BAND`]). For any other
//! vertex the title's own `z` is exported, bit for bit.

use super::*;

/// The leg's V runs on down the leg without wrapping: 0 of the shift up to
/// the first, all of it from the second on. (The thigh has up to 0.938.)
pub(super) const FROM: f32 = 1.0;
pub(super) const TILL: f32 = 1.15;
/// The lace's U runs up the leg: its part of the texture begins at the first,
/// and its hem ends at the second. From there on its shift grows.
pub(super) const LACE: f32 = 0.7235;
pub(super) const HEM: f32 = 0.755;
/// Nearer to the camera than this, in metres, nothing is moved.
pub(super) const NEAREST: f32 = 0.25;

/// The material's buffer in the table of root parameter 0, in dwords; its
/// first word is the mask's place in the heap. Dword 1 of the draw's constants
/// is where in it the material begins.
const MATERIAL: u32 = 688;

/// Where a mesh program is patched, and with what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shape {
    /// The export of the position: its dword, its first word, its registers.
    pub at: usize,
    pub word: u32,
    pub position: [u32; 4],
    /// The registers with U and V; the title may not export U.
    pub u: Option<u32>,
    pub v: u32,
    /// What comes with the draw: the table of root parameter 0, the material's
    /// offset, the heap.
    pub table: u32,
    pub offset: u32,
    pub heap: u32,
    /// Scalar registers the program leaves alone: a copy of those three.
    pub kept: [u32; 3],
    /// For our own use: behind the title's last instruction but its exports
    /// every scalar register is free.
    pub tables: u32,
    pub heaps: u32,
    pub eight: u32,
    pub quad: u32,
    pub pair: u32,
    pub single: u32,
    /// The first free vector register.
    pub vector: u32,
}

/// The title's fill ahead of the code: two instructions of three dwords.
const HEAD: usize = 6;
/// Behind the export of the position the title has no use for it.
const VCC: u32 = 106;
const REGISTERS: u32 = 11;

pub(super) fn shape(c: &Container, p: &NativeProgram) -> Result<Shape, &'static str> {
    let StageIo::Ms(io) = &p.io else { return Err("not a mesh program") };
    if !p.wave64 {
        return Err("a program of 32 lanes");
    }
    let lines: Vec<_> = decode(&p.code).map_err(|_| "not decoded")?.into_iter().collect();
    let text: Vec<String> = lines.iter().map(|i| i.text(true)).collect();
    let nop = |i: usize| lines.get(i).is_some_and(|l| l.name() == Some("v_nop") && l.words.len() == 3);
    if !nop(0) || !nop(1) {
        return Err("no room at its head");
    }

    // The exports: target, the channels, the registers.
    let export = |i: usize| {
        let w = &lines[i].words;
        (lines[i].name() == Some("exp") && w.len() == 2).then(|| (w[0] >> 4 & 0x3F, w[0] & 0xF, w[1].to_le_bytes().map(u32::from)))
    };
    let all = |target: u32| (0..lines.len()).filter_map(move |i| export(i).filter(|e| e.0 == target && e.1 != 0).map(|e| (i, e)));
    let only = |target: u32| {
        let mut of = all(target);
        of.next().filter(|_| of.next().is_none())
    };
    let (at, (_, channels, position)) = only(12).ok_or("not one position")?;
    // (Plain 32-bit values, or it is another form.)
    if channels != 0xF || lines[at].words[0] >> 10 & 1 != 0 {
        return Err("a position of another form");
    }
    let row = texcoord_row_of(c, 0).ok_or("no TEXCOORD0")?;
    let uv = io.outputs.iter().find(|o| o.row == row && o.param & 0x80 == 0).filter(|o| !o.fp16 && !o.pack2).ok_or("V is not exported")?;
    let (param, (_, channels, uv)) = only(32 + u32::from(uv.param)).ok_or("V is not exported")?;
    // From the position on only exports, so nothing of ours is in the way and
    // V is there already.
    let plain = |i: usize| matches!(lines[i].name(), Some("exp" | "s_endpgm" | "s_nop" | "s_waitcnt"));
    if channels & 2 == 0 || param < at || !(at..lines.len()).all(plain) {
        return Err("exports of another form");
    }

    // What comes with the draw, and nothing else in its way.
    let user = |dword: u32| MESH_USER + dword;
    let has = |root: RootType, slot: Option<u8>, dword: u8| {
        p.layout.iter().any(|r| r.root == root && slot.is_none_or(|s| s == r.slot) && r.user_data == dword)
    };
    let table = p.layout.iter().any(|r| (r.root, r.slot, r.table_offset_dwords, r.user_data) == (RootType::Table, 0, MATERIAL, 8));
    let constants = p.layout.iter().any(|r| r.root == RootType::Constants && r.user_data == 13 && r.sgprs == 2);
    if !table || !constants || !has(RootType::ResourceHeap, None, 15) {
        return Err("the material is not found");
    }
    let mut used = [false; 106];
    used[..32].fill(true);
    for r in text.iter().flat_map(|t| named(t, 's')).flatten() {
        if let Some(u) = used.get_mut(r as usize) {
            *u = true;
        }
    }
    // (Most of these programs leave but a few.)
    let mut free = (0..106).rev().filter(|&r| !used[r as usize]);
    let [Some(a), Some(b), Some(c)] = [free.next(), free.next(), free.next()] else { return Err("too few free registers") };
    let kept = [a, b, c];
    let mut next = 32;
    let mut take = |n: u32| {
        let at = (next..106 - n).step_by(4).find(|at| !kept.iter().any(|k| (*at..at + n).contains(k)));
        let at = at.ok_or("too few free registers")?;
        next = at + n.next_multiple_of(4);
        Ok::<_, &'static str>(at)
    };
    let (eight, quad, tables, heaps, pair, single) = (take(8)?, take(4)?, take(2)?, take(2)?, take(2)?, take(1)?);
    let vector = u32::from(p.vgprs);
    if vector + REGISTERS > 256 {
        return Err("too few free registers");
    }
    Ok(Shape {
        at: lines[at].offset / 4,
        word: lines[at].words[0],
        position,
        u: (channels & 1 != 0).then_some(uv[0]),
        v: uv[1],
        table: user(8),
        offset: user(14),
        heap: user(15),
        kept,
        tables,
        heaps,
        eight,
        quad,
        pair,
        single,
        vector,
    })
}

/// The first register of a mesh program that comes with the draw.
const MESH_USER: u32 = 8;

/// The row of `TEXCOORD<index>` in the output signature.
fn texcoord_row_of(c: &Container, index: u32) -> Option<u8> {
    row_in(c.part(FourCC::OSG1)?.data, index)
}

fn s_mov(dst: u32, src: u32) -> u32 {
    0xBE80_0300 | dst << 16 | src
}

/// In place of the title's fill at the head: what comes with the draw is kept,
/// as the title's code writes over it.
pub(super) fn head(s: &Shape) -> [u32; HEAD] {
    [s_mov(s.kept[0], s.table), s_mov(s.kept[1], s.heap), s_mov(s.kept[2], s.offset), S_NOP, S_NOP, S_NOP]
}

/// In place of the export of the position; it starts at dword `start`.
pub(super) fn lift(s: &Shape, start: usize) -> Vec<u32> {
    let mut a = Asm::default();
    let r = |i: u32| s.vector + i;
    let (z, t, last, far, share) = (r(0), r(1), r(2), r(3), r(4));
    let place = r(5); // three, and what is loaded
    let got = r(8);
    let (end, moved) = (r(9), r(10));
    let [_, _, own, w] = s.position;
    a.op1(Op1::Mov, z, v(own));
    a.mov64(s.pair, EXEC);
    let mut skips = Vec::new();
    // Goes on where `src0 > src1` (a register).
    let mut only = |a: &mut Asm, src0: u32, src1: u32| {
        a.0.push(0x7C28_0000 | src1 << 9 | src0);
        skips.push(a.0.len());
        a.0.push(0);
    };
    a.set(t, NEAREST);
    only(&mut a, v(w), t);

    // The mask of the draw's material.
    a.0.extend([s_mov(s.tables, s.kept[0]), s_mov(s.tables + 1, ZERO), s_mov(s.heaps, s.kept[1]), s_mov(s.heaps + 1, ZERO)]);
    a.descriptor(s.quad, s.tables, MATERIAL * 4);
    a.0.extend([0xF420_0000 | s.single << 6 | s.quad >> 1, s.kept[2] << 25, 0xBF8C_0000]);
    // s_lshl_b32 single, single, 5; s_load_dwordx8 eight, heaps, single
    a.0.push(0x8F00_0000 | s.single << 16 | (ZERO + 5) << 8 | s.single);
    a.0.extend([0xF40C_0000 | s.eight << 6 | s.heaps >> 1, s.single << 25, 0xBF8C_0000]);
    // image_get_resinfo dmask:8 dim:2d (the levels there are)
    a.op1(Op1::Mov, t, ZERO);
    a.0.extend([0xF038_0808, s.eight / 4 << 16 | last << 8 | t, 0xBF8C_0000]);
    a.op1(Op1::CvtF32U32, last, v(last));
    // `got` = the alpha of a texel of the level `back` before the last but one.
    let load = |a: &mut Asm, x: u32, y: u32, back: f32| {
        a.lit(Op2::Add, place + 2, -1.0 - back, last);
        a.op1(Op1::CvtU32F32, place + 2, v(place + 2));
        a.op1(Op1::Mov, place, ZERO + x);
        a.op1(Op1::Mov, place + 1, ZERO + y);
        // image_load_mip dmask:8 dim:2d
        a.0.extend([0xF004_0808, s.eight / 4 << 16 | got << 8 | place, 0xBF8C_0000]);
    };
    // The note in the last level, the magic in the third from the last.
    a.op1(Op1::Mov, far, ZERO);
    let marks = [(0, 0.0, combfix::NOTE)].into_iter().chain(MAGIC.iter().enumerate().map(|(i, m)| (4 * i as u32, 2.0, *m)));
    for (x, back, m) in marks {
        load(&mut a, x, 0, back);
        a.lit(Op2::Add, got, -f32::from(m) / 255.0, got);
        a.abs(Op2::Max, far, v(got), v(far), false);
        if m == combfix::NOTE {
            // (Another garment is through with this one look.)
            a.set(t, 0.0015);
            only(&mut a, v(t), far);
        }
    }
    a.set(t, 0.0015);
    only(&mut a, v(t), far);

    // `got` = what block `i` has in its left or right half, less 128.
    let of_block = |a: &mut Asm, i: usize, right: u32| {
        load(a, i as u32 % 4 * 4 + 2 * right, i as u32 / 4 * 4, 2.0);
        a.lit(Op2::Mul, got, 255.0, got);
        a.lit(Op2::Add, got, -128.0, got);
    };
    // `got` = a shift in steps; anything else there is none, so 0.
    let steps = |a: &mut Asm| {
        a.set(t, f32::from(mark::FOOT_MOST) + 0.5);
        a.cmp(CMP_LT, VCC, v(got), v(t));
        a.pick(got, ZERO, v(got), VCC);
        a.op1(Op1::Mov, t, HALF);
        a.cmp(CMP_GT, VCC, v(got), v(t));
        a.pick(got, ZERO, v(got), VCC);
    };
    of_block(&mut a, MAGIC.len() + mark::FOOT, 1);
    steps(&mut a);
    a.op2(Op2::Add, share, MINUS_ONE, s.v);
    a.set(t, 1.0 / (TILL - FROM));
    a.clamped(Op2::Mul, share, v(share), v(t));
    a.op2(Op2::Mul, moved, v(got), share);
    // Above the ankle the leg's, which goes over into the foot's.
    of_block(&mut a, mark::LEG, 1);
    a.set(t, 1.0);
    a.op2(Op2::Sub, t, v(t), share);
    a.op2(Op2::Fmac, moved, v(got), t);
    if let Some(u) = s.u {
        // (The lace's V goes past 1 too.)
        a.set(t, LACE);
        a.cmp(CMP_GT, VCC, v(u), v(t));
        a.pick(moved, v(moved), v(got), VCC);
        // From the hem to the column the mask names.
        of_block(&mut a, mark::BAND, 0);
        a.lit(Op2::Mul, t, 1.0 / 512.0, got);
        a.lit(Op2::Add, t, mark::FULL_FROM as f32 / 512.0 - HEM, t);
        a.op1(Op1::Rcp, t, v(t));
        a.lit(Op2::Add, end, -HEM, u);
        a.clamped(Op2::Mul, end, v(end), v(t));
        // The place around the leg: a texel of the level before the last.
        of_block(&mut a, mark::BAND, 1);
        a.lit(Op2::Add, t, LACE_REST, got);
        a.op1(Op1::Rcp, t, v(t));
        a.lit(Op2::Add, far, -LACE_V, s.v);
        a.op2(Op2::Mul, far, v(far), t);
        a.op1(Op1::Fract, far, v(far));
        a.lit(Op2::Mul, far, PLACES as f32, far);
        a.op1(Op1::CvtU32F32, far, v(far));
        // (Four blocks of 16: bits 0, 1 and 4 across, 2, 3 and 5 down.)
        for (k, low, high) in [(0, 0, 2), (1, 2, 3)] {
            a.op2(Op2::Shr, place + k, ZERO + low, far);
            a.op2(Op2::And, place + k, ZERO + 3, place + k);
            a.op2(Op2::Shr, t, ZERO + high, far);
            a.op2(Op2::And, t, ZERO + 4, t);
            a.op2(Op2::AddU, place + k, v(place + k), t);
        }
        a.lit(Op2::Add, place + 2, -2.0, last);
        a.op1(Op1::CvtU32F32, place + 2, v(place + 2));
        a.0.extend([0xF004_0808, s.eight / 4 << 16 | got << 8 | place, 0xBF8C_0000]);
        a.lit(Op2::Mul, got, 255.0, got);
        a.lit(Op2::Add, got, -128.0, got);
        // From the leg's at the hem to its own.
        a.op2(Op2::Sub, got, v(got), moved);
        a.op2(Op2::Fmac, moved, v(got), end);
    }
    of_block(&mut a, mark::SCALE, 1);
    a.op2(Op2::Mul, moved, v(got), moved);
    a.op1(Op1::Mov, t, ZERO);
    only(&mut a, v(moved), t);

    // z + z d / (w - d)
    a.lit(Op2::Mul, share, mark::FOOT_STEP / 1000.0, moved);
    a.op2(Op2::Sub, t, v(w), share);
    a.op1(Op1::Rcp, t, v(t));
    a.op2(Op2::Mul, share, v(z), share);
    a.op2(Op2::Fmac, z, v(share), t);
    // s_cbranch_execz to here
    for skip in skips {
        a.0[skip] = 0xBF88_0000 | (a.0.len() - skip - 1) as u32;
    }
    a.mov64(EXEC, s.pair);
    let [x, y, _, w] = s.position;
    a.0.extend([s.word, u32::from_le_bytes([x, y, z, w].map(|r| r as u8))]);
    a.branch(start, s.at + 2);
    a.0
}

/// The container of a mesh program with our code in it.
pub(in super::super) fn patched(container: &[u8]) -> Result<Vec<u8>, &'static str> {
    let c = Container::parse(container).map_err(|_| "not a container")?;
    let part = c.part(FourCC::DXIL).ok_or("no program")?;
    let programs = larp_shader::native_programs(part.data).map_err(|_| "no native program")?;
    let [p] = &programs[..] else { return Err("not one program") };
    if p.stage != HwStage::Ms {
        return Err("not a mesh program");
    }
    let s = shape(&c, p)?;
    let mut words: Vec<u32> = p.code.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
    words[..HEAD].copy_from_slice(&head(&s));
    let start = words.len();
    words.extend(lift(&s, start));
    words[s.at] = branch(s.at, start);
    words[s.at + 1] = S_NOP;
    let new = Patched { code: words.iter().flat_map(|w| w.to_le_bytes()).collect(), exports: Vec::new(), vgprs: s.vector + REGISTERS };

    // The material and the draw's constants become resources the program
    // reads, written as the title does in the programs that read them.
    let mut extra = Vec::new();
    let constants = p.layout.iter().find(|r| r.root == RootType::Constants).ok_or("the material is not found")?;
    if !p.used.iter().any(|u| (u.kind, u.root) == (ResourceType::Cbv, RootType::Constants)) {
        let mut entry = [0u8; 20];
        entry[..2].copy_from_slice(&[2, 0]);
        entry[8..12].copy_from_slice(&constants.base_register.to_le_bytes());
        entry[16..19].copy_from_slice(&[4, constants.user_data, constants.slot]);
        extra.push(entry);
    }
    let of = |r: &&larp_shader::native::RootParam| (r.root, r.slot, r.table_offset_dwords) == (RootType::Table, 0, MATERIAL);
    let register = p.layout.iter().find(of).ok_or("the material is not found")?.base_register;
    let listed = p.used.iter().any(|u| (u.kind, u.root, u.slot, u.table_offset_dwords) == (ResourceType::Srv, RootType::Table, 0, MATERIAL));
    let mut entry = [0u8; 20];
    entry[..2].copy_from_slice(&[0, 3]); // a buffer to read, of a table
    entry[4..8].copy_from_slice(&MATERIAL.to_le_bytes());
    entry[8..12].copy_from_slice(&register.to_le_bytes());
    entry[12..16].copy_from_slice(&1u32.to_le_bytes());
    entry[16..19].copy_from_slice(&[4, 8, 0]); // four dwords; user data 8; root parameter 0
    if !listed {
        extra.push(entry);
    }
    repacked(container, &c, MS_RECORD, &new, &extra).ok_or("not of the layout known")
}
