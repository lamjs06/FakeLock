//! The short messages and the Face ID island, drawn like the first FakeLock did. Every time and value is in MOTION_SPEC.md,
//! "Old island animations". Nothing here has state: the same clock gives the same picture.
use crate::{anim::*, bars::{self, Style}, gfx::*, lang::tr, model::*, views::*};
use E::*;
const TEXT_GREEN: C = C::rgb(0x34C759);
const AMBER: C = C::rgb(0xFF9F0A);
/// the icon of the app that sent a notification; without one, a coloured tile with its first letter
pub fn tile(p: &Pen, m: &Model, app: &str, k: R, round: f32, a: f32) { if let Some(i) = &m.toast_icon { return p.image(i, k, k.w * round, a); } p.rr(k, k.w * round, m.toast_c.a(a)); p.text(&app.chars().next().unwrap_or('•').to_uppercase().to_string(), k, Fam::Round, k.w * 0.58, 700, Al::M, WHITE.a(a)); }
/// "hello" as one pen stroke, our own drawing: the start, then curves (control, control, end). The baseline is y = 100.
const HELLO: ((f32, f32), [[(f32, f32); 3]; 22]) = ((0.0, 86.0), [
    [(22.0, 76.0), (45.0, 40.0), (45.0, 15.0)], [(45.0, 2.0), (33.0, 0.0), (29.0, 14.0)], [(24.0, 34.0), (19.0, 72.0), (15.0, 100.0)], [(19.0, 78.0), (31.0, 60.0), (42.0, 60.0)], [(53.0, 60.0), (50.0, 74.0), (48.0, 85.0)], [(46.0, 96.0), (51.0, 101.0), (60.0, 99.0)],
    [(75.0, 95.0), (92.0, 84.0), (92.0, 71.0)], [(92.0, 62.0), (84.0, 59.0), (77.0, 62.0)], [(66.0, 67.0), (63.0, 99.0), (84.0, 100.0)],
    [(106.0, 100.0), (131.0, 42.0), (131.0, 15.0)], [(131.0, 2.0), (120.0, 0.0), (115.0, 14.0)], [(108.0, 36.0), (101.0, 100.0), (121.0, 100.0)],
    [(141.0, 100.0), (166.0, 42.0), (166.0, 15.0)], [(166.0, 2.0), (155.0, 0.0), (150.0, 14.0)], [(143.0, 36.0), (136.0, 100.0), (155.0, 100.0)],
    [(174.0, 100.0), (182.0, 60.0), (204.0, 60.0)], [(186.0, 57.0), (174.0, 69.0), (174.0, 82.0)], [(174.0, 93.0), (182.0, 100.0), (193.0, 100.0)], [(206.0, 100.0), (216.0, 90.0), (216.0, 78.0)], [(216.0, 67.0), (212.0, 61.0), (204.0, 60.0)], [(204.0, 66.0), (210.0, 71.0), (218.0, 71.0)], [(224.0, 71.0), (229.0, 69.0), (233.0, 66.0)]]);
/// 你好 in the same hand: start and curves of each stroke
const NIHAO: [((f32, f32), &[[(f32, f32); 3]]); 7] = [
    ((28.6, 8.1), &[[(22.9, 25.3), (14.7, 40.9), (4.0, 53.2)]]),
    ((21.2, 30.2), &[[(21.2, 49.9), (20.4, 74.5), (20.0, 92.6)]]),
    ((59.8, 4.8), &[[(55.7, 19.6), (48.3, 31.9), (38.9, 40.9)], [(49.1, 27.8), (61.4, 19.6), (75.3, 18.4)], [(92.6, 17.9), (95.0, 29.4), (80.3, 44.2)]]),
    ((62.2, 40.9), &[[(64.7, 54.0), (66.3, 70.4), (64.7, 82.7)], [(63.0, 96.7), (53.2, 99.1), (45.0, 94.2)], [(33.5, 86.8), (31.9, 71.2), (42.5, 62.2)], [(53.2, 54.0), (72.1, 52.4), (86.0, 57.3)], [(99.1, 62.2), (96.7, 79.4), (85.2, 90.1)]]),
    ((146.7, 6.5), &[[(137.7, 23.7), (127.8, 40.1), (131.1, 56.5)], [(134.4, 72.9), (147.5, 84.4), (158.2, 91.7)]]),
    ((155.7, 30.2), &[[(155.7, 54.0), (148.3, 81.1), (128.6, 88.5)], [(115.5, 92.6), (107.3, 80.3), (108.1, 65.5)], [(109.8, 45.8), (135.2, 29.4), (164.7, 27.8)]]),
    ((171.3, 21.2), &[[(174.6, 9.7), (186.9, 3.2), (195.1, 7.3)], [(204.1, 14.7), (190.1, 31.1), (177.0, 38.4)], [(191.0, 39.3), (195.1, 58.1), (194.2, 72.9)], [(193.4, 89.3), (184.4, 98.3), (174.6, 94.2)], [(163.1, 88.5), (159.8, 73.7), (167.2, 62.2)], [(176.2, 49.9), (196.7, 50.7), (216.4, 55.7)]])];
