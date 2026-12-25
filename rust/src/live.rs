//! The pills of the longer activities (recording, agents, copies, timer) and the small pages they open into, with the
//! motion of the first FakeLock (MOTION_SPEC.md, "Old island animations"). `age` is the time since the pill came, in ms.
use crate::{anim::*, balls::{logo, pulse}, gfx::*, lang::tr, model::*, views::*};
use E::*;
const FILL: C = C::rgb(0x34C759);
const AMBER: C = C::rgb(0xFF9F0A);
/// minutes across the visible ruler
const SPAN: f32 = 32.0;
pub const RULER: f32 = 9.45 - 2.0 * EDGE;
/// the icon a copy or download starts with
fn prog_icon(g: &Prog) -> u32 { match g.title.as_str() { "Quick Share" => 0xE72D, "Copying" | "Done" => 0xE8C8, _ => 0xE896 } }
/// the ring of the first FakeLock; unknown amount = a quarter that turns once in 900 ms
pub fn ring(p: &Pen, x: f32, y: f32, d: f32, t: Option<f32>, c: C, now: f64) { let w = d * 0.16; let rad = (d - w) / 2.0; p.ring(x, y, rad, w, c.a(0.2)); match t { Some(t) => p.arc(x, y, rad, 0.0, t, w, c), None => p.arc(x, y, rad, (now / 0.9).fract() as f32, 0.28, w, c) } }
/// the unlock tick: the circle draws itself, then the tick
fn tick(p: &Pen, x: f32, y: f32, d: f32, t: f64, c: C) {
    let g = d / 24.0; p.arc(x, y, 9.0 * g, 0.0, atf(t, &[(60.0, 0.0, Lin), (240.0, 1.0, Out)]), 1.8 * g, c); let k = atf(t, &[(190.0, 0.0, Lin), (360.0, 1.0, Out)]) * 13.7; if k <= 0.0 { return; }
    let v = |a: f32, b: f32| (x + (a - 12.0) * g, y + (b - 12.0) * g); let mut l = vec![v(7.5, 12.5)]; let f = (k / 4.67).min(1.0); l.push(v(7.5 + 3.3 * f, 12.5 + 3.3 * f)); if k > 4.67 { let f = (k - 4.67) / 9.03; l.push(v(10.8 + 6.0 * f, 15.8 - 6.8 * f)); } p.path(&l, false, Some(2.0 * g), c);
}
impl Ui<'_, '_> {
    /// the star and one number; everything else is on the page
    pub(crate) fn agent(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(a) = m.agent() else { return }; let (cy, x1) = (q.cy(), q.x + q.w - self.end(q)); let turn = if a.work == Work::Working { m.now / 6.0 } else { 0.0 };
        logo(p, &a.id, q.x + q.h / 2.0, cy, 0.62 * u, 1.0, turn); let wait = |s: &str, c: C| { self.label(s, x1, cy, 0.42, c.a(swing(m.now * 1000.0, 1.0, 0.55, 650.0) as f32)); };
        match a.work { Work::Approval => wait(tr("Approve"), AMBER), Work::Input => wait(tr("Answer"), C::rgb(0x0A84FF)), _ => { self.label(&a.tokens.map_or_else(|| mmss(m.now - a.since), short_count), x1, cy, 0.42, if a.id == "claude" { CLAY } else { AMBER }); } }
    }
    pub(crate) fn agent_done(&self, q: R, id: &str) { logo(self.p, id, q.x + q.h / 2.0, q.cy(), 0.62 * self.u, 1.0, 0.0); self.label(tr("Done"), q.x + q.w - self.end(q), q.cy(), 0.42, WHITE); }
    pub(crate) fn rec(&self, q: R) {
        let (u, m) = (self.u, self.m); let a = atf(self.age, &[(150.0, 0.0, Lin), (350.0, 1.0, Out)]); self.p.dot(q.x + q.h / 2.0, q.cy(), 0.15 * u, RED.a(a * pulse(m.now))); self.label(&mmss(m.now - m.rec.unwrap_or(m.now)), q.x + q.w - self.end(q), q.cy(), 0.4, WHITE.a(a));
    }
    pub(crate) fn prog(&self, q: R) {
        let (u, m) = (self.u, self.m); let Some(g) = m.prog() else { return }; self.p.icon(prog_icon(g), q.x + q.h / 2.0, q.cy(), 0.44 * u * Self::pop(self.age), WHITE); ring(self.p, q.x + q.w - q.h / 2.0, q.cy(), 0.56 * u, g.shown(m.now), FILL, m.now);
        let n = m.progs.iter().filter(|p| !p.done).count(); if n > 1 { self.label(&n.to_string(), q.x + q.w - 0.96 * u, q.cy(), 0.24, FILL); }
    }
    pub(crate) fn prog_done(&self, q: R) { let u = self.u;
        // a file that went out: its picture and its name
        if let (Some(f), Some(g)) = (&self.m.x.file, self.m.progs.iter().find(|p| p.done && p.id == "qs")) { let d = 1.1 * u; let e = (q.h - d) / 2.0; let b = r(q.x + e, q.y + e, d, d); match &self.m.x.thumb { Some(t) => self.p.image_fit(t, b, 0.28 * u, 1.0), None => { self.p.rr(b, 0.28 * u, WHITE.a(0.14)); self.p.icon(0xE8A5, b.cx(), b.cy(), 0.6 * u, WHITE); } } let x = b.x + d + 0.32 * u; let w = q.x + q.w - q.h - x; self.t(tr("Quick Share"), x, q.cy() - 0.27 * u, w, 0.42, 700, Al::L, WHITE); self.t(&f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), x, q.cy() + 0.3 * u, w, 0.38, 400, Al::L, C::rgb(0x98989D)); return tick(self.p, q.x + q.w - q.h / 2.0, q.cy(), 1.0 * u, (self.m.now - g.at) * 1000.0, FILL); }
        if let Some(g) = self.m.progs.iter().find(|p| p.done) { self.p.icon(prog_icon(g), q.x + q.h / 2.0, q.cy(), 0.44 * u, WHITE); tick(self.p, q.x + q.w - q.h / 2.0, q.cy(), 0.78 * u, (self.m.now - g.at) * 1000.0, FILL); } }
    /// name and bar; one inset on all sides
    pub(crate) fn prog_x(&self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let done = m.progs.iter().find(|p| p.done); let Some(g) = m.prog().or(done) else { return }; let d = 0.9 * u; let e = (q.h - d) / 2.0; let cy = q.cy();
        p.dot(q.x + e + d / 2.0, cy, d / 2.0, WHITE.a(0.12)); p.icon(prog_icon(g), q.x + e + d / 2.0, cy, 0.46 * u, WHITE); let x = q.x + e + d + 0.3 * u;
        let s = g.shown(m.now).map_or(g.sub.clone(), |t| format!("{:.0}%", t * 100.0)); let end = self.label(&s, q.x + q.w - e - 0.1 * u, cy, 0.42, FILL) - 0.3 * u; let n = m.progs.iter().filter(|p| !p.done).count();
        self.t(&if n > 1 { format!("{}  +{}", tr(&g.title), n - 1) } else { tr(&g.title).into() }, x, cy - 0.2 * u, end - x, 0.42, 600, Al::L, WHITE); let b = r(x, cy + 0.22 * u, end - x, 0.14 * u); p.rr(b, 0.07 * u, FILL.a(0.2));
        // no known size: a soft pulse instead of a made-up amount
        match g.shown(m.now) { Some(t) => p.rr(r(b.x, b.y, (b.w * t).max(b.h), b.h), 0.07 * u, FILL), None => p.rr(b, 0.07 * u, FILL.a(swing(m.now * 1000.0, 0.35, 1.0, 700.0) as f32)) }
    }
    pub(crate) fn prog_done_x(&self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(g) = m.progs.iter().find(|p| p.done) else { return }; let d = 0.9 * u; let e = (q.h - d) / 2.0; let cy = q.cy(); let x = q.x + e + d + 0.3 * u; let b = 1.15 * u; let bx = q.x + q.w - q.h / 2.0; let end = bx - b / 2.0 - 0.35 * u;
        p.dot(q.x + e + d / 2.0, cy, d / 2.0, WHITE.a(0.12)); p.icon(prog_icon(g), q.x + e + d / 2.0, cy, 0.46 * u, WHITE); self.t(tr(&g.title), x, cy - 0.44 * u, end - x, 0.42, 600, Al::L, WHITE); self.t(tr("Finished"), x, cy + 0.06 * u, end - x, 0.42, 500, Al::L, FILL); p.rr(r(x, cy + 0.42 * u, end - x, 0.14 * u), 0.07 * u, FILL);
        let k = atf(self.age, &[(120.0, 0.4, Lin), (560.0, 1.0, Spring)]); p.dot(bx, cy, b / 2.0 * k, FILL); let g = b / 24.0 * k; p.path(&[(bx - 4.5 * g, cy + 0.5 * g), (bx - 1.2 * g, cy + 3.8 * g), (bx + 4.8 * g, cy - 3.0 * g)], false, Some(2.4 * g), WHITE);
    }
    pub(crate) fn timer(&self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let (s, a) = self.count(); ring_back(p, q.x + q.h / 2.0, q.cy(), 0.56 * u, m.timer_part(), AMBER); self.label(&s, q.x + q.w - self.end(q), q.cy(), 0.42, AMBER.a(a));
    }
    fn count(&self) -> (String, f32) { let m = self.m; match m.timer_done { Some(t) => (tr("Done").into(), 0.45 + 0.55 * (((m.now - t) * 2.5).cos().abs() as f32)), None => (mmss(m.timer_left().unwrap_or(0.0).ceil()), if m.timer_paused.is_some() { 0.55 } else { 1.0 }) } }
    pub(crate) fn timer_x(&mut self, q: R) {
        let (u, m) = (self.u, self.m); let d = 1.0 * u; let e = (q.h - d) / 2.0; let cy = q.cy(); let mut x = q.x + e + d / 2.0; let (s, a) = self.count();
        if m.timer_done.is_none() { self.button(x, cy, d / 2.0, Act::TimerPause, if m.timer_paused.is_some() { 0xF5B0 } else { 0xF8AE }, AMBER.a(0.36), AMBER); x += d + 0.22 * u; } self.button(x, cy, d / 2.0, Act::TimerStop, 0xE711, WHITE.a(0.25), WHITE);
        let w = self.p.g.text_w(&s, Fam::Text, 0.9 * u, 500); let x1 = q.x + q.w - e; self.t(&s, x1 - w - 2.0, cy, w + 3.0, 0.9, 500, Al::L, AMBER.a(a)); self.label(tr(if m.x.rest { "Break" } else { "Focus" }), x1 - w - 0.18 * u, cy + 0.18 * u, 0.42, AMBER);
    }
    /// the minute ruler: it slides under a fixed mark, every minute ticks
    pub(crate) fn timer_set(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; let k = r(q.x + e, q.y + e, RULER * u, 0.86 * u); let px = k.w / SPAN; let at = m.ruler.drawn() as f32; let n = m.ruler.minute();
        for i in ((at - SPAN / 2.0).floor() as i32).max(0)..=((at + SPAN / 2.0).ceil() as i32).min(180) {
            let x = k.cx() + (i as f32 - at) * px; let f = ((x - k.x) / k.w).clamp(0.0, 1.0); let a = (f.min(1.0 - f) / 0.18).min(1.0); if a <= 0.0 { continue; } let big = i % 5 == 0; let (w, h) = ((0.055 * u).max(2.0), 0.95 * u * if big { 0.5 } else { 0.44 });
            p.rr(r(x - w / 2.0, k.y + k.h - h, w, h), w / 2.0, AMBER.a(a * if i <= n { 1.0 } else { 0.35 })); if big { self.t(&i.to_string(), x - u, k.y + 0.1 * u, 2.0 * u, 0.42, 600, Al::M, AMBER.a(0.85 * a)); }
        }
        let y = k.y + k.h + 0.08 * u; let w = 0.11 * u; p.path(&[(k.cx() - w, y + w), (k.cx() + w, y + w), (k.cx(), y)], true, None, AMBER); self.hit(k, Act::Ruler);
        // this page keeps the scale of the pill, so its controls are made a little larger: their words are as large as the others on a small page
        self.u = u * 0.42 / 0.38; let h = 0.8 * self.u; let gap = 0.16 * u; let cy = q.y + q.h - e - h / 2.0; let s = mmss(n as f64 * 60.0);
        // room for the longest time, so nothing moves while you turn the ruler
        let tw = p.g.text_w("0:00:00", Fam::Text, 0.8 * u, 400); self.button(q.x + e + h / 2.0, cy, h / 2.0, Act::TimerSet(0), 0xF5B0, AMBER.a(0.36), AMBER); let x = q.x + e + h + gap; let bell = if m.rem_on { h + gap } else { 0.0 };
        let w = self.segment(Seg::Focus, x, cy, q.x + q.w - e - tw - 0.24 * u - bell - x, &[tr("Focus"), tr("Break")], Some(AMBER)); if m.rem_on { self.button(x + w + gap + h / 2.0, cy, h / 2.0, Act::Tab(View::Remind), 0xEA8F, GREYS.0, WHITE); }
        self.u = u; self.t(&s, q.x, cy, q.w - e, 0.8, 400, Al::R, AMBER);
    }
}
/// the timer's ring empties the other way round
fn ring_back(p: &Pen, x: f32, y: f32, d: f32, t: f32, c: C) { let w = d * 0.16; let rad = (d - w) / 2.0; p.ring(x, y, rad, w, c.a(0.25)); p.arc(x, y, rad, 1.0 - t, t, w, c); }
