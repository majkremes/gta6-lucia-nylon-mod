//! The page's picture.

use super::canvas::{Canvas, Colour, Face, Rect, black, rgb, style, white};
use super::page::*;
use super::{Menu, View};

/// As [`draw`], a thread for each of `parts`.
pub fn draw_in_parts(parts: &mut [Canvas], menu: &Menu, view: &View, scale: f32, glass: bool) -> Page {
    std::thread::scope(|s| {
        let threads: Vec<_> = parts.iter_mut().map(|c| s.spawn(move || draw(c, menu, view, scale, glass))).collect();
        threads.into_iter().filter_map(|t| t.join().ok()).last().expect("a thread that draws")
    })
}

/// Draws the panel at `scale` pixels to a unit. `glass`: the blurred game is
/// behind it; else it is more solid.
pub fn draw(canvas: &mut Canvas, menu: &Menu, view: &View, scale: f32, glass: bool) -> Page {
    let p = page(menu, view);
    canvas.start(WIDTH, p.height, scale);
    let whole = Rect::new(0.0, 0.0, WIDTH, p.height);
    let Colour(r, g, b, _) = rgb(0x0d141c);
    canvas.fill(whole, RADIUS, Colour(r, g, b, if glass { 0.72 } else { 0.93 }));
    top_light(canvas);
    canvas.border(whole, RADIUS, 1.0, white(0.28));
    for item in &p.items {
        paint(canvas, menu, item, p.height);
    }
    p
}

/// The light on the upper edge: `inset 0 1px 0`.
fn top_light(canvas: &mut Canvas) {
    let one = (1.0 / canvas.scale).max(1.0);
    canvas.fill_by(Rect::new(RADIUS * 0.6, 1.0, WIDTH - RADIUS * 1.2, one), 0.0, |x, _| {
        let near = (x.min(1.0 - x) * 24.0).min(1.0);
        white(0.25 * near)
    });
}

fn paint(c: &mut Canvas, menu: &Menu, item: &Item, height: f32) {
    c.alpha = 1.0;
    match item {
        Item::Card(r) => {
            c.fill(*r, 18.0, white(0.07));
            c.border(*r, 18.0, 1.0, faint());
        }
        Item::Field(r) if r.h > 50.0 => c.fill(*r, 16.0, black(0.32)),
        Item::Field(r) => {
            c.fill(*r, 12.0, black(0.25));
            c.border(*r, 12.0, 1.0, faint());
        }
        Item::Text { text, x, y, side, style, colour, dim } => {
            c.alpha = if *dim { DIM } else { 1.0 };
            let w = style.width(text);
            let x = match side {
                Side::Left => *x,
                Side::Middle => x - w / 2.0,
                Side::Right => x - w,
            };
            c.text(text, x, *y, *style, *colour);
        }
        Item::Dot { x, y, colour } => spot(c, *x, *y, *colour),
        Item::Veil => c.fill(Rect::new(0.0, 0.0, WIDTH, height), RADIUS, Colour(0.03, 0.05, 0.07, 0.62)),
        Item::Dialog(r) => {
            c.shadow(*r, 18.0, 10.0, 40.0, black(0.5));
            c.fill(*r, 18.0, Colour(0.106, 0.145, 0.184, 1.0));
            c.border(*r, 18.0, 1.0, white(0.22));
        }
        Item::Widget(w) => widget(c, menu, w),
    }
    c.alpha = 1.0;
}

/// A preset's dot.
fn spot(c: &mut Canvas, x: f32, y: f32, colour: Colour) {
    let r = Rect::new(x - 8.0, y - 8.0, 16.0, 16.0);
    c.fill(r, 8.0, colour);
    c.border(r, 8.0, 1.0, white(0.55));
}

fn middle(c: &mut Canvas, r: Rect, text: &str, st: super::canvas::Style, colour: Colour) {
    let (x, y) = r.centre();
    let text = st.fitted(text, r.w - 8.0);
    c.text(&text, x - st.width(&text) / 2.0, y, st, colour);
}

