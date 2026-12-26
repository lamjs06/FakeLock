//! The lock screen. Sizes and timings from reference V3 (MOTION_SPEC.md, K1 to K8), as fractions of the screen.
use crate::drop::Part;
use crate::{anim::{atf, swing, E}, balls::logo, bars::{self, Style}, gfx::*, digits::{Look, Shape, PAD}, material, lang::{self, tr}, model::*, spring::*, views::*, stack::{places, stretch, Place}};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LAct { V(Act), Artwork, Home, Lyrics, /// the queue page and a song on it; the "…" menu: open the music app, a speaker
    Queue, Pick(usize), More, Out, OpenApp, Speaker(usize), /// look at what Claude asks for (Face ID first), then allow or deny it
    Ask, Answer(u32, bool), Entry, AwakeOff, Volume }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Say { Hint, Entry, Checking, Wrong, Face, FaceNo, Open }
/// the look of the password box, from Settings
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boxed { Glass, Frosted, Clear, Dark }
/// Space before the match: the clock and the password go away and a big Face ID scans under the island, as in the old app
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Big { Off, In(f64), Fail(f64), /// when, how visible the face was, the password page comes back
    Out(f64, f32, bool) }
impl Big {
    pub fn scanning(self) -> bool { matches!(self, Big::In(_) | Big::Fail(_)) }
    fn face(self, now: f64) -> f32 { match self { Big::Off => 0.0, Big::Fail(_) => 1.0, Big::In(t) => { let ms = (now - t) * 1000.0; if ms < 1900.0 { atf(ms, &[(0.0, 0.0, E::Lin), (260.0, 1.0, E::Out), (1100.0, 0.5, E::Soft), (1900.0, 1.0, E::Soft)]) } else { swing(ms - 1900.0, 1.0, 0.5, 800.0) as f32 } } Big::Out(t, a, _) => atf((now - t) * 1000.0, &[(0.0, a as f64, E::Lin), (180.0, 0.0, E::Out)]) } }
    /// date, time, picture, name, password: they come back one after the other
    fn page(self, now: f64, i: usize) -> f32 { let d = 40.0 * i as f64; match self { Big::Off => 1.0, Big::In(t) => atf((now - t) * 1000.0, &[(0.0, 1.0, E::Lin), (220.0, 0.0, E::Out)]), Big::Fail(_) | Big::Out(_, _, false) => 0.0, Big::Out(t, ..) => atf((now - t) * 1000.0, &[(80.0 + d, 0.0, E::Lin), (380.0 + d, 1.0, E::Out)]) } }
}
type Cut = std::cell::RefCell<Option<((String, usize, u32, crate::digits::Look), Option<crate::digits::Digits>)>>;
pub struct Lock {
    /// clock colour from Settings: coloured glass. None = clear glass
    pub color: Option<C>, pub boxed: Boxed, /// a face is saved
    pub face: bool, pub big: Big,
    pub wall: Option<Bmp>, pub blur: Option<Bmp>, pub art: Option<Bmp>, pub old: Option<Bmp>, pub swap: Fade, pub full: Fade, pub split: Spring, /// the page beside the cover: 0 none, 1 lyrics, 2 queue. `tab` is what is asked for, `shown` what is drawn
    pub tab: u8, shown: u8, pub page: Fade, pub dot: Spring, pub spot: crate::drop::Knob, /// songs that just left the list, how many rows the list still has to rise, the song that was tapped
    gone: Vec<Next>, rise: Spring, pub picked: Option<usize>, pub menu: Fade, /// how far the menu has poured out of its button. It follows `menu`
    /// Stencil and Rail are made here, not by a font
    pub shape: crate::digits::Shape, /// the big clock; off, the time stands beside the date
    pub clock: bool, cut: Cut, /// the glass of the password box, and when a letter was typed last: the caret stands still then
    field: Cut, pub typed: f64, pop: Spring, /// the slider in your hand, and the glass knob on it. `seek`: where you hold the song
    pub grab: Option<Grab>, pub knob: crate::drop::Knob, on: Grab, pub seek: Option<f32>, pub outs: Vec<(String, String, bool)>, /// the picture drifts while music plays: seconds of drift so far, since when it goes on, and no drift on battery
    drift: f64, going: Option<f64>, pub still: bool, /// the compositor shows the picture, below this drawing
    pub under: bool, /// a video plays there, in place of the wallpaper
    pub live: bool, /// or the page draws its frames, so the glass can bend them: the frame, and its number
    pub film: Option<(Bmp, u64)>, pub ui: Fade, pub out: Fade,
    pub say: Say, pub pw: String, /// wrong passwords in a row, and until when the next one has to wait
    pub fails: u32, pub until: f64, /// why no password can be right now
    pub trouble: Option<&'static str>, /// a password is being checked, until then at the latest: if no answer ever comes, the box must open again
    pub asked: f64, /// the number of that question. Every unlock and every lock begins a new one
    pub ask_n: u32, pub shake: Fade, card: [Spring; CARDS], /// the cards from top to bottom, how many are folded behind the front one, the wheel past an end and when, where each one stands, how far it still is from there, the bigger card of a request
    order: [usize; CARDS], pub fold: Spring, raw: Option<(f64, f64)>, count: usize, place: [Place; CARDS], slide: [Spring; CARDS], moved: bool, ask: Spring, /// the request on the card, open or not, since when: a click only counts once it could be read
    seen: (u32, bool, f64), pub hits: Vec<(R, LAct)>, pub name: String, pub avatar: Option<Bmp>, pub font: (Fam, i32), pub volume: f32, pub unlocking: bool, first: bool,
}
const ROLLS: f64 = 0.2;
/// 0 player, 1 awake, 2 focus, 3 agent, 4 progress, 5 recording, 6 earbuds
const CARDS: usize = 8;
/// the wheel of the old app: no overshoot
const WHEEL: Kind = Kind { response: std::f64::consts::TAU / 18.0, damping: 1.0 };
/// an agent that waits for you stands in front
fn order(m: &Model) -> [usize; CARDS] { if !m.asks.is_empty() || m.agent().map_or(false, |a| matches!(a.work, Work::Approval | Work::Input)) { [3, 0, 4, 5, 1, 2, 7, 6] } else { [0, 3, 4, 5, 1, 2, 7, 6] } }
/// the running clocks of the cards (focus, awake, agent, recording): what stood there a second ago, and how long ago it changed
fn clocks(m: &Model) -> [Option<(String, f64)>; 4] {
    let up = |t: f64| (mmss((m.now - t - 1.0).max(0.0)), (m.now - t).max(0.0).fract());
    [m.timer_left().filter(|v| m.timer_paused.is_none() && *v > 0.0).map(|v| (mmss(v.ceil() + 1.0), v.ceil() - v)), m.awake.map(up), m.agent().filter(|a| !matches!(a.work, Work::Approval | Work::Input) && m.live.iter().any(|l| l.0 == Live::Ai)).map(|a| up(a.since)), m.rec.map(up)]
}
/// the caret of the password box, `t` seconds after the last letter
/// three wrong passwords are free, then each one makes the next wait 2 s longer, 30 s at most. Face ID never waits
fn wait(fails: u32) -> f64 { (fails.saturating_sub(2) * 2).min(30) as f64 }
fn caret(t: f64) -> bool { t < 0.5 || (t / 0.53) as i64 % 2 == 0 }
/// how wide `rolled` draws it: every digit takes the same room, so nothing shakes
fn clock_w(p: &Pen, s: &str, px: f32, wt: i32) -> f32 { if !s.contains(':') { return p.g.text_w(s, Fam::Text, px, wt); } s.chars().map(|c| if c == ':' { 0.5 } else { 1.0 }).sum::<f32>() * p.g.text_w("0", Fam::Text, px, wt) }
/// a time that ends at `x`: the digits that changed roll up
fn rolled(p: &Pen, s: &str, was: Option<&(String, f64)>, x: f32, y: f32, px: f32, wt: i32, c: C) {
    let k = was.map_or(1.0, |w| 1.0 - (1.0 - (w.1 / ROLLS).min(1.0)).powi(3)) as f32; let n = p.g.text_w("0", Fam::Text, px, wt); let clock = s.contains(':'); let old: Vec<char> = was.map_or(vec![], |w| w.0.chars().rev().collect());
    if !clock { p.text(s, r(x - 900.0, y - px, 900.0, px * 2.0), Fam::Text, px, wt, Al::R, c); return; }
    let mut x = x; for (i, d) in s.chars().rev().enumerate() { let w = if d == ':' { n * 0.5 } else { n }; x -= w; let put = |d: char, dy: f32, a: f32| if a > 0.0 { p.text(&d.to_string(), r(x - n, y - px + dy, w + 2.0 * n, px * 2.0), Fam::Text, px, wt, Al::M, c.a(c.3 * a)) }; let o = old.get(i).copied().unwrap_or(d); if o == d || k >= 1.0 { put(d, 0.0, 1.0) } else { put(o, -0.7 * px * k, 1.0 - k); put(d, 0.7 * px * (1.0 - k), k); } }
}
/// how the menu pours out of its button, and back
const POUR: Kind = Kind { response: 0.62, damping: 0.74 }; const BACK: Kind = Kind { response: 0.4, damping: 1.0 };
/// a slider of the artwork page. Tabs: the page that was open when you took it, and whether you moved it
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grab { Tabs(u8, bool), Seek, Volume }
impl Lock {
    /// the clock as liquid glass, made again when the minute, the font or the wallpaper changes. None: not possible, draw it plain
    fn digits(&self, p: &Pen, t: &str, q: R, px: f32, screen: R) -> Option<std::cell::Ref<'_, crate::digits::Digits>> { self.glass(&self.cut, p, t, q, px, screen, crate::digits::Look { fam: self.font.0, weight: self.font.1, shape: self.shape, tint: self.color }) }
    /// lays a piece of it over the wallpaper, or over the video. One below the page cannot be bent, but light can be added to it. `at`: where it looks at the wallpaper
    fn lay(&self, p: &Pen, d: &crate::digits::Digits, q: R, at: R, screen: R) {
        let film = self.film.as_ref().map(|f| (&f.0, f.1)); let q = r(q.x, q.y, q.w.ceil(), q.h.ceil());
        match film.or(self.wall.as_ref().map(|w| (w, 0))).filter(|_| !self.live) { None => p.image(&d.flat, q, 0.0, 1.0), Some((b, n)) => match d.over(p.g, b, n, screen, at) { Ok(b) => p.image(&b, q, 0.0, 1.0), Err(e) => { crate::util::log(&format!("clock glass: {e}")); p.image(&d.flat, q, 0.0, 1.0) } } }
    }
    fn glass<'a>(&self, cut: &'a Cut, p: &Pen, t: &str, q: R, px: f32, screen: R, k: crate::digits::Look) -> Option<std::cell::Ref<'a, crate::digits::Digits>> {
        let key = (t.to_string(), self.wall.as_ref().map_or(0, |w| windows::core::Interface::as_raw(w) as usize), px.to_bits(), k);
        if cut.borrow().as_ref().map_or(true, |c| c.0 != key) { let b = crate::digits::make(p.g, self.wall.as_ref(), screen, t, q, px, k).map_err(|e| crate::util::log(&format!("clock glass: {e}"))).ok(); *cut.borrow_mut() = Some((key, b)); }
        std::cell::Ref::filter_map(cut.borrow(), |c| c.as_ref()?.1.as_ref()).ok()
    }
    /// takes a slider: the glass knob swells
    pub fn take(&mut self, g: Grab, t: f32) { self.grab = Some(g); match g { Grab::Tabs(..) => self.spot.press(), _ => { self.on = g; self.knob.pos = Spring::at(t as f64); self.knob.press(); if g == Grab::Seek { self.seek = Some(t); } } } }
    /// the mouse on the slider you hold: 0 to 1 on a bar, 1 to 2 between lyrics and queue
    pub fn along(&self, x: f32) -> f32 { let at = |f: &dyn Fn(&LAct) -> bool| self.hits.iter().find(|h| f(&h.1)).map(|h| h.0); match self.grab {
        Some(Grab::Tabs(..)) => match (at(&|a| *a == LAct::Lyrics), at(&|a| *a == LAct::Queue)) { (Some(a), Some(b)) => (1.0 + (x - a.cx()) / (b.cx() - a.cx())).clamp(0.9, 2.1), _ => 1.0 },
        g => at(&|a| if g == Some(Grab::Seek) { matches!(a, LAct::V(Act::Seek(_))) } else { *a == LAct::Volume }).map_or(0.0, |q| ((x - q.x) / q.w).clamp(0.0, 1.0)) } }
    pub fn new() -> Self { Lock { color: None, shape: Default::default(), clock: true, boxed: Boxed::Glass, face: false, big: Big::Off, wall: None, blur: None, art: None, old: None, swap: Fade::at(1.0), full: Fade::at(0.0), split: Spring::at(0.0), tab: 0, shown: 0, page: Fade::at(0.0), dot: Spring::at(0.0), spot: crate::drop::Knob::at(1.0), gone: vec![], rise: Spring::at(0.0), picked: None, menu: Fade::at(0.0), pop: Spring::at(0.0), cut: Default::default(), field: Default::default(), typed: 0.0, grab: None, knob: crate::drop::Knob::at(0.0), on: Grab::Volume, seek: None, outs: vec![], drift: 0.0, going: None, still: false, under: false, live: false, film: None, ui: Fade::at(1.0), out: Fade::at(1.0), say: Say::Hint, pw: String::new(), fails: 0, until: 0.0, trouble: None, asked: 0.0, ask_n: 0, shake: Fade::at(0.0), card: std::array::from_fn(|_| Spring::at(0.0)), order: [0, 3, 4, 5, 1, 2, 7, 6], fold: Spring::at(0.0), raw: None, count: 0, place: [Place { y: 0.0, s: 1.0, a: 0.0, strip: None, free: false }; CARDS], slide: std::array::from_fn(|_| Spring::at(0.0)), moved: false, ask: Spring::at(0.0), seen: (0, false, 0.0), hits: vec![], name: String::new(), avatar: None, font: (Fam::Round, 700), volume: 0.5, unlocking: false, first: true } }
    pub fn reset(&mut self) { let (w, b, a, n, f, v, art) = (self.wall.take(), self.blur.take(), self.avatar.take(), std::mem::take(&mut self.name), self.font, self.volume, self.art.take()); *self = Lock { wall: w, blur: b, avatar: a, name: n, font: f, volume: v, art, color: self.color, shape: self.shape, clock: self.clock, boxed: self.boxed, ..Lock::new() }; }
    pub fn show_art(&mut self, on: bool) { if on && self.art.is_none() { return; } if on { self.full.go(1.0, 216.0, 0.0) } else { self.full.go(0.0, 165.0, 0.0); self.menu.go(0.0, 100.0, 0.0); self.side(0); } }
    /// lyrics (1), queue (2), or the picture alone (0). Between the two pages the old one goes in 65 ms, the new one comes in 65 ms, and the white dot slides over
    pub fn side(&mut self, t: u8) {
        let was = std::mem::replace(&mut self.tab, t); if was == t { return; } let on = (t > 0) as u8 as f64; self.split.go(on, SLIDE); self.dot.go(on, SLIDE); self.picked = None;
        if t > 0 { if was == 0 { self.spot.pos = Spring::at(t as f64); self.spot.tap() } else { self.spot.go(t as f64) } } if was == 0 && self.page.x <= 0.0 { self.shown = t; self.page.go(1.0, 65.0, 65.0) } else { self.page.go(0.0, 65.0, 0.0) }
    }
    pub fn toggle(&mut self, t: u8) { self.side(if self.tab == t { 0 } else { t }) }
    /// a new list: when songs have moved on, the rows rise to their new place and the ones above fade away
    pub fn set_queue(&mut self, old: Vec<Next>, new: &[Next]) { self.picked = None; let n = new.first().and_then(|k| old.iter().position(|o| o.title == k.title)).unwrap_or(0); if n > 0 { self.gone = old.into_iter().take(n).collect(); self.rise = Spring::at(n as f64); self.rise.go(0.0, SLIDE); } }
    pub fn set_art(&mut self, b: Option<Bmp>) { self.old = std::mem::replace(&mut self.art, b); self.swap = Fade::at(0.0); self.swap.go(1.0, 433.0, 0.0); if self.art.is_none() && self.full.to > 0.0 { self.show_art(false); } }
    /// after a Face ID match the scene waits for the green tick (`hold` ms)
    pub fn unlock(&mut self, hold: f64) { self.unlocking = true; self.pw.clear(); self.ui.go(0.0, 140.0, hold); self.out.go(0.0, 320.0, 60.0 + hold); }
    pub fn close_big(&mut self, now: f64, page: bool) { if self.big.scanning() { self.big = Big::Out(now, self.big.face(now), page); } }
    /// the big face, drawn with the island's unit
    pub fn draw_big(&self, p: &Pen, m: &Model, cx: f32, top: f32, u: f32) {
        let a = self.big.face(m.now); if a <= 0.0 { return; } let fail = if let Big::Fail(t) = self.big { Some((m.now - t) * 1000.0) } else { None }; let z = |k: [f64; 5]| fail.map_or(0.0, |t| atf(t, &[(0.0, 0.0, E::Lin), (70.0, k[0], E::Lin), (150.0, k[1], E::Lin), (230.0, k[2], E::Lin), (310.0, k[3], E::Lin), (390.0, k[4], E::Lin), (470.0, 0.0, E::Lin)]));
        let s = 1.5 * u / 24.0 * if let Big::In(t) = self.big { atf((m.now - t) * 1000.0, &[(0.0, 0.7, E::Lin), (420.0, 1.0, E::Spring)]) } else { 1.0 }; let (x, y, f) = (cx + z([-2.2, 2.2, -1.8, 1.4, -0.8]) * s, top + 2.65 * u, z([-0.8, 0.8, -0.6, 0.5, 0.0]));
        let line = |v: &[(f32, f32)], dx: f32, a: f32| if a > 0.0 { p.path(&v.iter().map(|q| (x + (q.0 - 12.0 + dx) * s, y + (q.1 - 12.0) * s)).collect::<Vec<_>>(), false, Some(1.4 * s), WHITE.a(a)) };
        for (sx, sy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] { let mut v = vec![(2.0, 7.0)]; v.extend((0..=8).map(|i| { let t = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2; (4.5 - 2.5 * t.cos(), 4.5 - 2.5 * t.sin()) })); v.push((7.0, 2.0)); line(&v.iter().map(|q| (12.0 + (q.0 - 12.0) * sx, 12.0 + (q.1 - 12.0) * sy)).collect::<Vec<_>>(), 0.0, a); }
        for v in [&[(8.0, 8.5), (8.0, 10.5)][..], &[(16.0, 8.5), (16.0, 10.5)], &[(12.5, 8.5), (12.5, 13.5), (11.5, 13.5)]] { line(v, f, a); }
        let quad = |b: f32, c: f32| (0..=10).map(|i| { let t = i as f32 / 10.0; (8.5 + 7.0 * t, b * (1.0 - t) * (1.0 - t) + 2.0 * c * t * (1.0 - t) + b * t * t) }).collect::<Vec<_>>(); let sad = fail.map_or(0.0, |t| atf(t, &[(0.0, 0.0, E::Lin), (160.0, 1.0, E::Out)])); line(&quad(16.2, 19.0), f, a * (1.0 - sad)); line(&quad(18.0, 15.2), f, a * sad);
    }
    /// down brings one more card out of the stack, up folds them, and one more up tucks the stack away
    pub fn wheel(&mut self, notches: f64, now: f64) {
        if self.full.to > 0.0 || self.big.scanning() || self.unlocking || self.count == 0 { return; } let hi = self.count as f64;
        let x = (self.raw.map_or(self.fold.to, |r| r.0) + notches).clamp(-3.0, hi + 3.0); self.raw = (x < 0.0 || x > hi).then_some((x, now)); self.fold.go(stretch(x, hi, 0.6), WHEEL);
    }
    pub fn read(&self, id: u32, now: f64) -> bool { self.seen.0 == id && self.seen.1 && now - self.seen.2 > 0.8 }
    fn tall(&self, i: usize, w: f32, h: f32) -> f32 { let row = 0.058 * h; match i { 0 => 4.95 * 0.164 * w / 9.4, 3 => row * (1.0 + self.ask.x as f32), _ => row } }
    fn stand(&mut self, w: f32, h: f32) {
        let was = self.place; let c: Vec<_> = self.order.iter().map(|&i| (self.tall(i, w, h), self.card[i].x as f32)).collect(); let p = places(&c, self.fold.x as f32, 0.016 * h, 0.81 * h, 0.164 * w / 360.0);
        for (n, &i) in self.order.iter().enumerate() { self.place[i] = p[n]; if self.moved && was[i].a > 0.0 { let d = (was[i].y - p[n].y) as f64; self.slide[i] = Spring::at(d); self.slide[i].go(0.0, WHEEL); } self.place[i].y += self.slide[i].x as f32; } self.moved = false;
    }
    /// the picture behind the cards, for their glass
    pub fn back(&mut self, m: &Model, w: f32, h: f32) -> crate::glass::Back {
        let full = self.full.x as f32; let x = if full > 0.0 { self.sway(m, w).0.round() as i32 } else { 0 }; let on = full > 0.0;
        crate::glass::Back { wall: self.film.as_ref().map(|f| &f.0).or(self.wall.as_ref()).cloned(), old: self.old.clone().filter(|_| on), art: self.art.clone().filter(|_| on), swap: if on && self.old.is_some() { self.swap.x as f32 } else { 1.0 }, full, q: (x, (-0.015 * h) as i32, (1.545 * w) as i32, (1.03 * h) as i32), frame: self.film.as_ref().filter(|_| full < 1.0).map_or(0, |f| f.1) }
    }
    fn shake(&mut self) { self.shake = Fade::at(1.0); self.shake.go(0.0, 420.0, 0.0); }
    /// is this the answer to the question that is open?
    pub fn answered(&mut self, n: u32) -> bool { let ok = self.asked > 0.0 && n == self.ask_n; if ok { self.asked = 0.0; } ok }
    pub fn forget(&mut self) { self.asked = 0.0; self.ask_n = self.ask_n.wrapping_add(1); }
    /// Escape: an empty box, but a check that runs goes on and counts
    pub fn clear(&mut self, now: f64) { self.pw.clear(); if now >= self.asked { self.say = Say::Hint; } }
    pub fn wrong(&mut self, now: f64) { self.say = Say::Wrong; self.pw.clear(); self.shake(); self.fails += 1; self.until = now + wait(self.fails); }
    /// Enter: the password to check. While you have to wait it stays in the box, and the box shakes.
    /// shortcut: counted in memory only, so a restart of the app starts at 0 again; keep it in a file if this ever has to be real security
    pub fn enter(&mut self, now: f64) -> Option<String> { if self.pw.is_empty() { self.say = Say::Entry; return None; } if now < self.until || now < self.asked { self.shake(); return None; } self.say = Say::Checking; self.forget(); self.asked = now + 10.0; Some(std::mem::take(&mut self.pw)) }
    pub fn step(&mut self, dt: f64, m: &Model) -> bool {
        let mut on = false; for f in [&mut self.swap, &mut self.full, &mut self.page, &mut self.menu, &mut self.ui, &mut self.out, &mut self.shake] { on |= f.step(dt); }
        if self.tab == 2 && m.media.is_none() { self.side(0); } if self.tab > 0 && self.shown != self.tab && self.page.x <= 0.0 { self.shown = self.tab; self.page.go(1.0, 65.0, 0.0); on = true; }
        on |= self.split.step(dt) | self.dot.step(dt) | self.spot.step(dt) | self.knob.step(dt); let open = self.menu.to > 0.0 && self.menu.x > 0.0 || self.menu.to <= 0.0 && self.menu.x >= 1.0; if (self.pop.to > 0.0) != open { if open { self.pop.go(1.0, POUR) } else { self.pop.go(0.0, BACK) } } on |= self.pop.step(dt); if self.rise.step(dt) { on = true } else { self.gone.clear() } if self.swap.x >= 1.0 { self.old = None; }
        let has = |k: Live| m.live.iter().any(|l| l.0 == k && l.1.is_none()); let want = [m.media.is_some(), m.awake.is_some(), m.timer_left().is_some(), has(Live::Ai) || !m.asks.is_empty(), has(Live::Prog), has(Live::Rec), m.buds_on.as_ref().map_or(false, |b| m.now - b.2 < 300.0), m.duo().is_some()];
        match self.big { Big::Off => {} Big::Out(t, ..) => { on = true; if m.now > t + 0.7 && !self.unlocking { self.big = Big::Off; } } Big::Fail(t) => { on = true; if m.now > t + 0.75 { self.close_big(m.now, true); } } Big::In(_) => on = true }
        for (s, w) in self.card.iter_mut().zip(want) { let t = w as u8 as f64; if self.first { *s = Spring::at(t); } else if s.to != t { s.go_auto(t); } on |= s.step(dt); }
        // 4 cards or more start folded, 3 or fewer lie open; a card that comes or goes keeps the rest where it was
        let n = want.iter().filter(|w| **w).count(); let rest = if n >= 4 { n as f64 - 1.0 } else { 0.0 };
        if self.first { self.fold = Spring::at(rest); } else if n != self.count { let f = self.fold.to; self.raw = None; self.fold.go(if (n >= 4) != (self.count >= 4) { rest } else if f > 0.0 { (f + n as f64 - self.count as f64).clamp(0.0, n as f64) } else { 0.0 }, WHEEL); } self.count = n;
        if let Some((_, t)) = self.raw { on = true; if m.now - t > 0.14 { self.raw = None; self.fold.go(self.fold.to.clamp(0.0, n as f64), WHEEL); } } on |= self.fold.step(dt);
        let o = order(m); if o != self.order { self.order = o; self.moved = !self.first; on = true; if o[0] == 3 && self.fold.to >= n as f64 && n > 0 { self.fold.go(n as f64 - 1.0, WHEEL); } }
        let k = (m.asks.first().map_or(0, |a| a.id), m.ready); if k != (self.seen.0, self.seen.1) { self.seen = (k.0, k.1, m.now); }
        for s in &mut self.slide { on |= s.step(dt); } let a = if m.asks.is_empty() { 0.0 } else if m.ready { 2.2 } else { 0.9 }; if self.first { self.ask = Spring::at(a); } else if self.ask.to != a { self.ask.go_auto(a); } on |= self.ask.step(dt);
        self.first = false; on
    }
    /// how often it must redraw when nothing moves, in seconds
    pub fn tick(&self, m: &Model) -> f64 {
        let play = m.media.as_ref().map_or(false, |k| k.playing); let art = self.full.to > 0.5; if self.say == Say::Open || (m.prog_moves() && !art) { return 1.0 / 30.0; } if self.shown == 1 && self.split.to > 0.5 && play && !m.lines.is_empty() { return 1.0 / 60.0; }
        // the caret comes and goes twice in about a second
        let blink = if matches!(self.say, Say::Entry | Say::Wrong) && !art { 0.532 - (m.now - self.typed).rem_euclid(0.53) } else { f64::MAX };
        // a digit rolls for 0.2 s, then nothing moves until the next one
        if !art { if let Some(t) = clocks(m).into_iter().flatten().map(|c| if c.1 < ROLLS { 1.0 / 30.0 } else { 1.0 - c.1 + 0.002 }).reduce(f64::min) { return t.min(blink); } }
        blink.min(if play || !m.live.is_empty() || m.call.is_some() { 1.0 } else { 60.0 - m.clock.s as f64 })
    }
    /// the slow drift of the picture, at most 3 px a second. The picture is 1.545 screens wide and 3 % too high, so no edge shows
    /// Returns its left edge, and whether it moves
    pub fn sway(&mut self, m: &Model, w: f32) -> (f32, bool) {
        let go = !self.still && m.media.as_ref().map_or(false, |k| k.playing); match self.going { Some(t) if !go => { self.drift += m.now - t; self.going = None } None if go => self.going = Some(m.now), _ => {} }
        let t = self.drift + self.going.map_or(0.0, |t| m.now - t); (-0.2725 * w - 0.25 * w * self.split.x as f32 + 0.02 * w * (t * 0.07).sin() as f32, go)
    }
    /// nothing about the picture changes: the compositor can take it over
    pub fn settled(&self) -> bool { self.full.x >= 1.0 && self.out.x >= 1.0 && self.ui.x >= 1.0 && self.old.is_none() && self.art.is_some() && self.split.x == self.split.to }
    pub fn draw(&mut self, p: &Pen, m: &Model, w: f32, h: f32) {
        let s = r(0.0, 0.0, w, h); let k = self.out.x as f32; self.hits.clear(); let full = self.full.x as f32; let ui = self.ui.x as f32 * k;
        if !self.live && (full < 1.0 || k < 1.0) { match self.film.as_ref().map(|f| &f.0).or(self.wall.as_ref()) { Some(b) => p.image(b, s, 0.0, k), None => p.rr(s, 0.0, BLACK.a(k)) } }
        if full > 0.0 {
            // the picture is 1.5 screens wide; the split layout slides it left by a quarter screen
            let q = r(self.sway(m, w).0, -0.015 * h, 1.545 * w, 1.03 * h); let n = self.swap.x as f32;
            if self.under { } else {
            if let Some(o) = &self.old { p.image(o, q, 0.0, full * k); } if let Some(a) = &self.art { p.image(a, q, 0.0, full * k * if self.old.is_some() { n } else { 1.0 }); } }
        }
        if ui <= 0.0 { return; } self.stand(w, h);
        let mut hits = vec![]; if full < 1.0 { p.layer(s, 0.0, ui * (1.0 - full), || self.home(p, m, w, h, &mut hits)); } if full > 0.0 { let mut b = vec![]; p.layer(s, 0.0, ui * full, || self.player(p, m, w, h, &mut b)); if full > 0.5 { hits = b; } } self.hits = hits;
    }
    /// what Claude asks for. It stays hidden until your face matched, and only then it can be answered
    fn request(&self, p: &Pen, m: &Model, a: &Ask, q: R, row: f32, hits: &mut Vec<(R, LAct)>) {
        let e = row * 0.28; let (bh, bw) = (row * 0.62, q.w - 2.0 * e); let y = q.y + q.h - e - bh; let btn = |q: R, s: &str, bg: C| p.squeezed(q, m.jelly(q), || { p.rr(q, q.h / 2.0, bg); p.text(s, q, Fam::Text, row * 0.26, 600, Al::M, WHITE); });
        if !m.ready { let b = r(q.x + e, y, bw, bh); btn(b, if self.face { tr("Show with Face ID") } else { tr("Unlock to answer") }, WHITE.a(0.16)); hits.push((b, LAct::Ask)); return; }
        // what is allowed here must be easy to read, whatever is behind the glass
        let ty = q.y - row * 0.08; if p.glass.is_some() { p.rr(r(q.x + e * 0.5, ty - row * 0.02, q.w - e, y - ty - row * 0.06), row * 0.2, BLACK.a(0.45)); } p.text(&a.tool, r(q.x + e, ty, bw, row * 0.3), Fam::Text, row * 0.23, 600, Al::L, WHITE.a(0.6)); let c = r(q.x + e, ty + row * 0.3, bw, row * 1.12);
        // only what can be read in full can be allowed
        let fits = p.g.fits(&a.what, Fam::Mono, row * 0.21, 500, c.w, c.h); if fits { p.para(&a.what, c, Fam::Mono, row * 0.21, 500, Al::L, WHITE); } else { p.para(tr("Too long to show here. Answer it in Claude."), c, Fam::Text, row * 0.23, 500, Al::L, WHITE.a(0.85)); }
        if !fits { let b = r(q.x + e, y, bw, bh); btn(b, tr("Deny"), C::rgb(0x3A3A3C)); hits.push((b, LAct::Answer(a.id, false))); return; }
        let half = (bw - e) / 2.0; for (i, (s, bg, ok)) in [(tr("Deny"), C::rgb(0x3A3A3C), false), (tr("Allow"), C::rgb(0x0A84FF), true)].into_iter().enumerate() { let b = r(q.x + e + (half + e) * i as f32, y, half, bh); btn(b, s, bg); hits.push((b, LAct::Answer(a.id, ok))); }
    }
    fn home(&self, p: &Pen, m: &Model, w: f32, h: f32, hits: &mut Vec<(R, LAct)>) {
        let s = r(0.0, 0.0, w, h); let c = m.clock; let t = |s: &str, x: f32, y: f32, ww: f32, px: f32, wt: i32, al: Al, c: C| p.text(s, r(x, y - px, ww, px * 2.0), Fam::Text, px, wt, al, c);
        let tinted = |s: &str, y: f32, px: f32, wt: i32, c: C| { t(s, 0.0, y + 1.0, w, px, wt, Al::M, BLACK.a(0.28 * c.3)); t(s, 0.0, y, w, px, wt, Al::M, c); }; let shadow = |s: &str, y: f32, px: f32, wt: i32| tinted(s, y, px, wt, WHITE);
        let full = r(0.0, 0.0, w, h); let show = |i: usize| self.big.page(m.now, i);
        // the clock gives way when the cards need its room
        let top = self.place.iter().filter(|p| p.a > 0.01).map(|p| p.y).fold(h, f32::min); let up = (0.303 * h - top).max(0.0); let head = || {
        let px = 0.137 * h; let q = r(((w - 4.2 * px) / 2.0).round(), (0.1 * h).round(), 4.2 * px, 0.175 * h); let hm = format!("{:02}:{:02}", c.h, c.mi); let glass = self.digits(p, &hm, q, px, s);
        // the date takes a light colour from the wallpaper, and the serif font when the clock has it
        p.layer(full, 0.0, show(0), || { let mut d = lang::full(c.wd as usize, c.mo, c.d); if !self.clock { d = format!("{d}  {hm}"); } let ink = self.color.map(|c| c.mix(WHITE, 0.25)).or(glass.as_ref().map(|g| g.date)).unwrap_or(WHITE); let (dq, dp) = (r(0.0, 0.0805 * h, w, 0.049 * h), 0.0265 * h); let f = if self.font.0 == Fam::Serif { Fam::Serif } else { Fam::Text };
            p.text(&d, r(0.0, dq.y + 1.0, w, dq.h), f, dp, 600, Al::M, BLACK.a(0.14 + 0.36 * glass.as_ref().map_or(0.0, |g| g.bright))); p.text(&d, dq, f, dp, 600, Al::M, ink); });
        if self.clock { p.layer(full, 0.0, show(1), || {
            let Some(d) = &glass else { return p.text(&hm, q, self.font.0, px, self.font.1, Al::M, WHITE.a(0.85)) };
            self.lay(p, d, q, r(q.x, q.y - up, q.w, q.h), s);   // the cards push the clock up, and it looks at the wallpaper where it is then
        }); }
        // status row
        p.layer(full, 0.0, show(1), || {
        let px = 0.0155 * h; let mut it: Vec<(u32, String, &str)> = vec![];
        if let Some((n, ac)) = m.battery { it.push((if ac { 0xE83E } else { 0xE83F }, format!("{n}%"), if ac { "Plugged in" } else { "" })); }
        if let Some(n) = m.mouse { it.push((0xE962, format!("{n}%"), tr("Mouse"))); }
        if let Some(x) = &m.weather { if let Some(a) = x.aqi { it.push((0xE81E, format!("AQI {a}"), match a { 0..=50 => tr("Good"), 51..=100 => tr("Moderate"), 101..=150 => tr("Sensitive"), 151..=200 => tr("Unhealthy"), _ => tr("Very bad") })); } it.push((match x.code { 0 | 1 => 0xE706, 51.. => 0xEB42, _ => 0xE753 }, format!("{:.0}°C", x.temp), tr(&x.text))); it.push((0xED39, x.sunset.clone(), "")); }
        let wd = |i: &(u32, String, &str)| px * 1.7 + p.g.text_w(&i.1, Fam::Text, px, 700) + if i.2.is_empty() { 0.0 } else { px * 0.45 + p.g.text_w(i.2, Fam::Text, px * 0.82, 500) }; let gap = px * 1.5; let all: f32 = it.iter().map(|i| wd(i)).sum::<f32>() + gap * it.len().saturating_sub(1) as f32; let (mut x, y) = ((w - all) / 2.0, 0.277 * h);
        for i in &it { p.icon(i.0, x + px * 0.6, y, px * 1.05, WHITE); let a = p.g.text_w(&i.1, Fam::Text, px, 700); t(&i.1, x + px * 1.7, y, a + 2.0, px, 700, Al::L, WHITE); if !i.2.is_empty() { t(i.2, x + px * 2.15 + a, y, w, px * 0.82, 500, Al::L, WHITE.a(0.85)); } x += wd(i) + gap; }
        }); }; if up > 0.0 { p.layer(full, 0.0, 1.0 - up / (0.16 * h), || p.moved(0.0, -up, head)) } else { head() }
        // Space looks for your face, and only its sign stays: the cards go with the rest
        p.layer(full, 0.0, show(1), || {
        // cards: a new one comes out from under the player and pushes it up
        let u = 0.164 * w / 9.4; let cw = 0.164 * w; let x = (w - cw) / 2.0; let row = 0.058 * h;
        let clock = clocks(m); *p.frost.borrow_mut() = self.blur.clone().map(|b| (b, s));
        // real glass: all cards are one picture, so what flows between two of them shows too
        if let Some(g) = p.glass { let on = self.order.iter().map(|&i| (self.place[i], self.tall(i, w, h))).filter(|c| c.0.a > 0.003); let (top, end) = on.fold((h, 0.0f32), |v, c| (v.0.min(c.0.y), v.1.max(c.0.y + c.1))); let b = 0.008 * h; if end > top { p.melted(g, r(x - b, top - b, cw + 2.0 * b, end - top + 2.0 * b)); } }
        for &i in self.order.iter().rev() {
            let pl = self.place[i]; if pl.a <= 0.003 { continue; } let ch = self.tall(i, w, h); let q = r(x, pl.y, cw, ch); let mut mine = vec![]; let hits_ = &mut mine; // a new one stands still; the cards above it, drawn later, rise and uncover it
            let mut card = || p.scaled(pl.s, w / 2.0, pl.y, || {
                if i == 0 {
                    material::paint(p, q, 1.0 * u, material::Kind::Card, if p.glass.is_some() { pl.a } else { 1.0 }); let mut hv = vec![]; p.layer(q, 1.0 * u, 1.0, || { let mut ui = Ui { page: None, p, m, u, hits: &mut hv, hover: None, note: None, age: 9999.0 }; ui.draw(View::Player, q); });
                    // the cover opens the artwork page here; only on the island it opens the music app
                    hits_.extend(hv.into_iter().filter(|h| !matches!(h.act, Act::Lyrics | Act::Output | Act::OpenMusic)).map(|h| (h.q, LAct::V(h.act)))); hits_.push((r(q.x, q.y, q.w, 2.3 * u), LAct::Artwork)); hits_.push((r(q.x, q.y + 3.2 * u, 2.0 * u, 1.7 * u), LAct::Lyrics)); hits_.push((r(q.x + q.w - 2.0 * u, q.y + 3.2 * u, 2.0 * u, 1.7 * u), LAct::Out));
                } else if i > 2 {
                    // what else is running: the name and how far it is, never what it is about
                    material::paint(p, q, row * 0.36, material::Kind::Card, if p.glass.is_some() { pl.a } else { 1.0 }); let all = q; let q = r(q.x, q.y, q.w, row); let (ix, tx) = (q.x + row * 0.5, q.x + row * 0.95); let mut on = None; let (l, v, c) = match i {
                        3 => { let Some(a) = m.agent() else { return }; logo(p, &a.id, ix, q.cy(), row * 0.5, 1.0, 0.0); (a.name.clone(), match a.work { _ if !m.asks.is_empty() => tr("Needs approval").into(), Work::Approval => tr("Needs approval").into(), Work::Input => tr("Needs your input").into(), _ => { on = clock[2].clone(); mmss(m.now - a.since) } }, ORANGE) }
                        6 => { let Some((n, b, _)) = &m.buds_on else { return }; let e = row * 0.62; crate::ears::picture(p, n, m.buds.as_ref(), r(ix - e / 2.0, q.cy() - e / 2.0, e, e), 1.0); (n.clone(), b.map_or(tr("Connected").into(), |b| format!("{b} %")), if b.map_or(false, |b| b <= 20) { RED } else { GREEN }) }
                        // the lesson: how much of the day is left, and a tick for done
                        7 => { let Some(s) = m.duo() else { return }; let e = row * 0.74; crate::pip::show(p, m, ix, q.cy(), e, crate::pip::Mood::of(m), 0.0); ("Duolingo".into(), crate::needs::hm(s), crate::pip::INK) }
                        4 => { let Some(k) = m.prog() else { return }; let g = GREEN; p.icon(0xE896, ix, q.cy(), row * 0.34, WHITE); (tr(&k.title).to_string(), k.shown(m.now).map_or("…".into(), |t| format!("{:.0} %", t * 100.0)), g) }
                        _ => { let Some(t) = m.rec else { return }; p.dot(ix, q.cy(), row * 0.12, RED); on = clock[3].clone(); (tr("Recording").into(), mmss(m.now - t), WHITE) } };
                    let end = if i == 7 { let rr = row * 0.3; let bx = q.x + q.w - row * 0.5; let b = r(bx - rr, q.cy() - rr, 2.0 * rr, 2.0 * rr); p.squeezed(b, m.jelly(b), || { p.dot(bx, q.cy(), rr, C::rgb(0x2C2C2E)); p.icon(0xE73E, bx, q.cy(), rr * 0.9, WHITE); }); hits_.push((b, LAct::V(Act::DuoDone))); row * 0.72 } else { 0.0 };
                    let q = r(q.x, q.y, q.w - end, q.h); let vw = clock_w(p, &v, row * 0.32, 600); rolled(p, &v, on.as_ref(), q.x + q.w - row * 0.35, q.cy(), row * 0.32, 600, c); t(&l, tx, q.cy(), q.x + q.w - row * 0.55 - vw - tx, row * 0.28, 600, Al::L, WHITE);
                    if let (3, Some(a)) = (i, m.asks.first()) { p.clip(all, || self.request(p, m, a, r(q.x, q.y + row, q.w, all.h - row), row, hits_)); }
                } else {
                    material::paint(p, q, row * 0.36, material::Kind::Card, if p.glass.is_some() { pl.a } else { 1.0 }); let rr = row * 0.3; let mut bx = q.x + row * 0.5; let mut btn = |ic: u32, bg: C, fg: C, a: LAct| { let b = r(bx - rr, q.cy() - rr, rr * 2.0, rr * 2.0); p.squeezed(b, m.jelly(b), || { p.dot(bx, q.cy(), rr, bg); p.icon(ic, bx, q.cy(), rr * 0.9, fg); }); hits_.push((b, a)); bx += rr * 2.4; };
                    let (l, v) = if i == 1 { btn(0xE711, C::rgb(0x2C2C2E), WHITE, LAct::AwakeOff); (tr("Stay Awake"), mmss(m.now - m.awake.unwrap_or(m.now))) } else { btn(if m.timer_paused.is_some() { 0xE768 } else { 0xE769 }, ORANGE.a(0.3), ORANGE, LAct::V(Act::TimerPause)); btn(0xE711, C::rgb(0x2C2C2E), WHITE, LAct::V(Act::TimerStop)); (tr("Focus"), mmss(m.timer_left().unwrap_or(0.0).ceil())) };
                    let vw = clock_w(p, &v, row * 0.46, 600); rolled(p, &v, clock[2 - i].as_ref(), q.x + q.w - row * 0.28, q.cy(), row * 0.46, 600, ORANGE); t(l, q.x, q.cy() + row * 0.05, q.w - row * 0.42 - vw, row * 0.26, 600, Al::R, ORANGE);
                }
                // the cards behind are a little lighter, so their edges show
                if pl.s < 1.0 { p.rr(q, if i == 0 { u } else { row * 0.36 }, WHITE.a((1.0 - pl.s) / 0.06 * 0.12)); }
            });
            p.layer(full, 0.0, pl.a, || match pl.strip { Some(v) => p.clip(r(x - 40.0, pl.y + (ch - v) * pl.s, cw + 80.0, v * pl.s + 40.0), card), None => card() });
            if pl.free { hits.append(&mut mine); }
        }
        *p.frost.borrow_mut() = None; // the island is drawn with the same pen, and it is black
        let n = self.count; let hid = (self.fold.x as f32 - n as f32 + 1.0).clamp(0.0, 1.0); if n > 0 && hid > 0.3 { let a = (hid - 0.3) / 0.7; let s = if lang::zh() { format!("{n} 个实时活动") } else { format!("{n} Live {}", if n == 1 { "Activity" } else { "Activities" }) }; let px = 0.0155 * h; let tw = p.g.text_w(&s, Fam::Text, px, 500); let (x, y) = ((w - tw) / 2.0 + px * 0.45, 0.8 * h); p.dot(x - px * 0.75, y, px * 0.2, WHITE.a(a)); t(&s, x, y, tw + 4.0, px, 500, Al::L, WHITE.a(a)); }
        });
        // you
        let (cx, cy, rr) = (w / 2.0, 0.873 * h, 0.0265 * h); let sh = (self.shake.x * std::f64::consts::TAU * 3.0).sin() as f32 * self.shake.x as f32 * 0.012 * h;
        p.layer(full, 0.0, show(2), || { p.dot(cx, cy, rr, WHITE.a(0.25)); if let Some(a) = &self.avatar { p.image(a, r(cx - rr, cy - rr, rr * 2.0, rr * 2.0), rr, 1.0) } else { p.icon(0xE77B, cx, cy, rr, WHITE) } });
        p.layer(full, 0.0, show(3), || shadow(&self.name, 0.92 * h, 0.0165 * h, 600)); hits.push((r(cx - 0.09 * w, 0.84 * h, 0.18 * w, 0.14 * h), LAct::Entry)); let y = 0.952 * h; let px = 0.0135 * h;
        // the line below takes a light colour from the wallpaper there, like the date
        let (bw, bh) = ((0.124 * w).round(), (0.033 * h).round()); let field = { let q = r((cx - bw / 2.0).round() - PAD, (y - 0.0165 * h).round() - PAD, bw + 2.0 * PAD, bh + 2.0 * PAD); self.glass(&self.field, p, "", q, bh * 8.0, s, Look { fam: Fam::Text, weight: 500, shape: Shape::Pane, tint: None }) };
        let hint = |s: &str| { let g = field.as_ref(); let b = g.map_or(0.0, |g| g.bright); if b > 0.0 { for (dx, dy) in [(0.0, 1.5), (-1.0, 0.5), (1.0, 0.5)] { t(s, dx, y - 0.006 * h + dy, w, px, 600, Al::M, BLACK.a(0.3 * b)); } } tinted(s, y - 0.006 * h, px, 600, g.map_or(WHITE, |g| if b > 0.3 { WHITE } else { g.date })) };
        p.layer(full, 0.0, show(4), || match self.say {
            Say::Entry | Say::Checking | Say::Wrong => {
                let glass = self.boxed == Boxed::Glass; let q = r((cx - bw / 2.0).round() + sh, (y - 0.0165 * h).round(), bw, bh); let rad = q.h / 2.0; let real = if let Some(d) = field.as_ref().filter(|_| glass) { let q = r(q.x - PAD, q.y - PAD, bw + 2.0 * PAD, bh + 2.0 * PAD); self.lay(p, d, q, q, s); p.rr(r(q.x + PAD, q.y + PAD, bw, bh), rad, BLACK.a(0.36 * d.bright)); true } else { false }; if real {} else if let (Boxed::Glass | Boxed::Frosted, Some(b)) = (self.boxed, &self.blur) { p.layer(q, rad, 1.0, || p.image(b, s, 0.0, 1.0)); }
                match self.boxed { _ if real => {} Boxed::Glass => { p.rr(q, rad, BLACK.a(0.14)); p.grad(q, rad, &[(0.0, WHITE.a(0.14)), (1.0, WHITE.a(0.05))], false) } Boxed::Frosted => p.rr(q, rad, WHITE.a(0.19)), Boxed::Clear => p.rr(q, rad, WHITE.a(0.1)), Boxed::Dark => p.rr(q, rad, BLACK.a(0.5)) } if self.boxed != Boxed::Dark && !real { p.stroke_rr(q, rad, WHITE.a(0.34), 1.0); }
                // as on the Mac: from the left, behind a caret
                let x = q.x + rad * 0.8; let d = q.h * 0.3; let left = (self.until - m.now).max(0.0).ceil(); let wait = left > 0.0; let n = self.pw.chars().count().min(if wait { 14 } else { 18 }); for i in 0..n { p.dot(x + (i as f32 + 0.4) * d, q.cy(), d * 0.34, WHITE); }
                if wait && n > 0 { t(&if lang::zh() { format!("{left} 秒") } else { format!("{left} s") }, q.x, q.cy(), q.w - rad * 0.8, px, 500, Al::R, WHITE.a(0.6)); }
                let again = if lang::zh() { format!("{left} 秒后重试") } else { format!("Try again in {left} s") }; if n == 0 { t(match self.say { _ if wait => &again, Say::Checking => tr("Checking…"), Say::Wrong if self.trouble.is_some() => tr(self.trouble.unwrap_or("")), Say::Wrong => tr("Wrong password"), _ => tr("Enter Password") }, x + 3.0, q.cy(), q.w - rad, px, 500, Al::L, WHITE.a(0.6)); }
                if self.say != Say::Checking && caret(m.now - self.typed) { let ch = q.h * 0.56; p.rr(r((x + n as f32 * d).round(), q.cy() - ch / 2.0, (h / 700.0).round().max(1.0), ch), 1.0, WHITE); }
            }
            Say::Open => { let t = ((m.now - m.scan.1).max(0.0) * 1000.0) % 3700.0; tinted(tr("Press any key to open"), y - 0.006 * h, px, 500, WHITE.a(atf(t, &[(0.0, 0.0, E::Lin), (350.0, 1.0, E::Out), (2850.0, 1.0, E::Lin), (3200.0, 0.0, E::Out)]))) }
            Say::Hint => hint(if self.face { tr("Enter Password, or click the island for Face ID") } else { tr("Enter Password") }), Say::Face => hint(tr("Looking for your face…")), Say::FaceNo => hint(tr("Not recognised. Click the island to try again, or type your password")),
        });
    }
    fn player(&self, p: &Pen, m: &Model, w: f32, h: f32, hits: &mut Vec<(R, LAct)>) {
        let sp = self.split.x as f32; let c = m.clock; let Some(k) = &m.media else { return }; let white = |a| WHITE.a(a);
        let t = |s: &str, x: f32, y: f32, ww: f32, px: f32, wt: i32, al: Al, c: C| p.text(s, r(x, y - px, ww, px * 2.0), Fam::Text, px, wt, al, c);
        // clock: from the middle to the top right corner, smaller
        let px = h * (0.031 - 0.014 * sp); let (a, b) = (format!("{:02}:{:02}", c.h, c.mi), lang::full(c.wd as usize, c.mo, c.d)); let (wa, wb) = (p.g.text_w(&a, Fam::Text, px, 700), p.g.text_w(&b, Fam::Text, px, 600)); let all = wa + wb + px * 0.6; let (x0, x1) = ((w - all) / 2.0, w * 0.965 - all); let x = x0 + (x1 - x0) * sp; let y = h * (0.09 - 0.048 * sp); t(&a, x, y, wa + 4.0, px, 700, Al::L, WHITE); t(&b, x + wa + px * 0.6, y, wb + 4.0, px, 600, Al::L, white(0.85));
        let x = w * (0.307 - 0.25 * sp); let ww = 0.381 * w; let rr = 0.021 * h; let round = |x: f32, y: f32| material::paint(p, r(x - rr, y - rr, 2.0 * rr, 2.0 * rr), rr, material::Kind::Round, 1.0); let circle = |ic: u32, cx: f32, cy: f32, on: bool| { let b = r(cx - rr, cy - rr, 2.0 * rr, 2.0 * rr); p.squeezed(b, m.jelly(b), || { if on { p.dot(cx, cy, rr, white(0.95)) } else { round(cx, cy) } p.icon(ic, cx, cy, rr * 0.9, if on { BLACK } else { WHITE }); }) }; let mx = x + ww - rr; let pour = self.pop.x as f32; if pour <= 0.001 { circle(0xE712, mx, 0.645 * h, false); } hits.push((r(mx - rr, 0.645 * h - rr, 2.0 * rr, 2.0 * rr), LAct::More));
        t(neat(&k.title), x, 0.628 * h, ww * 0.85, 0.0245 * h, 700, Al::L, WHITE); t(&k.artist, x, 0.662 * h, ww * 0.85, 0.0225 * h, 500, Al::L, white(0.7));
        let pos = k.pos_at(m.now); let q = r(x, 0.7145 * h, ww, 0.007 * h); let pos = self.seek.map_or(pos, |t| t as f64 * k.end); let slider = |v: R, val: f32, g: Grab, c: C| { let bar = |p: &Pen| bars::draw(p, Style::Thick, v, Some(val), c, m.now); let l = self.knob.lift.x as f32; if self.on == g && l > 0.01 { let q = self.knob.shape(v.x + v.h / 2.0 + (v.w - v.h) * val, v.cy(), 0.017 * h, 0.0115 * h, 12.0); crate::drop::draw(p, q, l, WHITE, l.min(1.0), |p, part| if part == Part::Back { p.picture() } else { bar(p) }) } else { bar(p) } };
        slider(q, if k.end > 0.0 { (pos / k.end) as f32 } else { 0.0 }, Grab::Seek, white(0.95)); hits.push((r(q.x, q.y - 0.012 * h, q.w, 0.031 * h), LAct::V(Act::Seek(0.0))));
        t(&mmss(pos), x, 0.745 * h, 0.1 * w, 0.0145 * h, 500, Al::L, white(0.65)); if k.end > 0.0 { t(&format!("−{}", mmss(k.end - pos)), x, 0.745 * h, ww, 0.0145 * h, 500, Al::R, white(0.65)); }
        let cy = 0.803 * h; for (a, dx, s) in [(Act::Prev, -0.073, 0.027), (Act::Toggle, 0.0, 0.038), (Act::Next, 0.073, 0.027)] { let gx = x + ww / 2.0 + dx * w; let b = r(gx - 0.03 * w, cy - 0.04 * h, 0.06 * w, 0.08 * h); p.squeezed(b, m.jelly(b), || glyph(p, a, gx, cy, s * h, k.playing, WHITE)); hits.push((b, LAct::V(a))); }
        // only what the music app offers
        for (ic, cx, on, a) in [k.shuffle.map(|on| (0xE8B1, x + 0.006 * w, on, Act::Shuffle)), k.repeat.map(|n| (if n == 1 { 0xE8ED } else { 0xE8EE }, x + ww - 0.006 * w, n > 0, Act::Repeat))].into_iter().flatten() { let b = r(cx - 0.02 * w, cy - 0.03 * h, 0.04 * w, 0.06 * h); p.squeezed(b, m.jelly(b), || p.icon(ic, cx, cy, 0.021 * h, white(if on { 1.0 } else { 0.55 }))); if on { p.dot(cx, cy + 0.022 * h, 0.0025 * h, WHITE); } hits.push((r(cx - 0.02 * w, cy - 0.03 * h, 0.04 * w, 0.06 * h), LAct::V(a))); }
        p.icon(0xE993, x + 0.004 * w, 0.885 * h, 0.017 * h, white(0.6)); p.icon(0xE995, x + ww - 0.004 * w, 0.885 * h, 0.017 * h, white(0.6)); let v = r(x + 0.02 * w, 0.8815 * h, ww - 0.04 * w, 0.007 * h); slider(v, self.volume, Grab::Volume, white(0.9)); hits.push((r(v.x, v.y - 0.012 * h, v.w, 0.031 * h), LAct::Volume));
        let (hx, hy, rr) = (0.074 * w, 0.955 * h, 0.021 * h); circle(0xE7F8, hx, hy, false); hits.push((r(hx - rr, hy - rr, 2.0 * rr, 2.0 * rr), LAct::Home));
        // lyrics and queue in one pill; the white dot stands on the page that is open
        let lx = 0.926 * w; let step = 2.3 * rr; let queue = true; let at = |n: f32| if queue { lx - step * (2.0 - n) } else { lx }; let pill = r(at(1.0) - rr, hy - rr, lx - at(1.0) + 2.0 * rr, 2.0 * rr); p.squeezed(pill, m.jelly(pill), || material::paint(p, pill, rr, material::Kind::Round, 1.0));
        let d = (self.dot.x as f32).clamp(0.0, 1.0); let l = self.spot.lift.x as f32; let spot = self.spot.shape(at(self.spot.pos.x as f32), hy, rr * 0.9 * (0.5 + 0.5 * d), rr * 0.9 * (0.5 + 0.5 * d), 2.3); let tabs = [(1.0, 0xE8BD, LAct::Lyrics), (2.0, 0xE8FD, LAct::Queue)];
        crate::drop::draw(p, spot, l, WHITE, d, |p, part| { let inside = part == Part::In; if part == Part::Back { return p.picture(); } for (n, ic, _) in &tabs { if *n < 2.0 || queue { p.icon(*ic, at(*n), hy, rr * 0.9, if inside { BLACK.mix(C::rgb(0x409CFF), l.min(1.0)) } else { WHITE }); } } });
        for (n, _, a) in tabs { if n < 2.0 || queue { hits.push((r(at(n) - rr * 1.1, hy - rr, 2.2 * rr, 2.0 * rr), a)); } }
        let g = self.page.x as f32; if g > 0.0 { let q = r(0.56 * w, 0.07 * h, 0.37 * w, 0.84 * h); p.layer(r(0.0, 0.0, w, h), 0.0, g, || p.scaled(0.97 + 0.03 * g, q.cx(), q.cy(), || if self.shown == 2 { self.next(p, m, q, h, hits) } else if m.lines.is_empty() { t(tr("No synced lyrics for this song"), q.x, 0.45 * h, q.w, 0.024 * h, 600, Al::L, white(0.6)) } else { lyric_list(p, m, q, 0.043 * h, 0.036 * h, 1.0, pos, 700) })); }
        // the "…" menu grows out of its button. While it is open a click anywhere else only closes it
        if pour > 0.001 { let (rh, mw) = (0.042 * h, 0.17 * w); let n = 1 + self.outs.len(); let q = r(mx + rr - mw, 0.645 * h - rr * 1.5 - rh * n as f32 - 0.012 * h, mw, rh * n as f32 + 0.012 * h); let mut own = vec![];
            use crate::drop::smooth; let by = 0.645 * h; let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
            // a drop rises out of the button, still hanging on to it, and opens into the menu
            let e = smooth(0.0, 0.5, pour); let b = smooth(0.24, 1.0, pour) + (pour - 1.0).max(0.0); let (dw, dh) = (2.0 * rr * (1.0 + 0.25 * e), 2.0 * rr * (1.0 + 0.9 * e)); let low = mix(by + rr, q.y + q.h, e);
            let drop = r(mix(mx - dw / 2.0, q.x, b), mix(low - dh, q.y, b), mix(dw, q.w, b), mix(dh, q.h, b)); let rad = mix(dw / 2.0, 0.02 * h, b.min(1.0)); let left = rr * (1.0 - 0.8 * smooth(0.0, 0.3, pour) * (1.0 - smooth(0.6, 1.0, pour))); 
            // while the two lie on the same spot they must not pull at each other: together they would swell into a larger circle
            let near = 48.0 * smooth(0.08, 0.32, pour) * (1.0 - smooth(0.5, 0.9, pour)); let dim = smooth(0.0, 0.3, pour); let gap = 0.008 * h;
            if let Some(g) = p.glass { p.melted(g, drop.inset(-gap)); let y = drop.y + drop.h; p.melted(g, r(mx - 1.6 * rr, y, 2.6 * rr + gap, (by + rr + gap - y).max(0.0))); }
            material::blob(p, r(mx - left, by - left, 2.0 * left, 2.0 * left), left, near, dim); material::blob(p, drop, rad, near, dim); p.icon(0xE712, mx, by, rr * 0.9, WHITE.a((left / rr * 1.6 - 0.6).max(0.0)));
            let app = if k.player.is_empty() { tr("Open the music app").to_string() } else { format!("{} {}", if lang::zh() { "打开" } else { "Open" }, k.player) }; let g = b.min(1.0);
            p.layer(drop, rad, smooth(0.25, 0.8, g), || p.blurred((1.0 - g) * 0.02 * h, |p| p.squeezed_to(q, drop, || { let t = |s: &str, x: f32, y: f32, ww: f32, px: f32, wt: i32, al: Al, c: C| p.text(s, r(x, y - px, ww, px * 2.0), Fam::Text, px, wt, al, c);
                for i in 0..n { let y = q.y + 0.006 * h + rh * (i as f32 + 0.5); let (ic, s, a) = if i == 0 { (0xE8A7, app.as_str(), LAct::OpenApp) } else { (if self.outs[i - 1].2 { 0xE73E } else { 0xE7F5 }, self.outs[i - 1].0.as_str(), LAct::Speaker(i - 1)) }; let on = i > 0 && self.outs[i - 1].2; p.icon(ic, q.x + 0.022 * h, y, 0.016 * h, white(if on { 1.0 } else { 0.6 })); t(s, q.x + 0.042 * h, y, q.w - 0.056 * h, 0.0155 * h, if on { 600 } else { 500 }, Al::L, WHITE); if i == 0 && n > 1 { p.rr(r(q.x + 0.014 * h, y + rh / 2.0, q.w - 0.028 * h, 1.0), 0.0, white(0.12)); } own.push((r(q.x, y - rh / 2.0, q.w, rh), a)); } })));
            if self.menu.to > 0.0 { own.push((r(0.0, 0.0, w, h), LAct::More)); *hits = own; } }
    }
    /// "Playing Next"
    fn next(&self, p: &Pen, m: &Model, q: R, h: f32, hits: &mut Vec<(R, LAct)>) {
        let t = |s: &str, x: f32, y: f32, ww: f32, px: f32, wt: i32, c: C| p.text(s, r(x, y - px, ww, px * 2.0), Fam::Text, px, wt, Al::L, c); let (row, z) = (0.084 * h, 0.06 * h); let top = q.y + 0.085 * h;
        t(tr("Playing Next"), q.x, q.y + 0.02 * h, q.w, 0.026 * h, 700, WHITE); if m.queue.is_empty() && self.gone.is_empty() { let pair = m.media.as_ref().map_or(false, |k| k.app.to_lowercase().contains("bitchord")) && !crate::connect::KNOWN.load(std::sync::atomic::Ordering::Relaxed); t(tr(if pair { "Pair BitChord to see what comes next: Settings, Lock Screen, Music, Connect" } else { "Nothing comes next, or this app does not say" }), q.x, q.y + 0.055 * h, q.w, 0.017 * h, 500, WHITE.a(0.65)); return; } t(tr("Continue Playing"), q.x, q.y + 0.05 * h, q.w, 0.017 * h, 500, WHITE.a(0.65));
        let rise = self.rise.x as f32; let gone = self.gone.len(); let one = |k: &Next, i: f32, a: f32, line: bool| { if a <= 0.0 { return; } let y = top + i * row; let c = r(q.x, y + (row - z) / 2.0, z, z); p.rr(c, 0.008 * h, WHITE.a(0.14 * a)); match &k.art { Some(b) => p.image(b, c, 0.008 * h, a), None => p.icon(0xEC4F, c.cx(), c.cy(), z * 0.42, WHITE.a(0.5 * a)) }
            let x = q.x + z + 0.016 * h; t(&k.title, x, c.cy() - 0.0125 * h, q.w - z - 0.016 * h, 0.019 * h, 600, WHITE.a(a)); t(&k.artist, x, c.cy() + 0.0145 * h, q.w - z - 0.016 * h, 0.0165 * h, 500, WHITE.a(0.65 * a)); if line { p.rr(r(x, y + row, q.w - z - 0.016 * h, 1.0), 0.0, WHITE.a(0.12 * a)); } };
        for (i, k) in self.gone.iter().enumerate() { let y = i as f32 - gone as f32 + rise; one(k, y, (rise / gone as f32 * 1.6 - 0.6).max(0.0) * (1.0 + y).clamp(0.0, 1.0), false); }
        // a tapped song: the others dim until it plays
        for (i, k) in m.queue.iter().enumerate() { one(k, i as f32 + rise, if self.picked.map_or(false, |n| n != i) { 0.35 } else { 1.0 } * (crate::queue::ROWS as f32 - i as f32 - rise).clamp(0.0, 1.0), i + 1 < m.queue.len()); hits.push((r(q.x, top + i as f32 * row, q.w, row), LAct::Pick(i))); }
    }
    pub fn at(&self, x: f32, y: f32) -> Option<(R, LAct)> { self.hits.iter().find(|h| h.0.has(x, y)).copied() }
}
#[test] fn wrong_passwords_make_you_wait() {
    assert_eq!([0, 2, 3, 4, 17, 99].map(wait), [0.0, 0.0, 2.0, 4.0, 30.0, 30.0]); let mut l = Lock::new(); let mut go = |l: &mut Lock, now: f64| { l.pw = "x".into(); l.enter(now) };
    for _ in 0..3 { assert!(go(&mut l, 100.0).is_some() && l.say == Say::Checking); l.answered(l.ask_n); l.wrong(100.0); } assert!(go(&mut l, 101.9).is_none()); assert!(l.pw == "x" && l.say == Say::Wrong, "what you typed stays"); assert!(go(&mut l, 102.0).is_some()); l.answered(l.ask_n); l.wrong(102.0); assert!(go(&mut l, 105.9).is_none() && go(&mut l, 106.0).is_some());
    l.pw.clear(); assert!(l.enter(200.0).is_none() && l.say == Say::Entry);
    // Escape, or a click, while a password is checked: no second one goes out before the answer
    let mut l = Lock::new(); assert!(go(&mut l, 1.0).is_some()); l.asked = 11.0; l.clear(1.1); assert!(l.say == Say::Checking); for t in [1.2, 5.0] { l.say = Say::Entry; assert!(go(&mut l, t).is_none(), "{t}"); } assert_eq!(l.pw, "x"); assert!(go(&mut l, 11.0).is_some(), "no answer ever came");
    // the first answer comes after the second question, or after an unlock: it is nobody's
    let mut l = Lock::new(); go(&mut l, 1.0); let old = l.ask_n; assert!(go(&mut l, 12.0).is_some()); assert!(!l.answered(old) && l.asked > 12.0); let n = l.ask_n; assert!(l.answered(n) && !l.answered(n)); go(&mut l, 13.0); let n = l.ask_n; l.forget(); assert!(!l.answered(n)); go(&mut l, 13.1); assert!(!l.answered(n));
    let mut l = Lock::new(); assert!(go(&mut l, 1.0).is_some()); l.answered(l.ask_n); l.wrong(1.2); l.clear(1.3); assert!(l.say == Say::Hint && go(&mut l, 1.4).is_some());
}
#[cfg(test)]
#[test] fn the_cover_on_the_card_opens_the_artwork_page() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } let g = Gfx::new().unwrap(); let c = g.ctx().unwrap(); let t = g.target(&c, 1920, 1080).unwrap(); let m = crate::shots::demo(&g, None); let mut l = Lock::new(); for _ in 0..300 { l.step(1.0 / 144.0, &m); }
    unsafe { c.SetTarget(&t); c.BeginDraw(); l.draw(&Pen::new(&g, &c), &m, 1920.0, 1080.0); c.EndDraw(None, None).unwrap(); }
    let q = l.hits.iter().find(|h| h.1 == LAct::Artwork).expect("the music card").0; assert!(l.at(q.x + 0.25 * q.h, q.cy()).unwrap().1 == LAct::Artwork); assert!(!l.hits.iter().any(|h| h.1 == LAct::V(Act::OpenMusic)));
}
