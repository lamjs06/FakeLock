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
/// how black the page `q` is from its top to its bottom, measured in Apple's pictures of the Siri cards of iOS 27: black, and in the last 0.3 of its width (at most 0.76 of its height) it melts into
/// clear glass. `low`: what is left at the bottom; it also tells how bright the desktop is. Only over a nearly white one the black holds longer, so words low on a page stay readable
pub fn shade(q: R, a: f32, low: f32, bend: bool) -> Vec<(f32, C)> {
    if !bend { return vec![(0.0, BLACK.a(a)), (0.5, BLACK.a(a)), (0.78, BLACK.a(a * (low + (1.0 - low) * 0.5))), (1.0, BLACK.a(a * low))]; }
    let light = ((low - 0.05) / 0.2).clamp(0.0, 1.0); let end = if low < 0.25 { 0.02 } else { 0.02 + (low - 0.25) / 0.75 * 0.98 }; let from = melts(q);
    (0..=24).map(|i| { let y = i as f32 / 24.0; let t = ((y - from) / (0.99 - from)).clamp(0.0, 1.0); (y, BLACK.a(a * (1.0 - (1.0 - end) * t.powf(1.3 + 2.8 * light.powi(4))))) }).collect()
}
/// where the black begins to melt, 0 to 1 from the top
pub fn melts(q: R) -> f32 { 1.0 - (0.3 * q.w / q.h.max(1.0)).min(0.76) }
/// how dark the tab bar is: as the pill below the Siri field, and lighter over a dark desktop, so it does not turn into a black hole
pub fn veil(low: f32) -> f32 { 0.56 + 0.3 * ((low - 0.05) / 0.2).clamp(0.0, 1.0) }
/// the island: black on top, `low` of the black left at the bottom. `bar`: the tab bar below it, how far it has dripped out, and how soft the two still are
pub fn island(p: &Pen, q: R, rad: f32, a: f32, low: f32, bend: bool, bar: Option<(R, R, f32)>) {
    let stops = shade(q, a, low, bend); let last = stops[stops.len() - 1].1; let see = ((1.0 - low) / 0.75).clamp(0.0, 1.0); let skin = p.g.skin(q, rad, see);
    let body = |p: &Pen, c: &[(f32, C)]| if low >= 1.0 { p.rr(q, rad, c[0].1) } else { match &skin { Ok(s) => p.fill_grad(s, q, c), Err(_) => p.grad(q, rad, c, false) } };
    match bar {
        None => body(p, &stops),
        Some((b, _, soft)) if soft <= 0.3 => { body(p, &stops); p.rr(b, b.h / 2.0, last); }
        Some((b, neck, soft)) => { let all = r(q.x.min(b.x) - soft * 3.0, q.y, q.w.max(b.w) + soft * 6.0, (b.y + b.h).max(q.y + q.h) - q.y + soft * 3.0);
            // the top is cut straight, so the blur does not round the screen edge off
            p.clip(all, || p.goo(soft, |p| { match &skin { Ok(s) => p.fill_shape(s, BLACK), Err(_) => p.rr(q, rad, BLACK) } p.rr(b, b.h / 2.0, BLACK); if neck.w > 0.0 { p.rr(neck, 0.0, BLACK); } }, |p| p.grad_over(all, 0.0, q, &stops))); }
    }
    if see * a > 0.01 { p.gleam(q, rad, see, see * a * if bend { 1.0 } else { 0.3 }); }
}
#[cfg(test)]
mod tests { use super::*;
    /// how black it is at `y` (0 to 1)
    fn at(s: &[(f32, C)], y: f32) -> f32 { let i = s.iter().position(|k| k.0 >= y).unwrap().max(1); let (a, b) = (s[i - 1], s[i]); a.1.3 + (b.1.3 - a.1.3) * (y - a.0) / (b.0 - a.0) }
    /// size of the card in the picture, and how much of the wallpaper shows at some heights
    #[test] fn a_page_melts_as_the_siri_cards_do() {
        for (name, w, h, v) in [("Golden Gate", 562.0, 206.0, &[(0.2, 0.0), (0.44, 0.19), (0.55, 0.31), (0.67, 0.47), (0.79, 0.68), (0.9, 0.93)][..]), ("New York", 422.0, 488.0, &[(0.7, 0.0), (0.8, 0.1), (0.89, 0.5), (0.98, 0.95)]), ("Tennis", 343.0, 300.0, &[(0.6, 0.0), (0.73, 0.14), (0.83, 0.42), (0.98, 0.98)])] {
            let s = shade(r(0.0, 0.0, w, h), 1.0, 0.1, true); for (y, see) in v { let k = 1.0 - at(&s, *y); assert!((k - see).abs() <= 0.12, "{name} at {y}: {k:.2}, Apple {see}"); }
        }
    }
    #[test] fn it_is_black_until_it_opens_and_words_stay_readable_over_white() {
        let q = r(0.0, 0.0, 635.0, 352.0); assert!(shade(q, 1.0, 1.0, true).iter().all(|s| s.1.3 > 0.99)); let white = shade(q, 1.0, 0.25, true);
        // the names of the lower tools: 4.5 : 1
        let l = ((1.0 - at(&white, 0.9) + 0.055) / 1.055f32).powf(2.4); assert!(1.05 / (l + 0.05) >= 4.5, "{}", 1.05 / (l + 0.05));
    }
}
/// a part of the "…" menu while it pours out of its button; parts nearer than `near` points flow together. `dim` 0: as clear as the button
pub fn blob(p: &Pen, q: R, rad: f32, near: f32, dim: f32) {
    let a = 1.0;
    let thin = 1.0 - p.glass.map_or(0.0, |s| s.a); if thin > 0.0 { p.rr(q, rad, C(0.11, 0.11, 0.12, 0.94 * a * thin)); } if let Some(s) = p.glass { p.pane(s, q, rad, a, Some((2, near))); if let Some(k) = s.panes.borrow_mut().last_mut() { k.dim = dim; } }
}