fn widget(c: &mut Canvas, menu: &Menu, w: &Widget) {
    let r = w.rect;
    c.alpha = if w.enabled { 1.0 } else { DIM };
    let over = w.enabled && menu.hover == Some(w.id);
    let down = over && menu.held == Some(w.id);
    // The state lies over the background and under the words.
    let state = |c: &mut Canvas, radius: f32, on_light: bool| {
        if down {
            c.fill(r, radius, black(if on_light { 0.16 } else { 0.22 }));
        } else if over {
            c.fill(r, radius, if on_light { white(0.5) } else { white(0.08) });
        }
    };
    let mut round = 12.0;
    match &w.kind {
        Kind::Close => {
            c.fill(r, round, white(0.08));
            state(c, round, false);
            c.border(r, round, 1.0, white(0.2));
            let (x, y) = (r.x + 12.0, r.y + 12.0);
            c.line(&[(x + 3.0, y + 3.0), (x + 13.0, y + 13.0)], 2.0, TEXT);
            c.line(&[(x + 13.0, y + 3.0), (x + 3.0, y + 13.0)], 2.0, TEXT);
        }
        Kind::Tab { on } => {
            if *on {
                c.fill(r, round, TEXT);
            }
            state(c, round, *on);
            middle(c, r, &w.text, HEAD, if *on { DARK } else { rgb(0xdbe3ea) });
        }
        Kind::Stop { on } => {
            round = 9.0;
            if *on {
                c.fill(r, round, TEXT);
            }
            state(c, round, *on);
            middle(c, r, &w.text, style(Face::SemiBold, 13.5), if *on { DARK } else { rgb(0xdbe3ea) });
        }
        Kind::Preset { dot, on } => {
            c.fill(r, round, if *on { white(0.2) } else { black(0.25) });
            state(c, round, false);
            c.border(r, round, if *on { 2.0 } else { 1.0 }, if *on { ACCENT } else { faint() });
            let mid = r.centre().1;
            spot(c, r.x + 20.0, mid, *dot);
            let st = style(Face::Medium, 13.5);
            c.text(&st.fitted(&w.text, r.w - 37.0 - 8.0), r.x + 37.0, mid, st, TEXT);
        }
        Kind::Slide { at, says, end, big } => {
            let head = if *big { HEAD } else { NAME };
            let t = track(w);
            let mid = r.y + if *big { 9.5 } else { LINES[0] / 2.0 };
            c.text(&w.text, r.x, mid, head, TEXT);
            c.text(says, r.right() - FIGURES.width(says), mid, FIGURES, TEXT);
            slider(c, t, *at, w.enabled, menu.held == Some(w.id), over);
            let mid = r.bottom() - LINES[1] / 2.0;
            c.text(end[0], r.x, mid, SMALL, SOFT);
            c.text(end[1], r.right() - SMALL.width(end[1]), mid, SMALL, SOFT);
        }
        Kind::Line { at, says, end } => {
            c.fill(r, round, black(0.25));
            c.border(r, round, 1.0, faint());
            let mid = r.centre().1;
            c.text(&w.text, r.x + 15.0, mid, NAME, TEXT);
            let t = track(w);
            if let Some([low, high]) = end {
                c.text(low, t.x - 8.0 - SMALL.width(low), mid, SMALL, SOFT);
                c.text(high, t.right() + 8.0, mid, SMALL, SOFT);
            }
            slider(c, t, *at, w.enabled, menu.held == Some(w.id), over);
            c.text(says, r.right() - 14.0 - FIGURES.width(says), mid, FIGURES, TEXT);
        }
        Kind::Swatch { colour, on } => {
            c.fill(r, round, colour.unwrap_or(black(0.25)));
            state(c, round, false);
            c.border(r, round, 1.0, white(0.4));
            if colour.is_none() {
                middle(c, Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h), &w.text, style(Face::Medium, 13.0), TEXT);
            }
            if *on {
                c.ring(r, round, 0.01, 2.0, DARK);
                c.ring(r, round, 2.0, 2.0, ACCENT);
            }
        }
        Kind::Custom { colour } => {
            c.fill(r, round, black(0.25));
            state(c, round, false);
            c.border(r, round, 1.0, white(0.2));
            let chip = Rect::new(r.x + 9.0, r.y + 8.0, 28.0, 28.0);
            c.fill(chip, 8.0, *colour);
            c.border(chip, 8.0, 1.0, white(0.5));
            c.text(&w.text, chip.right() + 10.0, r.centre().1, NAME, TEXT);
        }
        Kind::Arrow { left } => {
            round = 11.0;
            state(c, round, false);
            let (x, y) = (r.x + 15.0, r.y + 14.0);
            let (tip, back) = if *left { (4.0, 9.0) } else { (10.0, 5.0) };
            c.line(&[(x + back, y + 2.0), (x + tip, y + 7.0), (x + back, y + 12.0)], 2.0, TEXT);
        }
        Kind::Switch { on } => {
            c.fill(r, round, black(0.25));
            state(c, round, false);
            c.border(r, round, 1.0, faint());
            let mid = r.centre().1;
            c.text(&w.text, r.x + 15.0, mid, NAME, TEXT);
            let t = Rect::new(r.right() - 13.0 - 44.0, mid - 13.0, 44.0, 26.0);
            c.fill(t, 13.0, if *on { ACCENT } else { white(0.28) });
            c.fill(Rect::new(if *on { t.right() - 23.0 } else { t.x + 3.0 }, t.y + 3.0, 20.0, 20.0), 10.0, rgb(0xffffff));
        }
        Kind::Button { tone } => {
            round = 14.0;
            let (back, text) = match tone {
                Tone::Plain => (white(0.06), TEXT),
                Tone::Strong => (white(0.14), TEXT),
                Tone::Light => (TEXT, DARK),
                Tone::Danger => (rgb(0xc8434d), TEXT),
            };
            c.fill(r, round, back);
            state(c, round, *tone == Tone::Light);
            if matches!(tone, Tone::Plain | Tone::Strong) {
                c.border(r, round, 1.0, white(0.2));
            }
            middle(c, r, &w.text, if *tone == Tone::Plain { NAME } else { style(Face::SemiBold, 14.0) }, text);
        }
        Kind::Small { on } => {
            round = 9.0;
            c.fill(r, round, if *on { white(0.2) } else { white(0.08) });
            state(c, round, false);
            c.border(r, round, if *on { 2.0 } else { 1.0 }, if *on { ACCENT } else { white(0.2) });
            middle(c, r, &w.text, style(Face::Medium, 13.0), TEXT);
        }
        Kind::Shades { hue, at } => {
            c.fill_by(r, 10.0, |x, y| super::values::from_hsv([*hue, x, 1.0 - y]).into());
            c.border(r, 10.0, 1.0, white(0.3));
            knob(c, r.x + at[0] * r.w, r.y + at[1] * r.h, super::values::from_hsv([*hue, at[0], 1.0 - at[1]]).into());
        }
        Kind::Hue { at } => {
            round = 10.0;
            c.fill_by(Rect::new(r.x, r.y + 4.0, r.w, 12.0), 6.0, |x, _| super::values::from_hsv([x, 1.0, 1.0]).into());
            knob(c, r.x + 10.0 + at * (r.w - 20.0), r.centre().1, super::values::from_hsv([*at, 1.0, 1.0]).into());
        }
        Kind::Field { bad } => {
            c.fill(r, round, black(0.35));
            state(c, round, false);
            let on = menu.focus == Some(w.id);
            let edge = if *bad { rgb(0xf2b45c) } else if on { ACCENT } else { white(0.2) };
            c.border(r, round, if on || *bad { 2.0 } else { 1.0 }, edge);
            let mid = r.centre().1;
            // (Of a long text the end shows, where one types.)
            let mut text = w.text.as_str();
            while NAME.width(text) > r.w - 32.0 {
                text = &text[text.chars().next().map_or(0, char::len_utf8)..];
            }
            let end = c.text(text, r.x + 14.0, mid, NAME, TEXT);
            if on {
                c.fill(Rect::new(end + 1.0, mid - 9.0, 1.5, 18.0), 0.0, TEXT);
            }
        }
        Kind::Bar { rows, first, shown } => {
            round = 4.0;
            let t = Rect::new(r.x + 2.0, r.y, 4.0, r.h);
            c.fill(t, 2.0, white(0.12));
            let (part, from) = (*shown as f32 / *rows as f32, *first as f32 / *rows as f32);
            c.fill(Rect::new(t.x, t.y + from * t.h, t.w, part * t.h), 2.0, white(if over { 0.75 } else { 0.5 }));
        }
    }
    if menu.keys && menu.focus == Some(w.id) && !matches!(w.kind, Kind::Field { .. }) {
        let r = if matches!(w.kind, Kind::Slide { .. } | Kind::Line { .. }) { track(w) } else { r };
        c.ring(r, round + 2.0, 2.0, 2.0, rgb(0xffffff));
    }
}

