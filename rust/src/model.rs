//! Everything the views show. Sources fill it in from events; `now` is seconds since start, so captures are repeatable.
use crate::{gfx::{Bmp, C, WHITE}, lang::tr};
#[derive(Clone, Default)]
pub struct Media { pub app: String, /// its name in the start menu, empty = not known
    pub player: String, pub title: String, pub artist: String, pub album: String, pub playing: bool, pub pos: f64, pub end: f64, pub at: f64, pub rate: f64, /// None = the app does not offer it. repeat: 0 off, 1 this song, 2 the list
    pub shuffle: Option<bool>, pub repeat: Option<u8> }
/// a song that plays later
#[derive(Clone, Debug)]
pub struct Next { pub title: String, pub artist: String, pub art: Option<Bmp> }
impl Media { pub fn pos_at(&self, now: f64) -> f64 { let p = if self.playing { self.pos + (now - self.at) * self.rate } else { self.pos }; if self.end > 0.0 { p.clamp(0.0, self.end) } else { p.max(0.0) } } }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line { pub t: f64, pub end: f64, pub text: String, /// (start, end, first UTF-16 unit, length)
    pub words: Vec<(f64, f64, u32, u32)> }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Work { #[default] Working, Approval, Input, Done }
#[derive(Clone, Default, Debug)]
pub struct Agent { pub id: String, pub name: String, pub work: Work, pub steps: Vec<(String, bool)>, pub file: Option<(String, u32, u32)>, pub saving: bool, pub since: f64, pub usage: Vec<(String, f32)>, /// used by this session, if the agent tells
    pub tokens: Option<u64> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Ringing, Active, Ended }
#[derive(Clone, Debug)]
pub struct Call { pub app: String, pub who: String, pub phase: Phase, pub since: f64, pub muted: bool, pub can_mute: bool, pub can_end: bool, pub can_answer: bool, /// put away while it still rings: only the pill
    pub quiet: bool }
#[derive(Clone, Debug)]
pub struct Prog { pub id: String, pub title: String, pub sub: String, pub t: Option<f32>, pub done: bool, pub at: f64, /// what the ring showed when this value came
    pub from: f32 }
impl Prog { /// the ring runs to a new value in 450 ms
    pub fn shown(&self, now: f64) -> Option<f32> { use crate::anim::*; self.t.map(|t| atf((now - self.at) * 1000.0, &[(0.0, self.from as f64, E::Lin), (450.0, t as f64, E::Spring)]).clamp(0.0, 1.0)) } }
/// what can run for longer than a message
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Live { Rec, Ai, Prog, Timer, Media }
/// the minute ruler of the timer: `p` is the minute under the mark
#[derive(Clone, Default)]
pub struct Ruler { pub p: f64, pub v: f64, pub to: f64, /// mouse x and `p` when the drag began, then the last 100 ms
    pub drag: Option<(f64, f64)>, pub path: Vec<(f64, f64)>, pub shown: i32 }
impl Ruler {
    /// past 1 or 180 it stretches like rubber
    pub fn drawn(&self) -> f64 { let f = |o: f64| (1.0 - 1.0 / (o * 0.55 / 10.67 + 1.0)) * 10.67; if self.p > 180.0 { 180.0 + f(self.p - 180.0) } else if self.p < 1.0 { 1.0 - f(1.0 - self.p) } else { self.p } }
    pub fn minute(&self) -> i32 { (self.p.round() as i32).clamp(1, 180) }
    pub fn go(&mut self, m: f64) { self.to = m.round().clamp(1.0, 180.0); }
    pub fn step(&mut self, dt: f64) -> bool { if self.drag.is_some() { return false; } if (self.to - self.p).abs() < 0.02 && self.v.abs() < 0.5 { self.p = self.to; self.v = 0.0; return false; } let (w, c) = (14.0, self.p - self.to); let d = self.v + w * c; let e = (-w * dt).exp(); self.p = self.to + (c + d * dt) * e; self.v = (d - w * (c + d * dt)) * e; true }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Note {
    Volume(f32, bool), Brightness(f32), /// name, battery, connected
    Buds(String, Option<u8>, bool), /// earbuds switched: name, sound mode, battery
    Hear(String, u8, Option<u8>), Battery(u8, Power), MouseLow(u8), Copied(Copied), Caps(bool), Num(bool), FnLock(bool), Touchpad(bool), Silent(bool), Cam(bool), Mic(bool), /// tile, name
    Input(String, String), /// Wi-Fi or VPN, up, name
    Net(bool, bool, String), /// the internet is there again, or gone although the PC is connected
    Online(bool), Mode(u32), /// from, to
    Refresh(u32, u32), Light(u8), Text(u32, C, String, String), /// an agent finished
    Done(String), /// the word "hello" writes itself, after Windows started
    Hello, /// the recording is in the Videos folder
    Saved, /// app, title, text
    Toast(String, String, String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power { Charging, Low, Unplugged }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Copied { Text, File, Screenshot }
/// the light that runs along the edge of the pill; no colour = rainbow
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glow { pub c: Option<C>, pub ms: f64, pub blur: f32, pub passes: f64 }
impl Glow { pub fn end(&self) -> f64 { if self.c.is_none() { 1800.0 } else { 120.0 + self.ms * self.passes } } }
/// name and colour of the keyboard light profiles (4 to 6 are guesses, as before)
pub const LIGHTS: [(&str, Option<C>); 6] = [("Aurora", None), ("Purple", Some(C::rgb(0xBF5AF2))), ("Off", Some(C::rgb(0x8E8E93))), ("Blue", Some(C::rgb(0x0A84FF))), ("Cyan", Some(C::rgb(0x64D2FF))), ("Orange", Some(C::rgb(0xFF9F0A)))];
pub fn power_mode(m: u32) -> (String, u32, C) { let r = |n: &str, i, c| (tr(n).to_string(), i, C::rgb(c)); match m { 1 => r("Quiet", 0xEC48, 0x0A84FF), 2 => r("Balance", 0xEC49, 0xFFFFFF), 3 => r("Performance", 0xEC4A, 0xFF453A), 224 => r("Extreme", 0xEC4A, 0xFF453A), 255 => r("Custom", 0xE9F5, 0xBF5AF2), _ => (format!("{} {m}", if crate::lang::zh() { "模式" } else { "Mode" }), 0xEC49, WHITE) } }
/// 0 at 60 Hz, 1 at 144 Hz
pub fn rate_t(hz: u32) -> f64 { ((hz as f64 - 60.0) / 84.0).clamp(0.0, 1.0) }
pub fn rate_c(hz: u32) -> C { let t = rate_t(hz); if t < 0.1 { WHITE } else if t < 0.55 { C::rgb(0x64D2FF) } else { C::rgb(0x30D158) } }
impl Note {
    /// the same message again (it only updates), not a new one
    pub fn same(&self, o: &Note) -> bool { use Note::*; match (self, o) { (Volume(..), Volume(..)) | (Brightness(_), Brightness(_)) | (Input(..), Input(..)) => true, (Battery(_, a), Battery(_, b)) => a == b, (Buds(a, _, x), Buds(b, _, y)) => a == b && x == y, (Hear(a, ..), Hear(b, ..)) => a == b, _ => self == o } }
    pub fn level(&self) -> Option<f32> { match self { Note::Volume(v, m) => Some(if *m { 0.0 } else { *v }), Note::Brightness(v) => Some(*v), _ => None } }
    /// short messages that fold a live activity away and then give it back
    pub fn hud(&self) -> bool { matches!(self, Note::Volume(..) | Note::Brightness(_) | Note::Refresh(..) | Note::Mode(_) | Note::Light(_) | Note::Copied(_)) }
    /// the row of a simple message: what stands right of the camera
    pub fn words(&self) -> &str { tr(match self { Note::Caps(true) => "Caps On", Note::Caps(_) => "Caps Off", Note::Num(true) => "Numbers", Note::Num(_) => "Arrows", Note::FnLock(true) => "F1 – F12", Note::FnLock(_) => "Shortcuts", Note::Touchpad(true) => "Touchpad on", Note::Touchpad(_) => "Touchpad off", Note::Silent(true) => "Silent", Note::Silent(_) => "Ring",
        Note::Cam(true) => "Camera On", Note::Cam(_) => "Camera Off", Note::Mic(true) => "Mic Off", Note::Mic(_) => "Mic On", Note::Copied(_) => "Copied", Note::Online(true) => "Back online", Note::Online(_) => "No internet", Note::Done(_) => "Done", Note::Saved => "Saved", Note::Battery(..) => "Low Battery", Note::MouseLow(_) => "Mouse Battery",
        Note::Toast(a, ..) | Note::Text(_, _, a, _) | Note::Input(_, a) => return a, _ => "" }) }
    /// width and height in P: the heights of the old island animations (MOTION_SPEC.md), as wide as the words beside the camera need
    pub fn size(&self) -> (f32, f32) { use crate::views::{em, trail, CAM}; let row = |k: f32, h: f32, more: f32, min: f32| (trail(self.words(), k, h, more).max(min), h); let (w, h) = match self {
        // volume and brightness: the 3.96 : 1 capsule of the reference
        Note::Volume(..) | Note::Brightness(_) => (6.3, 1.6), Note::Buds(..) => (7.2, 2.0), Note::Hear(_, k, b) => crate::ears::size(*k, b.is_some()), Note::Hello => (3.52, 2.15),
        Note::Battery(_, Power::Low) | Note::MouseLow(_) => ((2.0 * (0.4 + em(self.words(), 0.42) + CAM)).max(6.4), 1.0), Note::Battery(..) => (7.56, 1.0),
        Note::Net(vpn, up, n) => ((2.0 * (1.05 + em(if !*vpn && *up && !n.is_empty() { n } else { "Wi-Fi" }, 0.42) + CAM)).clamp(6.2, 9.6), 1.0), Note::Copied(_) => row(0.42, 1.3, 0.0, 5.17), Note::Light(_) => (7.49, 1.6),
        Note::Num(_) => row(0.44, 1.6, 0.88, 5.17), Note::FnLock(_) => row(0.44, 1.6, 0.77, 5.17), Note::Mode(m) => (trail(&power_mode(*m).0, 0.48, 1.6, 0.0).max(5.17), 1.6),
        Note::Online(_) => row(0.42, 1.0, 0.0, 5.17), Note::Done(_) => (6.86, 1.0), Note::Saved => (5.67, 1.0), Note::Toast(..) => (10.4, 1.95),
        Note::Input(..) => row(0.42, 1.0, 0.0, 7.02), Note::Text(_, _, _, b) => if b.is_empty() { row(0.42, 1.3, 0.0, 5.6) } else { (8.4, 1.75) }, _ => row(0.48, 1.6, 0.0, 5.17) }; (w, h) }
    /// a message with a text in it is read, the others are only seen
    pub fn zoom(&self, m: &Model) -> f32 { if matches!(self, Note::Toast(..)) { (1.0 + m.x.zoom) / 2.0 } else { 1.0 } }
    pub fn hold(&self) -> f64 { match self { Note::Battery(_, Power::Low) | Note::MouseLow(_) => 3.5, Note::Battery(..) => 2.2, Note::Net(..) | Note::Online(_) => 2.5, Note::Input(..) => 1.6, Note::Done(_) => 10.0, Note::Saved => 0.9, Note::Hello => 2.8, _ => 3.0 } }
    pub fn glow(&self) -> Option<Glow> { let g = |c| Some(Glow { c: Some(c), ms: 1100.0, blur: 10.0, passes: 1.0 }); match self {
        Note::Battery(_, Power::Charging) => g(C::rgb(0x30D158)), Note::Battery(_, Power::Low) | Note::MouseLow(_) => g(C::rgb(0xFF453A)), Note::Net(vpn, true, _) => g(C::rgb(if *vpn { 0x30D158 } else { 0x0A84FF })), Note::Mode(m) => g(power_mode(*m).2),
        Note::Refresh(_, hz) => { let t = rate_t(*hz); Some(Glow { c: Some(rate_c(*hz)), ms: 1300.0 - 650.0 * t, blur: 6.0 + 10.0 * t as f32, passes: if t >= 0.75 { 2.0 } else { 1.0 } }) }
        Note::Light(3) => None, Note::Light(n) => Some(Glow { c: LIGHTS.get(*n as usize - 1).and_then(|l| l.1), ms: 1100.0, blur: 8.0, passes: 1.0 }), _ => None } }
}
/// a message on the island: when it came, when it was last updated, and what it said before that
#[derive(Clone, PartialEq, Debug)]
pub struct Shown { pub n: Note, pub at: f64, pub again: f64, pub until: f64, pub old: Option<Note>, /// where the level bar was at the last update
    pub from: f32 }
impl Shown {
    pub fn new(n: Note, now: f64, hold: f64) -> Shown { Shown { n, at: now, again: now, until: now + hold, old: None, from: 0.0 } }
    pub fn fresh(&self) -> bool { self.again == self.at }
    /// where the bar is right now
    pub fn bar(&self, now: f64) -> f32 { use crate::anim::*; let v = self.n.level().unwrap_or(0.0) as f64; let (ms, e) = if self.fresh() { (380.0, E::Spring) } else { (110.0, E::Out) }; atf((now - self.again) * 1000.0, &[(0.0, self.from as f64, E::Lin), (ms, v, e)]) }
    pub fn update(&mut self, n: Note, now: f64, hold: f64) { self.from = self.bar(now); self.old = Some(std::mem::replace(&mut self.n, n)); self.again = now; self.until = now + hold; }
    /// something inside still moves
    pub fn busy(&self, now: f64) -> bool { let t = (now - self.at) * 1000.0; t < match self.n { Note::Hear(..) => 1450.0, Note::Hello => 2000.0, _ => 950.0f64 }.max(self.n.glow().map_or(0.0, |g| g.end() + 320.0)) || (now - self.again) < if matches!(self.n, Note::Buds(..) | Note::Hear(..)) { 1.45 } else { 0.45 } }
}
/// the Face ID island of the lock screen
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Scan { #[default] Rest, /// camera on, no face yet
    Wait, Seen, No, /// matched, or the right password: tick, then the lock opens
    Yes, /// the lock is gone: tick and padlock fade, the island shrinks to rest
    Open }
#[derive(Clone, Default, Debug)]
pub struct Weather { pub temp: f32, pub code: u32, pub text: String, pub aqi: Option<u32>, pub sunset: String, /// chance of rain today in percent
    pub rain: Option<f32> }
#[derive(Clone, Debug, PartialEq)]
pub struct Event { pub start: i64, pub end: i64, pub title: String, pub all_day: bool, /// where to join its video call
    pub link: Option<String> }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock { pub y: i32, pub mo: u32, pub d: u32, pub h: u32, pub mi: u32, pub s: u32, /// 0 = Monday
    pub wd: u32 }
/// Face ID setup: the camera picture, when each direction (up, right, down, left) was done, and how it ended
#[derive(Default)]
pub struct Enroll { pub at: f64, pub pic: Option<Bmp>, pub soft: Option<Bmp>, pub dirs: [Option<f64>; 4], pub center: bool, pub end: Option<(bool, f64)> }
/// a permission Claude waits for.
/// the mouse on a button: where, since when, and when it was let go
#[derive(Clone, Copy)]
pub struct Press { pub x: f32, pub y: f32, pub at: f64, pub up: Option<f64> }
impl Press { pub fn new(x: f32, y: f32, at: f64) -> Self { Press { x, y, at, up: None } } pub fn moves(&self, now: f64) -> bool { self.up.map_or(now - self.at < 0.3, |u| now - u < WOBBLE) } }
/// seconds a button wobbles after it was let go
pub const WOBBLE: f64 = 0.8;
#[derive(Clone, Debug, PartialEq)]
pub struct Ask { pub id: u32, pub tool: String, pub what: String }
pub struct Model { /// the tools and the widgets of Home
    pub x: crate::tools::Tools, /// the desktop under the island's window, while its glass bends it
    pub behind: Option<crate::gfx::Bmp>,
    /// the last click and when: the button under it wobbles like jelly
    pub press: Option<Press>, /// the drop of glass on the slider in your hand, and where you hold it
    pub knob: crate::drop::Knob, pub seek: Option<f32>, /// how see-through the bottom of an open page is: 0 black, 1 nothing left
    pub clear: f32, pub now: f64, pub clock: Clock, pub media: Option<Media>, pub art: Option<Bmp>, pub old_art: Option<Bmp>, pub flip_at: f64, pub accent: C, pub lines: Vec<Line>,
    pub agents: Vec<Agent>, pub call: Option<Call>, /// the call that just went, so its picture can fade out
    pub was_call: Option<Call>, pub progs: Vec<Prog>, /// (ends at, total)
    pub timer: Option<(f64, f64)>, pub timer_paused: Option<f64>, pub awake: Option<f64>, pub weather: Option<Weather>, pub events: Vec<Event>, pub cal_on: bool, /// the day pressed on the calendar page (days since 1970), and how many months it is turned from this one
    pub day: Option<i64>, pub month: i32,
    pub battery: Option<(u8, bool)>, pub note: Option<Shown>, /// Face ID state, since when, and the one before it
    pub scan: (Scan, f64, Scan, f64), pub buds: Option<Bmp>, /// earbuds that are connected: name, battery, since when
    pub buds_on: Option<(String, Option<u8>, f64)>, /// left, right and case
    pub buds_power: Option<(String, crate::buds::Power)>, /// their sound mode, the one before, when it changed
    pub buds_mode: Option<(String, u8, Option<u8>, f64)>, /// battery of the mouse
    pub mouse: Option<u8>, /// what was copied, newest first
    pub clips: Vec<crate::clip::Clip>, /// the pictures of programs by their file; none = asked for, or it has none
    pub icons: std::collections::HashMap<String, Option<Bmp>>, /// what the shelf shows of a file: its picture, and its size in words
    pub files: std::collections::HashMap<std::path::PathBuf, (Option<Bmp>, String)>, /// what the empty island shows, what it showed before, and since when
    pub glance: Option<(crate::glance::Glance, Option<crate::glance::Glance>, f64)>, /// the drop of glass on the mode slider, and whether you hold it
    pub ear: crate::drop::Knob, pub ear_held: bool, /// when the buds last did not take a mode: they only do in the ear
    pub ear_no: f64, pub asks: Vec<Ask>, pub enroll: Option<Enroll>, pub light: Option<(u8, u8)>, pub rec: Option<f64>, pub cam: bool, pub mic: bool, pub tray: Vec<std::path::PathBuf>,
    /// newest first, with the time it went away; the one picked with the wheel or a tap stands first
    pub live: Vec<(Live, Option<f64>)>, pub pinned: Option<Live>, /// all balls sink in until then, before a page opens
    pub fold: Option<f64>, pub timer_done: Option<f64>, pub timer_total: f64, pub ruler: Ruler, /// a notification beside a live activity, until then
    pub queue: Vec<Next>, pub toast: Option<f64>, pub toast_icon: Option<Bmp>, pub toast_app: String, pub toast_c: C, /// Face ID matched, the open lock waits for a key
    pub ready: bool, /// colour of the camera / microphone dot, since when
    /// files are held over the island
    pub drag: bool, pub private: Option<(C, f64)>, pub vpn: bool, /// seconds since 1970, UTC
    pub unix: i64, /// a login code from a message, and until when it can be copied
    pub code: Option<(String, f64)>, /// a meeting that starts now: its start in local seconds, its link
    pub meet: Option<(i64, String)>, /// soonest first
    pub reminders: Vec<crate::needs::Reminder>, pub rem_on: bool, /// what is written on the reminder page
    pub typed: String, pub hung: Option<crate::needs::Hung>, /// Close was pressed once
    pub hung_sure: bool, pub qr: Option<(usize, Vec<bool>)>,
}
impl Default for Model { fn default() -> Self { Model { behind: None, icons: Default::default(), files: Default::default(), x: Default::default(), was_call: None, press: None, knob: Default::default(), seek: None, clear: 0.0, now: 0.0, clock: Clock::default(), media: None, art: None, old_art: None, flip_at: -9.0, accent: WHITE, lines: vec![], agents: vec![], call: None, progs: vec![],
    timer: None, timer_paused: None, awake: None, weather: None, events: vec![], cal_on: false, day: None, month: 0, battery: None, note: None, scan: (Scan::Rest, 0.0, Scan::Rest, 0.0), buds: None, buds_on: None, buds_power: None, buds_mode: None, mouse: None, clips: vec![], glance: None, ear: Default::default(), ear_held: false, ear_no: -9.0, asks: vec![], enroll: None, light: None, rec: None, cam: false, mic: false, tray: vec![], live: vec![], pinned: None, fold: None, timer_done: None, timer_total: 0.0, ruler: Ruler { p: 15.0, to: 15.0, shown: 15, ..Default::default() }, toast: None, queue: vec![], toast_app: String::new(), toast_c: WHITE, ready: false, toast_icon: None, drag: false, private: None, vpn: false, unix: 0, code: None, meet: None, reminders: vec![], rem_on: true, typed: String::new(), hung: None, hung_sure: false, qr: None } } }
impl Model {
    pub fn enroll_end(&self) -> Option<(bool, f64)> { self.enroll.as_ref().and_then(|e| e.end) }
    /// the call, or the one that just ended while it still fades out
    pub fn the_call(&self) -> Option<&Call> { self.call.as_ref().or(self.was_call.as_ref()) }
    pub fn agent(&self) -> Option<&Agent> { self.agents.iter().filter(|a| a.work != Work::Done).max_by_key(|a| (a.work != Work::Working) as u8).or(self.agents.first()) }
    pub fn line_at(&self, pos: f64) -> Option<usize> { let i = self.lines.partition_point(|l| l.t <= pos + 0.02); i.checked_sub(1) }
    pub fn scan(&mut self, s: Scan) { if self.scan.0 != s { self.scan = (s, self.now, self.scan.0, self.scan.1); } }
    /// which activities run now. A new one goes to the front; one that drops out for under 10 s (the next song) keeps its place
    pub fn track(&mut self, on: &[Live]) {
        for k in on { match self.live.iter_mut().find(|l| l.0 == *k) { Some(l) => l.1 = None, None => { self.live.insert(0, (*k, None)); self.pinned = None; } } }
        for l in &mut self.live { if l.1.is_none() && !on.contains(&l.0) { l.1 = Some(self.now); } } self.live.retain(|l| l.1.map_or(true, |t| self.now - t < 10.0)); if self.pinned.map_or(false, |p| !on.contains(&p)) { self.pinned = None; }
    }
    pub fn let_go(&mut self) { let now = self.now; if let Some(p) = &mut self.press { if p.up.is_none() { p.up = Some(now.max(p.at + 0.09)); } } }
    /// how much the button `q` is stretched: it swells while it is held, and wobbles like jelly when it is let go
    pub fn jelly(&self, q: crate::gfx::R) -> (f32, f32) {
        let Some(p) = self.press.filter(|p| q.has(p.x, p.y)) else { return (1.0, 1.0) }; let grown = |t: f64| 1.0 - (-22.0 * t.max(0.0) as f32).exp();
        match p.up.filter(|u| self.now > *u) { None => { let k = 1.0 + 0.14 * grown(self.now - p.at); (k, k) } Some(u) => { let t = (self.now - u) as f32; if t > WOBBLE as f32 { return (1.0, 1.0); } let a = 0.15 * grown(u - p.at) * (-7.0 * t).exp(); (1.0 + a * (19.0 * t).cos(), 1.0 + a * (19.0 * t + 1.1).cos()) } }
    }
    /// how far a button is pressed: 1 while it is held, and it sinks back after
    pub fn push(&self, q: crate::gfx::R) -> f32 { let Some(p) = self.press.filter(|p| q.has(p.x, p.y)) else { return 0.0 }; let up = |t: f64| 1.0 - (-22.0 * t.max(0.0) as f32).exp(); match p.up.filter(|u| self.now > *u) { None => up(self.now - p.at), Some(u) => { let k = up(u - p.at) * (-9.0 * (self.now - u) as f32).exp(); if k < 0.03 { 0.0 } else { k } } } }
    pub fn order(&self) -> Vec<Live> { let mut v: Vec<Live> = self.live.iter().filter(|l| l.1.is_none()).map(|l| l.0).collect(); if let Some(i) = self.pinned.and_then(|p| v.iter().position(|k| *k == p)) { let k = v.remove(i); v.insert(0, k); } v }
    /// the running copy or download that is furthest
    pub fn prog(&self) -> Option<&Prog> { self.progs.iter().filter(|p| !p.done).max_by(|a, b| a.t.unwrap_or(-1.0).total_cmp(&b.t.unwrap_or(-1.0))) }
    pub fn prog_moves(&self) -> bool { self.progs.iter().any(|p| p.t.is_none() || self.now - p.at < 0.5) }
    pub fn timing(&self) -> bool { self.timer_done.is_some() || self.timer_left().is_some() }
    /// how much of the timer is left, 0 to 1
    pub fn timer_part(&self) -> f32 { self.timer_left().map_or(0.0, |l| (l / self.timer_total.max(1.0)).clamp(0.0, 1.0) as f32) }
    pub fn timer_left(&self) -> Option<f64> { self.timer_paused.or(self.timer.map(|t| (t.0 - self.now).max(0.0))) }
}
/// the week of the year by ISO 8601: the one its Thursday is in
pub fn week(d: i64) -> i64 { let t = d - (d + 3).rem_euclid(7) + 3; (t - days(civil(t).0, 1, 1)) / 7 + 1 }
impl Model {
    pub fn today(&self) -> i64 { days(self.clock.y, self.clock.mo, self.clock.d) }
    /// the list of the calendar: a pressed day whole, or the rest of today and, with `more`, what comes after it, each title once
    pub fn agenda(&self, rows: usize, more: bool) -> Vec<&Event> {
        let t = self.today() * 86400; if let (Some(d), true) = (self.day, more) { return self.events.iter().filter(|e| e.end > d * 86400 && e.start < d * 86400 + 86400).take(rows).collect(); }
        let now = t + (self.clock.h * 3600 + self.clock.mi * 60) as i64; let mut v: Vec<&Event> = self.events.iter().filter(|e| e.end > now && e.start < t + 86400).take(rows).collect();
        if more { for e in self.events.iter().filter(|e| e.start >= t + 86400) { if v.len() >= rows { break; } if !v.iter().any(|x| x.title == e.title) { v.push(e); } } } v
    }
}
impl Agent {
    /// the small line of its page: how long, how many tokens, how many work
    pub fn facts(&self, m: &Model) -> String { let mut v = vec![]; if self.work != Work::Done { v.push(mmss(m.now - self.since)); } if let Some(n) = self.tokens { v.push(format!("{} {}", short_count(n), if crate::lang::zh() { "个 token" } else { "tokens" })); }
        let n = m.agents.iter().filter(|a| a.work == Work::Working).count(); if n > 1 { v.push(if crate::lang::zh() { format!("{n} 个智能体") } else { format!("{n} agents") }); } if v.is_empty() { tr("Progress").into() } else { v.join("  ·  ") } }
}
/// 940, 85K, 3.1M, 31M
pub fn short_count(n: u64) -> String { match n { 0..=999 => n.to_string(), 1_000..=999_499 => format!("{}K", (n + 500) / 1000), 999_500..=9_949_999 => format!("{:.1}M", n as f64 / 1e6), _ => format!("{}M", (n + 500_000) / 1_000_000) } }
pub fn mmss(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// days since 1970-01-01 and back (proleptic Gregorian)
pub fn days(y: i32, m: u32, d: u32) -> i64 { let y = if m <= 2 { y - 1 } else { y } as i64; let e = y.div_euclid(400); let yo = y - e * 400; let mp = (m as i64 + 9) % 12; e * 146097 + yo * 365 + yo / 4 - yo / 100 + (153 * mp + 2) / 5 + d as i64 - 1 - 719468 }
pub fn civil(z: i64) -> (i32, u32, u32) { let z = z + 719468; let e = z.div_euclid(146097); let o = z - e * 146097; let y = (o - o / 1460 + o / 36524 - o / 146096) / 365; let dy = o - (365 * y + y / 4 - y / 100); let mp = (5 * dy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 }; ((y + e * 400 + (m <= 2) as i64) as i32, m as u32, (dy - (153 * mp + 2) / 5 + 1) as u32) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn calendar_list() {
        assert_eq!([week(days(2026, 12, 23)), week(days(2026, 12, 31)), week(days(2027, 1, 1)), week(days(2027, 1, 4))], [52, 53, 53, 1]);
        let mut m = Model { clock: Clock { y: 2026, mo: 12, d: 23, h: 19, mi: 0, s: 0, wd: 2 }, ..Default::default() }; let t = m.today() * 86400; let e = |d: i64, h: i64, s: &str| Event { start: t + d * 86400 + h * 3600, end: t + d * 86400 + h * 3600 + 1800, title: s.into(), all_day: false, link: None };
        m.events = vec![e(-1, 9, "old"), e(0, 9, "over"), e(0, 20, "run"), e(1, 20, "run"), e(2, 9, "exam"), e(9, 9, "trip")]; let l = |m: &Model, n, more| m.agenda(n, more).iter().map(|e| e.title.clone()).collect::<Vec<_>>();
        assert_eq!(l(&m, 3, false), ["run"]); assert_eq!(l(&m, 5, true), ["run", "exam", "trip"]); assert_eq!(l(&m, 2, true), ["run", "exam"]); m.day = Some(m.today() + 1); assert_eq!(l(&m, 5, true), ["run"]); m.day = Some(m.today()); assert_eq!(l(&m, 5, true), ["over", "run"]); m.day = Some(m.today() + 3); assert!(l(&m, 5, true).is_empty());
    }
    #[test] fn dates_round_trip() { for z in [-1, 0, 59, 60, 11016, 20809, 30000] { let (y, m, d) = civil(z); assert_eq!(days(y, m, d), z); } assert_eq!(civil(days(2026, 12, 22)), (2026, 12, 22)); assert_eq!(days(2026, 12, 22).rem_euclid(7), 5); }
    #[test] fn the_newest_activity_leads_and_a_short_gap_keeps_the_place() {
        let mut m = Model::default(); m.track(&[Live::Media]); m.track(&[Live::Media, Live::Rec]); assert_eq!(m.order(), [Live::Rec, Live::Media]); m.pinned = Some(Live::Media); assert_eq!(m.order()[0], Live::Media);
        m.track(&[Live::Rec]); assert_eq!((m.order(), m.pinned), (vec![Live::Rec], None)); m.now = 5.0; m.track(&[Live::Media, Live::Rec]); assert_eq!(m.order()[0], Live::Rec); m.track(&[Live::Rec]); m.now = 16.0; m.track(&[Live::Rec]); m.track(&[Live::Rec, Live::Media]); assert_eq!(m.order()[0], Live::Media);
    }
    #[test] fn the_ruler_lands_on_a_minute_and_stretches_at_the_ends() { let mut r = Ruler { p: 15.0, v: 60.0, ..Default::default() }; r.go(15.0 + 60.0 * 0.2); for _ in 0..200 { r.step(1.0 / 144.0); } assert_eq!((r.p, r.minute()), (27.0, 27)); r.p = 200.0; assert!(r.drawn() > 180.0 && r.drawn() < 190.67); assert_eq!(r.minute(), 180); }
    #[test] fn position_stops_when_paused() { let mut m = Media { playing: true, pos: 10.0, at: 100.0, rate: 1.0, end: 60.0, ..Default::default() }; assert_eq!(m.pos_at(105.0), 15.0); m.playing = false; assert_eq!(m.pos_at(105.0), 10.0); m.playing = true; assert_eq!(m.pos_at(999.0), 60.0); }
}
