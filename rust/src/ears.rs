//! The sound mode of the earbuds: its icons, the message about a switch, and the page with the glass slider.
use crate::{anim::*, bars::{self, Style}, drop::{self, Part}, gfx::*, lang::tr, model::*, views::*};
use E::*;
/// the slider from left to right, in the numbers of the buds. Only Galaxy Buds have an adaptive mode of its own
pub fn order(name: &str) -> &'static [u8] { if crate::buds::kind(name) == Some(crate::buds::Kind::Samsung) { &[0, 2, 3, 1] } else { &[0, 2, 1] } }
/// the picture of these buds in the square `q`: the photo for Galaxy Buds, a drawn pair for any other make, headphones for those
pub fn picture(p: &Pen, name: &str, photo: Option<&Bmp>, q: R, a: f32) {
    if let (Some(i), Some(crate::buds::Kind::Samsung)) = (photo, crate::buds::kind(name)) { return p.image_fit(i, q, 0.0, a); }
    let n = name.to_lowercase(); let s = q.h; if ["head", "wh-", "space one", "space q", "life q"].iter().any(|k| n.contains(k)) { return p.icon(0xE7F6, q.cx(), q.cy(), 0.7 * s, WHITE.a(a)); }
    // solid colours: the parts lie on each other
    let (c, hole) = (C::rgb(0x1C1C1E).mix(WHITE, a), C::rgb(0x1C1C1E));
    for m in [-1.0f32, 1.0] {
        let oval = |x: f32, y: f32, w: f32, h: f32, deg: f32, c: C| { let (sn, cs) = deg.to_radians().sin_cos(); let v: Vec<_> = (0..40).map(|i| { let (b, d) = (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos(); (q.cx() + m * (x + w * d * cs - h * b * sn) * s, q.cy() + (y + w * d * sn + h * b * cs) * s) }).collect(); p.path(&v, true, None, c); };
        // from the middle outwards: a stem, the head leaning in, the opening for sound at its inner end, a vent on top
        let w = 0.125 * s; p.rr(r(q.cx() + m * 0.325 * s - w / 2.0, q.cy() - 0.1 * s, w, 0.55 * s), w / 2.0, c); oval(0.255, -0.19, 0.225, 0.185, -38.0, c); oval(0.135, -0.085, 0.082, 0.05, 52.0, hole); oval(0.3, -0.285, 0.055, 0.032, 25.0, hole);
    }
}
/// the battery of the emptier bud
pub fn low(p: &crate::buds::Power) -> Option<u8> { p[..2].iter().flatten().copied().min() }
const SHORT: [&str; 4] = ["Off", "ANC", "Ambient", "Adaptive"];
const LONG: [&str; 4] = ["Noise Control Off", "Noise Cancelling", "Ambient Sound", "Adaptive"];
pub fn slot(name: &str, mode: u8) -> f64 { order(name).iter().position(|m| *m == mode).unwrap_or(0) as f64 }
/// width and height of the message, in P
pub fn size(mode: u8, battery: bool) -> (f32, f32) { (2.05 + [4.6, 4.75, 4.25, 2.55][mode as usize & 3] + if battery { 1.85 } else { 0.65 }, 2.0) }
/// a head with shoulders, and around it what the mode does: nothing, a closed ring, sound coming in, sparkles.
/// `t`: ms since the mode came (large = at rest), `old`: the mode it leaves
pub fn icon(p: &Pen, mode: u8, x: f32, y: f32, s: f32, c: C, t: f64, old: Option<u8>) {
    let side = |m: u8| if m == 3 { 1.0 } else { 0.0 }; let go = atf(t, &[(0.0, side(old.unwrap_or(mode)) as f64, Lin), (420.0, side(mode) as f64, Spring)]); let nod = atf(t, &[(0.0, 1.0, Lin), (110.0, 0.9, Out), (480.0, 1.0, Spring)]);
    let (px, py) = (x - 0.09 * s * go, y + 0.05 * s * go); let head = py - 0.13 * s;
    p.scaled(nod, px, py + 0.42 * s, || { p.dot(px, head, 0.165 * s, c); let (w, h, b) = (0.29 * s, 0.33 * s, py + 0.42 * s);
        let mut v: Vec<(f32, f32)> = (0..=24).map(|i| { let a = std::f32::consts::PI * (1.0 - i as f32 / 24.0); (px + w * a.cos().signum() * a.cos().abs().powf(0.8), b - 0.05 * s - (h - 0.05 * s) * a.sin().max(0.0).powf(0.8)) }).collect(); v.push((px + w - 0.05 * s, b)); v.push((px - w + 0.05 * s, b)); p.path(&v, true, None, c); });
    if let Some(o) = old.filter(|o| *o != mode && t < 160.0) { let a = 1.0 - (t / 160.0) as f32; around(p, o, x, y, s, c.a(c.3 * a), 9999.0); }
    around(p, mode, x, y, s, c, t);
}
fn around(p: &Pen, mode: u8, x: f32, y: f32, s: f32, c: C, t: f64) {
    let head = y - 0.13 * s; let pi = std::f32::consts::PI;
    match mode {
        // the ring closes around the head from both sides
        1 => { let k = atf(t, &[(60.0, 0.0, Lin), (460.0, 1.0, Out)]); if k > 0.01 { let rad = s * atf(t, &[(60.0, 0.44, Lin), (620.0, 0.285, Spring)]); let half = 2.25 * k; let v: Vec<_> = (0..=40).map(|i| { let a = -pi / 2.0 - half + 2.0 * half * i as f32 / 40.0; (x + rad * a.cos(), head + rad * a.sin()) }).collect(); p.path(&v, false, Some(0.062 * s), c); } }
        // sound comes in: the dots pop up from the middle outwards, and one wave runs through them
        2 => for i in 0..9 { let a = -pi / 2.0 + (i as f32 - 4.0) * 0.5; let d = 60.0 + 38.0 * (i as f64 - 4.0).abs(); let k = atf(t, &[(d, 0.0, Lin), (d + 340.0, 1.0, Spring)]); if k <= 0.0 { continue; } let wave = atf(t, &[(380.0 + d, 0.0, Lin), (500.0 + d, 1.0, Out), (760.0 + d, 0.0, Out)]); let rad = s * (0.16 + 0.135 * k + 0.05 * wave); p.dot(x + rad * a.cos(), head + rad * a.sin(), (0.03 + 0.012 * wave) * s * k.min(1.2), c); },
        // two sparkles turn in, the small one a moment later
        3 => for (dx, dy, z, d) in [(0.27, -0.27, 0.155, 80.0), (0.09, -0.41, 0.085, 230.0)] { let k = atf(t, &[(d, 0.0, Lin), (d + 420.0, 1.0, Spring)]); if k <= 0.0 { continue; } let (sx, sy) = (x + dx * s, y + dy * s); let turn = atf(t, &[(d, -90.0, Lin), (d + 520.0, 0.0, Out)]);
            let v: Vec<_> = (0..32).map(|i| { let a = i as f32 / 32.0 * 2.0 * pi; let f = |v: f32| v.signum() * v.abs().powf(2.6); (sx + z * s * k * f(a.cos()), sy + z * s * k * f(a.sin())) }).collect(); p.turned(turn, 1.0, 1.0, sx, sy, || p.path(&v, true, None, c)); },
        _ => {}
    }
}
impl Ui<'_, '_> {
    /// the message: what the mode is now, large; whose it is, small
    pub(crate) fn ears(&self, q: R, s: &Shown, name: &str, mode: u8, battery: Option<u8>) {
        let (u, m, p) = (self.u, self.m, self.p); let t = (m.now - s.at) * 1000.0; let e = (m.now - s.again) * 1000.0; let cy = q.cy(); let old = if s.fresh() { None } else { match &s.old { Some(Note::Hear(_, o, _)) if *o != mode => Some(*o), _ => None } };
        let at = if old.is_some() { e } else { t - 120.0 }; let ix = q.x + q.h / 2.0 + 0.04 * u; p.scaled(Self::pop(t), ix, cy, || icon(p, mode, ix, cy, 1.3 * u, WHITE, at.max(0.0), old));
        let x = q.x + 2.05 * u; let d = 0.94 * u; let g = (q.h - d) / 2.0; let end = q.x + q.w - if battery.is_some() { d + 1.4 * g } else { g }; let line = |k: u8, dy: f32, a: f32| self.t(tr(LONG[k as usize]), x, cy + (dy - 0.24) * u, end - x, 0.5, 700, Al::L, WHITE.a(a));
        match old { Some(o) if e < 320.0 => { let a = (e / 140.0).min(1.0) as f32; line(o, -0.24 * a, 1.0 - a); let v = ((e - 70.0) / 250.0).clamp(0.0, 1.0) as f32; line(mode, 0.24 * (1.0 - v) * (1.0 - v), v); } _ => line(mode, 0.0, 1.0) }
        self.t(name, x, cy + 0.34 * u, end - x, 0.37, 500, Al::L, GREY);
        if let Some(b) = battery { let c = if b <= 20 { RED } else { C::rgb(0x34C759) }; let v = atf(t, &[(220.0, 0.0, Lin), (900.0, b as f64 / 100.0, Spring)]); let k = r(q.x + q.w - g - d, cy - d / 2.0, d, d); bars::draw(p, Style::Ring, k, Some(v), c, m.now); self.t(&b.to_string(), k.x, cy, d, 0.37, 700, Al::M, c); }
    }
    /// the page: the four modes on one track, with a drop of glass on the one that is on
    pub(crate) fn ears_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; let soft = if p.frost.borrow().is_some() { WHITE.a(0.8) } else { GREY }; let Some((name, mode, _, at)) = &m.buds_mode else { return };
        let z = 1.1 * u; let y = q.y + e + z / 2.0; let pic = r(q.x + e, y - z / 2.0, z, z); picture(p, name, m.buds.as_ref(), pic, 1.0);
        let x = pic.x + z + 0.3 * u; let x1 = q.x + q.w - e; let no = atf((m.now - m.ear_no) * 1000.0, &[(0.0, 0.0, Lin), (200.0, 1.0, Out), (2700.0, 1.0, Lin), (3000.0, 0.0, Out)]);
        // left, right and case on the two lines of the title; one number when only Windows knows the battery
        let green = |b: u8| if b <= 20 { RED } else { C::rgb(0x34C759) }; let parts: Vec<_> = m.buds_power.as_ref().filter(|o| o.0 == *name).map_or(vec![], |o| ["L", "R", tr("Case")].into_iter().zip(o.1).filter_map(|(l, b)| Some((l, b?))).collect()); let wide = 0.95 * u; let room = x1 - x - if parts.is_empty() { 1.4 * u } else { parts.len() as f32 * wide + 0.15 * u };
        for (i, (l, b)) in parts.iter().rev().enumerate() { let bx = x1 - i as f32 * wide - wide - if i > 0 && parts.len() > 2 { 0.2 * u } else { 0.0 }; self.t(tr(l), bx, y - 0.25 * u, wide, 0.38, 500, Al::R, soft); self.t(&b.to_string(), bx, y + 0.26 * u, wide, 0.42, 600, Al::R, green(*b)); }
        // the mouse beside them, where the page is wide enough
        let room = match m.mouse.filter(|_| m.cal_on) { Some(b) => { let bx = x + room - 1.7 * u; self.t(tr("Mouse"), bx, y - 0.25 * u, 1.3 * u, 0.38, 500, Al::R, soft); self.t(&b.to_string(), bx, y + 0.26 * u, 1.3 * u, 0.42, 600, Al::R, green(b)); room - 1.9 * u } None => room };
        for (s, c) in [(tr("Listening Mode"), soft.a(soft.3 * (1.0 - no))), (tr("Wear your buds to switch"), ORANGE.a(no))] { self.t(s, x, y - 0.25 * u, room, 0.38, 500, Al::L, c); } self.t(name, x, y + 0.26 * u, room, if parts.len() > 2 { 0.42 } else { 0.46 }, 700, Al::L, WHITE);
        if let Some(b) = m.buds_on.as_ref().filter(|_| parts.is_empty()).filter(|o| o.0 == *name).and_then(|o| o.1) { self.t(&format!("{b}%"), x, y, x1 - x, 0.42, 600, Al::R, green(b)); }
        let k = r(q.x + e, q.y + 2.12 * u, q.w - 2.0 * e, 1.4 * u); let modes = order(name); let w = k.w / modes.len() as f32; let mid = |i: f32| k.x + (i + 0.5) * w; p.rr(k, k.h / 2.0, WHITE.a(0.14)); let l = m.ear.lift.x as f32; let pos = m.ear.pos.x as f32;
        let mut spot = m.ear.shape(mid(pos), k.cy(), (w / 2.0).min(1.5 * u) - 0.1 * u, k.h / 2.0 - 0.1 * u, w / u); let over = 0.1 * u * (2.0 * l - 1.0); spot.x = spot.x.min(k.x + k.w + over - spot.w).max(k.x - over); let t = (m.now - at) * 1000.0; let far = |i: usize| (pos - i as f32).abs();
        // the icon under the drop rides along in it, clear and straight; the ones it passes bend at its edge
        drop::draw(p, spot, l, C(0.9, 0.9, 0.92, 1.0), 1.0, |p, part| if part != Part::Back { for (i, n) in modes.iter().copied().enumerate() { let a = drop::smooth(0.4, 0.75, far(i)); if a > 0.0 { icon(p, n, mid(i as f32), k.cy(), 0.95 * u, WHITE.a(a), 9999.0, None); } } });
        for (i, n) in modes.iter().copied().enumerate() { let a = 1.0 - drop::smooth(0.42, 0.58, far(i)); if a > 0.0 { icon(p, n, spot.cx(), k.cy(), 0.95 * u * (0.7 + 0.3 * a) * (1.0 + 0.12 * l), C::rgb(0x111114).mix(WHITE, l.clamp(0.0, 1.0)).a(a), if n == *mode { t } else { 9999.0 }, None); } }
        for (i, n) in modes.iter().copied().enumerate() { let near = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0); self.t(tr(SHORT[n as usize]), mid(i as f32) - w / 2.0, q.y + q.h - e - 0.19 * u, w, 0.38, 600, Al::M, soft.mix(WHITE, near)); }
        self.hit(r(k.x, k.y, k.w, q.y + q.h - k.y - 0.2 * u), Act::Ear(0.0));
    }
}
#[test] fn every_mode_has_its_place() { for (n, l) in [("Buds4 Pro", 4), ("Redmi Buds 5 Pro", 3)] { assert_eq!(order(n).len(), l); for m in 0..l as u8 { assert_eq!(order(n)[slot(n, m) as usize], m); } } }