/// A slider's track and knob, at `part` of it.
fn slider(c: &mut Canvas, t: Rect, part: f32, enabled: bool, held: bool, over: bool) {
    let line = Rect::new(t.x, t.y + 7.0, t.w, 6.0);
    c.fill(line, 3.0, white(0.24));
    if part > 0.0 {
        let to = t.w * part;
        c.fill_by(line, 3.0, |x, _| if x * line.w <= to { ACCENT } else { white(0.0) });
    }
    let knob = Rect::new(t.x + (t.w - 20.0) * part, t.y, 20.0, 20.0);
    if enabled {
        c.shadow(knob, 10.0, 2.0, 8.0, black(0.45));
    }
    c.fill(knob, 10.0, rgb(0xffffff));
    if held && enabled {
        c.ring(knob, 10.0, 1.0, 3.0, Colour(ACCENT.0, ACCENT.1, ACCENT.2, 0.55));
    } else if over {
        c.ring(knob, 10.0, 1.0, 2.0, white(0.35));
    }
}

/// The picker's handle.
fn knob(c: &mut Canvas, x: f32, y: f32, colour: Colour) {
    let r = Rect::new(x - 10.0, y - 10.0, 20.0, 20.0);
    c.shadow(r, 10.0, 2.0, 8.0, black(0.45));
    c.fill(r, 10.0, rgb(0xffffff));
    c.fill(r.inset(3.0), 7.0, colour);
}
