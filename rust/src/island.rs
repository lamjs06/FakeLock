//! One shape that morphs. Big pages use the springs of MOTION_SPEC.md (content out in 35 ms, empty box, content in over 65 ms;
//! closing goes through a 1.95P blob). Pills, messages and the lock use the timelines of the first FakeLock.
//! Every change starts from the current size and speed.
use crate::{balls::Balls, drop::{smooth, Knob}, anim::{self, E::{self, InOut, Lin, Out, Pop}, K}, gfx::*, material, model::*, spring::*, views::*};
const BLOB: f32 = 1.95;
/// the tab bar on its way out and back
const DRIP: Kind = Kind { response: 0.55, damping: 0.66 }; const FILM: Kind = Kind { response: 1.1, damping: 0.58 }; const SINK: Kind = Kind { response: 0.2, damping: 1.0 };
/// a running timeline: width, height, new content, old content
struct Flow { t: f64, w: Vec<K>, h: Vec<K>, fin: Vec<K>, fout: Vec<K>, shake: bool }
pub struct Island { /// where the glass lies behind the open page and its tab bar: place, corner, how much
    pub glass: [(R, f32, f32); 2], pub cur: View, prev: Option<View>, w: Spring, h: Spring, rad: Spring, fin: Fade, fout: Fade, tabs: Fade, /// the tab bar drips out of the island and sinks back into it; its drop of glass, and where the bar is now
    drip: Spring, pub tab: Knob, pub bar: R, pub held: bool, /// the film of the welcome tour: the bar drops later and slower
    pub film: bool, lift: Spring, then: Option<View>, flow: Option<Flow>, note: Option<Shown>, gone: Option<Shown>, scan: Scan, balls: Balls, /// when this view and the one before it came
    came: f64, went: f64, /// a swipe: the content slides this way
    pub slide: f32, /// how many tabs the bar has
    pub n: usize, pub hits: Vec<Hit>, pub hover: Option<Act>, pub over: bool, pub shown: Fade }
