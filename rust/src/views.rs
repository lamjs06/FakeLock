//! What is drawn inside the island. All sizes are in P (the pill height), measured from the references.
use crate::{bars::{self, Style}, gfx::*, lang::{self, tr}, model::*};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { Idle, /// small facts while nothing runs
    Glance, Music, Agent, Timer, Prog, /// the lesson of Duolingo that waits, and its small page
    Duo, DuoX, Rec, Call, Note, Home, Player, Lyrics, Agents, Calendar, Tray, Grid, CallCard, /// the clipboard shelf
    Clips, Lock, /// keyboard light with its brightness slider
    Keys, /// the small pages of a copy and of the timer
    /// the sound mode of the earbuds, and what has a battery
    Buds, Power, ProgX, ProgDone, ProgDoneX, TimerX, TimerSet, /// Face ID setup, grown out of the island
    Enroll, /// something waits for a click, and its small pages: a reminder that is due, a program that hangs, a new reminder, a code for the phone
    Need, Due, Hung, Remind, Qr, /// the tools: a notification that is open, the places for a dragged file, then one page each
    Msg, Drop, Prompt, Wipe, Trans, Notes, Breathe, Ocr, Stats, Remove, /// a break for the eyes, the back or a glass of water is due
    Pause }
/// the sets of choices with a sliding drop of glass
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seg { /// plain text or Markdown
    Text, Focus, Secs, Lang, /// what the clipboard page lets through
    Clips }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Prev, Toggle, Next, Shuffle, Repeat, Seek(f32), Volume, Lyrics, Output, Tab(View), Close, OpenAgent, Mute, Hang, Answer, Decline, OpenCall, NewEvent, Month(i32), Day(i64), TimerSet(u32), TimerPause, TimerStop, Awake, Record, Lock, Settings, KbLight(f32), Ear(f32), /// a tap on a side ball, the minute ruler
    Ball(Live), Ruler, TrayItem(usize), TrayShare, TrayClear, /// the shelf: open a file, take one off, choose all, a strip comes to the front
    TrayOpen(usize), TrayOff(usize), TrayAll, TrayRoll(usize), Clip(usize), /// a thin strip beside the cards: it comes to the front
    ClipRoll(usize), ClipClear, Pin(usize), ClipOpen(usize), ClipQr(usize), Done, Later, Forget(usize), Wait, End, OpenMusic, OpenMsg, Field, Send, Zone(usize), EditHome, Scan, /// one of a set of choices
    Pick(Seg, usize), PPlay, PBack, PStop, PSet, PPaste, PFile, PSpeed(i32), WipeKind(usize), WipeGo, TTo(usize), TPick, TCopy, TUse, NCopy, Care(usize), CareOn(usize), CareNext, CareHold, CareLater, OCopy, OTrans, Stat(usize), /// the Uninstall page: choose (a folder?), end what runs, end it by force, do it, leave it, put it back, open the bin, open Installed apps
    DuoOpen, DuoDone, RmPick(bool), RmEnd, RmForce, RmGo, RmNew, RmBack, RmBin, RmList }
impl Act { /// a button that swells and can be pulled. A slider, a set of choices and what can be dragged away have a motion of their own
    pub fn pulls(self) -> bool { !matches!(self, Act::Pick(..) | Act::Seek(_) | Act::Volume | Act::KbLight(_) | Act::Ear(_) | Act::Ruler | Act::TrayItem(_) | Act::TrayOpen(_) | Act::Zone(_) | Act::Field) } }
