//! The backgrounds of the island and of cards, and nothing else. Views never paint their own: on the lock screen a card is
//! real glass (glass.rs) when the pen has some, and blurred wallpaper when it has none. The island is black;
//! an open page of it turns to clear glass towards the bottom: the window is see-through there, and Windows blurs what is behind it (blur.rs). Nothing is captured.
use crate::gfx::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Island, Card, Chip, /// the "…" menu, a round button on the artwork page, the password box
    Menu, Round, Field }
pub fn paint(p: &Pen, q: R, rad: f32, kind: Kind, a: f32) {
    let glass = if matches!(kind, Kind::Island | Kind::Chip) { None } else { p.glass };
    let thin = 1.0 - glass.map_or(0.0, |s| s.a);
    if thin > 0.0 { let a = a * thin; if let (Kind::Card, Some((b, s))) = (kind, &*p.frost.borrow()) { p.layer(q, rad, a, || { p.image(b, *s, 0.0, 1.0); p.rr(q, 0.0, BLACK.a(0.35)); }); } else { p.rr(q, rad, match kind { Kind::Island | Kind::Card => BLACK.a(a), Kind::Chip => C::rgb(0x1C1C1E).a(a), Kind::Menu => C(0.11, 0.11, 0.12, 0.94 * a), Kind::Round | Kind::Field => WHITE.a(0.18 * a) }); } }
    if let Some(s) = glass { p.pane(s, q, rad, a, (kind == Kind::Card).then_some((1, crate::glass::MELT))); if matches!(kind, Kind::Menu | Kind::Field) { p.rr(q, rad, BLACK.a((s.veil + if kind == Kind::Menu { 0.4 } else { 0.0 }) * s.a * a)); } }
}
/// how black a page is from its top to its bottom
pub fn shade(a: f32, low: f32, bend: bool) -> [(f32, C); 4] {
    let hold = if bend { (0.4 + 2.1 * (low - 0.05)).clamp(low, 1.0) } else { low + (1.0 - low) * 0.5 };
    [(0.0, BLACK.a(a)), (if bend { 0.42 } else { 0.5 }, BLACK.a(a)), (if bend { 0.8 } else { 0.78 }, BLACK.a(a * hold)), (1.0, BLACK.a(a * low))]
}
/// the island: black on top, `low` of the black left at the bottom. `bar`: the tab bar below it, how far it has dripped out, and how soft the two still are
pub fn island(p: &Pen, q: R, rad: f32, a: f32, low: f32, bend: bool, bar: Option<(R, R, f32)>) {
    let stops = shade(a, low, bend);
    // over the bent desktop: dark as far as the words go, then quickly clear in the strip below them, where the edge bends. A bright desktop keeps more black behind the words
    let body = |p: &Pen, c: &[(f32, C)]| if low >= 1.0 { p.rr(q, rad, c[0].1) } else { p.grad(q, rad, c, false) };
    match bar {
        None => body(p, &stops),
        Some((b, _, soft)) if soft <= 0.3 => { body(p, &stops); p.rr(b, b.h / 2.0, stops[3].1); }
        Some((b, neck, soft)) => { let all = r(q.x.min(b.x) - soft * 3.0, q.y, q.w.max(b.w) + soft * 6.0, (b.y + b.h).max(q.y + q.h) - q.y + soft * 3.0);
            // the top is cut straight, so the blur does not round the screen edge off
            p.clip(all, || p.goo(soft, |p| { p.rr(q, rad, BLACK); p.rr(b, b.h / 2.0, BLACK); if neck.w > 0.0 { p.rr(neck, 0.0, BLACK); } }, |p| p.grad_over(all, 0.0, q, &stops))); }
    }
    let rim = (1.0 - low) * a; if rim > 0.01 { p.stroke_grad(q.inset(0.5), (rad - 0.5).max(0.0), &[(0.0, WHITE.a(0.0)), (0.5, WHITE.a(0.0)), (1.0, WHITE.a(0.2 * rim))], 1.0); }
}
/// a part of the "…" menu while it pours out of its button; parts nearer than `near` points flow together. `dim` 0: as clear as the button
pub fn blob(p: &Pen, q: R, rad: f32, near: f32, dim: f32) {
    let a = 1.0;
    let thin = 1.0 - p.glass.map_or(0.0, |s| s.a); if thin > 0.0 { p.rr(q, rad, C(0.11, 0.11, 0.12, 0.94 * a * thin)); } if let Some(s) = p.glass { p.pane(s, q, rad, a, Some((2, near))); if let Some(k) = s.panes.borrow_mut().last_mut() { k.dim = dim; } }
}
