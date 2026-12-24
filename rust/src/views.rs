//! What is drawn inside the island. All sizes are in P (the pill height), measured from the references.
use crate::{bars::{self, Style}, gfx::*, model::*};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { Idle, /// small facts while nothing runs
    Glance, Music, Agent, Timer, Prog, Rec, Call, Note, Home, Player, Lyrics, Agents, Calendar, Tray, Grid, CallCard, /// the clipboard shelf
    Clips, Lock, /// keyboard light with its brightness slider
    Keys, /// the small pages of a copy and of the timer
    /// the sound mode of the earbuds
    Buds, ProgX, ProgDone, ProgDoneX, TimerX, TimerSet, /// Face ID setup, grown out of the island
    Enroll, /// something waits for a click, and its small pages: a reminder that is due, a program that hangs, a new reminder, a code for the phone
    Need, Due, Hung, Remind, Qr }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Prev, Toggle, Next, Shuffle, Repeat, Seek(f32), Volume, Lyrics, Output, Tab(View), Close, OpenAgent, Mute, Hang, Answer, Decline, OpenCall, NewEvent, Month(i32), Day(i64), TimerSet(u32), TimerPause, TimerStop, Awake, Record, Lock, Settings, KbLight(f32), Ear(f32), /// a tap on a side ball, the minute ruler
    Ball(Live), Ruler, TrayItem(usize), TrayShare, TrayClear, Clip(usize), ClipClear, Pin(usize), ClipOpen(usize), ClipQr(usize), Done, Later, Forget(usize), Wait, End }
/// the one gap between a page's edge and what is on it: left, top, right and bottom the same. `--shots` measures it
pub const EDGE: f32 = 0.6;
/// how much further in a line of text beside a round corner of a page starts, so that its gap to the curve is EDGE too
const CORNER: f32 = 0.32;
/// from one tab button to the next
pub const TAB: f32 = 1.047;
/// a title without "(Official Video)" and the like
pub fn neat(s: &str) -> &str { let mut s = s; while let Some(i) = s.rfind(['(', '[']).filter(|i| *i > 0 && s.trim_end().ends_with([')', ']'])) { let l = s[i..].to_lowercase(); if ["official", "lyric", "audio", "video", "visuali"].iter().any(|k| l.contains(k)) { s = s[..i].trim_end() } else { break } } s }
#[test] fn titles() { assert_eq!(neat("Say Something (Official Video)"), "Say Something"); assert_eq!(neat("Halo (Live) [Lyrics]"), "Halo (Live)"); assert_eq!(neat("(Official Video)"), "(Official Video)"); }
pub struct Hit { pub q: R, pub act: Act }
impl View {
    /// a small pill that may slide away while a window is under it; messages, questions and pages stay
    pub fn rests(self) -> bool { matches!(self, View::Idle | View::Glance | View::Music | View::Agent | View::Timer | View::Prog | View::Rec | View::Call) }
    pub fn big(self) -> bool { matches!(self, View::Home | View::Player | View::Lyrics | View::Agents | View::Calendar | View::Tray | View::Clips | View::Grid | View::Buds | View::CallCard) }
    /// small pages: they open like a pill, but close when the mouse leaves
    pub fn page(self) -> bool { matches!(self, View::Keys | View::ProgX | View::ProgDoneX | View::TimerX | View::TimerSet | View::Due | View::Hung | View::Remind | View::Qr) }
    /// the live activity it shows
    pub fn live(self) -> Option<Live> { Some(match self { View::Rec => Live::Rec, View::Agent => Live::Ai, View::Prog => Live::Prog, View::Timer => Live::Timer, View::Music => Live::Media, _ => return None }) }
    pub fn tabs(self) -> bool { self.big() && self != View::CallCard }
    /// width, height, radius in P
    pub fn size(self, m: &Model) -> (f32, f32, f32) {
        match self {
            View::Idle => (1.95, 1.0, 0.5),
            View::Music | View::Prog | View::Glance => (4.4, 1.0, 0.5), View::Timer | View::ProgDone => (6.86, 1.0, 0.5), View::Rec => (4.85, 1.0, 0.5), View::Agent => (4.4, if m.agent().map_or(false, |a| a.work != Work::Working) { 1.15 } else { 1.0 }, 0.5),
            View::ProgX | View::ProgDoneX | View::TimerX => (9.45, 1.9, 0.95), View::TimerSet => (9.45, 3.1, 1.05), View::Call => (4.4, 1.0, 0.5),
            View::Note => { let (w, h) = m.note.as_ref().map_or((1.95, 1.0), |n| n.n.size()); (w, h, (h / 2.0).min(1.05)) }
            View::Player => (9.4, 4.95, 1.2), // the three tabs are one size: a press never moves the edge away from the mouse
            View::Home | View::Tray | View::Clips | View::Grid | View::Buds => if m.cal_on { (16.2, 4.95, 1.2) } else { (9.4, 4.95, 1.2) },
            View::Lyrics => (9.4, 5.0, 1.2), View::Agents => (12.8, 5.2, 1.25), View::Calendar => (14.5, 8.1, 1.4),
            View::CallCard => (7.85 + 1.65 * m.the_call().map_or(1, |c| call_buttons(c).len()) as f32, 2.4, 1.2), View::Lock => (4.4, 1.0, 0.5), View::Enroll => (11.85, 14.2, 1.55), View::Keys => (9.45, 2.4, 1.05),
            View::Need => m.need_size(), View::Due => m.due_size(), View::Hung => (9.45, 3.1, 1.05), View::Remind => m.remind_size(), View::Qr => (6.2, 6.2, 1.2),
        }
    }
}
/// only buttons that really work (DECISIONS.md)
fn call_buttons(c: &Call) -> Vec<(Act, u32, C, C)> {
    let (grey, red) = (C::rgb(0x3A3A3C), C::rgb(0xFF453A)); let mut b = vec![(Act::OpenCall, 0xE8A7, grey, WHITE)];
    if c.phase == Phase::Active && c.can_mute { b.push(if c.muted { (Act::Mute, 0xF781, WHITE, BLACK) } else { (Act::Mute, 0xE720, grey, WHITE) }); }
    if c.phase == Phase::Ringing && c.can_answer { b.push((Act::Decline, 0xE711, red, WHITE)); b.push((Act::Answer, 0xE717, GREEN, WHITE)); }
    if c.phase == Phase::Active && c.can_end { b.push((Act::Hang, 0xE711, red, WHITE)); } b
}
pub struct Ui<'a, 'b> { pub p: &'a Pen<'b>, pub m: &'a Model, pub u: f32, pub hits: &'a mut Vec<Hit>, pub hover: Option<Act>, /// the message to draw: a leaving one is not the model's any more
    pub note: Option<&'a Shown>, /// ms since this view came
    pub age: f64 }
