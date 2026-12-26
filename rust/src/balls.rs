//! The small balls beside the island: a second live activity on the left, recording, a third one, a notification and the
//! camera / microphone dot on the right. They bud out through a neck of liquid and sink back. From the first FakeLock
//! (MOTION_SPEC.md, "Old island animations"). Lengths are in P, x is measured from the middle of the island.
use crate::{anim::{self, *}, gfx::*, material, model::*, views::*};
use E::*;
pub const BALL: f64 = 0.92;
const GAP: f64 = 0.42;
const REACH: f64 = GAP * 0.98;
/// the room for all the balls of one side
pub const SIDE: f32 = (GAP + 4.0 * BALL + 3.0 * GAP * 0.6) as f32;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dot { Live(Live), Toast, Mic }
/// the left ball: springs, so it can turn round at any moment
#[derive(Default)]
struct Liquid { what: Option<Live>, on: bool, x: f64, v: f64, s: f64, sv: f64, w: f64, wv: f64, neck: bool, hide: bool, clear: f64 }
impl Liquid {
    fn size(&self) -> (f64, f64) { let w = self.w.clamp(-0.05, 0.05); let st = (self.v.abs() * 0.0046).min(0.06); (self.s * (1.0 + st + w), self.s * (1.0 - st * 0.8 - w * 0.8)) }
    fn step(&mut self, dt: f64, edge: f64, half: f64, want: Option<Live>) -> bool {
        if let Some(k) = want { if !self.on { *self = Liquid { on: true, x: edge + BALL * 0.3, s: 0.42, neck: true, ..Default::default() }; } self.what = Some(k); self.hide = false; } else { self.hide = true; }
        if !self.on { return false; } let to = if self.hide { edge + BALL * 0.35 } else { -(half + GAP + BALL / 2.0) }; let ts = if self.hide { 0.55 } else { 1.0 }; let h = dt / 4.0;
        for _ in 0..4 { self.v += (170.0 * (to - self.x) - 16.5 * self.v) * h; self.x += self.v * h; self.sv += (170.0 * (ts - self.s) - 18.2 * self.sv) * h; self.s += self.sv * h; self.wv += (-420.0 * self.w - 10.0 * self.wv) * h; self.w += self.wv * h; }
        let (sx, sy) = self.size(); let gap = edge - (self.x + BALL / 2.0 * sx); self.clear = (gap / (BALL * 0.25)).clamp(0.0, 1.0);
        if self.hide && gap < REACH * 0.75 { self.neck = true; } if self.neck && !self.hide && (gap > REACH || waist(gap, sy, 1.3) < BALL / 2.0 * sy * 0.16) { self.neck = false; self.wv += 1.6; }
        if self.hide && self.x > edge + BALL * 0.15 { *self = Liquid::default(); return true; }
        let still = (self.x - to).abs() < 0.003 && self.v.abs() < 0.03 && (self.s - ts).abs() < 0.003 && self.w.abs() < 0.002 && self.wv.abs() < 0.05; if still { self.x = to; self.v = 0.0; self.s = ts; self.sv = 0.0; self.w = 0.0; self.wv = 0.0; } !still
    }
}
fn waist(gap: f64, s: f64, pow: f64) -> f64 { BALL / 2.0 * s * (1.0 - gap.max(0.0) / REACH).max(0.0).powf(pow) }
/// a ball on the right: timelines
#[derive(Default)]
struct Side { what: Option<Dot>, out: bool, t: f64, x: Vec<K>, sx: Vec<K>, sy: Vec<K>, a: Vec<K>, ia: Vec<K>, is: Vec<K>, to: f64 }
impl Side {
    fn now(&self, k: &[K], rest: f64) -> f64 { if k.is_empty() { rest } else { anim::at(self.t, k) } }
    fn pos(&self) -> f64 { self.now(&self.x, self.to) }
    fn end(&self) -> f64 { [&self.x, &self.sx, &self.sy, &self.a, &self.ia, &self.is].iter().filter_map(|k| k.last()).fold(0.0, |a: f64, k| a.max(k.0)) }
    fn step(&mut self, dt: f64, edge: f64, to: f64, want: Option<Dot>, kind: usize) -> bool {
        match want {
            Some(d) => {
                let fresh = !self.out; let swap = self.out && d == Dot::Toast && self.what != want; self.what = want;
                if fresh || (to - self.to).abs() > 0.001 {
                    let (x0, s0) = if fresh && self.t >= self.end() { (match kind { 1 => to - BALL * 0.9, 2 => edge - BALL / 2.0, _ => edge - BALL * 0.4 }, if kind == 2 { 0.6 } else { 0.4 }) } else { (self.pos(), self.now(&self.sx, 1.0)) };
                    let (w, xe, se) = match kind { 0 => (80.0, 620.0, 540.0), 2 => (0.0, 600.0, 520.0), _ => (120.0, 680.0, 600.0) };
                    if fresh { let toast = kind == 2; self.a = vec![(0.0, 1.0, Lin)]; self.ia = if toast { vec![(420.0, 0.0, Lin), (620.0, 1.0, Out)] } else { vec![] }; self.is = if toast { vec![(240.0, 0.5, Lin), (620.0, 1.0, Spring)] } else { vec![] }; } else { self.ia.clear(); self.is.clear(); }
                    self.t = 0.0; self.x = vec![(w, x0, Lin), (xe, to, Spring)]; self.sx = vec![(w, s0, Lin), (se, 1.0, Spring)]; self.sy = self.sx.clone(); self.to = to; self.out = true;
                } else if swap { self.is = vec![(self.t, 0.6, Lin), (self.t + 380.0, 1.0, Spring)]; }
            }
            None if self.out => {
                self.out = false; let (x, sx, sy) = (self.pos(), self.now(&self.sx, 1.0), self.now(&self.sy, 1.0)); self.t = 0.0; self.is.clear(); let both = |k: Vec<K>| (k.clone(), k);
                match kind {
                    0 => { self.x = vec![(0.0, x, Lin)]; (self.sx, self.sy) = both(vec![(0.0, sx, Lin), (260.0, 0.3, In)]); self.a = vec![(200.0, 1.0, Lin), (260.0, 0.0, Lin)]; }
                    1 => { self.x = vec![(0.0, x, Lin), (260.0, x - BALL * 0.9, In)]; (self.sx, self.sy) = both(vec![(0.0, sx, Lin), (300.0, 0.4, In)]); self.a = vec![(220.0, 1.0, Lin), (300.0, 0.0, Lin)]; }
                    // a drop into a bigger drop: a tiny pull away, then it speeds up and is swallowed
                    2 => { self.ia = vec![(0.0, 1.0, Lin), (160.0, 0.0, Out)]; self.x = vec![(0.0, x, Lin), (90.0, x + 0.065, Out), (400.0, edge - BALL * 0.15, In)]; self.sx = vec![(0.0, sx, Lin), (90.0, 0.96, Out), (300.0, 0.92, In), (400.0, 0.5, In)]; self.sy = vec![(0.0, sy, Lin), (90.0, 1.03, Out), (300.0, 0.8, In), (400.0, 0.35, In)]; self.a = vec![(399.0, 1.0, Lin), (400.0, 0.0, Lin)]; }
                    _ => { self.x = vec![(0.0, x, Lin), (300.0, edge - BALL * 0.4, In)]; (self.sx, self.sy) = both(vec![(0.0, sx, Lin), (320.0, 0.4, In)]); self.a = vec![(240.0, 1.0, Lin), (320.0, 0.0, Lin)]; }
                }
            }
            None => if self.what.is_none() { return false; }
        }
        let on = self.t < self.end(); if on { self.t += dt * 1000.0; } else if !self.out { *self = Side::default(); } on
    }
}
#[derive(Default)]
pub struct Balls { left: Liquid, right: [Side; 4], bump: f64 }
impl Balls {
    /// `half` is where the island is going, `edge` where its side is now
    pub fn step(&mut self, dt: f64, m: &Model, v: View, half: f64, edge: f64) -> bool {
        let page = v.big() || v.page() || v == View::Lock; let mut o = m.order(); let c = v.live(); o.retain(|k| Some(*k) != c);
        if page || v == View::Idle || m.fold.is_some() || (v == View::Note && m.note.as_ref().map_or(true, |n| n.n.hud())) { o.clear(); }
        let rec = o.iter().position(|k| *k == Live::Rec).map(|i| Dot::Live(o.remove(i))); let mut l = o.first().copied(); let mut third = o.get(1).copied();
        if c == Some(Live::Rec) { std::mem::swap(&mut l, &mut third); } // beside the recording the second one stands on the right
        // a ball that is already out stays on its side
        if let Some(k) = self.left.what.filter(|k| !self.left.hide && o.contains(k)) { l = Some(k); third = o.iter().find(|x| **x != k).copied(); }
        let toast = (m.toast.is_some() && c.is_some() && !page).then_some(Dot::Toast); let mic = (m.private.is_some() && v != View::Idle && v != View::Lock).then_some(Dot::Mic);
        let mut on = self.left.step(dt, -edge, half, l); let mut to = half + GAP + BALL / 2.0; let mut e = edge;
        for (i, w) in [rec, third.map(Dot::Live), toast, mic].into_iter().enumerate() {
            let was = self.right[i].out; on |= self.right[i].step(dt, edge, to, w, i); if w.is_some() { to += BALL + GAP * 0.6; } if i == 0 && self.right[0].out { e = self.right[0].pos() + BALL / 2.0; }
            if i == 2 && was && !self.right[2].out { self.bump = 0.001; }
        }
        let _ = e; if self.bump > 0.0 { self.bump += dt * 1000.0; if self.bump > 900.0 { self.bump = 0.0; } on = true; } on
    }
    /// the island swells once when it has swallowed a ball
    pub fn swell(&self) -> f32 { if self.bump > 0.0 { atf(self.bump, &[(330.0, 0.0, Lin), (420.0, BALL * 0.28, Out), (900.0, 0.0, Spring)]) } else { 0.0 } }
    /// a red dot or a spinning ring in a ball needs steady redraws
    pub fn alive(&self, m: &Model) -> bool { self.right.iter().map(|s| s.what).chain([self.left.what.map(Dot::Live)]).any(|d| match d { Some(Dot::Live(Live::Rec)) => true, Some(Dot::Live(Live::Prog)) => m.prog_moves(), _ => false }) }
    /// how far the balls reach to the left and right
    pub fn reach(&self) -> (f32, f32) { let r = self.right.iter().filter(|s| s.out).map(|s| s.pos() + BALL / 2.0).fold(0.0, f64::max); (if self.left.on { (BALL / 2.0 - self.left.x) as f32 } else { 0.0 }, r as f32) }
    /// drawn before the island, so it hides what is still inside
    pub fn draw(&self, p: &Pen, m: &Model, cx: f32, top: f32, u: f32, edge: f64, alpha: f32, hits: &mut Vec<Hit>) {
        let cy = top + 0.5 * u; let b = &self.left; let hit = |x: f64, k: Live| Hit { q: r(cx + (x - BALL / 2.0) as f32 * u, top, BALL as f32 * u, u), act: Act::Ball(k) };
        if b.on { if let Some(k) = b.what {
            let (sx, sy) = b.size(); if b.neck { neck(p, cx, cy, u, -edge, b.x, sx, sy, waist(-edge - (b.x + BALL / 2.0 * sx), sy, 1.3), alpha); }
            ball(p, m, Dot::Live(k), cx + b.x as f32 * u, cy, u, (sx as f32, sy as f32), alpha, b.clear as f32, 1.0); if !b.hide { hits.push(hit(b.x, k)); }
        } }
        for (i, s) in self.right.iter().enumerate() { let Some(d) = s.what else { continue };
            let (x, sx, sy) = (s.pos(), s.now(&s.sx, 1.0), s.now(&s.sy, 1.0)); let a = s.now(&s.a, 1.0) as f32 * alpha; let e = if i == 1 && self.right[0].what.is_some() { self.right[0].pos() + BALL / 2.0 } else { edge };
            let g = x - BALL / 2.0 * sx - e; let w = waist(g, sx, 0.55); if a >= 0.3 && g <= REACH && w >= BALL / 2.0 * sx * 0.14 && x >= e { neck(p, cx, cy, u, e, x, sx, sx, w, alpha); }
            ball(p, m, d, cx + x as f32 * u, cy, u, (sx as f32, sy as f32), a, s.now(&s.ia, 1.0) as f32, s.now(&s.is, 1.0) as f32); if let (Dot::Live(k), true) = (d, s.out) { hits.push(hit(x, k)); }
        }
    }
}
/// two curves from the island's side to the ball, thinnest in the middle
fn neck(p: &Pen, cx: f32, cy: f32, u: f32, edge: f64, x: f64, sx: f64, sy: f64, waist: f64, a: f32) {
    let d = (x - edge).signum(); let rad = BALL / 2.0 * sy; let ax = edge - d * rad * 0.7; let h = (rad * 1.05).min(0.48); let mx = (edge + x - d * BALL / 2.0 * sx) / 2.0;
    let side = |s: f64| (0..=14).map(move |i| { let t = i as f64 / 14.0; let q = |a: f64, b: f64, c: f64| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c; (cx + q(ax, mx, x) as f32 * u, cy + s as f32 * q(h, waist, rad * 0.85) as f32 * u) });
    let mut v: Vec<(f32, f32)> = side(-1.0).collect(); v.extend(side(1.0).collect::<Vec<_>>().into_iter().rev()); p.path(&v, true, None, BLACK.a(a));
}
fn ball(p: &Pen, m: &Model, d: Dot, x: f32, y: f32, u: f32, s: (f32, f32), a: f32, ia: f32, is: f32) {
    let rad = BALL as f32 / 2.0 * u; p.turned(0.0, s.0, s.1, x, y, || material::paint(p, r(x - rad, y - rad, rad * 2.0, rad * 2.0), rad, material::Kind::Island, a));
    let a = a * ia; if a <= 0.0 { return; } let k = s.0.min(s.1) * is; let z = rad * 2.0 * k; let pic = |b: &Bmp, f: f32| p.image(b, r(x - z * f / 2.0, y - z * f / 2.0, z * f, z * f), z * f / 2.0, a);
    match d {
        Dot::Live(Live::Rec) => p.dot(x, y, 0.15 * u * k, RED.a(a * pulse(m.now))),
        Dot::Live(Live::Media) => match &m.art { Some(b) => pic(b, 0.84), None => p.icon(0xE8D6, x, y, 0.42 * u * k, WHITE.a(a)) },
        Dot::Live(Live::Ai) => logo(p, m.agent().map_or("claude", |g| &g.id), x, y, 0.46 * u * k, a, 0.0),
        Dot::Live(Live::Duo) => p.layer(r(x - rad, y - rad, 2.0 * rad, 2.0 * rad), rad, a, || crate::pip::show(p, m, x, y + 0.06 * u, 0.62 * u * k, crate::pip::Mood::of(m), 0.0)),
        Dot::Live(Live::Timer) => p.icon(0xE916, x, y, 0.5 * u * k, ORANGE.a(a)),
        Dot::Live(Live::Prog) => if let Some(g) = m.prog() { crate::live::ring(p, x, y, 0.56 * u * k, g.shown(m.now), C::rgb(0x34C759).a(a), m.now) },
        Dot::Toast => { let z = 0.62 * u * k; crate::notes::tile(p, m, &m.toast_app, r(x - z / 2.0, y - z / 2.0, z, z), 0.24, a) }
        Dot::Mic => if let Some((c, _)) = m.private { p.dot(x, y, 0.13 * u * k, c.a(a)) },
    }
}
/// the recording dot: full, down to 35 % and back
pub fn pulse(now: f64) -> f32 { anim::swing(now * 1000.0, 1.0, 0.35, 700.0) as f32 }
/// the monster of Claude Code, `s` wide. While it works it walks: one leg of each pair is up, then the other
pub fn monster(p: &Pen, x: f32, y: f32, s: f32, c: C, turn: f64) {
    // place and size in its 14 x 10 pixels: the head, between and beside the eyes, the arms, the body
    const BODY: [(f32, f32, f32, f32); 6] = [(2.0, 0.0, 10.0, 2.2), (2.0, 2.0, 2.0, 2.2), (5.0, 2.0, 4.0, 2.2), (10.0, 2.0, 2.0, 2.2), (0.0, 4.0, 14.0, 2.2), (2.0, 6.0, 10.0, 2.0)]; let k = s / 14.0; let step = (turn != 0.0).then(|| (turn * 14.0).rem_euclid(2.0) as usize); let (x, y) = (x - 7.0 * k, y - 5.0 * k - if step == Some(1) { 0.4 * k } else { 0.0 });
    for (a, b, w, h) in BODY { p.rr(r(x + a * k, y + b * k, w * k, h * k), 0.0, c); }
    for (i, a) in [3.0, 5.0, 8.0, 10.0].into_iter().enumerate() { let h = if step.map_or(false, |n| i % 2 == n) { 1.0 } else { 2.0 }; p.rr(r(x + a * k, y + 7.8 * k, k, (h + 0.2) * k), 0.0, c); }
}
pub fn logo(p: &Pen, id: &str, x: f32, y: f32, s: f32, a: f32, turn: f64) {
    if id.starts_with("claude") { return monster(p, x, y, s * 1.2, CLAY.a(a), turn); }
    let (g, c) = match id { "gemini" => ("\u{2726}", 0x8AB4F8), "antigravity" => ("\u{25B2}", 0x4C8DF6), "copilot" => ("\u{25C9}", 0xA371F7), _ => ("\u{25CF}", 0xEBEBF5) }; p.text(g, r(x - s, y - s, s * 2.0, s * 2.0), Fam::Text, s * 0.85, 400, Al::M, C::rgb(c).a(a));
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(b: &mut Balls, m: &Model, v: View, half: f64, s: f64) -> bool { let mut on = false; for _ in 0..(s * 144.0) as i32 { on = b.step(1.0 / 144.0, m, v, half, half); } on }
    #[test] fn the_second_activity_buds_out_settles_and_sinks_back() {
        let mut m = Model::default(); m.track(&[Live::Media]); m.track(&[Live::Media, Live::Timer]); assert_eq!(m.order(), [Live::Timer, Live::Media]); let mut b = Balls::default();
        run(&mut b, &m, View::Timer, 3.43, 0.02); assert!(b.left.neck); assert!(!run(&mut b, &m, View::Timer, 3.43, 2.0)); assert!(!b.left.neck && (b.left.x + 3.43 + GAP + BALL / 2.0).abs() < 1e-9 && b.left.s == 1.0);
        m.track(&[Live::Timer]); assert!(!run(&mut b, &m, View::Timer, 3.43, 2.0)); assert!(!b.left.on);
    }
    #[test] fn recording_and_a_third_one_stand_on_the_right_without_touching() {
        let mut m = Model::default(); for k in [&[Live::Rec][..], &[Live::Rec, Live::Media], &[Live::Rec, Live::Media, Live::Ai], &[Live::Rec, Live::Media, Live::Ai, Live::Timer]] { m.track(k); } let mut b = Balls::default(); assert!(!run(&mut b, &m, View::Timer, 3.43, 2.0));
        assert_eq!(b.left.what, Some(Live::Ai)); assert_eq!(b.right[1].what, Some(Dot::Live(Live::Media))); assert!(b.right[1].pos() - b.right[0].pos() > BALL); assert!(b.right[0].pos() - BALL / 2.0 - 3.43 > 0.4);
        assert!(!run(&mut b, &m, View::Player, 4.7, 2.0)); assert!(!b.left.on && b.right.iter().all(|s| s.what.is_none()));
    }
}