fn round(h: f64) -> f64 { (h / 2.0).min(1.05) }
impl Island {
    pub fn new() -> Self { Island { glass: Default::default(), cur: View::Idle, prev: None, w: Spring::at(BLOB as f64), h: Spring::at(1.0), rad: Spring::at(0.5), fin: Fade::at(1.0), fout: Fade::at(0.0), tabs: Fade::at(0.0), drip: Spring::at(0.0), tab: Knob::at(0.0), bar: r(0.0, 0.0, 0.0, 0.0), held: false, film: false, lift: Spring::at(0.0), then: None, flow: None, note: None, gone: None, scan: Scan::Rest, balls: Balls::default(), came: -9.0, went: -9.0, slide: 0.0, n: 3, hits: vec![], hover: None, over: false, shown: Fade::at(1.0) } }
    pub fn busy_view(&self) -> View { self.then.unwrap_or(self.cur) }
    /// true when it starts to move
    pub fn go(&mut self, v: View, m: &Model) -> bool {
        if v == self.busy_view() {
            if v == View::Note { return self.message(m); } if v == View::Lock { return self.lock(m); }
            if self.then.is_none() && self.flow.is_none() { let z = v.size(m); let was = (self.w.to, self.h.to); self.size(z); return was != (self.w.to, self.h.to); } return false;
        }
        let was = self.cur; let hud = |n: &Option<Shown>, v: View| v == View::Note && n.as_ref().map_or(false, |n| n.n.hud()); let was_hud = hud(&self.note, was);
        if self.then.is_none() { self.prev = Some(was); self.gone = if was == View::Note { self.note.take() } else { None }; }
        if v == View::Note { self.note = m.note.clone(); } if !v.tabs() { self.tabs.go(0.0, 35.0, 0.0); } self.cur = v; self.then = None; self.went = self.came; self.came = m.now;
        if was.big() || v.big() {
            self.flow = None; if self.prev == Some(was) { self.fout.x = self.fin.x; self.fout.go(0.0, 35.0, 0.0); self.fin = Fade::at(0.0); }
            // a closing page goes through the small blob first
            if was.big() && !v.big() { self.then = Some(v); self.size((BLOB, 1.0, 0.5)); } else { self.arrive(v, m, 70.0); }
        } else if v == View::Enroll || was == View::Enroll {
            // the big card of the old app: it springs out of the island and shrinks back into it with everything on it
            let to = v.size(m); let (w, h) = (to.0 as f64, to.1 as f64); self.rad.go_auto(to.2 as f64);
            if v == View::Enroll { self.play(vec![(700.0, w, E::Spring)], vec![(650.0, h, E::Spring)], vec![(200.0, 0.0, Lin), (450.0, 1.0, Out)], vec![(0.0, 1.0, Lin), (120.0, 0.0, Out)]) }
            else { self.play(vec![(600.0, w, E::Spring)], vec![(600.0, h, E::Spring)], vec![(350.0, 0.0, Lin), (550.0, 1.0, Out)], vec![(250.0, 1.0, Lin), (450.0, 0.0, Out)]) }
        } else { let to = v.size(m); self.morph(to, was == View::Idle, v == View::Idle, was != View::Lock && v != View::Lock && was_hud != hud(&self.note, v)); }
        if v == View::Lock { self.scan = Scan::Rest; } true
    }
    /// a new message while one is up, or the same one again
    fn message(&mut self, m: &Model) -> bool {
        let Some(n) = &m.note else { return false }; if self.note.as_ref() == Some(n) { return false; } if self.then.is_some() { self.note = Some(n.clone()); return true; }
        if self.note.as_ref().map_or(false, |o| o.at == n.at) {
            let quiet = n.n.level().is_some(); self.note = Some(n.clone()); if quiet { return true; } let (w, h) = n.n.size(); let (w, h) = (w as f64, h as f64);
            self.play(vec![(90.0, w * 1.02, Out), (420.0, w, Pop)], vec![(90.0, h * 1.06, Out), (420.0, h, Pop)], vec![(0.0, 1.0, Lin)], vec![(0.0, 0.0, Lin)]);
        } else { let via = self.note.as_ref().map_or(false, |o| o.n.hud() != n.n.hud()); self.gone = self.note.replace(n.clone()); self.prev = Some(View::Note); self.morph(View::Note.size(m), false, false, via); }
        true
    }
    fn morph(&mut self, to: (f32, f32, f32), fresh: bool, close: bool, via: bool) {
        let (w, h) = (to.0 as f64, to.1 as f64); let early = 1.0 + (h - 1.0) * 0.3;
        if close { return self.play(vec![(80.0, self.w.x, Lin), (520.0, w, E::Spring)], vec![(60.0, self.h.x, Lin), (460.0, h, E::Spring)], vec![(300.0, 0.0, Lin), (460.0, 1.0, Out)], vec![(0.0, 1.0, Lin), (120.0, 0.0, Out)]); }
        let out = vec![(0.0, 1.0, Lin), (140.0, 0.0, Out)];
        if fresh { self.play(vec![(560.0, w, Pop)], vec![(120.0, early, Out), (560.0, h, Pop)], vec![(140.0, 0.0, Lin), (320.0, 1.0, Out)], out) }
        else if via { self.play(vec![(260.0, BLOB as f64, InOut), (820.0, w, Pop)], vec![(260.0, 1.0, InOut), (380.0, early, Out), (820.0, h, Pop)], vec![(330.0, 0.0, Lin), (500.0, 1.0, Out)], out) }
        else { self.play(vec![(560.0, w, Pop)], vec![(560.0, h, Pop)], vec![(40.0, 0.0, Lin), (220.0, 1.0, Out)], out) }
    }
    /// the size steps start from wherever the island is now
    fn play(&mut self, mut w: Vec<K>, mut h: Vec<K>, fin: Vec<K>, fout: Vec<K>) { w.insert(0, (0.0, self.w.x, Lin)); h.insert(0, (0.0, self.h.x, Lin)); self.fin = Fade::at(anim::at(0.0, &fin)); self.fout = Fade::at(anim::at(0.0, &fout)); self.flow = Some(Flow { t: 0.0, w, h, fin, fout, shake: false }); }
    fn lock(&mut self, m: &Model) -> bool {
        let s = m.scan.0; if s == self.scan || self.then.is_some() { return false; } let was = std::mem::replace(&mut self.scan, s); let (rw, rest) = (View::Lock.size(m).0 as f64, BLOB as f64); let (w, h) = (self.w.x, self.h.x);
        let (kw, kh) = match s {
            Scan::Wait if was == Scan::Seen => return true, Scan::Wait | Scan::Seen => { if was == Scan::Wait || was == Scan::Seen { return true; } (vec![(620.0, 5.17, E::Spring)], vec![(560.0, 1.6, E::Spring)]) }
            Scan::Rest => (vec![(560.0, rw, E::Spring)], vec![(500.0, 1.0, E::Spring)]),
            Scan::No => (vec![(950.0, w.max(5.17), E::Spring), (1510.0, rw, E::Spring)], vec![(950.0, h.max(1.6), E::Spring), (1450.0, 1.0, E::Spring)]),
            Scan::Yes => (vec![(600.0, w.max(5.17), E::Spring), (4000.0, w.max(5.17), Lin), (4560.0, rw, E::Spring)], vec![(600.0, h.max(1.6), E::Spring), (4000.0, h.max(1.6), Lin), (4500.0, 1.0, E::Spring)]),
            Scan::Open => (vec![(500.0, rest, Out)], vec![(450.0, 1.0, E::Spring)]),
        };
        let (a, b) = (self.fin.x, self.fout.x); self.play(kw, kh, vec![(0.0, a, Lin), (150.0, 1.0, Lin)], vec![(0.0, b, Lin), (100.0, 0.0, Lin)]); if let Some(f) = &mut self.flow { f.shake = s == Scan::No; } true
    }
    fn size(&mut self, s: (f32, f32, f32)) { self.w.go_auto(s.0 as f64); self.h.go_auto(s.1 as f64); self.rad.go_auto(s.2 as f64); }
    fn arrive(&mut self, v: View, m: &Model, wait: f64) { self.size(v.size(m)); self.fin.go(1.0, 65.0, wait); if v.tabs() { self.tabs.go(1.0, 65.0, wait + if self.film { 200.0 } else { 17.0 }); } }
    /// true while anything still moves
    pub fn step(&mut self, dt: f64, m: &Model) -> bool {
        self.n = tabs(m); let mut on = self.lift.step(dt);
        if let Some(f) = &mut self.flow {
            f.t += dt * 1000.0; let end = [&f.w, &f.h, &f.fin, &f.fout].iter().filter_map(|k| k.last()).fold(0.0, |a: f64, k| a.max(k.0));
            // the springs keep position and speed, so a page opened now goes on from here
            for (s, k) in [(&mut self.w, &f.w), (&mut self.h, &f.h)] { let x = anim::at(f.t, k); s.v = if dt > 0.0 { (x - s.x) / dt } else { 0.0 }; s.x = x; s.to = x; }
            self.rad.set(round(self.h.x)); self.fin = Fade::at(anim::at(f.t, &f.fin)); self.fout = Fade::at(anim::at(f.t, &f.fout)); if f.t >= end { self.flow = None; self.w.v = 0.0; self.h.v = 0.0; } on = true;
        } else { for s in [&mut self.w, &mut self.h, &mut self.rad] { on |= s.step(dt); } }
        for f in [&mut self.fin, &mut self.fout, &mut self.tabs, &mut self.shown] { on |= f.step(dt); }
        let out = (self.tabs.x > 0.0 && self.tabs.to > 0.0) as u8 as f64; if self.drip.to != out { self.drip.go(out, if out > 0.0 { if self.film { FILM } else { DRIP } } else { SINK }); } on |= self.drip.step(dt);
        if self.cur.tabs() { let n = tab_of(self.cur) as f64; if self.drip.x <= 0.0 { self.tab = Knob::at(n) } else if !self.held { self.tab.go(n) } } on |= self.tab.step(dt);
        if let Some(v) = self.then { if (self.w.x - BLOB as f64).abs() < 0.12 && self.h.x < 1.15 { self.then = None; self.arrive(v, m, 130.0); } on = true; }
        if self.fout.x <= 0.0 { self.prev = None; self.gone = None; }
        let (v, half) = if self.then.is_some() { (View::Lock, BLOB as f64 / 2.0) } else { (self.cur, self.flow.as_ref().map_or(self.w.to, |f| f.w.last().map_or(0.0, |k| k.1)) / 2.0) }; on |= self.balls.step(dt, m, v, half, self.w.x / 2.0);
        if (m.now - self.came) > 0.45 { self.slide = 0.0; } on || self.running(m)
    }
    /// the content itself moves at full speed: a message coming in, the Face ID rings, the opening lock
    fn running(&self, m: &Model) -> bool { match self.cur { View::Note => self.note.as_ref().map_or(false, |n| n.busy(m.now) || matches!(n.n, Note::Buds(..)) && m.buds_mode.as_ref().map_or(false, |b| m.now - b.3 < 0.4)), View::Lock => { let t = m.now - m.scan.1; match m.scan.0 { Scan::Seen => true, Scan::Rest => t < 0.5, Scan::Wait => false, Scan::No => t < 1.5, Scan::Yes => t < 4.8, Scan::Open => t < 0.7 } } View::Enroll => m.enroll.as_ref().map_or(false, |e| m.now - e.at < 0.8 || e.dirs.iter().flatten().any(|t| m.now - t < 0.3) || e.end.map_or(false, |x| m.now - x.1 < 1.7)), View::Buds => m.ear.lift.x > 0.0 || m.now - m.ear_no < 3.1 || m.buds_mode.as_ref().map_or(false, |b| m.now - b.3 < 1.5), View::Idle => m.private.map_or(false, |p| m.now - p.1 < 0.35), View::Glance => Ui::rolls(m) || m.now - self.came < 0.6, View::ProgDone => m.progs.iter().any(|p| p.done && m.now - p.at < 0.4), _ => m.now - self.came < 0.6 && !self.cur.big() } }
    pub fn set_over(&mut self, o: bool) { if o != self.over { self.over = o; self.lift.go(if o && !self.cur.big() { 1.0 } else { 0.0 }, Kind { response: 0.3, damping: 1.0 }); } }
    /// needs steady redraws although nothing changes size
    pub fn alive(&self, m: &Model) -> bool {
        let play = m.media.as_ref().map_or(false, |k| k.playing);
        self.balls.alive(m) || match self.cur { View::Music | View::Player | View::Home | View::Lyrics => play, View::Agent | View::Agents => m.agent().map_or(false, |a| a.work == Work::Working), View::Prog | View::ProgX => m.prog_moves(), View::Rec => true, View::Tray => m.drag, View::Timer | View::TimerX => m.timer_done.is_some(), _ => false }
    }
    pub fn rect(&self, cx: f32, top: f32, u: f32) -> R {
        let l = self.lift.x as f32; let (w, h) = ((self.w.x as f32 + 0.47 * l + self.balls.swell()) * u, (self.h.x as f32 + 0.13 * l) * u);
        let dx = self.flow.as_ref().filter(|f| f.shake).map_or(0.0, |f| 0.28 * u * anim::atf(f.t, &[(150.0, 0.0, Lin), (200.0, -1.0, Lin), (270.0, 1.0, Lin), (340.0, -0.8, Lin), (410.0, 0.6, Lin), (480.0, -0.3, Lin), (580.0, 0.0, Out)])); r(cx - w / 2.0 + dx, top, w, h)
    }
    pub fn draw(&mut self, p: &Pen, m: &Model, cx: f32, top: f32, u: f32) {
        let q = self.rect(cx, top, u); let rad = (self.rad.x as f32 * u).min(q.h / 2.0).max(if self.h.x < 1.4 { q.h / 2.0 } else { 0.0 }); let mut hits = vec![];
        let a = self.shown.x as f32; self.glass = Default::default(); if a <= 0.0 { self.hits.clear(); return; }
        let mut ui = Ui { p, m, u, hits: &mut hits, hover: self.hover, note: None, age: 9999.0 }; let flow = self.flow.is_some();
        self.balls.draw(p, m, cx, top, u, self.w.x / 2.0, a, ui.hits); let d = self.drip.x as f32; let see = if self.cur == View::Enroll || self.prev == Some(View::Enroll) { 0.0 } else { smooth(3.2, 4.2, self.h.x as f32) }; let low = 1.0 - m.clear * see;
        // a drop leaves the bottom of the island, hangs on by a neck, lets go and spreads into the bar
        let end = q.y + q.h; let wide = (self.n - 1) as f32 * crate::views::TAB + 0.26; let (w, y, n, soft) = if self.film { (0.93 + wide * smooth(0.66, 1.0, d) + (d - 1.0).max(0.0) * 1.8, 1.42 * d - 0.95, (0.98 - d).max(0.0) * 1.1, smooth(0.9, 1.0, d)) } else { (0.9 + wide * smooth(0.35, 0.95, d) + (d - 1.0).max(0.0), 1.42 * d - 0.95, (0.62 - 0.9 * d).max(0.0) * 1.4, smooth(0.7, 0.98, d)) };
        self.bar = r(cx - w * u / 2.0, end + y * u, w * u, 0.93 * u); let n = n * u; let neck = r(cx - n / 2.0, end - 0.3 * u, n, (self.bar.y + 0.4 * u - end + 0.3 * u).max(0.0));
        if m.clear > 0.0 { let (b, k) = (self.bar.inset(1.0), a * see); self.glass = [(q.inset(1.0), rad - 1.0, k), (b, b.h / 2.0, k * soft)]; }
        material::island(p, q, rad, a, low, (d > 0.01).then_some((self.bar, neck, 0.2 * u * (1.0 - soft))));
        let show = |v: View, n: Option<&Shown>, f: f32, coming: bool, ui: &mut Ui| {
            if f <= 0.0 { return; } let z = match n { Some(n) if v == View::Note => n.n.size(), _ => { let z = v.size(m); (z.0, z.1) } }; let l = self.lift.x as f32;
            // pills keep their two ends at the ends of the island, whatever its size is now; pages are drawn at full size and cut
            let full = if matches!(v, View::Lock | View::Enroll) || (!v.big() && l > 0.0) { q } else { r(q.cx() - z.0 * u / 2.0, top + if v.big() { 0.0 } else { (q.h - z.1 * u) / 2.0 }, z.0 * u, z.1 * u) }; let note = n; let age = (m.now - if coming { self.came } else { self.went }) * 1000.0;
            if f >= 1.0 && a >= 1.0 && !flow && self.w.x == self.w.to && self.h.x == self.h.to { Ui { p, m, u, hits: &mut *ui.hits, hover: ui.hover, note, age }.draw(v, full); return; }
            p.layer(q, rad, f * a, || { let blur = if coming && f < 1.0 && !flow { (1.0 - f) * 0.22 * u } else { 0.0 }; p.blurred(blur, |bp| { let mut b = Ui { p: bp, m, u, hits: &mut *ui.hits, hover: None, note, age }; let ms = (m.now - self.came) * 1000.0; let dx = self.slide * u / 31.0 * if coming { anim::atf(ms, &[(0.0, 24.0, Lin), (420.0, 0.0, E::Spring)]) } else { anim::atf(ms, &[(0.0, 0.0, Lin), (220.0, -24.0, Out)]) }; if dx == 0.0 { b.draw(v, full) } else { bp.moved(dx, 0.0, || b.draw(v, full)) } }) });
        };
        if let Some(v) = self.prev { show(v, self.gone.as_ref(), self.fout.x as f32, false, &mut ui); ui.hits.retain(|h| matches!(h.act, Act::Ball(_))); }
        if self.then.is_none() { show(self.cur, self.note.as_ref(), self.fin.x as f32, true, &mut ui); }
        if let (View::Note, Some(n), None) = (self.cur, &self.note, self.then) { if let Some(g) = if matches!(n.n, Note::Toast(..)) { Some(Glow { c: Some(m.toast_c), ms: 1100.0, blur: 10.0, passes: 1.0 }) } else { n.n.glow() } { let t = (m.now - n.at) * 1000.0; if t < g.end() + 300.0 { p.edge(q, rad, &g, t, u / 31.0); } } }
        if self.cur.tabs() || d > 0.0 { let s = if self.film { smooth(0.84, 1.0, d) } else { smooth(0.55, 0.95, d) }; if s > 0.0 { ui.tab_bar(self.bar, self.n, &self.tab, s * a); } }
        self.hits = hits;
    }
    /// the place between the tabs under `x`: 0 to the last
    pub fn tab_at(&self, x: f32, u: f32) -> f32 { ((x - self.bar.cx()) / (crate::views::TAB * u) + (self.n - 1) as f32 / 2.0).clamp(0.0, (self.n - 1) as f32) }
    /// left and right end with the balls, from the middle
    pub fn reach(&self) -> (f32, f32) { self.balls.reach() }
    pub fn at(&self, x: f32, y: f32) -> Option<&Hit> { self.hits.iter().find(|h| h.q.has(x, y)) }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// an open page that nobody touches costs nothing
    #[test] fn an_open_page_comes_to_rest() { let mut m = Model::default(); let mut i = Island::new(); i.go(View::Home, &m); run(&mut i, &mut m, 3.0); assert!(!i.step(1.0 / 144.0, &m), "drip {} tab {} {}", i.drip.x, i.tab.pos.x, i.tab.lift.x); i.go(View::Grid, &m); run(&mut i, &mut m, 3.0); assert!(!i.step(1.0 / 144.0, &m)); assert_eq!(i.tab.pos.x, tab_of(View::Grid) as f64); }
    #[test] fn closing_passes_the_blob_then_grows() {
        let m = Model::default(); let mut i = Island::new(); i.go(View::Player, &m); for _ in 0..288 { i.step(1.0 / 144.0, &m); } assert!((i.w.x - 9.4).abs() < 0.01);
        i.go(View::Music, &m); let mut low = 99.0f64; for _ in 0..288 { i.step(1.0 / 144.0, &m); low = low.min(i.w.x); } assert!(low < 2.1, "{low}"); assert!((i.w.x - 4.4).abs() < 0.01);
    }
    #[test] fn reversing_mid_open_never_jumps() {
        let m = Model::default(); let mut i = Island::new(); i.go(View::Player, &m); for _ in 0..12 { i.step(1.0 / 144.0, &m); } let w = i.w.x; i.go(View::Music, &m); i.step(0.0005, &m); assert!((i.w.x - w).abs() < 0.1);
        i.go(View::Player, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } assert_eq!(i.cur, View::Player); assert!((i.w.x - 9.4).abs() < 0.01);
    }
    fn note(m: &mut Model, n: Note) { m.note = Some(Shown::new(n, m.now, 3.0)); }
    fn run(i: &mut Island, m: &mut Model, s: f64) -> f64 { let mut peak = 0.0f64; for _ in 0..(s * 144.0) as i32 { m.now += 1.0 / 144.0; i.step(1.0 / 144.0, m); peak = peak.max(i.w.x); } peak }
    #[test] fn a_message_opens_with_a_small_overshoot_and_closes_to_rest() {
        let mut m = Model::default(); let mut i = Island::new(); note(&mut m, Note::Num(true)); i.go(View::Note, &m); let p = run(&mut i, &mut m, 0.7); assert!(p > 5.25 && p < 5.45, "{p}"); assert_eq!((i.w.x, i.h.x), (5.17f32 as f64, 1.6f32 as f64));
        m.note = None; i.go(View::Idle, &m); run(&mut i, &mut m, 0.6); assert!((i.w.x - 1.95).abs() < 0.001 && i.h.x == 1.0 && i.gone.is_none());
    }
    #[test] fn volume_over_music_folds_first() { let mut m = Model::default(); let mut i = Island::new(); i.go(View::Music, &m); run(&mut i, &mut m, 1.0); note(&mut m, Note::Volume(0.4, false)); i.go(View::Note, &m); run(&mut i, &mut m, 0.26); assert!(i.w.x < 2.1, "{}", i.w.x); run(&mut i, &mut m, 1.0); assert!((i.w.x - 6.3).abs() < 0.001); }
    #[test] fn another_message_replaces_the_first() { let mut m = Model::default(); let mut i = Island::new(); note(&mut m, Note::Caps(true)); i.go(View::Note, &m); run(&mut i, &mut m, 1.0); note(&mut m, Note::Light(2)); assert!(i.go(View::Note, &m)); assert_eq!(i.gone.as_ref().unwrap().n, Note::Caps(true)); run(&mut i, &mut m, 1.0); assert!((i.w.x - 7.49).abs() < 0.001); assert!(!i.go(View::Note, &m)); }
    #[test] fn a_password_plays_like_face_id() { let mut m = Model::default(); let mut i = Island::new(); i.go(View::Lock, &m); run(&mut i, &mut m, 1.0); m.scan(Scan::Yes); i.go(View::Lock, &m); run(&mut i, &mut m, 1.1); assert!((i.w.x - 5.17).abs() < 0.001 && (i.h.x - 1.6).abs() < 0.001, "{} {}", i.w.x, i.h.x); m.scan(Scan::Open); i.go(View::Lock, &m); run(&mut i, &mut m, 0.6); assert!((i.w.x - 1.95).abs() < 0.001 && i.h.x == 1.0); }
    #[test] fn face_id_opens_the_card_then_rests_small() {
        let mut m = Model::default(); let mut i = Island::new(); i.go(View::Lock, &m); run(&mut i, &mut m, 1.0); m.scan(Scan::Wait); i.go(View::Lock, &m); run(&mut i, &mut m, 1.0); assert!((i.h.x - 1.6).abs() < 0.001);
        m.scan(Scan::Seen); i.go(View::Lock, &m); run(&mut i, &mut m, 0.5); m.scan(Scan::Yes); i.go(View::Lock, &m); run(&mut i, &mut m, 0.5); assert!((i.w.x - 5.17).abs() < 0.001, "{}", i.w.x); m.scan(Scan::Open); i.go(View::Lock, &m); run(&mut i, &mut m, 2.0); assert!((i.w.x - 1.95).abs() < 0.001 && i.h.x == 1.0);
    }
}