/// the first part of the word, `v` of its length, stroke by stroke; empty before the pen touches down
fn hello(v: f32, zh: bool) -> Vec<Vec<(f32, f32)>> {
    // each point with the length of the word up to it; between two strokes the pen is lifted
    static P: [std::sync::OnceLock<Vec<Vec<(f32, f32, f32)>>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    let p = P[zh as usize].get_or_init(|| { let all: Vec<((f32, f32), &[[(f32, f32); 3]])> = if zh { NIHAO.to_vec() } else { vec![(HELLO.0, &HELLO.1[..])] }; let mut at = 0.0;
        all.into_iter().map(|(from, curves)| { let mut c = from; let mut o = vec![(c.0, c.1, at)]; for [a, b, d] in curves { for i in 1..=24 { let t = i as f32 / 24.0; let n = 1.0 - t; let f = |c: f32, a: f32, b: f32, d: f32| n * n * n * c + 3.0 * n * n * t * a + 3.0 * n * t * t * b + t * t * t * d; let (x, y) = (f(c.0, a.0, b.0, d.0), f(c.1, a.1, b.1, d.1)); let l = o[o.len() - 1]; o.push((x, y, l.2 + (x - l.0).hypot(y - l.1))); } c = *d; } at = o[o.len() - 1].2 + 14.0; o }).collect() });
    if v <= 0.0 { return vec![]; } let last = &p[p.len() - 1]; let end = last[last.len() - 1].2 * v.min(1.0);
    p.iter().filter(|p| p[0].2 < end).map(|p| { let i = p.partition_point(|q| q.2 < end).clamp(1, p.len() - 1); let (a, b) = (p[i - 1], p[i]); let k = ((end - a.2) / (b.2 - a.2)).min(1.0); p[..i].iter().map(|q| (q.0, q.1)).chain([(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)]).collect() }).collect()
}
impl Ui<'_, '_> {
    /// the space between the right end and what stands there; the icon on the left is centred in the round end instead
    pub(crate) fn end(&self, q: R) -> f32 { 0.28 * q.h + 0.12 * self.u }
    pub(crate) fn pop(t: f64) -> f32 { atf(t, &[(0.0, 0.4, Lin), (120.0, 0.4, Lin), (560.0, 1.0, Spring)]) }
    fn big(&self, q: R) -> bool { q.h > 1.45 * self.u }
    fn lead(&self, q: R, ic: u32, c: C, k: f32) { let s = if self.big(q) { 0.67 } else { 0.46 }; self.p.icon(ic, q.x + q.h / 2.0, q.cy(), s * self.u * k, c); }
    pub(crate) fn w(&self, s: &str, k: f32) -> f32 { self.p.g.text_w(s, Fam::Text, k * self.u, 600) }
    /// a label that ends at `x`; returns where it starts
    pub(crate) fn label(&self, s: &str, x: f32, cy: f32, k: f32, c: C) -> f32 { let w = self.w(s, k); self.t(s, x - w - 2.0, cy, w + 3.0, k, 600, Al::L, c); x - w }
    fn row(&self, q: R, ic: u32, c: C, s: &str, tc: C, t: f64) { self.lead(q, ic, c, Self::pop(t)); let k = if self.big(q) { 0.48 } else { 0.42 }; self.label(s, q.x + q.w - self.end(q), q.cy(), k, tc); }
    fn battery(&self, x: f32, cy: f32, v: f32, c: C) -> f32 {
        let (u, p) = (self.u, self.p); let (w, h) = (0.82 * u, 0.42 * u); let nub = 0.06 * u; let o = r(x - w - nub - 1.0, cy - h / 2.0, w, h); let g = WHITE.a(0.5); let line = 0.04 * u;
        p.stroke_rr(o.inset(line / 2.0), h * 0.3, g, line); p.rr(r(x - nub, cy - h * 0.2, nub, h * 0.4), nub * 0.4, g); let i = o.inset(line + 0.05 * u); p.rr(r(i.x, i.y, i.w * v, i.h), h * 0.18, c); o.x
    }
    /// a battery that runs low: its name on the left, the level and a red battery on the right
    fn low(&self, q: R, name: &str, b: u8, t: f64) {
        let (u, p) = (self.u, self.p); let (cy, x1) = (q.cy(), q.x + q.w - self.end(q)); self.t(name, q.x + self.end(q), cy, 5.0 * u, 0.42, 600, Al::L, WHITE);
        let (w, h, nub) = (0.86 * u, 0.44 * u, 0.06 * u); let o = r(x1 - w - nub - 0.03 * u, cy - h / 2.0, w, h); let v = atf(t, &[(0.0, 1.0, Lin), (150.0, 1.0, Lin), (750.0, (b as f64 / 100.0).max(0.08), Out)]);
        p.rr(o, h * 0.3, RED.a(0.45)); p.rr(r(x1 - nub, cy - h * 0.17, nub, h * 0.34), nub * 0.4, RED.a(0.45)); p.clip(r(o.x, o.y, o.w * v, o.h), || p.rr(o, h * 0.3, RED)); self.label(&format!("{b}%"), o.x - 0.18 * u, cy, 0.42, RED);
    }
    pub(crate) fn message(&mut self, q: R) {
        let Some(s) = self.note else { return }; let words = s.n.words(); let (u, m, p) = (self.u, self.m, self.p); let t = (m.now - s.at) * 1000.0; let (cy, x1) = (q.cy(), q.x + q.w - self.end(q)); let (ix, iy) = (q.x + q.h / 2.0, cy);
        match &s.n {
            Note::Volume(..) | Note::Brightness(_) => {
                let ic = match s.n { Note::Volume(v, mute) => if mute { 0xE74F } else if v < 0.01 { 0xE992 } else if v < 0.34 { 0xE993 } else if v < 0.67 { 0xE994 } else { 0xE995 }, _ => 0xE706 };
                self.lead(q, ic, WHITE, Self::pop(t)); let v = s.bar(m.now); let b = r(q.x + q.h, cy - 0.09 * u, x1 - q.x - q.h, 0.18 * u); let e = (m.now - s.again) * 1000.0; let to = s.n.level().unwrap_or(0.0);
                // pushing past the end: the bar stretches toward the push and springs back
                let push = !s.fresh() && s.old.as_ref().and_then(|o| o.level()) == Some(to) && (to <= 0.0 || to >= 1.0); let f = |k: f64| if push { atf(e, &[(0.0, 1.0, Lin), (90.0, k, Lin), (420.0, 1.0, Spring)]) } else { 1.0 };
                p.turned(0.0, f(1.05), f(0.8), if to >= 1.0 { b.x } else { b.x + b.w }, cy, || bars::draw(p, Style::Segments, b, Some(v), WHITE, m.now));
            }
            Note::Caps(on) => { let c = if *on { TEXT_GREEN } else { GREY }; self.row(q, 0xE765, c, words, c, t) }
            Note::Num(on) => {
                let c = if *on { TEXT_GREEN } else { AMBER }; self.lead(q, if *on { 0xE8EF } else { 0xE7C2 }, c, Self::pop(t)); let s = 0.78 * u; let k = r(q.x + q.w - (q.h - s) / 2.0 - s, cy - s / 2.0, s, s); self.label(words, k.x - 0.26 * u, cy, 0.44, c);
                for i in 0..9 { let a = atf(t, &[(150.0 + 35.0 * i as f64, 0.0, Lin), (260.0 + 35.0 * i as f64, 1.0, Lin)]); let g = s / 3.0; let cell = r(k.x + g * (i % 3) as f32, k.y + g * (i / 3) as f32 - 0.3 * u + g / 2.0, g, 0.6 * u);
                    let (l, c) = if *on { (["7", "8", "9", "4", "5", "6", "1", "2", "3"][i], c) } else { match i { 1 => ("↑", c), 3 => ("←", c), 5 => ("→", c), 7 => ("↓", c), _ => ("·", WHITE.a(0.33)) } }; p.text(l, cell, Fam::Text, 0.22 * u, 700, Al::M, c.a(a)); }
            }
            Note::FnLock(on) => {
                let c = if *on { C::rgb(0x64D2FF) } else { WHITE }; self.lead(q, if *on { 0xE72E } else { 0xE785 }, c, Self::pop(t)); let w = self.w("Fn", 0.27) + 0.22 * u; let k = r(x1 - w, cy - 0.23 * u, w, 0.46 * u);
                if *on { p.rr(k, 0.1 * u, c.a(0.2)); } p.stroke_rr(k, 0.1 * u, c, 0.045 * u); self.t("Fn", k.x, cy, k.w, 0.27, 700, Al::M, c); self.label(words, k.x - 0.22 * u, cy, 0.44, c);
            }
            Note::Touchpad(on) => { let c = if *on { WHITE } else { GREY }; self.row(q, 0xEFA5, c, words, c, t) }
            Note::Cam(on) => { let c = if *on { GREEN } else { RED }; self.row(q, 0xE722, c, words, c, t) }
            Note::Mic(off) => { let c = if *off { RED } else { WHITE }; self.row(q, if *off { 0xF781 } else { 0xE720 }, c, words, c, t) }
            Note::Copied(k) => { let (ic, c) = match k { Copied::Screenshot => (0xE722, WHITE), Copied::File => (0xE8D5, TEXT_GREEN), Copied::Text => (0xE73E, TEXT_GREEN) }; self.row(q, ic, c, words, WHITE, t) }
            Note::Silent(off) => {
                let c = if *off { RED } else { WHITE }; self.label(words, x1, cy, 0.48, c); let s = 0.67 * u;
                let d = if *off { atf(t, &[(140.0, 0.0, Lin), (260.0, -16.0, Lin), (420.0, 0.0, Lin)]) } else { atf(t, &[(140.0, 0.0, Lin), (240.0, -24.0, Lin), (340.0, 20.0, Lin), (440.0, -14.0, Lin), (540.0, 9.0, Lin), (640.0, -4.0, Lin), (760.0, 0.0, Lin)]) };
                p.turned(d, 1.0, 1.0, ix, iy - 0.38 * s, || self.lead(q, if *off { 0xE7ED } else { 0xEA8F }, c, Self::pop(t)));
            }
            Note::Mode(k) => { let (n, ic, c) = power_mode(*k); self.label(&n, x1, cy, 0.48, c); let d = atf(t, &[(0.0, -30.0, Lin), (140.0, -30.0, Lin), (520.0, 0.0, Spring)]); p.turned(d, 1.0, 1.0, ix, iy + 0.12 * 0.78 * u, || self.lead(q, ic, c, 1.16 * Self::pop(t))) }
            Note::Refresh(from, hz) => {
                let (f, c) = (rate_t(*hz), rate_c(*hz)); let k = atf(t, &[(0.0, 0.4, Lin), (100.0, 0.4, Lin), (240.0 - 60.0 * f, 1.0 + 0.18 * f, Lin), (600.0, 1.0, Spring)]);
                if f > 0.1 { p.blurred((4.0 + 8.0 * f as f32) * u / 31.0 * 0.67, |p| p.icon(0xE7F4, ix, iy, 0.67 * u * k, c.a(0.4 + 0.4 * f as f32))); } self.lead(q, 0xE7F4, c, k);
                let r = 1.0 - (1.0 - (t / 360.0).clamp(0.0, 1.0)).powi(3); self.label(&format!("{:.0} Hz", *from as f64 + (*hz as f64 - *from as f64) * r), x1, cy, 0.48, WHITE);
            }
            Note::Light(n) => {
                let l = LIGHTS.get((*n as usize).wrapping_sub(1)).copied().unwrap_or((tr("Light"), None)); let c = l.1.unwrap_or(WHITE); self.lead(q, 0xE765, c, Self::pop(t)); let d = 0.18 * u; let mut x = x1 - d / 2.0;
                for i in (1..=6u8).rev() { p.dot(x, cy, d / 2.0, if i == *n { c } else { WHITE.a(0.25) }); x -= d * 1.6; } self.t(tr(l.0), q.x + q.h, cy, q.cx() - CAM * u - q.x - q.h, 0.46, 600, Al::L, WHITE);
            }
            Note::Input(g, l) => {
                let z = 0.56 * u; let e = (m.now - s.again) * 1000.0; let k = atf(t, &[(0.0, 0.5, Lin), (100.0, 0.5, Lin), (520.0, 1.0, Spring)]); let b = r(ix - z * k / 2.0, cy - z * k / 2.0, z * k, z * k); p.rr(b, z * k * 0.26, C::rgb(0xF2F2F7)); let ink = C::rgb(0x111114);
                let mark = |g: &str, dy: f32, a: f32| p.text(g, r(b.x, b.y + dy * k - 0.3 * u, b.w, b.h + 0.6 * u), Fam::Text, if g.chars().count() > 1 { 0.25 } else { 0.34 } * u * k, 600, Al::M, ink.a(a));
                match &s.old { Some(Note::Input(og, ol)) if e < 360.0 => {
                    p.layer(b, z * k * 0.26, 1.0, || { mark(og, -0.8 * z * atf(e, &[(0.0, 0.0, Lin), (260.0, 1.0, Out)]), 1.0 - (e / 160.0).min(1.0) as f32); mark(g, 0.8 * z * (1.0 - atf(e, &[(0.0, 0.0, Lin), (40.0, 0.0, Lin), (360.0, 1.0, Out)])), ((e - 40.0) / 200.0).clamp(0.0, 1.0) as f32); });
                    if e < 110.0 { self.label(ol, x1, cy, 0.42, WHITE.a(1.0 - (e / 110.0) as f32)); } else { self.label(l, x1, cy, 0.42, WHITE.a(((e - 110.0) / 200.0).min(1.0) as f32)); } }
                    _ => { mark(g, 0.0, 1.0); self.label(l, x1, cy, 0.42, WHITE); } }
            }
            Note::Battery(b, how) => {
                let (ic, c) = match how { Power::Charging => (0xE945, GREEN), Power::Low => (0xE850, RED), Power::Unplugged => (0xE83F, WHITE) }; if *how != Power::Low { self.lead(q, ic, c, Self::pop(t)); } let v = (*b as f32 / 100.0).max(0.06); let s = format!("{b}%");
                if *how == Power::Low { self.low(q, tr("Low Battery"), *b, t); }
                else { let v = if *how == Power::Charging { atf(t, &[(0.0, 0.06, Lin), (150.0, 0.06, Lin), (750.0, v as f64, Spring)]) } else { v }; let x = self.battery(x1, cy, v, c); self.label(&s, x - 0.2 * u, cy, 0.42, c); }
            }
            Note::MouseLow(b) => self.low(q, tr("Mouse Battery"), *b, t),
            Note::Net(vpn, up, name) => {
                let c = if !*up { GREY } else if *vpn { GREEN } else { BLUE }; self.lead(q, if *vpn { 0xEA18 } else { 0xE701 }, c, Self::pop(t)); self.label(tr(if *up { "Connected" } else { "Off" }), x1, cy, 0.42, c);
                let x0 = q.x + q.h * 1.05; self.t(if *vpn { "VPN" } else if *up && !name.is_empty() { name } else { "Wi-Fi" }, x0, cy, q.cx() - CAM * u - x0, 0.42, 600, Al::L, WHITE);
            }
            Note::Buds(name, b, on) => {
                // the card of the reference (picture, two lines, ring) with the old pop-in and filling ring
                let g = 0.32 * u; let z = q.h - 2.0 * g; let k = Self::pop(t); let a = if *on { 1.0 } else { 0.45 }; let pic = r(q.x + g + z * (1.0 - k) / 2.0, cy - z * k / 2.0, z * k, z * k);
                crate::ears::picture(p, name, m.buds.as_ref(), pic, a); let x = q.x + 2.0 * g + z;
                let d = 1.0 * u; let e = (q.h - d) / 2.0; let end = if b.is_some() && *on { q.x + q.w - d - 1.6 * e } else { q.x + q.w - e }; let line = |s: &str, dy: f32, a: f32| self.t(s, x, cy + (dy - 0.29) * u, end - x, 0.38, 400, Al::L, GREY.a(a));
                match m.buds_mode.as_ref().filter(|o| *on && o.0 == *name) {
                    // the mode takes the place of "Connected"; a new one rolls in while the card is up
                    Some((_, k, old, at)) => { let e = (m.now - at) * 1000.0; let l = |k: u8| tr(crate::buds::MODES[k as usize]); if *at > s.at && e < 320.0 { line(old.map_or(tr("Connected"), l), -0.22 * (e / 140.0).min(1.0) as f32, 1.0 - (e / 140.0).min(1.0) as f32); let v = ((e - 80.0) / 240.0).clamp(0.0, 1.0) as f32; line(l(*k), 0.22 * (1.0 - v) * (1.0 - v), v); } else { line(l(*k), 0.0, 1.0); } }
                    None => line(if *on { tr("Connected") } else { tr("Disconnected") }, 0.0, 1.0),
                }
                 self.t(name, x, cy + 0.26 * u, end - x, 0.46, 700, Al::L, WHITE.a(a.max(0.7)));
                if let (Some(b), true) = (b, *on) { let c = if *b <= 20 { RED } else { TEXT_GREEN }; let t = if matches!(s.old, Some(Note::Buds(_, None, _))) { (m.now - s.again) * 1000.0 } else { t }; let v = atf(t, &[(0.0, 0.0, Lin), (220.0, 0.0, Lin), (900.0, *b as f64 / 100.0, Spring)]); let k = r(q.x + q.w - e - d, cy - d / 2.0, d, d); bars::draw(p, Style::Ring, k, Some(v), c, m.now); self.t(&b.to_string(), k.x, cy, d, 0.4, 700, Al::M, c); }
            }
            Note::Hear(name, k, b) => self.ears(q, s, name, *k, *b),
            Note::Online(on) => self.row(q, if *on { 0xE774 } else { 0xF384 }, if *on { BLUE } else { RED }, words, WHITE, t),
            Note::Done(id) => self.agent_done(q, id),
            Note::Saved => self.row(q, 0xE73E, TEXT_GREEN, words, TEXT_GREEN, t),
            // the drawing is 233 x 96 and its line 9 wide, so 0.01 P a unit leaves 0.55 P on every side, and the camera above it
            Note::Hello => { let k = 0.01 * u; let zh = crate::lang::zh(); let (mx, w) = if zh { (110.5, 8.2) } else { (116.5, 9.0) }; for l in hello(atf(t, &[(250.0, 0.0, Lin), (1850.0, 1.0, Soft)]), zh) { let l: Vec<_> = l.iter().map(|a| (q.cx() + (a.0 - mx) * k, cy + (a.1 - 52.0) * k)).collect(); p.path(&l, false, Some(w * k), WHITE); } }
            // the app's own icon and its name; what the message says stays private
            Note::Toast(..) => self.msg_head(q, atf(t, &[(120.0, 0.0, Lin), (320.0, 1.0, Out)]), false),
            Note::Text(ic, c, a, b) => {
                if b.is_empty() { self.row(q, *ic, *c, a, WHITE, t) }
                else { if *ic == crate::pip::PIP { p.scaled(Self::pop(t), ix, cy, || crate::pip::show(p, self.m, ix + 0.08 * u, cy + 0.04 * u, 1.3 * u, crate::pip::Mood::of(self.m), t / 1000.0)); } else { p.icon(*ic, ix, cy, 0.7 * u * Self::pop(t), *c); } let x = q.x + q.h; let w = q.x + q.w - 0.55 * u - x; self.t(a, x, cy - 0.27 * u, w, 0.44, 700, Al::L, WHITE); self.t(b, x, cy + 0.27 * u, w, 0.39, 400, Al::L, GREY); }
            }
        }
    }
    pub(crate) fn keys(&mut self, q: R) {
        let (u, p) = (self.u, self.p); let Some((n, b)) = self.m.light else { return }; let l = LIGHTS[(n - 1) as usize]; let c = l.1.unwrap_or(WHITE); let g = 0.6 * u; let (y1, y2) = (q.y + 0.84 * u, q.y + q.h - 0.84 * u); let x = q.x + g + 0.25 * u;
        p.icon(0xE765, x, y1, 0.5 * u, c); self.t(&format!("{}  ·  {} {n}", tr(l.0), if crate::lang::zh() { "方案" } else { "Profile" }), q.x + g + 0.8 * u, y1, 6.0 * u, 0.42, 600, Al::L, WHITE); self.t(&b.to_string(), q.x, y1, q.w - g, 0.42, 600, Al::R, WHITE.a(0.6));
        p.icon(0xE706, x, y2, 0.46 * u, WHITE); let k = r(q.x + g + 0.8 * u, y2 - 0.12 * u, q.w - 2.0 * g - 0.8 * u, 0.24 * u); slide(p, &self.m.knob, k, self.m.seek.unwrap_or(b as f32 / 9.0), u, c, self.m.now); self.hit(r(k.x, k.y - 0.35 * u, k.w, k.h + 0.7 * u), Act::KbLight(0.0));
    }
    /// Face ID setup: the camera in a circle, four arcs that turn blue one by one, and at the end rings that turn into a green tick
    pub(crate) fn enroll(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(e) = &m.enroll else { return }; let age = (m.now - e.at) * 1000.0; let k = if e.end.is_some() { (q.h / (14.2 * u)).min(1.0) } else { atf(age, &[(150.0, 0.7, Lin), (700.0, 1.0, Spring)]) };
        let d = 8.77 * u; let (cx, cy) = (q.cx(), q.y + 1.54 * u + d / 2.0); let end = e.end.map(|x| (x.0, (m.now - x.1) * 1000.0));
        p.scaled(k, q.cx(), q.y, || {
            let c = d * 0.4; p.dot(cx, cy, c, C::rgb(0x202022)); let box_ = r(cx - c, cy - c, c * 2.0, c * 2.0); let done = end.filter(|x| x.0).map(|x| x.1); let soft = done.map_or(0.0, |t| atf(t, &[(0.0, 0.0, Lin), (450.0, 1.0, Out)]));
            if let Some(b) = &e.pic { p.image(b, box_, c, 1.0 - 0.4 * soft); } if let (Some(b), true) = (&e.soft, soft > 0.0) { p.image(b, box_, c, soft); }
            for (i, t) in e.dirs.iter().enumerate() {
                let on = if done.is_some() && t.is_none() { 1.0 } else { t.map_or(0.0, |t| ((m.now - t) / 0.26).clamp(0.0, 1.0) as f32) }; let (a, b) = (WHITE.a(0.35), C::rgb(0x0A84FF)); let mix = |x: f32, y: f32| x + (y - x) * on;
                let v: Vec<_> = (0..=24).map(|n| { let g = (i as f32 * 90.0 - 31.0 + 62.0 * n as f32 / 24.0).to_radians(); (cx + 0.47 * d * g.sin(), cy - 0.47 * d * g.cos()) }).collect(); p.path(&v, false, Some(d * 0.032), C(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3)));
            }
            if let Some(t) = done {
                let g = d * 0.36 / 24.0; let a = atf(t, &[(150.0, 0.0, Lin), (350.0, 1.0, Out), (1150.0, 1.0, Lin), (1300.0, 0.0, Out)]); let z = atf(t, &[(150.0, 0.6, Lin), (600.0, 1.0, Spring)]); let turn = (t / 1400.0 * 360.0) as f32;
                if a > 0.0 { let rings = |p: &Pen| for (i, (c, w, o)) in [(0x64D2FF, 1.3, 1.0), (0x9BE7FF, 1.1, 0.85), (0x0A84FF, 1.1, 0.8)].into_iter().enumerate() {
                    let n = i as f64; let s = atf(t, &[(0.0, 1.0, Lin), (280.0 + 70.0 * n, 0.12, Soft), (560.0 + 140.0 * n, 1.0, Soft), (780.0 + 70.0 * n, 0.2, Soft), (1100.0, 1.0, Spring)]); let o = if i > 0 { o * atf(t, &[(950.0, 1.0, Lin), (1100.0, 0.0, Out)]) } else { o };
                    p.turned(turn + 60.0 * i as f32, s * z, z, cx, cy, || p.ring(cx, cy, 9.0 * g, w * g, C::rgb(c).a(o * a))); }; p.blurred(4.0 * g, |p| rings(p)); rings(p); }
                let f = atf(t, &[(1100.0, 0.0, Lin), (1350.0, 1.0, Out)]); if f > 0.0 { let g0 = g; let n = (48.0 * f).ceil() as i32; let v: Vec<_> = (0..=n).map(|j| { let g = std::f32::consts::TAU * f * j as f32 / n as f32; (cx + 9.0 * g0 * g.sin(), cy - 9.0 * g0 * g.cos()) }).collect(); p.path(&v, false, Some(1.4 * g), GREEN); }
                let f = atf(t, &[(1300.0, 0.0, Lin), (1520.0, 1.0, Out)]); if f > 0.0 { let v = |x: f32, y: f32| (cx + (x - 12.0) * g, cy + (y - 12.0) * g); let mut s = vec![v(7.5, 12.5)]; let a = (f / 0.35).min(1.0); s.push(v(7.5 + 3.3 * a, 12.5 + 3.3 * a)); if f > 0.35 { let b = (f - 0.35) / 0.65; s.push(v(10.8 + 6.0 * b, 15.8 - 6.8 * b)); } p.path(&s, false, Some(1.6 * g), GREEN); }
            }
            let s = match end { Some((true, _)) => tr("Face ID is set up"), Some(_) => "Setup didn't finish - try again", None if e.center => tr("Move your head slowly up, right, down and left to complete the circle"), None => tr("Position your face in the circle") };
            p.para(s, r(q.cx() - 5.04 * u, cy + d / 2.0 + 0.63 * u, 10.07 * u, 2.4 * u), Fam::Text, 0.56 * u, 600, Al::M, WHITE);
        });
    }
    /// the island on the lock screen: lock on the left, what Face ID sees on the right. `q` is the island as it is now
    pub(crate) fn scan(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let (st, at_, was, was_at) = m.scan; let t = (m.now - at_) * 1000.0; let cy = q.cy();
        // ---- the lock ----
        let open = matches!(st, Scan::Yes | Scan::Open); let d = 400.0; let gone = if st == Scan::Open { atf(t, &[(0.0, 1.0, Lin), (150.0, 0.0, Out)]) } else { 1.0 };
        let a = gone; let since = if st == Scan::Open { (m.now - was_at) * 1000.0 } else { t };
        let (k, sx, sy) = if open { (atf(since, &[(0.0, 1.0, Lin), (110.0 + d, 0.88, Out), (450.0 + d, 1.0, Pop)]), atf(since, &[(170.0 + d, 0.0, Lin), (470.0 + d, 4.6, Pop)]), atf(since, &[(120.0 + d, 0.0, Lin), (220.0 + d, -3.0, Out), (480.0 + d, -1.6, Spring)])) } else { (1.0, 0.0, 0.0) };
        let c = WHITE.a(0.95 * a); let g = 0.55 * u / 24.0 * k; let (ox, oy) = (q.x + q.h / 2.0 - 12.0 * g, cy - 12.75 * g); let v = |x: f32, y: f32| (ox + x * g, oy + y * g);
        let mut s = vec![v(7.5 + sx, 11.0 + sy)]; s.extend((0..=16).map(|i| { let a = std::f32::consts::PI * i as f32 / 16.0; v(12.0 + sx - 4.5 * a.cos(), 7.5 + sy - 4.5 * a.sin()) })); s.push(v(16.5 + sx, 11.0 + sy));
        p.path(&s, false, Some(2.4 * g), c); p.rr(r(ox + 4.5 * g, oy + 10.5 * g, 15.0 * g, 12.0 * g), 2.8 * g, c);
        // ---- Face ID, in a 24-unit box centred in the right end ----
        let g = 0.93 * u / 24.0; let (bx, by) = (q.x + q.w - q.h / 2.0, cy); let v = |x: f32, y: f32| (bx + (x - 12.0) * g, by + (y - 12.0) * g);
        let ball = |a: f32, k: f32, lone: f32, age: f64, live: bool| {
            if a <= 0.0 { return; } let breath = if live { swing(age, 1.0, 0.45, 900.0) as f32 } else { 1.0 }; let turn = if live { (age / 1400.0).fract() as f32 * 360.0 } else { 0.0 };
            let rings = |p: &Pen, glow: bool| for (i, (c, w, o)) in [(0x64D2FF, 1.6, 1.0), (0x9BE7FF, 1.3, 0.85), (0x0A84FF, 1.3, 0.8)].into_iter().enumerate() {
                let q = swing(age, 1.0, 0.12, 560.0 + 140.0 * i as f64) as f32; let q = q + (1.0 - q) * lone; let o = if i > 0 { o * (1.0 - lone) } else { o }; let c = if glow { C::rgb(0x40C8FF) } else { C::rgb(c) };
                p.turned(turn + 60.0 * i as f32, q * k, k, bx, by, || p.ring(bx, by, 9.0 * g, w * g, c.a(o * a * breath)));
            };
            p.blurred(5.0 * g, |p| rings(p, true)); rings(p, false);
        };
        let mark = |a: f32, k: f32, frown: f32, c: C, shake: f32| {
            if a <= 0.0 { return; } let c = c.a(a); let w = 1.7 * g; p.scaled(k, bx, by, || {
                for (fx, fy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] { let mut s = vec![v(12.0 - 10.0 * fx, 12.0 - 5.0 * fy)]; s.extend((0..=8).map(|i| { let a = std::f32::consts::FRAC_PI_2 * i as f32 / 8.0; v(12.0 - (7.5 + 2.5 * a.cos()) * fx, 12.0 - (7.5 + 2.5 * a.sin()) * fy) })); s.push(v(12.0 - 5.0 * fx, 12.0 - 10.0 * fy)); p.path(&s, false, Some(w), c); }
                p.moved(shake * g, 0.0, || {
                    for s in [&[(8.0, 8.5), (8.0, 10.5)][..], &[(16.0, 8.5), (16.0, 10.5)], &[(12.5, 8.5), (12.5, 13.5), (11.5, 13.5)]] { p.path(&s.iter().map(|a| v(a.0, a.1)).collect::<Vec<_>>(), false, Some(w), c); }
                    let lip = |y: f32, m: f32, a: f32| if a > 0.0 { p.path(&(0..=10).map(|i| { let t = i as f32 / 10.0; v(8.5 + 7.0 * t, (1.0 - t).powi(2) * y + 2.0 * t * (1.0 - t) * m + t * t * y) }).collect::<Vec<_>>(), false, Some(w), c.a(a)) }; lip(16.2, 19.0, 1.0 - frown); lip(18.0, 15.2, frown);
                });
            });
        };
        let done = |a: f32, k: f32, ring: f32, tick: f32| { if a <= 0.0 { return; } let c = TEXT_GREEN.a(a); p.scaled(k, bx, by, || { p.arc(bx, by, 9.0 * g, 0.0, ring, 1.7 * g, c); if tick > 0.0 {
            let pts = [(7.5f32, 12.5f32), (10.8, 15.8), (16.8, 9.0)]; let mut left = 13.8 * tick; let mut s = vec![v(pts[0].0, pts[0].1)]; for w in pts.windows(2) { let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1); let k = (left / l).min(1.0); s.push(v(w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k)); left -= l; if left <= 0.0 { break; } } p.path(&s, false, Some(1.8 * g), c); } }) };
        let seen = |t: f64| (atf(t, &[(100.0, 0.0, Lin), (300.0, 1.0, Out)]), atf(t, &[(100.0, 0.6, Lin), (560.0, 1.0, Spring)])); let age = (m.now - was_at) * 1000.0; let before = if was == Scan::Seen { seen(age).0 } else { 0.0 };
        match st {
            Scan::Seen => { let (a, k) = seen(t); ball(a, k, 0.0, t, true) }
            Scan::Rest | Scan::Wait => ball(before * atf(t, &[(0.0, 1.0, Lin), (240.0, 0.0, Out)]), atf(t, &[(0.0, 1.0, Lin), (400.0, 0.4, Out)]), 0.0, age, true),
            Scan::No => {
                ball(before * atf(t, &[(0.0, 1.0, Lin), (150.0, 0.0, Out)]), 1.0, 0.0, age, true); let a = atf(t, &[(0.0, 0.0, Lin), (150.0, 1.0, Out), (950.0, 1.0, Lin), (1190.0, 0.0, Out)]); let k = atf(t, &[(0.0, 0.8, Lin), (400.0, 1.0, Spring), (950.0, 1.0, Lin), (1350.0, 0.5, Out)]);
                mark(a, k, atf(t, &[(0.0, 0.0, Lin), (180.0, 1.0, Out)]), GREY.mix(C::rgb(0xAEAEB2), (t / 150.0).clamp(0.0, 1.0) as f32), atf(t, &[(150.0, 0.0, Lin), (260.0, -2.4, Out), (410.0, 2.4, Soft), (560.0, -1.7, Soft), (700.0, 1.0, Soft), (840.0, 0.0, Spring)]));
            }
            Scan::Yes | Scan::Open => {
                // the tick stays 4 s, or until the lock opens
                if st == Scan::Yes { ball(before.max(if was == Scan::Seen { atf(t, &[(0.0, 0.0, Lin), (180.0, 1.0, Lin)]) } else { 0.0 }) * atf(t, &[(180.0, 1.0, Lin), (300.0, 0.0, Out)]), 1.0, atf(t, &[(0.0, 0.0, Lin), (200.0, 1.0, Spring)]), age, t < 1.0); }
                let t = since; done(gone * atf(t, &[(170.0, 0.0, Lin), (230.0, 1.0, Lin), (4000.0, 1.0, Lin), (4150.0, 0.0, Out)]), atf(t, &[(170.0, 0.9, Lin), (550.0, 1.0, Spring)]), atf(t, &[(170.0, 0.0, Lin), (410.0, 1.0, Out)]), atf(t, &[(370.0, 0.0, Lin), (570.0, 1.0, Out)]));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test] fn hello_is_written_from_start_to_end() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 0.1; let points = |v, zh| super::hello(v, zh).concat().len();
        for (zh, from, to, strokes) in [(false, (0.0, 86.0), (233.0, 66.0), 1), (true, (28.6, 8.1), (216.4, 55.7), 7)] {
            assert!(super::hello(0.0, zh).is_empty()); for v in [0.001, 0.5, 1.0] { assert!(near(super::hello(v, zh)[0][0], from)); }
            let all = super::hello(1.0, zh); assert_eq!(all.len(), strokes); assert!(near(*all.last().unwrap().last().unwrap(), to)); assert!(points(0.5, zh) < points(1.0, zh));
        }
    }
}