/// the one gap between a page's edge and what is on it: left, top, right and bottom the same. `--shots` measures it
pub const EDGE: f32 = 0.6;
/// the camera the island is drawn around, as on a phone: a hole in the middle of the first line. Half its width with the gap beside it;
/// a pill keeps its icon left of it and its value right of it. Pages and tall messages ignore it: equal margins look better there
pub const CAM: f32 = 0.45;
/// about how wide a text of size `k` is, in P (the sizes are known before there is a font)
pub fn em(s: &str, k: f32) -> f32 { s.chars().map(|c| if c as u32 > 0x2E80 { 1.02 } else { 0.6 }).sum::<f32>() * k }
/// the width of a pill of height `h` whose text, and `more` beside it, stands right of the camera
pub fn trail(s: &str, k: f32, h: f32, more: f32) -> f32 { 2.0 * (CAM + em(s, k) + 0.28 * h + 0.12 + more) }
/// how many files of the shelf stand in front
pub const FILES: usize = 4;
/// how far the files can move on
pub fn shelf_most(m: &Model) -> f64 { m.tray.len().saturating_sub(FILES) as f64 }
/// a name that is too long loses its middle: its start and its ending say what it is
pub(crate) fn middle(s: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(s) { return s.into(); } let c: Vec<char> = s.chars().collect(); let kind = c.iter().rev().position(|c| *c == '.').map_or(3, |n| n + 1).min(6); let end = |more: usize| c[c.len().saturating_sub(kind + more)..].iter().collect::<String>();
    // at least four letters of its start, if need be with a shorter end
    for more in [3, 0] { let e = end(more); let e = e.trim_start_matches('.'); if let Some(s) = (1..c.len()).rev().map(|n| (n, format!("{}…{e}", c[..n].iter().collect::<String>().trim_end()))).find(|s| fits(&s.1)).filter(|s| s.0 > 3 || more == 0) { return s.1; } } end(0)
}
#[test] fn long_names() { assert_eq!(middle("Notes.md", |s| s.chars().count() <= 12), "Notes.md"); let s = middle("Archive (4 items).zip", |s| s.chars().count() <= 14); assert!(s.starts_with("Archiv") && s.ends_with("s).zip") && s.chars().count() <= 14, "{s}"); assert_eq!(middle("abcdefgh", |_| false), "fgh"); assert_eq!(middle("SourceOfTheHero.swift", |s| s.chars().count() <= 12), "SourceO…swift".chars().take(6).collect::<String>() + "…swift"); }
/// how many cards of the clipboard page stand in front, at their full width
pub const CARDS: usize = 3;
/// where the cards stand after `roll` of `n` have passed: place, left edge, width, and how much of a full card each is (0 = a strip).
/// The ones in front share what the strips beside them leave, so both margins stay the same while everything moves
pub fn fan(n: usize, front: usize, roll: f32, x: f32, w: f32, u: f32) -> Vec<(usize, f32, f32, f32)> {
    let gap = 0.2 * u; let far = |t: f32| (-t).max(t - (front - 1) as f32).max(0.0);
    // full, the first strip, the second one, gone; `near` lets the space beside a card go with it
    let v: Vec<(usize, f32, f32, f32)> = (0..n).filter_map(|i| { let d = far(i as f32 - roll); let near = (3.0 - d).clamp(0.0, 1.0); let strip = if d <= 1.0 { 0.62 * d } else if d <= 2.0 { 0.62 - 0.22 * (d - 1.0) } else { 0.4 * near } * u; (near > 0.0).then_some((i, strip, (1.0 - d).max(0.0), near)) }).collect();
    let after = |k: usize| v.get(k + 1).map_or(0.0, |n| gap * n.3.min(v[k].3)); let fixed: f32 = (0..v.len()).map(|k| v[k].1 + after(k)).sum(); let share: f32 = v.iter().map(|c| c.2).sum(); let full = ((w - fixed) / share.max(1.0)).min((w + gap) / front as f32 - gap); let mut at = x;
    (0..v.len()).map(|k| { let (i, strip, f, _) = v[k]; let c = (i, at, strip + f * full, f); at += c.2 + after(k); c }).collect()
}
#[test] fn the_fan_keeps_its_margins() { for n in [4, 5, 9, 24] { for k in 0..=(n - CARDS) * 20 { let v = fan(n, CARDS, k as f32 / 20.0, 10.0, 300.0, 20.0); let l = v.last().unwrap(); let end = l.1 + l.2; assert!((v[0].1 - 10.0).abs() < 0.01 && (end - 310.0).abs() < 0.01, "{n} {k} {end}"); if k % 20 == 0 { assert_eq!(v.iter().filter(|c| c.3 == 1.0).count(), CARDS); } } } let v = fan(2, CARDS, 0.0, 0.0, 300.0, 20.0); assert!(v[1].1 + v[1].2 < 210.0, "two cards stay cards"); }
/// how far the cards can move on
pub fn clip_most(m: &Model) -> f64 { crate::clip::shown(&m.clips, m.x.sort).len().saturating_sub(CARDS) as f64 }
/// the card an action belongs to
pub fn clip_of(a: Act) -> Option<usize> { match a { Act::Clip(i) | Act::Pin(i) | Act::ClipOpen(i) | Act::ClipQr(i) => Some(i), _ => None } }
/// "Now", "6m", "2h", "3d"
fn ago(s: i64) -> String { let zh = lang::zh(); match s { ..=59 => tr("Now").into(), 60..=3599 => format!("{}{}", s / 60, if zh { "分" } else { "m" }), 3600..=86399 => format!("{}{}", s / 3600, if zh { "时" } else { "h" }), _ => format!("{}{}", s / 86400, if zh { "天" } else { "d" }) } }
/// black letters read better on it than white ones: the contrast of WCAG
fn ink_black(c: C) -> bool { let f = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }; let l = 0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2); (l + 0.05) / 0.05 > 1.05 / (l + 0.05) }
#[test] fn cards() { assert_eq!([-5, 59, 60, 3600, 90000].map(ago), ["Now", "Now", "1m", "1h", "1d"]); assert!(ink_black(C::rgb(0xFFCC00)) && !ink_black(C::rgb(0x1219ED))); }
/// small grey words on a card: 5.9:1 on it, the guidelines ask for 4.5:1
const SOFT: C = C(0.68, 0.68, 0.7, 1.0);
/// how much further in a line of text beside a round corner of a page starts, so that its gap to the curve is EDGE too
const CORNER: f32 = 0.32;
/// from one tab button to the next
pub const TAB: f32 = 1.047;
/// a title without "(Official Video)" and the like
pub fn neat(s: &str) -> &str { let mut s = s; while let Some(i) = s.rfind(['(', '[']).filter(|i| *i > 0 && s.trim_end().ends_with([')', ']'])) { let l = s[i..].to_lowercase(); if ["official", "lyric", "audio", "video", "visuali"].iter().any(|k| l.contains(k)) { s = s[..i].trim_end() } else { break } } s }
#[test] fn titles() { assert_eq!(neat("Say Something (Official Video)"), "Say Something"); assert_eq!(neat("Halo (Live) [Lyrics]"), "Halo (Live)"); assert_eq!(neat("(Official Video)"), "(Official Video)"); }
#[derive(Clone)]
pub struct Hit { pub q: R, pub act: Act }
impl View {
    pub const ALL: &'static [View] = &[View::Idle, View::Glance, View::Music, View::Agent, View::Timer, View::Prog, View::Rec, View::Call, View::Note, View::Home, View::Player, View::Lyrics, View::Agents, View::Calendar, View::Tray, View::Grid, View::CallCard, View::Clips, View::Lock, View::Keys, View::Buds, View::Power, View::ProgX, View::ProgDone, View::ProgDoneX, View::TimerX, View::TimerSet, View::Enroll,
        View::Duo, View::DuoX, View::Need, View::Due, View::Hung, View::Remind, View::Qr, View::Msg, View::Drop, View::Prompt, View::Wipe, View::Trans, View::Notes, View::Breathe, View::Ocr, View::Stats, View::Remove, View::Pause];
    /// a small pill that may slide away while a window is under it; messages, questions and pages stay
    pub fn rests(self) -> bool { matches!(self, View::Idle | View::Glance | View::Music | View::Agent | View::Timer | View::Prog | View::Rec | View::Call | View::Duo) }
    pub fn big(self) -> bool { self.tool() || matches!(self, View::Home | View::Player | View::Lyrics | View::Agents | View::Calendar | View::Tray | View::Clips | View::Grid | View::Buds | View::Power | View::CallCard) }
    /// small pages: they open like a pill, but close when the mouse leaves
    pub fn page(self) -> bool { matches!(self, View::Keys | View::ProgX | View::ProgDoneX | View::TimerX | View::TimerSet | View::Due | View::Hung | View::Remind | View::Qr | View::Pause | View::DuoX) }
    /// the pages of the tab bar have lighter buttons, as the Control Center
    pub fn light(self) -> bool { matches!(self, View::Grid | View::Home | View::Player | View::Clips | View::Tray | View::Buds | View::Power) }
    /// its bottom can be glass: every page, large or small
    pub fn glassy(self) -> bool { self.big() || self.page() }
    /// the live activity it shows
    pub fn live(self) -> Option<Live> { Some(match self { View::Rec => Live::Rec, View::Agent => Live::Ai, View::Prog => Live::Prog, View::Timer => Live::Timer, View::Music => Live::Media, View::Duo => Live::Duo, _ => return None }) }
    /// it has the tab bar below it. The small pages that belong to Tools have it too: there it holds the way back
    pub fn tabs(self) -> bool { self.big() && !matches!(self, View::CallCard | View::Msg | View::Drop) || matches!(self, View::TimerX | View::TimerSet | View::Remind) }
    /// a page you came to from Tools
    pub fn deep(self) -> bool { self != View::Grid && self.tabs() && tab_of(self) == 1 }
    pub fn tool(self) -> bool { matches!(self, View::Msg | View::Drop | View::Prompt | View::Wipe | View::Trans | View::Notes | View::Breathe | View::Ocr | View::Stats | View::Remove) }
    /// how much larger than the pill's own scale it is drawn: a large page has to be read. Pills and the small pages keep the scale they were made for
    pub fn zoom(self, m: &Model) -> f32 { match self { View::Note => m.note.as_ref().map_or(1.0, |n| n.n.zoom(m)), v if v.big() && v != View::CallCard || v == View::ProgDone && m.x.file.is_some() => m.x.zoom, _ => 1.0 } }
    /// width, height, radius in P
    pub fn size(self, m: &Model) -> (f32, f32, f32) { let (z, k) = (self.base(m), self.zoom(m)); (z.0 * k, z.1 * k, z.2 * k) }
    /// without the zoom, for what is laid out inside
    pub fn base(self, m: &Model) -> (f32, f32, f32) { if let Some(z) = crate::tools::size(self, m) { return z; }
        match self {
            View::Idle => (1.95, 1.0, 0.5),
            View::Music | View::Prog | View::Glance => (4.4, 1.0, 0.5), View::Duo => (5.2, 1.0, 0.5), View::DuoX => (9.45, 3.4, 1.05), View::Timer | View::ProgDone => (6.86, 1.0, 0.5), View::Rec => (4.85, 1.0, 0.5), View::Agent => match m.agent().map(|a| a.work) { None | Some(Work::Working) => (4.4, 1.0, 0.5), Some(w) => (trail(tr(if w == Work::Approval { "Approve" } else { "Answer" }), 0.42, 1.15, 0.0).max(4.4), 1.15, 0.5) },
            View::TimerX => (9.45, 1.9, 0.95), View::ProgX | View::ProgDoneX => (9.45, 1.9, 1.05), View::TimerSet => (10.6, 4.0, 1.2), View::Call => (if m.the_call().map_or(false, |c| c.phase == Phase::Ringing) { trail(tr("Incoming"), 0.42, 1.0, 0.0).max(4.4) } else { 4.4 }, 1.0, 0.5),
            View::Note => { let (w, h) = m.note.as_ref().map_or((1.95, 1.0), |n| n.n.size()); (w, h, (h / 2.0).min(1.05)) }
            View::Player => (9.4, 4.95, 1.2), // the tabs are as wide as your Home, so a press does not move the edge away from the mouse
            View::Clips => (16.4, 5.75, 1.2), // three cards wide enough for the name of a program, and the strips beside them
            View::Tray => (if m.tray.is_empty() || m.drag { 9.4 } else { 16.4 }, if m.tray.is_empty() || m.drag { 4.4 } else { 5.7 }, 1.2),
            View::Buds | View::Power => (crate::tools::home_size(&m.x.home).0.clamp(9.4, 16.2), 4.95, 1.2),
            View::Lyrics => (9.4, 5.0, 1.2), View::Agents => (11.4, 5.2, 1.25), View::Calendar => (14.5, 8.1, 1.4),
            View::CallCard => (7.85 + 1.65 * m.the_call().map_or(1, |c| call_buttons(c).len()) as f32, 2.4, 1.2), View::Lock => (4.4, 1.0, 0.5), View::Enroll => (11.85, 14.2, 1.55), View::Keys => (9.45, 2.4, 1.05),
            View::Need => m.need_size(), View::Due => m.due_size(), View::Hung | View::Pause => (9.45, 3.4, 1.05), View::Remind => m.remind_size(), View::Qr => (6.2, 6.2, 1.2), _ => (9.4, 4.95, 1.2), // the tools have their own sizes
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
pub struct Ui<'a, 'b> { /// the open page it draws on, and how much black is left at its bottom
    pub page: Option<(R, f32)>, pub p: &'a Pen<'b>, pub m: &'a Model, pub u: f32, pub hits: &'a mut Vec<Hit>, pub hover: Option<Act>, /// the message to draw: a leaving one is not the model's any more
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
    crate::balls::monster(p, x + s / 2.0, y + 0.52 * s, s, c, 0.0);
}
pub const CLAY: C = C::rgb(0xD97757);
/// how tall a button and a set of choices is, and how large its words are: 28 pt and 11.6 pt on a 1080p screen at 125 %
pub const TALL: f32 = 1.0;
pub const TEXT: f32 = 0.42;
fn smooth(a: f32, b: f32, t: f32) -> f32 { let t = ((t - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// what stands on a button
#[derive(Clone, PartialEq)]
pub struct Face { pub sign: u32, pub word: String, /// of a sign that stands alone, in P; 0 = as the button has room
    pub size: f32, pub fg: C, /// a control of the tools page: sign and word together in the middle, and below the word how it stands now
    pub sub: Option<&'static str> }
/// what every button showed last, so it can change softly: action, face, colour, the ones before, since when, and when it was drawn last
type Turned = (Act, Face, C, Option<(Face, C, R)>, f64, f64, R);
thread_local! { static TURNED: std::cell::RefCell<Vec<Turned>> = const { std::cell::RefCell::new(vec![]) }; static BUSY: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; }
/// buttons change or signs move until then
pub fn busy() -> f64 { BUSY.get() }
const TURN: f64 = 0.38;
/// how far a button is on its way to `f` (0 to 1), and what it showed before
fn turned(act: Act, f: &Face, bg: C, now: f64, q: R) -> (f32, Option<(Face, C, R)>) { TURNED.with(|v| {
    let v = &mut *v.borrow_mut(); v.retain(|x| now - x.5 < 1.5 && now >= x.5); let Some(x) = v.iter_mut().find(|x| x.0 == act) else { v.push((act, f.clone(), bg, None, now - 9.0, now, q)); return (1.0, None) };
    // the clock did not move: a picture for a test, or the same frame
    if (x.1 != *f || x.2 != bg) && now > x.5 { x.3 = Some((x.1.clone(), x.2, x.6)); x.4 = now; BUSY.set(BUSY.get().max(now + TURN)); } x.1 = f.clone(); x.2 = bg; x.5 = now; x.6 = q; let t = ((now - x.4) / TURN).clamp(0.0, 1.0) as f32; if t >= 1.0 { x.3 = None; } (t, x.3.clone())
}) }
/// a button that changes swells a little and lands: 1 in the middle of the change. On the iPhone "December" becomes "2026" like this
fn hop(t: f32) -> f32 { if t >= 1.0 { 0.0 } else { (std::f32::consts::PI * t.max(0.0).sqrt()).sin().max(0.0) } }
/// the old goes into a blur, the new comes out of it. `draw` gets the pen, whether it is the new one, and how much of it is there
fn swap(p: &Pen, t: f32, u: f32, draw: impl Fn(&Pen, bool, f32)) { let k = smooth(0.0, 0.45, t); if k < 1.0 { p.blurred(0.22 * u * k, |p| draw(p, false, 1.0 - k)); } let k = smooth(0.35, 1.0, t); if k > 0.0 { p.blurred(0.22 * u * (1.0 - k), |p| draw(p, true, k)); } }
/// a sign that does a little of what it stands for when the mouse comes to it (`t` seconds ago), once
pub fn lively(p: &Pen, code: u32, x: f32, y: f32, d: f32, c: C, t: f64) {
    use crate::anim::{atf, E::*}; use crate::signs::*; if t >= LIVELY { return p.sign_or_icon(code, x, y, d, c); } let ms = t * 1000.0; let s = d / 256.0; let there = atf(ms, &[(0.0, 0.0, Lin), (170.0, 1.0, Out), (560.0, 0.0, Pop)]);
    match code {
        // the lid of the bin
        0xE74D => { p.sign(BIN1, x, y, d, c); let hinge = (x - 84.0 * s, y - 60.0 * s); p.turned(-26.0 * there, 1.0, 1.0, hinge.0, hinge.1, || p.sign(BIN2, x, y - 6.0 * s * there, d, c)); }
        0xE72D => for (n, from) in [(SHARE1, 0.0), (SHARE2, 60.0), (SHARE3, 130.0)] { let k = atf(ms, &[(from, 0.0, Lin), (from + 380.0, 1.0, Pop)]); let k = if n == SHARE1 { 1.0 } else { k }; p.sign(n, x, y, d * (0.6 + 0.4 * k), c.a(k.clamp(0.0, 1.0))); },
        // a bell swings, a sun and a gear turn, a tick and an arrow go their way
        0xEA8F | 0xE7ED => p.turned(15.0 * (ms / 85.0).sin() as f32 * (1.0 - ms as f32 / 600.0).max(0.0), 1.0, 1.0, x, y - 90.0 * s, || p.sign(code, x, y, d, c)),
        0xE706 | 0xE713 | 0xE777 | 0xE8EE | 0xE8ED => p.turned(atf(ms, &[(0.0, 0.0, Lin), (560.0, if code == 0xE713 || code == 0xE706 { 45.0 } else { 360.0 }, Out)]), 1.0, 1.0, x, y, || p.sign(code, x, y, d, c)),
        0xE8A7 | 0xE740 => p.sign(code, x + 16.0 * s * there, y - 16.0 * s * there, d, c), 0xE74A => p.sign(code, x, y - 20.0 * s * there, d, c), 0xE896 => p.sign(code, x, y + 14.0 * s * there, d, c), 0xE76C => p.sign(code, x + 20.0 * s * there, y, d, c), 0xE76B => p.sign(code, x - 20.0 * s * there, y, d, c),
        0xE711 | 0xE710 => p.turned(90.0 * atf(ms, &[(0.0, 0.0, Lin), (380.0, 1.0, Pop)]), 1.0, 1.0, x, y, || p.sign_or_icon(code, x, y, d, c)),
        _ => p.scaled(1.0 + 0.13 * there, x, y, || p.sign_or_icon(code, x, y, d, c)),
    }
}
/// seconds a sign moves
pub const LIVELY: f64 = 0.6;
/// the two colours of a button: an ordinary one, and one with a meaning
/// the dark grey a control stands on, with an edge you hardly see
pub fn bed(p: &Pen, q: R, rad: f32, a: f32) { p.rr(q, rad, BLACK.a(if crate::jelly::frosted() { 0.2 } else { 0.5 })); p.rr(q, rad, WHITE.a(a)); p.rim(q, rad, 0.16); }
/// the sign on a control that is on: blue on white, as in the Control Center
pub const ON: C = C::rgb(0x0071E3);
pub const GREYS: (C, C) = (WHITE.a(0.12), C(0.92, 0.92, 0.94, 1.0));
pub fn tinted(c: C) -> (C, C) { (c.a(0.28), c.mix(WHITE, 0.25)) }
impl Ui<'_, '_> {
    pub(crate) fn hit(&mut self, q: R, act: Act) { self.hits.push(Hit { q, act }); }
    pub(crate) fn lit(&self, a: Act) -> f32 { if self.hover == Some(a) { 1.0 } else { 0.0 } }
    /// words in one line. Grey ones let the glass shine through, so they stay readable on it
    pub(crate) fn t(&self, s: &str, x: f32, y: f32, w: f32, k: f32, wt: i32, al: Al, c: C) { let u = self.u; let c = if crate::jelly::frosted() && c.3 == 1.0 && c.0 < 0.75 && (c.0 - c.2).abs() < 0.03 && c.0 > 0.5 { WHITE.a(0.76) } else { c }; self.p.text(s, r(x, y - u, w, u * 2.0), Fam::Text, k * u, wt, al, c) }
    /// every button of a page: glass (jelly.rs) with a sign, a word or both on it. Where the desktop shines through the page it bends that desktop, as the page does at its edge; on black there is nothing to bend, so it is dark glass.
    /// When its words or its colour change, the old ones blur into the new ones
    pub(crate) fn glass(&mut self, q: R, act: Act, bg: C, f: Face) {
        let (m, p, u) = (self.m, self.p, self.u); let frost = crate::jelly::frosted(); let see = self.page.filter(|(k, low)| !crate::drop::flat() && *low < 0.98 && (frost || q.y + q.h > k.y + (1.0 - 0.3 * k.w / k.h).max(0.15) * k.h)).zip(m.behind.as_ref());
        let desk = |p: &Pen, w: R| if let Some(((k, low), b)) = see { let s = unsafe { b.GetSize() }; p.rr(w, 0.0, BLACK); let show = |p: &Pen| p.image(b, r(0.0, 0.0, s.width, s.height), 0.0, 1.0); if frost { p.clip(w, || p.frosted_glass(0.3 * u, 1.1, show)); } else { show(p); } p.grad_over(w, 0.0, k, &crate::material::shade(k, 1.0, low, true)); if !frost { p.rr(w, 0.0, BLACK.a(0.22)); } };
        let (t, old) = turned(act, &f, bg, m.now, q);
        // another word needs another width: the button grows into it, and swells a little on the way
        let q = match &old { Some((_, _, o)) if !f.word.is_empty() && (o.y - q.y).abs() < 1.0 => { let k = smooth(0.0, 0.8, t); r(o.x + (q.x - o.x) * k, q.y, o.w + (q.w - o.w) * k, q.h) } _ => q }; let fat = 0.05 * q.h * if old.is_some() { hop(t) } else { 0.0 }; let q = q.inset(-fat); let mixed = old.as_ref().map_or(bg, |o| o.1.mix(bg, t)); crate::jelly::body(p, m, crate::jelly::Body { q, rad: q.h / 2.0, bg: mixed }, self.lit(act), see.is_some().then_some(&desk as &dyn Fn(&Pen, R)));
        let (bend, dim) = crate::jelly::face(m, q); let hover = if self.hover == Some(act) { m.now - m.hover_at } else { 9.0 };
        p.squeezed(q, bend, || match old { Some((o, ..)) if t < 1.0 => p.scaled(1.0 + 2.0 * fat / q.h, q.cx(), q.cy(), || swap(p, t, u, |p, new, a| self.words(p, q, if new { &f } else { &o }, a * dim, 9.0))), _ => self.words(p, q, &f, dim, hover) });
        self.hit(q.inset(-0.1 * u), act);
    }
    fn words(&self, p: &Pen, q: R, f: &Face, a: f32, hover: f64) {
        let u = self.u; let d = f.size * u; if f.word.is_empty() { return lively(p, f.sign, q.cx(), q.cy(), if f.size > 0.0 { d } else { 0.56 * q.h }, f.fg.a(a), hover); }
        if let Some(sub) = f.sub {
            let (d, gap, big, small) = (0.56 * u, 0.15 * u, 0.38, 0.33); let room = q.w - 0.9 * u - d - gap; let wide = self.w(&f.word, big).max(self.w(sub, small)).min(room); let x = q.cx() - (d + gap + wide) / 2.0; let at = x + d + gap; lively(p, f.sign, if room < u { q.cx() } else { x + d / 2.0 }, q.cy(), d, f.fg.a(a), hover); if room < u { return; }
            let line = |s: &str, k: f32, wt: i32, y: f32, a: f32| { let k = (k * room / self.w(s, k).max(1.0)).min(k); p.text(s, r(at, q.cy() + y * u - u, room + 4.0, 2.0 * u), Fam::Text, k * u, wt, Al::L, f.fg.a(a)); };
            line(&f.word, big, 600, if sub.is_empty() { 0.0 } else { -0.19 }, a); return line(sub, small, 500, 0.27, 0.74 * a);
        }
        let d = if f.sign > 0 { 0.52 * u } else { 0.0 }; let gap = if f.sign > 0 { 0.14 * u } else { 0.0 }; let k = ((q.w - d - gap - 0.4 * u) / self.w(&f.word, TEXT).max(1.0)).min(1.0) * TEXT; let w = self.w(&f.word, k); let x = q.cx() - (d + gap + w) / 2.0; if f.sign > 0 { lively(p, f.sign, x + d / 2.0, q.cy(), d, f.fg.a(a), hover); } p.text(&f.word, r(x + d + gap, q.cy() - u, w + 4.0, 2.0 * u), Fam::Text, k * u, 600, Al::L, f.fg.a(a));
    }
    /// one of our solid signs (icons/signs.py), `d` wide
    pub(crate) fn mark(&self, code: u32, x: f32, y: f32, d: f32, a: f32) { self.p.sign(code, x, y, d, WHITE.a(a)); }
    /// a round glass button; `on`: the colour of what is switched on
    pub(crate) fn knob(&mut self, x: f32, y: f32, rad: f32, act: Act, sign: u32, on: Option<C>) { self.button(x, y, rad, act, sign, on.unwrap_or(GREYS.0), WHITE); }
    pub(crate) fn button(&mut self, x: f32, y: f32, rad: f32, act: Act, sign: u32, bg: C, fg: C) { self.glass(r(x - rad, y - rad, rad * 2.0, rad * 2.0), act, bg, Face { sign, word: String::new(), size: 0.0, fg, sub: None }); }
    /// the same as a capsule with a word, and a sign before it if `sign` is not 0
    pub(crate) fn cap(&mut self, q: R, act: Act, sign: u32, s: &str, (bg, fg): (C, C)) { self.glass(q, act, bg, Face { sign, word: s.into(), size: 0.0, fg, sub: None }); }
    /// how wide it has to be
    pub(crate) fn cap_w(&self, sign: u32, s: &str) -> f32 { self.w(s, TEXT) + if sign > 0 { 1.56 } else { 0.9 } * self.u }
    /// a set of choices on one track, at most `room` wide. A drop of clear glass slides to the chosen one, bends the words it passes, and settles
    pub(crate) fn segment(&mut self, seg: Seg, x: f32, cy: f32, room: f32, items: &[&str], tint: Option<C>) -> f32 {
        let (u, p) = (self.u, self.p); let (n, h, gap) = (items.len(), TALL * u, 0.05 * u); let k = &self.m.x.segs[seg as usize]; let (x, cy) = (x + k.dx.x as f32 * h, cy + k.dy.x as f32 * h); let code = |s: &str| s.strip_prefix('\u{1}').and_then(|s| s.chars().next()).map(|c| c as u32); let ws: Vec<f32> = items.iter().map(|s| if code(s).is_some() { 0.6 * u } else { self.w(s, TEXT) }).collect(); let all: f32 = ws.iter().sum(); let pad = ((room - all) / (2 * n) as f32).min(0.4 * u);
        let q = r(x, cy - h / 2.0, all + 2.0 * n as f32 * pad, h); let mut at = x; let cells: Vec<R> = ws.iter().map(|w| { let c = r(at, q.y, w + 2.0 * pad, h); at += c.w; c }).collect();
        let k = &self.m.x.segs[seg as usize]; let l = k.lift.x as f32; let t = k.pos.x as f32; let i = (t.floor().max(0.0) as usize).min(n - 2); let f = t - i as f32; let (a, b) = (cells[i], cells[i + 1]); let here = a.cx() + (b.cx() - a.cx()) * f;
        // the drop grows by as much on a wide word as on a narrow one
        let s = k.shape(here, cy, 0.5 * u, h / 2.0 - gap, 1.0); let w = a.w + (b.w - a.w) * f - 2.0 * gap + s.w - u + 0.12 * u * l; let more = 0.1 * u * l; let s = r(s.cx() - w / 2.0, s.y - more, w, s.h + 2.0 * more); let on = tint.unwrap_or(C::rgb(0x409CFF));
        // as on the iPhone: a black pill marks the choice. On its way it is clear, and only what lies inside it has the colour
        crate::drop::draw(p, s, l, BLACK.a(0.78), 1.0, |p, part| {
            if part != crate::drop::Part::In { let q = q.inset(-0.03 * h * l.clamp(0.0, 1.0)); bed(p, q, q.h / 2.0, 0.115 + 0.05 * l.clamp(0.0, 1.0)); }
            if part != crate::drop::Part::Back { for (c, s) in cells.iter().zip(items) { if l <= 0.02 && part == crate::drop::Part::Out && (c.cx() - here).abs() < 1.0 { continue; } let ink = if part == crate::drop::Part::In { on } else { C(0.92, 0.92, 0.94, 1.0) }; p.scaled(if part == crate::drop::Part::In { 1.0 + 0.12 * l.clamp(0.0, 1.0) } else { 1.0 }, c.cx(), cy, || match code(s) { Some(k) => p.sign(k, c.cx(), cy, 0.6 * u, ink), None => p.text(s, r(c.x, cy - u, c.w, 2.0 * u), Fam::Text, TEXT * u, 600, Al::M, ink) }) } }
        });
        for (i, c) in cells.into_iter().enumerate() { self.hit(c, Act::Pick(seg, i)); } q.w
    }
    /// a button that floats over a page: what lies under it is only a soft Gaussian blur, so its words stay easy to read. `under` draws that page
    pub(crate) fn frosted(&mut self, q: R, act: Act, icon: u32, s: &str, under: impl Fn(&Pen)) {
        let (u, p) = (self.u, self.p); let l = self.lit(act); under(p);
        p.squeezed(q, self.m.jelly(q), || { p.layer(q, q.h / 2.0, 1.0, || { p.rr(q, 0.0, C::rgb(0x1C1C1E)); p.blurred(0.42 * u, |p| under(p)); p.rr(q, 0.0, C::rgb(0x2C2C2E).a(0.55)); if l > 0.0 { p.rr(q, 0.0, WHITE.a(0.07)); } }); p.rim(q, q.h / 2.0, 0.16); let w = self.w(s, 0.38); let x = q.cx() - (w + 0.5 * u) / 2.0; p.icon(icon, x + 0.16 * u, q.cy(), 0.4 * u, WHITE); self.t(s, x + 0.5 * u, q.cy(), w + 4.0, 0.38, 600, Al::L, WHITE); }); self.hit(q, act);
    }
    /// `q` is the full size of the view; the island clips it while it moves
    pub fn draw(&mut self, v: View, q: R) {
        crate::jelly::page(v.light() && (self.m.behind.is_some() || self.m.clear > 0.0));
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
                let s = match c.phase { Phase::Ringing => tr("Incoming").into(), Phase::Active => mmss(m.now - c.since), Phase::Ended => tr("Ended").into() };
                self.label(&s, q.x + q.w - self.end(q), cy, 0.42, col);
            },
            View::Note => self.message(q),
            View::Player => self.player(q),
            View::Home => self.home_page(q),
            View::Lyrics => self.lyrics(q), View::Agents => self.agents(q), View::Tray => self.tray(q), View::Clips => self.clips(q), View::Grid => self.tiles_page(q), View::Buds => self.ears_page(q), View::Power => self.power_page(q), View::CallCard => self.call(q),
            View::Calendar => { let c = q.inset(EDGE * u); let w = 6.0 * u; self.day(r(c.x, c.y, w, c.h), 5); let x = c.x + w + 0.9 * u; self.month(r(x, c.y, c.x + c.w - x, c.h)); }
            View::Lock => self.scan(q), View::Enroll => self.enroll(q), View::Keys => self.keys(q),
            View::Duo => self.duo(q), View::DuoX => self.duo_page(q), View::Need => self.need(q), View::Due => self.due_page(q), View::Hung => self.hung_page(q), View::Remind => self.remind_page(q), View::Qr => self.qr_page(q), View::Pause => self.pause_page(q), v => self.tool(v, q),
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
    pub(crate) fn player(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let (x, y) = (q.x, q.y); let soft = if p.frost.borrow().is_some() { WHITE.a(0.8) } else { GREY }; // grey is lost on glass
        let Some(k) = &m.media else { self.t(tr("Nothing playing"), x, y + q.h / 2.0, q.w, 0.45, 500, Al::M, GREY); return };
        let e = EDGE * u; let x1 = x + q.w - e; self.cover(r(x + e, y + e, 1.65 * u, 1.65 * u), 0.36); self.hit(r(x + e, y + e, 1.65 * u, 1.65 * u), Act::OpenMusic); let tx = x + e + 1.65 * u + 0.35 * u; let w = x1 - 1.7 * u - tx; let title = neat(&k.title); let big = (0.45 * w / p.g.text_w(title, Fam::Text, 0.45 * u, 700).max(1.0)).clamp(0.38, 0.45);
        self.t(title, tx, y + e + 0.55 * u, w, big, 700, Al::L, WHITE); self.t(&k.artist, tx, y + e + 1.1 * u, w, 0.42, 400, Al::L, soft); wave(p, x1 - 0.705 * u, y + e + 0.55 * u, u, 6, m, true);
        let pos = m.seek.map_or(k.pos_at(m.now), |t| t as f64 * k.end); let t = if k.end > 0.0 { (pos / k.end) as f32 } else { 0.0 }; let tw = p.g.text_w(&format!("−{}", mmss(k.end)), Fam::Text, 0.37 * u, 500) + 0.3 * u; let bar = r(x + e + tw, y + 2.62 * u, q.w - 2.0 * (e + tw), 0.29 * u);
        self.t(&mmss(pos), x + e, bar.cy(), tw, 0.37, 500, Al::L, soft); if k.end > 0.0 { self.t(&format!("−{}", mmss(k.end - pos)), x1 - tw, bar.cy(), tw, 0.37, 500, Al::R, soft); }
        slide(p, &m.knob, bar, t, u, C(0.82, 0.82, 0.84, 1.0), m.now); self.hit(r(bar.x, bar.y - 0.25 * u, bar.w, bar.h + 0.5 * u), Act::Seek(0.0));
        let cy = y + q.h - e - 0.46 * u; let c = q.x + q.w / 2.0;
        for (a, dx, s) in [(Act::Prev, -1.65, 0.55), (Act::Toggle, 0.0, 0.74), (Act::Next, 1.65, 0.55)] { let k2 = s * (1.0 + 0.08 * self.lit(a)); let b = r(c + (dx - 0.75) * u, cy - 0.75 * u, 1.5 * u, 1.5 * u); p.squeezed(b, m.jelly(b), || glyph(p, a, c + dx * u, cy, k2 * u, k.playing, C(0.92, 0.92, 0.94, 1.0))); self.hit(b, a); }
        for (a, x, i) in [(Act::Lyrics, x + e + 0.31 * u, 0xE8FD), (Act::Output, x1 - 0.31 * u, 0xE7F8)] { let b = r(x - 0.6 * u, cy - 0.6 * u, 1.2 * u, 1.2 * u); p.squeezed(b, m.jelly(b), || p.icon(i, x, cy, 0.62 * u, WHITE.a(0.8).mix(WHITE, self.lit(a)))); self.hit(b, a); }
    }
    /// one centred line each: the sung one white in the middle, filling word by word, the others fading out to the top and bottom
    fn lyrics(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(k) = &m.media else { self.t(tr("Nothing playing"), q.x, q.cy(), q.w, 0.45, 500, Al::M, GREY); return };
        if m.lines.is_empty() { self.t(tr("No synced lyrics for this song"), q.x, q.cy(), q.w, 0.42, 500, Al::M, GREY); return; }
        let pos = k.pos_at(m.now); let cur = m.line_at(pos); let i0 = cur.unwrap_or(0) as i32; let e = EDGE * u; let (step, w) = (1.18 * u, q.w - 2.0 * e);
        let roll = if cur.is_some() { let mut s = crate::spring::Spring::at(1.0); s.go(0.0, crate::spring::ROLL); s.step((pos - m.lines[i0 as usize].t).max(0.0)); s.x as f32 } else { 0.0 }; // 1 = the line before still stands in the middle
        p.faded(q, 1.7 * u, || for i in (i0 - 3).max(0)..=(i0 + 2).min(m.lines.len() as i32 - 1) {
            let n = &m.lines[i as usize]; let d = (i - i0) as f32 + if i0 > 0 { roll } else { 0.0 }; let y = q.cy() + d * step; let near = (1.0 - d.abs()).max(0.0); let a = 0.34 + 0.66 * near; if d.abs() > 2.6 { continue; }
            // a long line gets smaller; only a very long one is cut
            let full = p.g.text_w(&n.text, Fam::Text, 0.54 * u, 600); let px = (0.54 * (w / full.max(1.0)).min(1.0)).max(0.34) * u; let tw = full * px / (0.54 * u); if tw > w + 1.0 { self.t(&n.text, q.x + e, y, w, px / u, 600, Al::M, WHITE.a(a)); continue; }
            let Some(l) = p.g.layout(&n.text, Fam::Text, px, 600, tw + 8.0, true) else { continue }; let (x, y) = (q.cx() - tw / 2.0, y - layout_h(&l) / 2.0);
            if Some(i as usize) == cur && !n.words.is_empty() { let sp: Vec<_> = n.words.iter().map(|w| (w.2, w.3, ((pos - w.0) / (w.1 - w.0).max(0.05)).clamp(0.0, 1.0) as f32)).collect(); p.karaoke(&l, x, y, WHITE.a(0.45), WHITE, &sp) } else { let c = WHITE.a(if Some(i as usize) == cur || i < i0 { a } else { 0.34 }); let far = 1.0 - near; if far > 0.15 && Some(i as usize) != cur { p.blurred(0.055 * u * far, |p| p.lay(&l, x, y, c)) } else { p.lay(&l, x, y, c) } }
        });
        self.hit(q, Act::Tab(View::Player));
    }
    fn agents(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; let x = q.x + e; let y0 = q.y + e + 0.5 * TALL * u;
        p.icon(0xE9D5, x + (0.22 + CORNER) * u, y0, 0.42 * u, GREY); self.t(&m.agent().map_or(tr("Progress").into(), |a| a.facts(m)), x + (0.62 + CORNER) * u, y0, q.w - 4.2 * u, 0.4, 500, Al::L, GREY);
        self.button(q.x + q.w - e - 1.7 * u, y0, 0.5 * TALL * u, Act::OpenAgent, 0xE8A7, C::rgb(0x12381F), GREEN); self.button(q.x + q.w - e - 0.5 * u, y0, 0.5 * TALL * u, Act::Close, 0xE711, GREYS.0, WHITE);
        let Some(a) = m.agent() else { self.t(tr("No agent is working"), q.x, q.cy(), q.w, 0.45, 500, Al::M, GREY); return };
        let y = q.y + 1.95 * u; mascot(p, x, y - 0.42 * u, 0.8 * u, CLAY); self.t(&a.name, x + 1.1 * u, y, 4.0 * u, 0.55, 700, Al::L, WHITE);
        let nx = x + 1.3 * u + p.g.text_w(&a.name, Fam::Text, 0.55 * u, 700); let (s, c) = match a.work { Work::Working => (tr("Working on your task"), CLAY), Work::Approval => (tr("Needs your approval"), ORANGE), Work::Input => (tr("Waiting for your answer"), ORANGE), Work::Done => (tr("Finished"), GREEN) };
        p.dot(nx + 0.1 * u, y, 0.1 * u, c); self.t(s, nx + 0.36 * u, y, q.x + q.w - nx - 0.6 * u, 0.42, 600, Al::L, c);
        let w = q.w - 2.0 * e - 0.66 * u; let n = a.steps.len().saturating_sub(3);
        for (i, (s, done)) in a.steps[n..].iter().enumerate() {
            let y = q.y + (2.86 + 0.74 * i as f32) * u; let k = x + 0.25 * u;
            if *done { p.path(&[(k - 0.16 * u, y), (k - 0.04 * u, y + 0.13 * u), (k + 0.18 * u, y - 0.15 * u)], false, Some(0.075 * u), CLAY) } else { p.path(&[(k - 0.12 * u, y - 0.16 * u), (k + 0.18 * u, y), (k - 0.12 * u, y + 0.16 * u)], true, None, CLAY) }
            self.t(&lang::step(s), x + 0.66 * u, y, w, 0.42, 500, Al::L, WHITE);
        }
    }
    /// one row: who, and what can be done. Everything round lies on the circle of the card's own ends
    fn call(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(c) = m.the_call() else { return }; let (d, e, cy) = (1.4 * u, 0.5 * u, q.cy()); let x = q.x + e;
        p.dot(x + d / 2.0, cy, d / 2.0, if c.app.contains("WhatsApp") { C::rgb(0x25D366) } else { C::rgb(0x5865F2) }); p.icon(0xE717, x + d / 2.0, cy, 0.7 * u, WHITE);
        let b = call_buttons(c); let x1 = q.x + q.w - e - (1.65 * b.len() as f32 - 0.25) * u; let tx = x + d + 0.35 * u; let w = x1 - 0.3 * u - tx;
        let s = match c.phase { Phase::Ringing => if lang::zh() { format!("{} 来电", c.app) } else { format!("{} call", c.app) }, Phase::Active => mmss(m.now - c.since), Phase::Ended => tr("Call ended").into() };
        self.t(&s, tx, cy - 0.33 * u, w, 0.42, 500, Al::L, GREY); self.t(if c.phase == Phase::Ringing && c.who.ends_with(" call") { tr("Incoming") } else { &c.who }, tx, cy + 0.27 * u, w, 0.52, 700, Al::L, WHITE);
        for (i, (a, ic, bg, fg)) in b.into_iter().enumerate() { self.button(x1 + d / 2.0 + i as f32 * 1.65 * u, cy, d / 2.0, a, ic, bg, fg); }
        if c.phase != Phase::Ended { self.hit(q, Act::OpenCall); }
    }
    pub(crate) fn day(&mut self, q: R, rows: usize) {
        let (u, m, p) = (self.u, self.m, self.p); let small = rows <= 3; let today = m.today(); let day = if small { today } else { m.day.unwrap_or(today) };
        let wk = week(day); let y = q.y + 0.3 * u;
        // the date: at the right on the home page, behind its two buttons, and at the left on the calendar page
        let (a, b, w) = (lang::day((day + 3).rem_euclid(7) as usize).to_uppercase(), civil(day).2.to_string(), if lang::zh() { format!("{wk}周") } else { format!("W{wk}") }); let tw = |s: &str, k: f32| p.g.text_w(s, Fam::Text, k * u, 700); let (wa, wb, ww) = (tw(&a, 0.42), tw(&b, 0.42), tw(&w, 0.37)); let g = 0.16 * u; let x = if small { q.x + q.w - wa - wb - ww - 2.0 * g - CORNER * u } else { q.x + CORNER * u };
        self.t(&a, x, y, wa + 4.0, 0.42, 700, Al::L, RED); self.t(&b, x + wa + g, y, wb + 4.0, 0.42, 700, Al::L, WHITE); self.t(&w, x + wa + wb + 2.0 * g, y, ww + 4.0, 0.37, 700, Al::L, RED.a(0.6));
        if small { self.button(x - 0.65 * u, y, 0.4 * u, Act::Tab(View::Calendar), 0xE740, WHITE.a(0.16), WHITE); self.button(x - 1.6 * u, y, 0.4 * u, Act::NewEvent, 0xE710, WHITE.a(0.16), WHITE); }
        let evs = m.agenda(rows, !small); let hues = [C::rgb(0x7D6BE8), C::rgb(0x3E8EF7), C::rgb(0xE8A33D), C::rgb(0x4CC38A)];
        let gap = 0.14 * u; let top = q.y + 0.86 * u; let n = evs.len().max(1) as f32; let all = q.y + q.h - top; let h = ((all - gap * (n - 1.0)) / n).min(1.38 * u); let y0 = top + (all - h * n - gap * (n - 1.0)) / 2.0; // a few events stand in the middle
        for (i, e) in evs.iter().enumerate() {
            let k = r(q.x, y0 + i as f32 * (h + gap), q.w, h); let hue = hues[i % 4]; // concentric with the corner of the page, so the gap stays the same around it
            p.rr(k, (0.72 * u).min(k.h / 2.0), hue.a(0.17)); p.rr(r(k.x + 0.32 * u, k.y + 0.24 * u, 0.1 * u, k.h - 0.48 * u), 0.05 * u, hue);
            self.t(&e.title, k.x + 0.58 * u, k.cy() - 0.22 * u, k.w - 0.9 * u, 0.4, 600, Al::L, hue.mix(WHITE, 0.25)); let hm = |s: i64| { let s = s.rem_euclid(86400); format!("{:02}:{:02}", s / 3600, s / 60 % 60) }; let when = if e.all_day { tr("All day").into() } else { format!("{} – {}", hm(e.start), hm(e.end)) };
            // an event of a later day says which day
            let on = e.start.div_euclid(86400); let when = if on > day { let (_, mo, d) = civil(on); let w = lang::day((on + 3).rem_euclid(7) as usize); let on = if on == day + 1 { tr("Tomorrow").into() } else if on < day + 7 { if lang::zh() { w } else { format!("{w} {d}") } } else { lang::date2(mo, d) }; format!("{on} · {when}") } else { when }; self.t(&when, k.x + 0.58 * u, k.cy() + 0.22 * u, k.w - 0.9 * u, 0.37, 500, Al::L, hue);
        }
        if evs.is_empty() { self.t(if day != today { tr("No events") } else if small { tr("No more events today") } else { tr("No events coming up") }, q.x, (top + q.y + q.h) / 2.0, q.w, 0.4, 500, Al::M, GREY); }
        if small { self.hit(r(q.x, top, q.w, q.y + q.h - top), Act::Tab(View::Calendar)); }
    }
    fn month(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let c = m.clock; let n = c.mo as i32 - 1 + m.month; let (yr, mo) = (c.y + n.div_euclid(12), n.rem_euclid(12) as u32 + 1); let name = lang::month(mo).to_uppercase(); let name = if yr == c.y { name } else { if lang::zh() { format!("{yr}年{name}") } else { format!("{name} {yr}") } };
        let end = q.x + q.w - CORNER * u; self.t(&name, q.x, q.y + 0.4 * u, end - q.x, 0.42, 700, Al::R, RED); let x = end - p.g.text_w(&name, Fam::Text, 0.42 * u, 700) - 0.7 * u;
        for (x, by, ic, can) in [(x, 1, 0xE76C, m.month < 11), (x - 1.0 * u, -1, 0xE76B, m.month > -1)] { if can { self.button(x, q.y + 0.4 * u, 0.4 * u, Act::Month(by), ic, WHITE.a(0.16), WHITE); } }
        let cw = (q.w - 0.66 * u) / 6.0; let q0 = q; let q = r(q.x + 0.33 * u - cw / 2.0, q.y, q.w, q.h);
        for i in 0..7 { self.t(lang::day1(i), q.x + i as f32 * cw, q.y + 1.15 * u, cw, 0.37, 600, Al::M, if i > 4 { GREY } else { WHITE }); }
        let first = days(yr, mo, 1); let now = m.today(); let off = (first + 3).rem_euclid(7); let next = if mo == 12 { days(yr + 1, 1, 1) } else { days(yr, mo + 1, 1) };
        for d in 0..next - first { let i = d + off; let (x, y) = (q.x + (i % 7) as f32 * cw, q.y + (1.8 + 0.68 * (i / 7) as f32) * u); let z = first + d; let today = z == now; let on = m.day.map_or(today, |k| k == z); let act = Act::Day(z);
            // the filled circle is the day in the list; today stays red without it
            if on { p.dot(x + cw / 2.0, y, 0.33 * u, if today { RED } else { WHITE }); } else if self.lit(act) > 0.0 { p.dot(x + cw / 2.0, y, 0.33 * u, WHITE.a(0.16)); }
            self.t(&(d + 1).to_string(), x, y, cw, 0.38, 600, Al::M, if on && !today { BLACK } else if today && !on { RED } else if i % 7 > 4 && !on { GREY } else { WHITE });
            if !on && m.events.iter().any(|e| e.end > z * 86400 && e.start < z * 86400 + 86400) { p.dot(x + cw / 2.0, y + 0.27 * u, 0.04 * u, WHITE.a(0.6)); } self.hit(r(x, y - 0.34 * u, cw, 0.68 * u), act); }
        let k = r(q0.x, q0.y + q0.h - 1.0 * u, q0.w, 1.0 * u); p.squeezed(k, self.m.jelly(k), || { p.rr(k, 0.5 * u, WHITE.a(0.14 + 0.06 * self.lit(Act::NewEvent))); self.t(&format!("+  {}", tr("New event")), k.x, k.cy(), k.w, 0.43, 600, Al::M, WHITE); }); self.hit(k, Act::NewEvent);
    }
    /// the dot of the iPhone, two thirds along: an app uses the camera, the microphone, the screen or your location
    fn privacy(&self, q: R) { if let Some((c, t)) = self.m.private { self.p.dot(q.x + 0.67 * q.w, q.cy(), 0.085 * self.u, c.a(((self.m.now - t) / 0.3).clamp(0.0, 1.0) as f32)); } }
    /// what you copied, the pinned ones first; a press copies it again. Every card is built the same: what it is, and below it the program it came from and when
    fn clips(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u);
        if m.clips.is_empty() { p.stroke_rr(k, 0.6 * u, WHITE.a(0.16), 1.5); self.mark(0xE77F, q.cx(), q.cy() - 0.45 * u, 1.1 * u, 0.9); self.t(tr("What you copy shows here"), q.x, q.cy() + 0.5 * u, q.w, 0.42, 500, Al::M, GREY); return }
        // the filter in the middle, one button at the end
        let names = ["All", "Colors", "Links", "Images", "Code"].map(tr); let cy = k.y + 0.5 * TALL * u; let cw = self.cap_w(0, tr("Clear")); let room = k.w - 2.0 * (cw + 0.2 * u);
        let w = (names.iter().map(|s| self.w(s, TEXT)).sum::<f32>() + 0.8 * u * names.len() as f32).min(room); self.segment(Seg::Clips, q.cx() - w / 2.0, cy, room, &names, None); self.cap(r(k.x + k.w - cw, k.y, cw, TALL * u), Act::ClipClear, 0, tr("Clear"), GREYS);
        let area = r(k.x, k.y + 1.22 * u, k.w, k.h - 1.22 * u); let v = crate::clip::shown(&m.clips, m.x.sort); if v.is_empty() { self.t(tr("Nothing of this kind yet"), area.x, area.cy(), area.w, 0.42, 500, Al::M, GREY); return }
        // the strips at the side show that the cards go on
        let v2 = fan(v.len(), CARDS, m.x.roll.x as f32, area.x, area.w, u); let full = v2.iter().map(|c| c.2).fold(0.0, f32::max);
        p.clip(area, || for (n, x, w, f) in v2 { if w > 1.0 { self.clip_card(v[n], n, r(x, area.y, w, area.h), f, full); } });
    }
    /// `f`: 1 = a full card, 0 = a strip; `full`: the width its words are set in, so they do not wrap anew while it opens
    fn clip_card(&mut self, i: usize, n: usize, k: R, f: f32, full: f32) {
        use crate::clip::*; let (u, m, p) = (self.u, self.m, self.p); let c = &m.clips[i]; let on = self.hover.and_then(clip_of) == Some(i); let (foot, pad, rad) = (0.92 * u * f, 0.24 * u, (0.45 * u).min(k.w / 2.0)); let seen = ((f - 0.6) / 0.4).clamp(0.0, 1.0); let b = r(k.x, k.y, k.w, k.h - foot); let fy = k.y + k.h - foot / 2.0;
        // what you can do with it stands in the last line, and only on the card under the mouse. The buttons come before the card: the first one under the mouse gets the click
        let text = if let What::Text(s) = &c.what { s.as_str() } else { "" }; let link = crate::needs::link(text); let mut acts = vec![]; if on { if !text.is_empty() && (c.pin || pins(&m.clips) < PINS) { acts.push((Act::Pin(i), if c.pin { 0xE841 } else { 0xE718 })); } if let Some(l) = link { if l.len() <= 200 { acts.push((Act::ClipQr(i), 0xED14)); } acts.push((Act::ClipOpen(i), 0xE8A7)); } }
        p.squeezed(k, m.jelly(k), || {
            p.rr(k, rad, WHITE.a(if on { 0.16 } else { 0.11 }));
            // a picture and a colour fill their card at every width; the words come only when there is room for them
            let paint = c.sort() == Sort::Color; let [x, y, z] = color(text).unwrap_or_default(); let hue = C::rgb((x as u32) << 16 | (y as u32) << 8 | z as u32);
            if paint { p.layer(k, rad, 1.0, || p.rr(b, 0.0, hue)); } if let (Sort::Picture, Some(s)) = (c.sort(), &c.small) { p.layer(k, rad, 1.0, || p.image(s, b, 0.0, 1.0)); }
            if f < 0.5 && !paint && c.small.is_none() { if let Some(Some(s)) = m.icons.get(&c.exe) { let d = 0.4 * u; p.image(s, r(k.cx() - d / 2.0, k.cy() - d / 2.0, d, d), 0.0, 1.0 - 2.0 * f); } }
            if seen <= 0.0 { if self.hover == Some(Act::ClipRoll(n)) { p.rr(k, rad, WHITE.a(0.12)); } return; }
            let edge = k; let (k, b) = (r(k.x, k.y, full.max(k.w), k.h), r(b.x, b.y, full.max(k.w), b.h)); let words = || { match (c.sort(), &c.small) {
                (Sort::Color, _) => { let ink = if ink_black(hue) { BLACK } else { WHITE }; p.text(&format!("#{x:02X}{y:02X}{z:02X}"), r(b.x, b.cy() - 0.72 * u, b.w, 0.8 * u), Fam::Text, 0.5 * u, 700, Al::M, ink); p.text(&format!("RGB {x}, {y}, {z}"), r(b.x, b.cy() - 0.02 * u, b.w, 0.6 * u), Fam::Text, 0.38 * u, 500, Al::M, ink); }
                (Sort::Link, _) => { let s = text.trim(); let s = s.split_once("://").map_or(s, |s| s.1); let (host, path) = s.split_once('/').unwrap_or((s, "")); let d = 0.42 * u; p.rr(r(b.cx() - d, b.y + 0.24 * u, 2.0 * d, 2.0 * d), 0.24 * u, BLUE); p.icon(0xE71B, b.cx(), b.y + 0.24 * u + d, 0.42 * u, WHITE); let (x, w) = (b.x + pad, b.w - 2.0 * pad); let y = if path.is_empty() { 0.12 } else { 0.0 } * u; self.t(host.trim_start_matches("www."), x, b.y + 1.38 * u + y, w, 0.4, 600, Al::M, WHITE); if !path.is_empty() { self.t(&format!("/{path}"), x, b.y + 1.76 * u, w, 0.37, 500, Al::M, SOFT); } }
                (Sort::Picture, Some(_)) => {} (Sort::Picture, None) => p.icon(0xE8B9, b.cx(), b.cy(), 0.8 * u, SOFT),
                (Sort::Code, _) => p.code(&block(text), r(b.x + pad, b.y + pad, b.w - 2.0 * pad, b.h - pad), 0.37 * u, C(0.92, 0.92, 0.94, 1.0), [C::rgb(0xFF7AB2), C::rgb(0xFF8170), C::rgb(0xD9C97C), C::rgb(0x9BA5AE)]),
                // a text that is longer than its card fades out; the fade at the top lies above the first line
                (Sort::Text, _) => if let Some(l) = p.g.layout(&lines(text), Fam::Text, 0.38 * u, 500, b.w - 2.0 * pad, true) { let h = b.h - pad; let draw = || p.lay(&l, b.x + pad, b.y + pad, C(0.92, 0.92, 0.94, 1.0)); if layout_h(&l) > h { let f = 0.5 * u; p.faded(r(b.x + pad, b.y + pad - f, b.w - 2.0 * pad, h + f), f, draw) } else { draw() } }
            }
            // the last line: the program, and when. A pin takes the place of the time
            let d = 0.46 * u; let x = k.x + pad; let mut end = k.x + k.w - pad; let known = !c.name.is_empty(); match m.icons.get(&c.exe) { Some(Some(s)) if known => p.image(s, r(x, fy - d / 2.0, d, d), 0.0, 1.0), _ => p.icon(match c.sort() { Sort::Link => 0xE71B, Sort::Picture => 0xE8B9, Sort::Code => 0xE943, Sort::Color => 0xE790, Sort::Text => 0xE8C1 }, x + d / 2.0, fy, 0.36 * u, SOFT) }
            if !acts.is_empty() { end -= acts.len() as f32 * 0.92 * u - pad + 0.1 * u; } else if c.pin { p.icon(0xE841, end - 0.15 * u, fy, 0.32 * u, ORANGE); end -= 0.42 * u; } else if c.at > 0 { let s = ago(m.local() - c.at); let w = self.w(&s, 0.37); self.t(&s, end - w - 2.0, fy, w + 2.0, 0.37, 500, Al::R, SOFT); end -= w + 0.12 * u; }
            let x = x + d + 0.14 * u; if end - x > 0.9 * u { let s = if known { c.name.as_str() } else { tr(match c.sort() { Sort::Link => "Link", Sort::Picture => "Image", Sort::Code => "Code", Sort::Color => "Color", Sort::Text => "Text" }) }; self.t(s, x, fy, end - x, 0.37, 600, Al::L, WHITE); }
            }; if seen < 1.0 { p.layer(edge, rad, seen, words); } else { words(); } let k = edge;
            if on { p.stroke_rr(k.inset(0.03 * u), rad - 0.03 * u, WHITE.a(0.9), 0.05 * u); }
        });
        if f < 0.99 { return self.hit(k, Act::ClipRoll(n)); }
        let mut x = k.x + k.w - 0.5 * u; for (a, ic) in acts { self.button(x, fy, 0.4 * u, a, ic, WHITE.a(0.2), if a == Act::Pin(i) && c.pin { ORANGE } else { WHITE }); x -= 0.92 * u; } self.hit(k, Act::Clip(i));
    }
    /// the shelf: what you dropped here, the newest first. A press chooses a card, two open it, and it can be dragged out
    fn tray(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let zh = lang::zh();
        if m.tray.is_empty() || m.drag { if m.drag { p.dashes(k, 0.6 * u, WHITE.a(0.5), 1.5, -14.0 * (m.now / 0.9).fract() as f32) } else { p.stroke_rr(k, 0.6 * u, WHITE.a(0.16), 1.5) } let s = crate::anim::atf(self.age * 1000.0, &[(120.0, 0.4, crate::anim::E::Lin), (560.0, 1.0, crate::anim::E::Spring)]); self.mark(crate::signs::TRAY, q.cx(), q.cy() - 0.4 * u, 1.1 * u * s, 0.9); self.t(tr("Drop files here"), q.x, q.cy() + 0.55 * u, q.w, 0.42, 500, Al::M, GREY); return }
        // what the buttons work on: the chosen ones, or all of them
        let (n, all) = (m.x.picked.len(), m.tray.len()); let (d, y) = (0.5 * TALL * u, k.y + 0.5 * TALL * u); self.knob(k.x + d, y, d, Act::TrayAll, crate::signs::TICK, (n == all).then_some(BLUE)); let mut x = k.x + 3.0 * d + 0.2 * u;
        if crate::app::quick_share_exe().exists() { self.knob(x, y, d, Act::TrayShare, 0xE72D, None); x += 2.0 * d + 0.2 * u; } self.knob(k.x + k.w - d, y, d, Act::TrayClear, 0xE74D, None); let _ = x;
        let s = match (n, zh) { (0, true) => format!("{all} 个文件"), (0, _) => format!("{all} {}", if all == 1 { "file" } else { "files" }), (_, true) => format!("已选 {n} / {all}"), _ => format!("{n} of {all} selected") }; self.t(&s, k.x, y, k.w, 0.4, 600, Al::M, WHITE);
        let area = r(k.x, k.y + 1.22 * u, k.w, k.h - 1.22 * u); let v = fan(all, FILES, m.x.shelf.x as f32, area.x, area.w, u); let full = v.iter().map(|c| c.2).fold(0.0, f32::max);
        p.clip(area, || for (i, x, w, f) in v { if w > 1.0 { self.file_card(i, r(x, area.y, w, area.h), f, full); } });
    }
    fn file_card(&mut self, i: usize, k: R, f: f32, full: f32) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(file) = m.tray.iter().rev().nth(i) else { return }; let on = m.x.picked.contains(file); let over = matches!(self.hover, Some(Act::TrayItem(n) | Act::TrayOff(n)) if n == i); let rad = (0.45 * u).min(k.w / 2.0); let seen = ((f - 0.6) / 0.4).clamp(0.0, 1.0); let (pic, info) = m.files.get(file).map_or((&None, ""), |x| (&x.0, x.1.as_str()));
        p.squeezed(k, m.jelly(k), || {
            p.rr(k, rad, if on { BLUE } else { BLACK.a(0.4) }); if !on { p.rr(k, rad, WHITE.a(if over { 0.2 } else { 0.12 })); }
            // the picture keeps its own shape
            let room = r(k.x + 0.12 * u, k.y + 0.28 * u, (k.w - 0.24 * u).max(1.0), 1.75 * u); p.layer(k, rad, 1.0, || match pic { Some(b) => { let s = unsafe { b.GetSize() }; let z = (room.h / s.height).min((full - 0.6 * u) / s.width); let (w, h) = (s.width * z, s.height * z); p.image(b, r(room.cx() - w / 2.0, room.cy() - h / 2.0, w, h), 0.1 * u, 1.0); } None => self.mark(if file.is_dir() { 0xE8B7 } else { 0xE8A5 }, room.cx(), room.cy(), 1.3 * u, 0.9) });
            if seen > 0.0 { p.layer(k, rad, seen, || { let w = full - 0.3 * u; let x = k.cx() - w / 2.0; let s = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); self.t(&middle(&s, |s| self.w(s, 0.4) <= w), x, k.y + 2.42 * u, w, 0.4, 600, Al::M, WHITE); let info = if self.w(info, 0.37) > w { info.split(" · ").next().unwrap_or("") } else { info }; self.t(info, x, k.y + 2.86 * u, w, 0.37, 500, Al::M, WHITE.a(0.8)); }); }
        });
        if f < 0.99 { return self.hit(k, Act::TrayRoll(i)); }
        if over { let d = 0.4 * u; let (x, y) = (k.x + k.w - d - 0.12 * u, k.y + d + 0.12 * u); self.button(x, y, d, Act::TrayOff(i), 0xE711, BLACK.a(0.45), WHITE); } self.hit(k, Act::TrayItem(i));
    }
    /// the tab bar `q` with its drop of glass. On a page of Tools the sign of Tools becomes an arrow: the same place leads back
    pub fn tab_bar(&mut self, q: R, has: [bool; 6], v: [f32; 6], k: &crate::drop::Knob, a: f32, cur: View) {
        let u = self.u; let at = |i: f32| q.cx() + TAB * (place(&v, i) - v[5] / 2.0) * u; let l = k.lift.x as f32; let icons = [0xEA8A, if cur.deep() { 0xE76B } else { crate::signs::SQUARES }, 0xE7F6, 0xE83F, 0xE77F, 0xE8B7]; let open = (v[3] - v[2]).clamp(0.0, 1.0); let seen = |i: usize| match i { 2 => open, 3 => has[3] as u8 as f32, _ => 1.0 };
        let (t, old) = turned(Act::Tab(View::Grid), &Face { sign: icons[1], word: String::new(), size: 0.0, fg: WHITE, sub: None }, BLACK, self.m.now, q); let old = old.map(|o| o.0.sign); let hop = hop(t); let dark = if self.m.behind.is_some() { ((self.m.clear - 0.8) / 0.15).clamp(0.0, 1.0) } else { 0.0 }; self.p.rr(q, q.h / 2.0, WHITE.a((0.03 + 0.08 * dark) * a)); self.p.rim(q, q.h / 2.0, 0.22 * a);
        // the earbuds and the batteries share one pill
        if open > 0.0 { let (x, h) = (at(2.0) - 0.5 * u, 0.385 * u); self.p.rr(r(x, q.cy() - h, at(3.0) + 0.5 * u - x, 2.0 * h), h, WHITE.a(0.12 * open * a)); }
        let spot = k.shape(at(k.pos.x as f32), q.cy(), 0.5 * u, 0.385 * u, 1.05);
        self.p.layer(q.inset(-0.8 * u), 0.0, a, || crate::drop::draw(self.p, spot, l, BLACK.a(0.44), 1.0, |p, part| if part != crate::drop::Part::Back { for (i, ic) in icons.into_iter().enumerate().filter(|x| seen(x.0) > 0.02) {
            // what lies inside the lifted drop is a little larger, as under a lens
            let (x, c, z) = (at(i as f32), if part == crate::drop::Part::In { C::rgb(0x4DA6FF) } else { WHITE.a(0.9) }, 0.56 * u * if part == crate::drop::Part::In { 1.0 + 0.16 * l.clamp(0.0, 1.0) } else { 1.0 });
            match old.filter(|_| i == 1 && t < 1.0) { Some(o) => p.scaled(1.0 + 0.24 * hop, x, q.cy(), || swap(p, t, u, |p, new, a| p.sign(if new { ic } else { o }, x, q.cy(), z, c.a(a)))), None => p.sign(ic, x, q.cy(), z, c.a(c.3 * seen(i))) }
        } }));
        for (i, v) in TABS.into_iter().enumerate().filter(|x| has[x.0]) { self.hit(r(at(i as f32) - 0.52 * u, q.y, 1.04 * u, q.h), Act::Tab(v)); }
    }
}
/// the battery page is there when anything has a battery. Buds joins it while the mode of the earbuds is known
pub const TABS: [View; 6] = [View::Home, View::Grid, View::Buds, View::Power, View::Clips, View::Tray];
/// where the tabs stand, one tab wide each. `power`: the battery page is there; `open`: how far the sign of the earbuds has come out beside it. What is not there takes no room
pub fn places(power: bool, open: f32) -> [f32; 6] { let b = power as u8 as f32; let o = b * open.max(0.0); [0.0, 1.0, 1.0 + b, 1.0 + b + o, 2.0 + b + o, 3.0 + b + o] }
/// the place of a drop that is between two tabs
pub fn place(v: &[f32; 6], i: f32) -> f32 { let n = (i.max(0.0) as usize).min(4); v[n] + (v[n + 1] - v[n]) * (i - n as f32) }
/// the other way round: which tab lies at the place `x`
pub fn tab_under(v: &[f32; 6], x: f32) -> f32 { let x = x.clamp(0.0, v[5]); (0..5).find(|n| x <= v[n + 1] && v[n + 1] > v[*n]).map_or(5.0, |n| n as f32 + (x - v[n]) / (v[n + 1] - v[n])) }
#[test] fn tabs_have_their_places() { for v in [places(false, 0.0), places(true, 0.0), places(true, 0.4), places(true, 1.0)] { for i in 0..=50 { let x = v[5] * i as f32 / 50.0; assert!((place(&v, tab_under(&v, x)) - x).abs() < 1e-4); } } assert_eq!(places(false, 1.0)[5], 3.0); assert_eq!(places(true, 1.0), [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]); }
/// the tab a page belongs to
pub fn tab_of(v: View) -> usize { match v { View::Tray => 5, View::Clips => 4, View::Power => 3, View::Grid | View::TimerX | View::TimerSet | View::Remind | View::Calendar | View::Prompt | View::Wipe | View::Trans | View::Notes | View::Breathe | View::Ocr | View::Stats | View::Remove => 1, View::Buds => 2, _ => 0 } }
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