pub fn glyph(p: &Pen, k: Act, x: f32, y: f32, s: f32, playing: bool, c: C) {
    let tri = |x: f32, d: f32| p.path(&[(x - d * s * 0.42, y - s * 0.46), (x + d * s * 0.42, y), (x - d * s * 0.42, y + s * 0.46)], true, None, c);
    match k {
        Act::Prev => { tri(x - s * 0.42, -1.0); tri(x + s * 0.42, -1.0) } Act::Next => { tri(x - s * 0.42, 1.0); tri(x + s * 0.42, 1.0) }
        _ if playing => { p.rr(r(x - s * 0.44, y - s * 0.62, s * 0.3, s * 1.24), s * 0.08, c); p.rr(r(x + s * 0.14, y - s * 0.62, s * 0.3, s * 1.24), s * 0.08, c) }
        _ => p.path(&[(x - s * 0.42, y - s * 0.62), (x + s * 0.62, y), (x - s * 0.42, y + s * 0.62)], true, None, c),
    }
}
/// the bars of the waveform: steady when paused
pub fn wave(p: &Pen, x: f32, y: f32, u: f32, n: usize, m: &Model, big: bool) {
    let on = m.media.as_ref().map_or(false, |k| k.playing); let (w, gap) = (u * 0.055, u * 0.075);
    for i in 0..n {
        let f = 1.9 + (i as f64 * 1.7).sin().abs() * 1.6; let a = ((m.now * f + i as f64 * 0.9).sin() * 0.5 + 0.5) as f32;
        let h = if on { u * (0.1 + a * if big { 0.26 } else { 0.32 }) } else { u * 0.09 };
        p.rr(r(x + i as f32 * (w + gap), y - h / 2.0, w, h), w / 2.0, m.accent);
    }
}
/// the pixel mascot of the agent page, drawn from squares
pub fn mascot(p: &Pen, x: f32, y: f32, s: f32, c: C) {
    const M: [&str; 6] = [".######.", ".#.##.#.", "########", ".######.", ".#.##.#.", ".#.##.#."];
    let k = s / 8.0; for (j, l) in M.iter().enumerate() { for (i, ch) in l.bytes().enumerate() { if ch == b'#' { p.rr(r(x + i as f32 * k, y + (j as f32 + 1.0) * k, k + 0.35, k + 0.35), 0.0, c); } } }
}
pub const CLAY: C = C::rgb(0xD97757);
impl Ui<'_, '_> {
    pub(crate) fn hit(&mut self, q: R, act: Act) { self.hits.push(Hit { q, act }); }
    pub(crate) fn lit(&self, a: Act) -> f32 { if self.hover == Some(a) { 1.0 } else { 0.0 } }
    pub(crate) fn t(&self, s: &str, x: f32, y: f32, w: f32, k: f32, wt: i32, al: Al, c: C) { let u = self.u; self.p.text(s, r(x, y - u, w, u * 2.0), Fam::Text, k * u, wt, al, c) }
    pub(crate) fn button(&mut self, x: f32, y: f32, rad: f32, act: Act, icon: u32, bg: C, fg: C) { let k = 1.0 + 0.05 * self.lit(act); let q = r(x - rad, y - rad, rad * 2.0, rad * 2.0); self.p.squeezed(q, self.m.jelly(q), || { self.p.dot(x, y, rad * k, bg); self.p.icon(icon, x, y, rad * 0.85 * k, fg); }); self.hit(q, act); }
    /// `q` is the full size of the view; the island clips it while it moves
    pub fn draw(&mut self, v: View, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let cy = q.cy();
        match v {
            View::Idle => {
                if m.vpn { p.icon(0xEA18, q.x + q.h / 2.0, cy, 0.3 * u, GREEN); }
                self.privacy(q);
            }
            View::Glance => self.glance(q),
            View::Music => { let k = Self::pop(self.age); let z = 0.62 * u; let (x, w) = (q.x + q.h / 2.0, q.x + q.w - self.end(q) - 0.575 * u); p.scaled(k, x, cy, || self.cover(r(x - z / 2.0, cy - z / 2.0, z, z), 0.17)); wave(p, w, cy, u, 5, m, false); }
            View::Agent => self.agent(q), View::Timer => self.timer(q), View::Prog => self.prog(q), View::Rec => self.rec(q),
            View::ProgX => self.prog_x(q), View::ProgDone => self.prog_done(q), View::ProgDoneX => self.prog_done_x(q), View::TimerX => self.timer_x(q), View::TimerSet => self.timer_set(q),
            View::Call => if let Some(c) = m.the_call() {
                let col = if c.phase == Phase::Ended { RED } else { GREEN }; p.icon(0xE717, q.x + q.h / 2.0, cy, u * 0.5, col);
                let s = match c.phase { Phase::Ringing => "Incoming".into(), Phase::Active => mmss(m.now - c.since), Phase::Ended => "Ended".into() };
                self.label(&s, q.x + q.w - self.end(q), cy, 0.42, col);
            },
            View::Note => self.message(q),
            View::Player => self.player(q),
            View::Home => {
                self.player(r(q.x, q.y, 9.4 * u, q.h));
                if m.cal_on { let e = EDGE * u; p.rr(r(q.x + 9.4 * u, q.y + e, 0.035 * u, q.h - 2.0 * e), 0.0, WHITE.a(0.14)); self.day(r(q.x + 9.4 * u + e, q.y + e, q.w - 9.4 * u - 2.0 * e, q.h - 2.0 * e), 3); }
            }
            View::Lyrics => self.lyrics(q), View::Agents => self.agents(q), View::Tray => self.tray(q), View::Clips => self.clips(q), View::Grid => self.grid(q), View::Buds => self.ears_page(q), View::CallCard => self.call(q),
            View::Calendar => { let c = q.inset(EDGE * u); let w = 6.0 * u; self.day(r(c.x, c.y, w, c.h), 5); let x = c.x + w + 0.9 * u; self.month(r(x, c.y, c.x + c.w - x, c.h)); }
            View::Lock => self.scan(q), View::Enroll => self.enroll(q), View::Keys => self.keys(q),
            View::Need => self.need(q), View::Due => self.due_page(q), View::Hung => self.hung_page(q), View::Remind => self.remind_page(q), View::Qr => self.qr_page(q),
        }
    }
    /// cover with the flip of a song change: squeeze away, open blurred, sharpen
    pub fn cover(&self, q: R, rad: f32) {
        let (p, m) = (self.p, self.m); let t = (m.now - m.flip_at) as f32 * 1000.0; let rad = rad * self.u;
        let sq = |k: f32| r(q.cx() - q.w * k / 2.0, q.y, q.w * k, q.h);
        if t < 65.0 { if let Some(b) = &m.old_art { return p.image_fit(b, sq(1.0 - (t / 65.0).powi(2)), rad * (1.0 - t / 65.0).max(0.4), 1.0); } }
        match &m.art {
            Some(b) if t < 235.0 => { let k = ((t - 65.0) / 70.0).clamp(0.02, 1.0); let bl = q.w * 0.3 * (1.0 - ((t - 135.0) / 100.0).clamp(0.0, 1.0)); p.layer(sq(k), rad, 1.0, || p.blurred(bl, |p| p.image_fit(b, sq(k), 0.0, 1.0))); }
            Some(b) => p.image(b, q, rad, 1.0),
            None => { p.rr(q, rad, C::rgb(0x2C2C2E)); p.icon(0xE8D6, q.cx(), q.cy(), q.w * 0.45, GREY) }
        }
    }
    fn player(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let (x, y) = (q.x, q.y); let soft = if p.frost.borrow().is_some() { WHITE.a(0.8) } else { GREY }; // grey is lost on glass
        let Some(k) = &m.media else { self.t("Nothing playing", x, y + q.h / 2.0, q.w, 0.45, 500, Al::M, GREY); return };
        let e = EDGE * u; let x1 = x + q.w - e; self.cover(r(x + e, y + e, 1.65 * u, 1.65 * u), 0.36); let tx = x + e + 1.65 * u + 0.35 * u; let w = x1 - 1.7 * u - tx; let title = neat(&k.title); let big = (0.45 * w / p.g.text_w(title, Fam::Text, 0.45 * u, 700).max(1.0)).clamp(0.38, 0.45);
        self.t(title, tx, y + e + 0.55 * u, w, big, 700, Al::L, WHITE); self.t(&k.artist, tx, y + e + 1.1 * u, w, 0.42, 400, Al::L, soft); wave(p, x1 - 0.705 * u, y + e + 0.55 * u, u, 6, m, true);
        let pos = m.seek.map_or(k.pos_at(m.now), |t| t as f64 * k.end); let t = if k.end > 0.0 { (pos / k.end) as f32 } else { 0.0 }; let tw = p.g.text_w(&format!("−{}", mmss(k.end)), Fam::Text, 0.33 * u, 500) + 0.3 * u; let bar = r(x + e + tw, y + 2.62 * u, q.w - 2.0 * (e + tw), 0.29 * u);
        self.t(&mmss(pos), x + e, bar.cy(), tw, 0.33, 500, Al::L, soft); if k.end > 0.0 { self.t(&format!("−{}", mmss(k.end - pos)), x1 - tw, bar.cy(), tw, 0.33, 500, Al::R, soft); }
        slide(p, &m.knob, bar, t, u, C(0.82, 0.82, 0.84, 1.0), m.now); self.hit(r(bar.x, bar.y - 0.25 * u, bar.w, bar.h + 0.5 * u), Act::Seek(0.0));
        let cy = y + q.h - e - 0.46 * u; let c = q.x + q.w / 2.0;
        for (a, dx, s) in [(Act::Prev, -1.65, 0.55), (Act::Toggle, 0.0, 0.74), (Act::Next, 1.65, 0.55)] { let k2 = s * (1.0 + 0.08 * self.lit(a)); let b = r(c + (dx - 0.75) * u, cy - 0.75 * u, 1.5 * u, 1.5 * u); p.squeezed(b, m.jelly(b), || glyph(p, a, c + dx * u, cy, k2 * u, k.playing, C(0.92, 0.92, 0.94, 1.0))); self.hit(b, a); }
        for (a, x, i) in [(Act::Lyrics, x + e + 0.31 * u, 0xE8FD), (Act::Output, x1 - 0.31 * u, 0xE7F8)] { let b = r(x - 0.6 * u, cy - 0.6 * u, 1.2 * u, 1.2 * u); p.squeezed(b, m.jelly(b), || p.icon(i, x, cy, 0.62 * u, WHITE.a(0.8).mix(WHITE, self.lit(a)))); self.hit(b, a); }
    }
    /// one centred line each: the sung one white in the middle, filling word by word, the others fading out to the top and bottom
    fn lyrics(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(k) = &m.media else { self.t("Nothing playing", q.x, q.cy(), q.w, 0.45, 500, Al::M, GREY); return };
        if m.lines.is_empty() { self.t("No synced lyrics for this song", q.x, q.cy(), q.w, 0.42, 500, Al::M, GREY); return; }
        let pos = k.pos_at(m.now); let cur = m.line_at(pos); let i0 = cur.unwrap_or(0) as i32; let e = EDGE * u; let (step, w) = (1.18 * u, q.w - 2.0 * e);
        let roll = if cur.is_some() { let mut s = crate::spring::Spring::at(1.0); s.go(0.0, crate::spring::ROLL); s.step((pos - m.lines[i0 as usize].t).max(0.0)); s.x as f32 } else { 0.0 }; // 1 = the line before still stands in the middle
        p.faded(q, 1.7 * u, || for i in (i0 - 3).max(0)..=(i0 + 2).min(m.lines.len() as i32 - 1) {
            let n = &m.lines[i as usize]; let d = (i - i0) as f32 + if i0 > 0 { roll } else { 0.0 }; let y = q.cy() + d * step; let near = (1.0 - d.abs()).max(0.0); let a = 0.34 + 0.66 * near; if d.abs() > 2.6 { continue; }
            // a long line gets smaller; only a very long one is cut
            let full = p.g.text_w(&n.text, Fam::Text, 0.54 * u, 600); let px = (0.54 * (w / full.max(1.0)).min(1.0)).max(0.34) * u; let tw = full * px / (0.54 * u); if tw > w + 1.0 { self.t(&n.text, q.x + e, y, w, px / u, 600, Al::M, WHITE.a(a)); continue; }
            let Some(l) = p.g.layout(&n.text, Fam::Text, px, 600, tw + 8.0, true) else { continue }; let (x, y) = (q.cx() - tw / 2.0, y - layout_h(&l) / 2.0);
            if Some(i as usize) == cur && !n.words.is_empty() { let sp: Vec<_> = n.words.iter().map(|w| (w.2, w.3, ((pos - w.0) / (w.1 - w.0).max(0.05)).clamp(0.0, 1.0) as f32)).collect(); p.karaoke(&l, x, y, WHITE.a(0.45), WHITE, &sp) } else { p.lay(&l, x, y, WHITE.a(if Some(i as usize) == cur || i < i0 { a } else { 0.34 })) }
        });
        self.hit(q, Act::Tab(View::Player));
    }
    fn agents(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; let x = q.x + e; let y0 = q.y + e + 0.34 * u;
        p.icon(0xE9D5, x + (0.22 + CORNER) * u, y0, 0.42 * u, GREY); self.t(&m.agent().map_or("Progress".into(), |a| a.facts(m)), x + (0.62 + CORNER) * u, y0, 8.6 * u, 0.4, 500, Al::L, GREY);
        self.button(q.x + q.w - e - 1.19 * u, y0, 0.34 * u, Act::OpenAgent, 0xE8A7, C::rgb(0x12381F), GREEN); self.button(q.x + q.w - e - 0.34 * u, y0, 0.34 * u, Act::Close, 0xE711, C::rgb(0x2C2C2E), GREY);
        let Some(a) = m.agent() else { self.t("No agent is working", q.x, q.cy(), q.w, 0.45, 500, Al::M, GREY); return };
        let y = q.y + 1.95 * u; mascot(p, x, y - 0.42 * u, 0.8 * u, CLAY); self.t(&a.name, x + 1.1 * u, y, 4.0 * u, 0.55, 700, Al::L, WHITE);
        let nx = x + 1.3 * u + p.g.text_w(&a.name, Fam::Text, 0.55 * u, 700); let (s, c) = match a.work { Work::Working => ("Working on your task", CLAY), Work::Approval => ("Needs your approval", ORANGE), Work::Input => ("Waiting for your answer", ORANGE), Work::Done => ("Finished", GREEN) };
        p.dot(nx + 0.1 * u, y, 0.1 * u, c); self.t(s, nx + 0.36 * u, y, q.x + q.w - nx - 0.6 * u, 0.42, 600, Al::L, c);
        let card = a.file.is_some(); let w = if card { 6.0 * u } else { q.w - 2.2 * u }; let n = a.steps.len().saturating_sub(3);
        for (i, (s, done)) in a.steps[n..].iter().enumerate() {
            let y = q.y + (2.86 + 0.74 * i as f32) * u; let k = x + 0.25 * u;
            if *done { p.path(&[(k - 0.16 * u, y), (k - 0.04 * u, y + 0.13 * u), (k + 0.18 * u, y - 0.15 * u)], false, Some(0.075 * u), CLAY) } else { p.path(&[(k - 0.12 * u, y - 0.16 * u), (k + 0.18 * u, y), (k - 0.12 * u, y + 0.16 * u)], true, None, CLAY) }
            self.t(s, x + 0.66 * u, y, w, 0.42, 500, Al::L, WHITE);
        }
        if let Some((f, add, del)) = &a.file {
            let c = r(q.x + q.w - e - 5.4 * u, q.y + q.h - e - 2.05 * u, 5.4 * u, 2.05 * u); crate::material::paint(p, c, 0.5 * u, crate::material::Kind::Chip, 1.0);
            p.icon(0xE8A5, c.x + 0.6 * u, c.y + 0.62 * u, 0.42 * u, CLAY); let tw = |s: String| p.g.text_w(&s, Fam::Text, 0.38 * u, 700); let dw = tw(format!("−{del}")) + tw(format!("+{add}")) + 0.5 * u; self.t(f, c.x + 1.0 * u, c.y + 0.62 * u, c.w - 1.2 * u - dw, 0.4, 700, Al::L, CLAY);
            self.t(&format!("−{del}"), c.x, c.y + 0.62 * u, c.w - 0.4 * u, 0.38, 700, Al::R, C::rgb(0xE5644E)); let d = p.g.text_w(&format!("−{del}"), Fam::Text, 0.38 * u, 700); self.t(&format!("+{add}"), c.x, c.y + 0.62 * u, c.w - 0.62 * u - d, 0.38, 700, Al::R, GREEN);
            self.t(if a.saving { "Saving…" } else { "Saved" }, c.x + 0.4 * u, c.y + 1.2 * u, c.w, 0.34, 500, Al::L, GREY);
            bars::draw(p, Style::Thin, r(c.x + 0.4 * u, c.y + 1.6 * u, c.w - 0.8 * u, 0.085 * u), if a.saving { None } else { Some(1.0) }, CLAY, m.now);
        } else if !a.usage.is_empty() {
            for (i, (l, left)) in a.usage.iter().take(2).enumerate() { let y = q.y + q.h - e - (0.12 + 0.6 * i as f32) * u; self.t(l, x, y, 3.6 * u, 0.34, 500, Al::L, GREY); bars::draw(p, Style::Thin, r(x + 3.7 * u, y - 0.05 * u, 5.4 * u, 0.1 * u), Some(left / 100.0), CLAY, m.now); self.t(&format!("{left:.0}% left"), q.x, y, q.w - e, 0.34, 500, Al::R, GREY); }
        }
    }
    /// one row: who, and what can be done. Everything round lies on the circle of the card's own ends
    fn call(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(c) = m.the_call() else { return }; let (d, e, cy) = (1.4 * u, 0.5 * u, q.cy()); let x = q.x + e;
        p.dot(x + d / 2.0, cy, d / 2.0, if c.app.contains("WhatsApp") { C::rgb(0x25D366) } else { C::rgb(0x5865F2) }); p.icon(0xE717, x + d / 2.0, cy, 0.7 * u, WHITE);
        let b = call_buttons(c); let x1 = q.x + q.w - e - (1.65 * b.len() as f32 - 0.25) * u; let tx = x + d + 0.35 * u; let w = x1 - 0.3 * u - tx;
        let s = match c.phase { Phase::Ringing => format!("{} call", c.app), Phase::Active => mmss(m.now - c.since), Phase::Ended => "Call ended".into() };
        self.t(&s, tx, cy - 0.33 * u, w, 0.38, 500, Al::L, GREY); self.t(if c.phase == Phase::Ringing && c.who.ends_with(" call") { "Incoming" } else { &c.who }, tx, cy + 0.27 * u, w, 0.52, 700, Al::L, WHITE);
        for (i, (a, ic, bg, fg)) in b.into_iter().enumerate() { self.button(x1 + d / 2.0 + i as f32 * 1.65 * u, cy, d / 2.0, a, ic, bg, fg); }
        if c.phase != Phase::Ended { self.hit(q, Act::OpenCall); }
    }
    fn day(&mut self, q: R, rows: usize) {
        let (u, m, p) = (self.u, self.m, self.p); let small = rows <= 3; let today = m.today(); let day = if small { today } else { m.day.unwrap_or(today) };
        let wk = week(day); let y = q.y + 0.3 * u;
        // the date: at the right on the home page, behind its two buttons, and at the left on the calendar page
        let (a, b, w) = (DAYS[(day + 3).rem_euclid(7) as usize].to_uppercase(), civil(day).2.to_string(), format!("W{wk}")); let tw = |s: &str, k: f32| p.g.text_w(s, Fam::Text, k * u, 700); let (wa, wb, ww) = (tw(&a, 0.42), tw(&b, 0.42), tw(&w, 0.34)); let g = 0.16 * u; let x = if small { q.x + q.w - wa - wb - ww - 2.0 * g - CORNER * u } else { q.x + CORNER * u };
        self.t(&a, x, y, wa + 4.0, 0.42, 700, Al::L, RED); self.t(&b, x + wa + g, y, wb + 4.0, 0.42, 700, Al::L, WHITE); self.t(&w, x + wa + wb + 2.0 * g, y, ww + 4.0, 0.34, 700, Al::L, RED.a(0.6));
        if small { self.button(x - 0.55 * u, y, 0.3 * u, Act::Tab(View::Calendar), 0xE740, WHITE.a(0.16), WHITE); self.button(x - 1.3 * u, y, 0.3 * u, Act::NewEvent, 0xE710, WHITE.a(0.16), WHITE); }
        let evs = m.agenda(rows, !small); let hues = [C::rgb(0x7D6BE8), C::rgb(0x3E8EF7), C::rgb(0xE8A33D), C::rgb(0x4CC38A)];
        let gap = 0.14 * u; let top = q.y + 0.86 * u; let n = evs.len().max(1) as f32; let all = q.y + q.h - top; let h = ((all - gap * (n - 1.0)) / n).min(1.38 * u); let y0 = top + (all - h * n - gap * (n - 1.0)) / 2.0; // a few events stand in the middle
        for (i, e) in evs.iter().enumerate() {
            let k = r(q.x, y0 + i as f32 * (h + gap), q.w, h); let hue = hues[i % 4]; // concentric with the corner of the page, so the gap stays the same around it
            p.rr(k, (0.72 * u).min(k.h / 2.0), hue.a(0.17)); p.rr(r(k.x + 0.32 * u, k.y + 0.24 * u, 0.1 * u, k.h - 0.48 * u), 0.05 * u, hue);
            self.t(&e.title, k.x + 0.58 * u, k.cy() - 0.22 * u, k.w - 0.9 * u, 0.4, 600, Al::L, hue.mix(WHITE, 0.25)); let hm = |s: i64| { let s = s.rem_euclid(86400); format!("{:02}:{:02}", s / 3600, s / 60 % 60) }; let when = if e.all_day { "All day".into() } else { format!("{} – {}", hm(e.start), hm(e.end)) };
            // an event of a later day says which day
            let on = e.start.div_euclid(86400); let when = if on > day { let (_, mo, d) = civil(on); let w = DAYS[(on + 3).rem_euclid(7) as usize]; let on = if on == day + 1 { "Tomorrow".into() } else if on < day + 7 { format!("{w} {d}") } else { format!("{d} {}", MONTHS[mo as usize - 1]) }; format!("{on} · {when}") } else { when }; self.t(&when, k.x + 0.58 * u, k.cy() + 0.22 * u, k.w - 0.9 * u, 0.35, 500, Al::L, hue);
        }
        if evs.is_empty() { self.t(if day != today { "No events" } else if small { "No more events today" } else { "No events coming up" }, q.x, (top + q.y + q.h) / 2.0, q.w, 0.4, 500, Al::M, GREY); }
        if small { self.hit(r(q.x, top, q.w, q.y + q.h - top), Act::Tab(View::Calendar)); }
    }
    fn month(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let c = m.clock; let n = c.mo as i32 - 1 + m.month; let (yr, mo) = (c.y + n.div_euclid(12), n.rem_euclid(12) as u32 + 1); let name = MONTHS[mo as usize - 1].to_uppercase(); let name = if yr == c.y { name } else { format!("{name} {yr}") };
        let end = q.x + q.w - CORNER * u; self.t(&name, q.x, q.y + 0.3 * u, end - q.x, 0.42, 700, Al::R, RED); let x = end - p.g.text_w(&name, Fam::Text, 0.42 * u, 700) - 0.55 * u;
        for (x, by, ic, can) in [(x, 1, 0xE76C, m.month < 11), (x - 0.75 * u, -1, 0xE76B, m.month > -1)] { if can { self.button(x, q.y + 0.3 * u, 0.3 * u, Act::Month(by), ic, WHITE.a(0.16), WHITE); } }
        let cw = (q.w - 0.66 * u) / 6.0; let q0 = q; let q = r(q.x + 0.33 * u - cw / 2.0, q.y, q.w, q.h);
        for i in 0..7 { self.t(&DAYS[i][..1], q.x + i as f32 * cw, q.y + 1.15 * u, cw, 0.37, 600, Al::M, if i > 4 { GREY } else { WHITE }); }
        let first = days(yr, mo, 1); let now = m.today(); let off = (first + 3).rem_euclid(7); let next = if mo == 12 { days(yr + 1, 1, 1) } else { days(yr, mo + 1, 1) };
        for d in 0..next - first { let i = d + off; let (x, y) = (q.x + (i % 7) as f32 * cw, q.y + (1.8 + 0.68 * (i / 7) as f32) * u); let z = first + d; let today = z == now; let on = m.day.map_or(today, |k| k == z); let act = Act::Day(z);
            // the filled circle is the day in the list; today stays red without it
            if on { p.dot(x + cw / 2.0, y, 0.33 * u, if today { RED } else { WHITE }); } else if self.lit(act) > 0.0 { p.dot(x + cw / 2.0, y, 0.33 * u, WHITE.a(0.16)); }
            self.t(&(d + 1).to_string(), x, y, cw, 0.38, 600, Al::M, if on && !today { BLACK } else if today && !on { RED } else if i % 7 > 4 && !on { GREY } else { WHITE });
            if !on && m.events.iter().any(|e| e.end > z * 86400 && e.start < z * 86400 + 86400) { p.dot(x + cw / 2.0, y + 0.27 * u, 0.04 * u, WHITE.a(0.6)); } self.hit(r(x, y - 0.34 * u, cw, 0.68 * u), act); }
        let k = r(q0.x, q0.y + q0.h - 1.0 * u, q0.w, 1.0 * u); p.squeezed(k, self.m.jelly(k), || { p.rr(k, 0.5 * u, WHITE.a(0.14 + 0.06 * self.lit(Act::NewEvent))); self.t("+  New event", k.x, k.cy(), k.w, 0.43, 600, Al::M, WHITE); }); self.hit(k, Act::NewEvent);
    }
    /// the dot of the iPhone, two thirds along: an app uses the camera, the microphone, the screen or your location
    fn privacy(&self, q: R) { if let Some((c, t)) = self.m.private { self.p.dot(q.x + 0.67 * q.w, q.cy(), 0.085 * self.u, c.a(((self.m.now - t) / 0.3).clamp(0.0, 1.0) as f32)); } }
    /// what you copied, the pinned ones first; a press copies it again
    fn clips(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p);
        const LINE: f32 = 0.384;   // one line of the small text: whole ones, never a cut one
        if m.clips.is_empty() { p.stroke_rr(q.inset(EDGE * u), 0.6 * u, WHITE.a(0.16), 1.5); p.icon(0xE77F, q.cx(), q.cy() - 0.4 * u, 0.8 * u, GREY); self.t("What you copy shows here", q.x, q.cy() + 0.5 * u, q.w, 0.42, 500, Al::M, GREY); return }
        let full = View::Clips.size(m).0 - 2.0 * EDGE + 0.15; let n = (full / 2.5) as usize; let step = full / n as f32;
        for (i, c) in m.clips.iter().take(n).enumerate() {
            let k = r(q.x + (EDGE + step * i as f32) * u, q.y + EDGE * u, (step - 0.15) * u, 2.8 * u); let lit = self.lit(Act::Clip(i));
            // its buttons lie on the card, so they come before it: the first one under the mouse gets the click
            if let crate::clip::What::Text(s) = &c.what { let (y, s1) = (k.y + k.h - 0.46 * u, 0.28 * u); let free = crate::clip::pins(&m.clips) < crate::clip::PINS; if c.pin || free { let a = Act::Pin(i); self.hit(r(k.x + k.w - 0.46 * u - s1, y - s1, 2.0 * s1, 2.0 * s1), a); } if let Some(l) = crate::needs::link(s) { self.hit(r(k.x + 0.46 * u - s1, y - s1, 2.0 * s1, 2.0 * s1), Act::ClipOpen(i)); if l.len() <= 200 { self.hit(r(k.x + 1.14 * u - s1, y - s1, 2.0 * s1, 2.0 * s1), Act::ClipQr(i)); } } }
            p.squeezed(k, m.jelly(k), || { p.rr(k, 0.4 * u, WHITE.a(0.1 + 0.06 * lit)); match (&c.what, &c.small) {
                (crate::clip::What::Text(s), _) => p.clip(r(k.x + 0.22 * u, k.y + 0.22 * u, k.w - 0.44 * u, 4.0 * LINE * u), || p.para(&crate::clip::lines(s), k.inset(0.22 * u), Fam::Text, 0.32 * u, 500, Al::L, WHITE.a(0.92))),
                (_, Some(b)) => { p.image(b, k, 0.4 * u, 1.0); if lit > 0.0 { p.rr(k, 0.4 * u, WHITE.a(0.12)); } }
                _ => p.icon(0xE8B9, k.cx(), k.cy(), 0.9 * u, GREY) } });
            for h in self.hits.iter() { let (ic, c) = match h.act { Act::Pin(n) if n == i => if c.pin { (0xE841, ORANGE) } else { (0xE718, WHITE) }, Act::ClipOpen(n) if n == i => (0xE8A7, WHITE), Act::ClipQr(n) if n == i => (0xED14, WHITE), _ => continue }; p.dot(h.q.cx(), h.q.cy(), h.q.w / 2.0, WHITE.a(0.14 + 0.1 * self.lit(h.act))); p.icon(ic, h.q.cx(), h.q.cy(), 0.3 * u, c); }
            self.hit(k, Act::Clip(i));
        }
        self.t("Press one to copy it again", q.x + (EDGE + CORNER) * u, q.y + q.h - (EDGE + 0.32) * u, 6.0 * u, 0.36, 500, Al::L, WHITE.a(0.75));
        let k = r(q.x + q.w - (EDGE + CORNER + 1.7) * u, q.y + q.h - (EDGE + 0.64) * u, 1.7 * u, 0.64 * u); p.squeezed(k, m.jelly(k), || self.t("Clear", k.x, k.cy(), k.w, 0.38, 600, Al::R, RED)); self.hit(k, Act::ClipClear);
    }
    fn tray(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p);
        if m.tray.is_empty() || m.drag { let ms = self.age * 1000.0; if m.drag { p.dashes(q.inset(EDGE * u), 0.6 * u, WHITE.a(0.5), 1.5, -14.0 * (m.now / 0.9).fract() as f32) } else { p.stroke_rr(q.inset(EDGE * u), 0.6 * u, WHITE.a(0.16), 1.5) } p.icon(0xE896, q.cx(), q.cy() - 0.4 * u, 0.8 * u * crate::anim::atf(ms as f64, &[(120.0, 0.4, crate::anim::E::Lin), (560.0, 1.0, crate::anim::E::Spring)]), if m.drag { WHITE } else { GREY }); self.t("Drop files here", q.x, q.cy() + 0.5 * u, q.w, 0.42, 500, Al::M, GREY); return }
        let full = View::Tray.size(m).0 - 2.0 * EDGE + 0.15; let n = ((full / 2.19) as usize).max(5); let step = full / n as f32;
        for (i, f) in m.tray.iter().rev().take(n).enumerate() { let k = r(q.x + (EDGE + step * i as f32) * u, q.y + EDGE * u, (step - 0.15) * u, 2.5 * u); p.rr(k, 0.4 * u, WHITE.a(0.08 + 0.06 * self.lit(Act::TrayItem(i)))); p.icon(if f.is_dir() { 0xE8B7 } else { 0xE8A5 }, k.cx(), k.y + 0.95 * u, 0.9 * u, C(0.8, 0.8, 0.82, 1.0)); self.t(&f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), k.x + 0.12 * u, k.y + 2.0 * u, k.w - 0.24 * u, 0.32, 500, Al::M, WHITE); self.hit(k, Act::TrayItem(i)); }
        self.t(&format!("{} files", m.tray.len()), q.x + (EDGE + CORNER) * u, q.y + q.h - (EDGE + 0.32) * u, 4.0 * u, 0.36, 500, Al::L, WHITE.a(0.75)); let k = r(q.x + q.w - (EDGE + CORNER + 1.7) * u, q.y + q.h - (EDGE + 0.64) * u, 1.7 * u, 0.64 * u); p.squeezed(k, self.m.jelly(k), || self.t("Clear", k.x, k.cy(), k.w, 0.38, 600, Al::R, RED)); self.hit(k, Act::TrayClear);
        if crate::app::quick_share_exe().exists() { let k = r(q.cx() - 1.5 * u, k.y, 3.0 * u, k.h); p.squeezed(k, self.m.jelly(k), || { p.rr(k, k.h / 2.0, WHITE.a(0.12 + 0.06 * self.lit(Act::TrayShare))); self.t("Quick Share", k.x, k.cy(), k.w, 0.38, 600, Al::M, WHITE); }); self.hit(k, Act::TrayShare); }
    }
    fn grid(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let t = m.timer_left();
        let it: [(Act, u32, String, bool); 6] = [(Act::Tab(View::TimerSet), 0xE916, t.map_or("Timer".into(), |s| mmss(s.ceil())), t.is_some()), (Act::TimerSet(1500), 0xEC4A, "Focus 25".into(), false), (Act::Awake, 0xE7B3, "Awake".into(), m.awake.is_some()), (Act::Record, 0xE7C8, m.rec.map_or("Record".into(), |s| mmss(m.now - s)), m.rec.is_some()),
            (Act::Tab(View::Calendar), 0xE787, "Calendar".into(), false), (Act::Lock, 0xE72E, "Lock".into(), false)];
        // beside a calendar the page is wide: tiles fill it, where six small buttons would stand far apart
        if m.cal_on {
            let gap = 0.24; let (w, h) = ((View::Grid.size(m).0 - 2.0 * EDGE - 2.0 * gap) / 3.0, (View::Grid.size(m).1 - 2.0 * EDGE - gap) / 2.0);
            for (i, (a, ic, s, on)) in it.into_iter().enumerate() {
                let k = r(q.x + (EDGE + (w + gap) * (i % 3) as f32) * u, q.y + (EDGE + (h + gap) * (i / 3) as f32) * u, w * u, h * u); let d = 0.52 * u; let cx = k.x + k.h / 2.0;
                p.squeezed(k, m.jelly(k), || { p.rr(k, 0.6 * u, WHITE.a(0.1 + 0.06 * self.lit(a))); p.dot(cx, k.cy(), d, if on { ORANGE } else { WHITE.a(0.16) }); p.icon(ic, cx, k.cy(), 0.85 * d, WHITE); let x = cx + d + 0.3 * u; self.t(&s, x, k.cy(), k.x + k.w - x - 0.2 * u, 0.44, 600, Al::L, if on { ORANGE } else { WHITE }); }); self.hit(k, a);
            }
            return;
        }
        for (i, (a, ic, s, on)) in it.into_iter().enumerate() { let n = i / 3; let (cx, cy) = (q.cx() + ((i % 3) as f32 - 1.0) * (View::Grid.size(m).0 / 2.0 - EDGE - 0.6) * u, if n == 0 { q.y + (EDGE + 0.6) * u } else { q.y + q.h - (EDGE + 1.03) * u }); self.button(cx, cy, 0.6 * u, a, ic, if on { ORANGE } else { WHITE.a(0.14) }, WHITE); self.t(&s, cx - 1.45 * u, cy + 0.9 * u, 2.9 * u, 0.34, 500, Al::M, if on { ORANGE } else { WHITE.a(0.82) }); }
    }
    /// the tab bar `q` with its drop of glass
    pub fn tab_bar(&mut self, q: R, n: usize, k: &crate::drop::Knob, a: f32) {
        let u = self.u; let at = |i: f32| q.cx() + TAB * (i - (n - 1) as f32 / 2.0) * u; let l = k.lift.x as f32; let icons = [0xEA8A, 0xE8B7, 0xE77F, 0xF0E2, 0xE7F6]; self.p.rim(q, q.h / 2.0, 0.45 * a);
        let spot = k.shape(at(k.pos.x as f32), q.cy(), 0.5 * u, 0.385 * u, 1.05);
        self.p.layer(q.inset(-0.8 * u), 0.0, a, || crate::drop::draw(self.p, spot, l, WHITE.a(0.24), 1.0, |p, part| if part != crate::drop::Part::Back { for (i, ic) in icons.into_iter().take(n).enumerate() { p.icon(ic, at(i as f32), q.cy(), 0.43 * u, if part == crate::drop::Part::In { WHITE.mix(C::rgb(0x409CFF), l.clamp(0.0, 1.0)) } else { C(0.8, 0.8, 0.84, 1.0) }); } }));
        for (i, v) in TABS.into_iter().take(n).enumerate() { self.hit(r(at(i as f32) - 0.52 * u, q.y, 1.04 * u, q.h), Act::Tab(v)); }
    }
}
/// the last one is there only while the mode of the earbuds is known
pub const TABS: [View; 5] = [View::Home, View::Tray, View::Clips, View::Grid, View::Buds];
pub fn tabs(m: &Model) -> usize { if m.buds_mode.is_some() { 5 } else { 4 } }
/// the tab a page belongs to
pub fn tab_of(v: View) -> usize { match v { View::Tray => 1, View::Clips => 2, View::Grid | View::Calendar => 3, View::Buds => 4, _ => 0 } }
/// a bar with a drop of glass on its end while you hold it
pub fn slide(p: &Pen, k: &crate::drop::Knob, v: R, val: f32, u: f32, c: C, now: f64) {
    let l = k.lift.x as f32; let bar = |p: &Pen| bars::draw(p, Style::Thick, v, Some(val), c, now); if l <= 0.01 { return bar(p); }
    crate::drop::draw(p, k.shape(v.x + v.h / 2.0 + (v.w - v.h) * val, v.cy(), 0.4 * u, 0.27 * u, 12.0), l, WHITE, l.min(1.0), |p, part| if part != crate::drop::Part::Back { bar(p) });
}
/// the lyric column of the island and the lock screen. The roll between lines comes from the line times, so it is right
/// after a pause, a seek or a song change without any state to reset.
pub fn lyric_list(p: &Pen, m: &Model, q: R, px: f32, gap: f32, alpha: f32, pos: f64, weight: i32) {
    let cur = m.line_at(pos); let i0 = cur.unwrap_or(0); let since = cur.map_or(9.0, |i| pos - m.lines[i].t);
    let roll = { let mut s = crate::spring::Spring::at(1.0); s.go(0.0, crate::spring::ROLL); s.step(since.max(0.0)); s.x as f32 };   // 1 = previous line still in place
    let lay = |i: usize| p.g.layout(&m.lines[i].text, Fam::Text, px, weight, q.w, true);
    let prev_h = if i0 > 0 && roll > 0.001 { lay(i0 - 1).map_or(0.0, |l| layout_h(&l) + gap) } else { 0.0 }; let above = |i: usize| if i > 0 { lay(i - 1).map_or(0.0, |l| layout_h(&l) + gap) } else { 0.0 }; let mut y = q.y + if i0 > 0 { above(i0) } else { 0.0 } * (1.0 - roll) + (if i0 > 0 { above(i0 - 1) } else { 0.0 } + prev_h) * roll;
    p.clip(r(q.x - 4.0, q.y, q.w + 8.0, q.h), || {
        if i0 > 0 { if let Some(l) = lay(i0 - 1) { let top = y - layout_h(&l) - gap; p.lay(&l, q.x, top, WHITE.a(alpha * (0.3 + 0.7 * roll))); if i0 > 1 && roll > 0.001 { if let Some(b) = lay(i0 - 2) { p.lay(&b, q.x, top - layout_h(&b) - gap, WHITE.a(alpha * 0.3 * roll)); } } } }
        let mut i = i0; while i < m.lines.len() && y < q.y + q.h {
            let n = &m.lines[i]; let Some(l) = lay(i) else { break }; let on = Some(i) == cur; let far = ((y - q.y) / q.h).clamp(0.0, 1.0); let dim = WHITE.a(alpha * 0.42 * (1.0 - far * 0.8));
            if on && !n.words.is_empty() { let sp: Vec<_> = n.words.iter().map(|w| (w.2, w.3, ((pos - w.0) / (w.1 - w.0).max(0.05)).clamp(0.0, 1.0) as f32)).collect(); p.karaoke(&l, q.x, y, WHITE.a(alpha * 0.45), WHITE.a(alpha), &sp) }
            else if on { p.lay(&l, q.x, y, WHITE.a(alpha * (0.42 + 0.58 * (1.0 - roll)))) } else { p.lay(&l, q.x, y, dim) }
            y += layout_h(&l) + gap; i += 1;
        }
    });
}
