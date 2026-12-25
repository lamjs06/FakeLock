//! The tools of the island and the widgets of its Home page: what they know and how they look. What talks to Windows is in work.rs.
use crate::{drop::Knob, gfx::*, lang::tr, model::*, spring::Spring, views::*};
use serde_json::{json, Value};
use std::path::PathBuf;
const RED2: C = C::rgb(0xFF453A); const AMBER: C = C::rgb(0xFF9F0A); const GREEN: C = C::rgb(0x30D158); const BLUE: C = C::rgb(0x0A84FF); const GREY: C = C::rgb(0x98989D); const INK: C = C(0.92, 0.92, 0.94, 1.0);

// ---- a text field: enough for notes, a reply and a word to translate ----
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Edit { pub s: String, /// the caret, in bytes
    pub at: usize }
impl Edit {
    pub fn set(&mut self, s: &str) { self.s = s.replace("\r\n", "\n"); self.at = self.s.len(); }
    pub fn put(&mut self, t: &str, most: usize) { let room = most.saturating_sub(self.s.chars().count()); let t: String = t.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).take(room).collect(); self.s.insert_str(self.at, &t); self.at += t.len(); }
    fn left(&self) -> usize { self.s[..self.at].char_indices().last().map_or(0, |c| c.0) }
    fn right(&self) -> usize { self.s[self.at..].chars().next().map_or(self.at, |c| self.at + c.len_utf8()) }
    pub fn back(&mut self) { let a = self.left(); self.s.replace_range(a..self.at, ""); self.at = a; }
    /// Ctrl + Backspace
    pub fn back_word(&mut self) { let t = self.s[..self.at].trim_end(); let a = t.rfind(|c: char| c.is_whitespace()).map_or(0, |i| i + t[i..].chars().next().map_or(1, |c| c.len_utf8())); self.s.replace_range(a..self.at, ""); self.at = a; }
    pub fn del(&mut self) { let b = self.right(); self.s.replace_range(self.at..b, ""); }
    /// left, right, start and end of the line; the caret stays on a whole letter
    pub fn go(&mut self, vk: u16) -> bool { match vk { 0x25 => self.at = self.left(), 0x27 => self.at = self.right(), 0x24 => self.at = self.s[..self.at].rfind('\n').map_or(0, |i| i + 1), 0x23 => self.at = self.s[self.at..].find('\n').map_or(self.s.len(), |i| self.at + i), 0x2E => self.del(), _ => return false } true }
    fn utf16(&self) -> u32 { self.s[..self.at].encode_utf16().count() as u32 }
    pub fn from_utf16(&mut self, n: u32) { let mut k = 0; self.at = self.s.char_indices().find(|(_, c)| { let hit = k >= n; k += c.len_utf16() as u32; hit }).map_or(self.s.len(), |c| c.0); }
}

// ---- Home ----
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum W { Player, Calendar, Timer, Notes, Stats, Breather, Files, Tools }
pub const WIDGETS: [(W, &str); 8] = [(W::Player, "player"), (W::Calendar, "calendar"), (W::Timer, "timer"), (W::Notes, "notes"), (W::Stats, "stats"), (W::Breather, "breather"), (W::Files, "files"), (W::Tools, "tools")];
impl W { pub fn wide(self) -> f32 { match self { W::Player => 9.4, W::Calendar => 6.8, W::Notes => 6.8, W::Stats => 6.6, W::Timer => 6.4, W::Breather => 6.6, W::Files => 6.4, W::Tools => 5.0 } } }
/// a widget and how wide it is made: 0.85, 1 or 1.25 of its own width
pub type Set = (W, f32);
pub fn wide(w: &Set) -> f32 { w.0.wide() * w.1 }
/// the row of widgets from style.json ("stats" or "stats:1.25"); without one it is the old page: the player, and the day if there is a calendar
pub fn home(style: &Value, cal: bool, room: f32) -> Vec<Set> {
    let mut v = match style["home"].as_array() { Some(a) => { let mut v: Vec<Set> = vec![]; for k in a.iter().filter_map(|k| k.as_str()) { let (n, z) = k.split_once(':').unwrap_or((k, "1")); if let Some(w) = WIDGETS.iter().find(|w| w.1 == n) { if !v.iter().any(|x| x.0 == w.0) { v.push((w.0, z.parse::<f32>().ok().filter(|z| z.is_finite()).unwrap_or(1.0).clamp(0.85, 1.25))); } } } v.truncate(4); v } None if cal => vec![(W::Player, 1.0), (W::Calendar, 1.0)], None => vec![(W::Player, 1.0)] };
    while v.len() > 1 && v.iter().map(wide).sum::<f32>() > room { v.pop(); } v
}
pub fn home_size(v: &[Set]) -> (f32, f32) { if v.is_empty() { (7.4, 2.9) } else { (v.iter().map(wide).sum::<f32>().max(5.4), 4.95) } }

// ---- a notification ----
#[derive(Clone, Default)]
pub struct Msg { pub app: String, pub title: String, pub text: String, /// how to answer it
    pub back: crate::work::Back, pub icon: Option<Bmp>, pub face: Option<Bmp>, pub at: f64 }

// ---- numbers of this PC ----
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K { Cpu, Ram, Gpu, Disk, Net, Battery }
pub const KINDS: [K; 6] = [K::Cpu, K::Ram, K::Gpu, K::Disk, K::Net, K::Battery];
impl K { fn face(self) -> (&'static str, u32, C) { match self { K::Cpu => ("CPU", 0xE950, C::rgb(0xA7A5FF)), K::Ram => ("RAM", 0xE964, C::rgb(0x7DF0CE)), K::Gpu => ("GPU", 0xE7F4, C::rgb(0xFF9ECF)), K::Disk => ("Disk", 0xEDA2, C::rgb(0xFFC86B)), K::Net => ("Network", 0xE774, C::rgb(0x7CC8FF)), K::Battery => ("Battery", 0xE83F, C::rgb(0x8BE28B)) } } }
#[derive(Clone, Default, Debug)]
pub struct Stat { pub now: f32, pub used: f64, pub total: f64, pub up: f64, pub down: f64, pub past: Vec<f32> }
pub const PAST: usize = 28;
impl Stat { pub fn push(&mut self, v: f32) { self.now = v; self.past.push(v); if self.past.len() > PAST { self.past.remove(0); } } fn peak(&self) -> f32 { self.past.iter().copied().fold(0.0, f32::max) } fn avg(&self) -> f32 { self.past.iter().sum::<f32>() / self.past.len().max(1) as f32 } }

// ---- eyes, stretch, water ----
/// name, what to do, sign, colour, how many a day, seconds between two
pub const CARE: [(&str, &str, u32, C, u32, f64); 3] = [("Eyes", "Look 6 m away for 20 seconds", EYE, C::rgb(0x64D2FF), 8, 1200.0), ("Stretch", "Stand up and move for a minute", 0xE805, C::rgb(0xBF5AF2), 6, 3000.0), ("Water", "Drink a glass of water", 0xEB42, C::rgb(0x0A84FF), 8, 3600.0)];
/// the break as a title, and what one of them is called when they are counted
const BREAKS: [(&str, &str); 3] = [("Eye rest", "looks"), ("Stretch", "stretches"), ("Water", "glasses")];
#[derive(Clone, Default, Debug)]
pub struct Care { pub on: [bool; 3], pub done: [u32; 3], pub day: i64, /// when the last break of each kind was
    pub last: [f64; 3], pub asked: Option<usize>, /// all of them wait; the one the page shows, if it is not the next one
    pub hold: bool, pub look: Option<usize>, /// the days before, for the week and the streak
    pub past: Vec<(i64, [u32; 3])> }
impl Care {
    pub fn today(&mut self, day: i64) { if self.day != day { if self.day > 0 && self.done != [0; 3] { self.past.push((self.day, self.done)); let n = self.past.len().saturating_sub(366); self.past.drain(..n); } self.day = day; self.done = [0; 3]; } }
    pub fn of(&self, day: i64) -> [u32; 3] { if day == self.day { self.done } else { self.past.iter().find(|p| p.0 == day).map_or([0; 3], |p| p.1) } }
    /// days in a row with a break. Today counts as soon as it has one, and breaks nothing before that
    pub fn streak(&self) -> u32 { let any = |d: i64| self.of(d) != [0; 3]; let mut d = if any(self.day) { self.day } else { self.day - 1 }; let mut n = 0; while any(d) { n += 1; d -= 1; } n }
    /// the one that comes next, and in how many seconds
    pub fn next(&self, now: f64) -> Option<(usize, f64)> { (0..3).filter(|i| self.on[*i]).map(|i| (i, (self.last[i] + CARE[i].5 - now).max(0.0))).min_by(|a, b| a.1.total_cmp(&b.1)) }
    pub fn shown(&self, now: f64) -> usize { self.look.or(self.next(now).map(|n| n.0)).unwrap_or(0) }
    /// the one that is due; `rest`: you were away, that counts as a break for the eyes and the back
    pub fn due(&mut self, now: f64, rest: bool, busy: bool) -> Option<usize> { if rest { self.last[0] = now; self.last[1] = now; } if self.hold { return None; } let i = (0..3).find(|i| self.on[*i] && now - self.last[*i] > CARE[*i].5)?; if busy { return None; } self.last[i] = now; self.asked = Some(i); Some(i) }
}

pub const LANGS: [(&str, &str); 24] = [("en", "English"), ("zh-CN", "简体中文"), ("ms", "Melayu"), ("de", "Deutsch"), ("zh-TW", "繁體中文"), ("ja", "日本語"), ("ko", "한국어"), ("id", "Indonesia"), ("th", "ไทย"), ("vi", "Tiếng Việt"), ("ta", "தமிழ்"), ("hi", "हिन्दी"), ("ar", "العربية"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano"), ("pt", "Português"), ("nl", "Nederlands"), ("pl", "Polski"), ("ru", "Русский"), ("uk", "Українська"), ("tr", "Türkçe"), ("sv", "Svenska"), ("tl", "Filipino")];
pub fn lang_name(c: &str) -> &str { LANGS.iter().find(|l| l.0 == c).or_else(|| LANGS.iter().find(|l| l.0.split('-').next() == c.split('-').next())).map_or(c, |l| l.1) }
#[derive(Clone, Default)]
pub struct Trans { pub from: Edit, pub to: String, pub out: String, /// the language it was in
    pub src: String, pub busy: bool, pub bad: bool, pub pick: bool, /// what was selected in another program
    pub got: Option<Got>, pub n: u32, /// a copy that belongs to us, until then
    pub grab: f64 }
/// how many letters are translated at once
pub const LONG: usize = 4500;
/// a selection: where it was, the text as it goes into the field, the spaces around it, and whether it was longer than that
#[derive(Clone, Default)]
pub struct Got { pub spot: crate::work::Spot, pub text: String, pub edge: (String, String), pub cut: bool }
impl Got { pub fn new(spot: crate::work::Spot, s: &str) -> Got { let s = s.replace("\r\n", "\n"); let t = s.trim(); let a = s.len() - s.trim_start().len(); Got { spot, text: t.chars().take(LONG).collect(), edge: (s[..a].into(), s[a + t.len()..].into()), cut: t.chars().count() > LONG } } }
impl Trans { /// Replace is only right for all of the selection, as it was
    pub fn whole(&self) -> Option<&Got> { self.got.as_ref().filter(|g| !g.cut && g.text == self.from.s) } fn cut(&self) -> bool { self.got.as_ref().map_or(false, |g| g.cut && g.text == self.from.s) } }
#[derive(Clone, Default)]
pub struct Prompt { pub text: String, pub wpm: u32, /// seconds read, and since when it runs
    pub pos: f64, pub run: Option<f64>, /// its buttons are the ones that set it up
    pub set: bool }
impl Prompt {
    pub fn words(&self) -> usize { self.text.chars().filter(|c| *c as u32 > 0x2E80).count() + self.text.split_whitespace().filter(|w| w.chars().any(|c| (c as u32) < 0x2E80)).count() }
    pub fn all(&self) -> f64 { self.words() as f64 * 60.0 / self.wpm.max(1) as f64 }
    pub fn at(&self, now: f64) -> f64 { (self.pos + self.run.map_or(0.0, |t| now - t)).clamp(0.0, self.all()) }
    pub fn play(&mut self, now: f64) { if self.run.is_some() { self.pos = self.at(now); self.run = None; } else if !self.text.is_empty() { if self.at(now) >= self.all() { self.pos = 0.0; } self.run = Some(now); } }
    /// another speed: it stays at the same word
    pub fn speed(&mut self, d: i32, now: f64) { let k = self.at(now) / self.all().max(0.01); self.wpm = (self.wpm as i32 + d).clamp(60, 300) as u32; self.pos = k * self.all(); if self.run.is_some() { self.run = Some(now); } }
    pub fn seek(&mut self, d: f64, now: f64) { self.pos = (self.at(now) + d).clamp(0.0, self.all()); if self.run.is_some() { self.run = Some(now); } }
}
#[derive(Clone, Default)]
pub struct Wipe { pub keys: bool, pub mouse: bool, pub black: bool, pub secs: u32, /// runs until then
    pub end: Option<f64> }
/// how large the pages are without a choice in Settings, as a part of the pill's own scale
pub const PAGE: f32 = 1.05;
pub struct Tools { /// how large pages are, 1 = as the pill; the pictures of the tools
    pub zoom: f32, pub icons: std::collections::HashMap<&'static str, Bmp>, pub home: Vec<Set>, /// the calendar has a picture of your own
    pub own_cal: bool, /// what the settings turned off
    pub off: Vec<&'static str>, pub msg: Option<Msg>, pub draft: Edit, pub sent: Option<(f64, bool)>, pub notes: Edit, /// notes.dat cannot be read or written now
    pub shut: bool, pub scroll: f32, pub stats: [Stat; 6], pub show: [K; 2], pub care: Care, pub tr: Trans, pub prompt: Prompt, pub wipe: Wipe, pub ocr: String, /// it is shown and copied as Markdown
    pub md: bool, /// the drops of the sets of choices, and the one the mouse holds
    pub segs: [Knob; 5], /// what the clipboard page lets through (0 = everything), and how many cards it has moved on
    pub sort: usize, pub roll: Spring, /// the files you chose on the shelf, how far it has moved on, and the last click there
    pub picked: Vec<PathBuf>, pub shelf: Spring, pub tap: Option<(usize, f64)>, /// since when the file hangs over this place, and over which one before
    pub zone_at: f64, pub zone_was: Option<usize>, pub held: Option<Seg>, /// a picture for the text reader is on its way, until then
    pub remove: crate::remove::Remove, pub ocr_wait: f64, pub ocr_n: u32, pub reading: bool, /// minutes of Focus and of Break, and which is on
    pub len: [i32; 2], pub rest: bool, /// the drop zone under the file
    pub zone: Option<usize>, /// what Quick Share got last, and its picture
    pub file: Option<PathBuf>, pub thumb: Option<Bmp>, /// the keyboard is here
    pub typing: bool }
impl Default for Tools { fn default() -> Self { Tools { own_cal: false, zoom: 1.0, md: false, segs: Default::default(), sort: 0, roll: Spring::at(0.0), picked: vec![], shelf: Spring::at(0.0), tap: None, zone_at: -9.0, zone_was: None, held: None, icons: Default::default(), home: vec![(W::Player, 1.0)], off: vec![], msg: None, draft: Edit::default(), sent: None, notes: Edit::default(), shut: false, scroll: 0.0, stats: Default::default(), show: [K::Cpu, K::Ram], care: Care::default(), tr: Trans { to: "en".into(), ..Default::default() }, prompt: Prompt { wpm: 140, ..Default::default() }, wipe: Wipe { keys: true, mouse: false, black: false, secs: 30, end: None }, ocr: String::new(), remove: Default::default(), ocr_wait: 0.0, ocr_n: 0, reading: false, len: [25, 5], rest: false, zone: None, file: None, thumb: None, typing: false } } }
impl Tools {
    pub fn has(&self, k: &str) -> bool { !self.off.contains(&k) }
    pub fn save(&self) -> Value { json!({ "wpm": self.prompt.wpm, "to": self.tr.to, "len": self.len, "md": self.md, "care": self.care.on, "hold": self.care.hold, "past": self.care.past.iter().map(|(d, n)| [*d, n[0] as i64, n[1] as i64, n[2] as i64]).collect::<Vec<_>>(), "done": self.care.done, "day": self.care.day, "show": self.show.iter().map(|k| KINDS.iter().position(|x| x == k)).collect::<Vec<_>>() }) }
    pub fn load(&mut self, j: &Value) {
        if let Some(n) = j["wpm"].as_u64() { self.prompt.wpm = (n as u32).clamp(60, 300); } if let Some(s) = j["script"].as_str() { self.prompt.text = s.into(); } if let Some(s) = j["to"].as_str().filter(|s| LANGS.iter().any(|l| l.0 == *s)) { self.tr.to = s.into(); }
        for i in 0..2 { if let Some(n) = j["len"][i].as_i64() { self.len[i] = (n as i32).clamp(1, 180); } if let Some(k) = j["show"][i].as_u64().and_then(|n| KINDS.get(n as usize)) { self.show[i] = *k; } } if self.show[0] == self.show[1] { self.show = [K::Cpu, K::Ram]; }
        for i in 0..3 { if let Some(b) = j["care"][i].as_bool() { self.care.on[i] = b; } if let Some(n) = j["done"][i].as_u64() { self.care.done[i] = n as u32; } } self.care.day = j["day"].as_i64().unwrap_or(0); self.care.hold = j["hold"].as_bool().unwrap_or(false); self.md = j["md"].as_bool().unwrap_or(false);
        if let Some(a) = j["past"].as_array() { self.care.past = a.iter().filter_map(|p| Some((p[0].as_i64()?, [p[1].as_u64()? as u32, p[2].as_u64()? as u32, p[3].as_u64()? as u32]))).collect(); }
    }
    /// the chosen one of a set
    pub fn at(&self, s: Seg) -> usize { match s { Seg::Text => self.md as usize, Seg::Focus => self.rest as usize, Seg::Secs => SECS.iter().position(|n| *n == self.wipe.secs).unwrap_or(1), Seg::Lang => LANGS.iter().position(|l| l.0 == self.tr.to).map_or(0, |i| i.min(4)), Seg::Clips => self.sort } }
    /// moves the drops: on a page you see they slide, on the others they already stand where they belong. True while one moves
    pub fn step(&mut self, dt: f64, v: View) -> bool {
        let mut on = false;
        if v == View::Clips { on |= self.roll.step(dt); } if v == View::Tray { on |= self.shelf.step(dt); }
        for s in [Seg::Text, Seg::Focus, Seg::Secs, Seg::Lang, Seg::Clips] {
            let seen = match s { Seg::Text => v == View::Ocr, Seg::Focus => matches!(v, View::Home | View::TimerSet), Seg::Secs => v == View::Wipe, Seg::Lang => v == View::Trans, Seg::Clips => v == View::Clips }; let n = self.at(s) as f64;
            if !seen { if self.held == Some(s) { self.held = None; } self.segs[s as usize] = Knob::at(n); continue; } let k = &mut self.segs[s as usize]; if self.held != Some(s) { k.go(n); } on |= k.step(dt);
        } on
    }
    /// what Text Capture shows and copies
    pub fn read(&self) -> String { if self.md { markdown(&self.ocr) } else { self.ocr.clone() } }
    /// a click on a card: the next number that the other card does not show
    pub fn swap(&mut self, i: usize) { let mut n = KINDS.iter().position(|k| *k == self.show[i]).unwrap_or(0); loop { n = (n + 1) % 6; if KINDS[n] != self.show[1 - i] { break; } } self.show[i] = KINDS[n]; }
}
pub const SECS: [u32; 3] = [15, 30, 60];
/// text from a picture as Markdown: the first line is the title, a short line before a list is a heading, and the dots become dashes
pub fn markdown(s: &str) -> String {
    let dot = |l: &str| l.trim_start().strip_prefix(['•', '·', '▪', '◦', '●', '∙', '*', '-', '–']).map(|r| r.trim_start().to_string()).filter(|r| !r.is_empty()); let l: Vec<&str> = s.lines().collect(); let first = l.iter().position(|x| !x.trim().is_empty());
    let short = |x: &str| x.trim().chars().count() <= 40 && !x.trim().ends_with(['.', ',', ';', '。', '，']);
    l.iter().enumerate().map(|(i, x)| if let Some(r) = dot(x) { format!("- {r}") } else if x.trim().is_empty() || x.starts_with('#') || !short(x) { x.to_string() } else if Some(i) == first && l.len() > i + 1 { format!("# {x}") } else if l.get(i + 1).map_or(false, |n| dot(n).is_some()) { format!("## {x}") } else { x.to_string() }).collect::<Vec<_>>().join("\n")
}
fn gb(b: f64) -> String { let g = b / 1073741824.0; if g >= 100.0 { format!("{g:.0} GB") } else { format!("{g:.1} GB") } }
fn speed(b: f64) -> String { if b >= 1048576.0 { format!("{:.1} MB/s", b / 1048576.0) } else { format!("{:.0} KB/s", b / 1024.0) } }

/// a picture of every widget in its three widths, for the window where you arrange them
pub fn pictures(g: &Gfx, m: &Model, dir: &std::path::Path) -> windows::core::Result<()> { let _ = std::fs::create_dir_all(dir); for (w, n) in WIDGETS { for z in [85, 100, 125] { snap(g, (w.wide() * z as f32 / 100.0 * 60.0, 4.95 * 60.0), &dir.join(format!("{n}-{z}.png")), 60.0, m, |ui, q| ui.widget(w, q))?; } } Ok(()) }
/// draws a page on black
pub fn snap(g: &Gfx, (w, h): (f32, f32), file: &std::path::Path, u: f32, m: &Model, draw: impl FnOnce(&mut Ui, R)) -> windows::core::Result<()> {
    let c = g.ctx()?; let t = g.target(&c, w as u32, h as u32)?; unsafe { c.SetTarget(&t); c.BeginDraw(); c.Clear(None); let p = Pen::new(g, &c); draw(&mut Ui { page: None, p: &p, m, u, hits: &mut vec![], hover: None, note: None, age: 9999.0 }, r(0.0, 0.0, w, h)); c.EndDraw(None, None)?; } g.save(&c, &t, file, false)
}
/// our own drawings (icons/make.py), made as large as they are shown. A picture of the same name in the folder "icons" beside the app takes their place
pub fn icons(g: &Gfx, c: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext, u: f32) -> std::collections::HashMap<&'static str, Bmp> {
    let px = (ICON * u).round().max(16.0) as u32; macro_rules! all { ($($n:literal)*) => { [$(($n, &include_bytes!(concat!("../icons/", $n, ".png"))[..])),*] } }
    all!("focus" "calendar" "notes" "translate" "teleprompter" "ocr" "keywipe" "stats" "breather" "reminder" "player" "files" "share" "tools" "uninstall" "folder" "clipboard" "m-focus" "m-calendar" "m-notes" "m-translate" "m-teleprompter" "m-ocr" "m-keywipe" "m-stats" "m-breather" "m-reminder" "m-awake" "m-record" "m-lock" "m-edit" "m-tray" "m-arrow" "m-share1" "m-share2" "m-share3" "m-share" "m-bin1" "m-bin2" "m-bin" "m-check" "m-clipboard" "m-doc" "m-folder").into_iter().filter_map(|(n, b)| { let own = std::fs::read(crate::util::data_dir().join("icons").join(format!("{n}.png"))).ok().and_then(|b| g.decode(c, &b, Some((px, px))).ok()); Some((n, match own { Some(b) => b, None => g.decode(c, b, Some((px, px))).ok()? })) }).collect()
}
/// a tool on the widgets page, in the units of a page
const ICON: f32 = 1.62;
/// the tiles of the widgets page: action, name, picture, runs now
pub fn tiles(m: &Model) -> Vec<(Act, String, &'static str, bool)> {
    let v = [(Act::Tab(View::TimerSet), "Focus", "focus", "", m.timing()), (Act::Tab(View::Calendar), "Calendar", "calendar", "", false), (Act::Tab(View::Notes), "Notes", "notes", "notes", false), (Act::Tab(View::Trans), "Translate", "translate", "translate", false), (Act::Tab(View::Prompt), "Teleprompter", "teleprompter", "teleprompter", m.x.prompt.run.is_some()),
        (Act::Scan, "Text Capture", "ocr", "ocr", false), (Act::Tab(View::Wipe), "KeyWipe", "keywipe", "keywipe", false), (Act::Tab(View::Stats), "System Stats", "stats", "stats", false), (Act::Tab(View::Breathe), "Breather", "breather", "breather", false), (Act::Tab(View::Remind), "Reminder", "reminder", "reminders", false)];
    v.into_iter().filter(|t| m.x.has(t.3)).map(|(a, n, i, _, on)| (a, if a == Act::Tab(View::TimerSet) { m.timer_left().map_or(tr(n).into(), |s| mmss(s.ceil())) } else { tr(n).into() }, i, on)).collect()
}
pub fn size(v: View, m: &Model) -> Option<(f32, f32, f32)> {
    let grow = |s: &str, w: f32, k: f32| -> f32 { s.split('\n').map(|l| (em(l, k) / w).ceil().max(1.0)).sum() };
    Some(match v {
        View::Home => { let (w, h) = home_size(&m.x.home); (w, h, 1.2) }
        View::Grid => { let n = tiles(m).len(); (1.0 + 2.56 * n.min(5).max(3) as f32, 2.08 + 2.52 * n.div_ceil(5).max(1) as f32, 1.2) }
        View::Msg => { let Some(k) = &m.x.msg else { return Some((10.4, 1.95, 0.97)) }; let rows = grow(&k.text, 7.0, 0.4).clamp(1.0, 4.0); (10.4, 1.95 + 0.52 * (rows - 1.0) + if k.back.reply.is_some() { 1.15 } else { 0.0 }, 1.0) }
        View::Drop => (2.0 * EDGE - 0.2 + 3.1 * zones(m).len() as f32, 4.0, 1.15), View::Remove => (12.4, 4.2, 1.2),
        View::Prompt => (11.4, 5.4, 1.2), View::Wipe => (9.4, 4.6, 1.2), View::Trans => (10.4, 5.4, 1.2), View::Notes => (9.4, 5.4, 1.2), View::Breathe => (10.4, 5.35, 1.2), View::Ocr => (9.4, 5.6, 1.2), View::Stats => (12.4, 5.1, 1.2), View::ProgDone if m.x.file.is_some() && m.progs.iter().any(|p| p.done && p.id == "qs") => (9.4, 1.95, 0.97), _ => return None })
}
/// drawn again all the time
pub fn alive(v: View, m: &Model) -> bool { match v { View::Prompt => m.x.prompt.run.is_some(), View::Wipe => m.x.wipe.end.is_some(), View::Trans => m.x.tr.busy, View::Ocr => m.x.reading, View::Msg => m.x.sent.is_some(), View::Remove => m.x.remove.busy(), _ => false } }
/// the places for a dragged file: which one, its name, its picture
pub fn zones(m: &Model) -> Vec<(usize, &'static str, &'static str)> { let mut v = vec![(0, "Shelf", "tray")]; if crate::app::quick_share_exe().exists() { v.push((1, "Quick Share", "share")); } if m.x.has("uninstall") { v.push((2, "Uninstall", "uninstall")); } v }

impl Ui<'_, '_> {
    pub(crate) fn chip(&mut self, x: f32, cy: f32, s: &str, a: Act, on: Option<C>) -> f32 { let w = self.cap_w(0, s); self.cap(r(x, cy - 0.4 * self.u, w, 0.8 * self.u), a, 0, s, on.map_or(GREYS, tinted)); w }
    /// text over many lines in `q`, from `up` further down; with the caret when the keyboard is here
    fn field(&mut self, e: &Edit, q: R, k: f32, hint: &str, caret: Option<C>, up: f32, act: Act) {
        let (u, p) = (self.u, self.p); let px = k * u; if e.s.is_empty() { p.para(hint, q, Fam::Text, px, 400, Al::L, GREY); }
        if let Some(l) = p.g.layout(&e.s, Fam::Text, px, 400, q.w, true) { let mut c = (0.0, 0.0, px * 1.2); unsafe { let mut h = Default::default(); let _ = l.HitTestTextPosition(e.utf16(), false, &mut c.0, &mut c.1, &mut h); let h: windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS = h; if h.height > 0.0 { c.2 = h.height; } }
            // the line you write stays in sight
            let off = if caret.is_some() { (c.1 + c.2 - q.h).max(0.0) } else { (up * u).min((layout_h(&l) - q.h).max(0.0)) };
            p.clip(r(q.x - 2.0, q.y, q.w + 4.0, q.h), || { p.lay(&l, q.x, q.y - off, INK); if let Some(k) = caret { if (self.m.now * 1.0).fract() < 0.6 || self.m.x.typing { p.rr(r(q.x + c.0, q.y - off + c.1 + 0.08 * c.2, 0.05 * u, c.2 * 0.84), 0.02 * u, k); } } }); }
        self.hit(q, act);
    }
    pub(crate) fn tool(&mut self, v: View, q: R) { match v { View::Msg => self.msg_page(q), View::Drop => self.drop_page(q), View::Prompt => self.prompt_page(q), View::Wipe => self.wipe_page(q), View::Trans => self.trans_page(q), View::Notes => self.notes_page(q), View::Breathe => self.care_page(q), View::Ocr => self.ocr_page(q), View::Remove => self.remove_page(q), View::Stats => { let e = EDGE * self.u; let w = (q.w - 2.0 * e - 0.3 * self.u) / 2.0; for i in 0..2 { self.stat(i, r(q.x + e + i as f32 * (w + 0.3 * self.u), q.y + e, w, q.h - 2.0 * e)); } } _ => {} } }
    pub(crate) fn home_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u;
        if m.x.home.is_empty() { p.icon(0xE710, q.cx(), q.y + 1.0 * u, 0.6 * u, INK); self.t(tr("Add widgets"), q.x, q.y + 1.95 * u, q.w, 0.42, 600, Al::M, INK); return self.hit(q, Act::EditHome); }
        let mut x = q.x + (q.w - m.x.home.iter().map(wide).sum::<f32>() * u) / 2.0;
        for (i, w) in m.x.home.iter().enumerate() { let k = r(x, q.y, wide(w) * u, q.h); if i > 0 { p.rr(r(x, q.y + e, 0.035 * u, q.h - 2.0 * e), 0.0, WHITE.a(0.14)); } self.widget(w.0, k); x += k.w; }
    }
    pub(crate) fn widget(&mut self, w: W, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u);
        match w {
            W::Player => self.player(q), W::Calendar => self.day(k, 3),
            W::Timer => { let on = m.timing() || m.timer_done.is_some(); let n = m.x.len[m.x.rest as usize]; self.segment(Seg::Focus, k.x, k.y + 0.4 * u, k.w, &[tr("Focus"), tr("Break")], Some(AMBER)); let s = m.timer_left().map_or(mmss(n as f64 * 60.0), |s| mmss(s.ceil())); self.t(&s, k.x, k.y + 1.78 * u, k.w, 1.3, 500, Al::L, AMBER); let (y, d) = (k.y + k.h - 0.48 * u, 0.48 * u);
                if on { self.button(k.x + d, y, d, Act::TimerPause, if m.timer_paused.is_some() { 0xF5B0 } else { 0xF8AE }, AMBER.a(0.36), AMBER); self.button(k.x + 3.4 * d, y, d, Act::TimerStop, 0xE711, WHITE.a(0.2), WHITE); } else { self.button(k.x + d, y, d, Act::TimerSet(n as u32 * 60), 0xF5B0, AMBER.a(0.36), AMBER); self.button(k.x + 3.4 * d, y, d, Act::Tab(View::TimerSet), 0xE70F, GREYS.0, WHITE); } }
            W::Notes => { self.t(tr("Notes"), k.x, k.y + 0.3 * u, k.w, 0.42, 600, Al::L, C::rgb(0xFFD60A)); let f = r(k.x, k.y + 0.8 * u, k.w, k.h - 0.8 * u); self.field(&m.x.notes.clone(), f, 0.4, tr("Write something down"), None, 0.0, Act::Tab(View::Notes)); }
            W::Stats => { let w = (k.w - 0.25 * u) / 2.0; for i in 0..2 { self.stat_small(i, r(k.x + i as f32 * (w + 0.25 * u), k.y, w, k.h)); } }
            W::Breather => self.rings(r(k.x, k.y + 0.25 * u, k.w, k.h - 0.25 * u), 0.72),
            W::Files => { if m.tray.is_empty() { p.stroke_rr(k, 0.6 * u, WHITE.a(0.16), 1.5); self.mark("tray", k.cx(), k.cy() - 0.4 * u, 1.0 * u, 0.9); self.t(tr("Drop files here"), k.x, k.cy() + 0.5 * u, k.w, 0.38, 500, Al::M, GREY); } else { for (i, f) in m.tray.iter().rev().take(3).enumerate() { let y = k.y + (0.55 + 1.2 * i as f32) * u; let b = r(k.x, y - 0.55 * u, k.w, 1.1 * u); p.rr(b, 0.4 * u, WHITE.a(0.08 + 0.06 * self.lit(Act::TrayOpen(i)))); self.file(f, r(b.x + 0.22 * u, y - 0.34 * u, 0.68 * u, 0.68 * u)); self.t(&f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), b.x + 1.05 * u, y, b.w - 1.3 * u, 0.38, 500, Al::L, WHITE); self.hit(b, Act::TrayOpen(i)); } } }
            W::Tools => { let v: Vec<_> = tiles(m).into_iter().filter(|t| matches!(t.0, Act::Tab(View::Prompt | View::Wipe | View::Trans) | Act::Scan)).collect(); for (i, (a, _, ic, _)) in v.into_iter().enumerate() { let d = 1.7f32.min((k.w / u - 0.2) / 2.0) * u; let b = r(k.x + (i % 2) as f32 * (k.w - d), k.y + (i / 2) as f32 * (k.h - d), d, d); p.squeezed(b, m.jelly(b), || { p.rr(b, 0.27 * d, WHITE.a(0.1 + 0.07 * self.lit(a))); self.mark(ic, b.cx(), b.cy(), 0.56 * d, 1.0); }); self.hit(b, a); } }
        }
    }
    pub(crate) fn picture(&self, n: &str, q: R, a: f32) { match self.m.x.icons.get(n) { Some(b) => self.p.image(b, q, 0.0, a), None => self.p.rr(q, q.w * 0.24, WHITE.a(0.2 * a)) }
        // the empty sheet of the calendar gets the date of today; a picture of your own stays as it is
        if n == "calendar" && !self.m.x.own_cal { let (p, c) = (self.p, self.m.clock); let line = |s: &str, y: f32, k: f32, w: i32, c: C| p.text(s, r(q.x, q.y + (y - 0.5) * q.h, q.w, q.h), Fam::Text, k * q.w, w, Al::M, c.a(a)); line(&crate::lang::day(c.wd as usize).to_uppercase(), 0.265, 0.185, 700, C::rgb(0xFF3B30)); line(&c.d.to_string(), 0.6, 0.5, 400, C::rgb(0x1C1C1E)); }
    }
    /// a file with the picture Explorer has for it
    pub(crate) fn file(&self, f: &std::path::Path, q: R) { match self.m.icons.get(f.to_string_lossy().as_ref()) { Some(Some(b)) => self.p.image(b, q, 0.0, 1.0), _ => self.mark(if f.is_dir() { "folder" } else { "doc" }, q.cx(), q.cy(), q.w, 0.9) } }
    /// switches on top, below them the tools with their names
    pub(crate) fn tiles_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let top = q.inset(EDGE * u); let (g, h) = (0.2 * u, 1.05 * u); let w = (top.w - 3.0 * g) / 4.0;
        // four glass capsules of one kind, sign and word together in the middle. Only what is on has a colour
        for (i, (a, k, on, name)) in [(Act::Awake, "awake", m.awake.map(|_| BLUE), "Awake"), (Act::Record, "record", m.rec.map(|_| RED2), if m.rec.is_some() { "Stop" } else { "Record" }), (Act::Lock, "lock", None, "Lock"), (Act::EditHome, "edit", None, "Edit")].into_iter().enumerate() {
            let b = r(top.x + i as f32 * (w + g), top.y, w, h); let s = tr(name); let (d, tw) = (0.5 * u, self.w(s, 0.4)); let words = d + 0.16 * u + tw < w - 0.5 * u; let x = b.cx() - if words { (d + 0.16 * u + tw) / 2.0 } else { d / 2.0 };
            self.glass(b, h / 2.0, a, on.unwrap_or(GREYS.0), |_| { self.mark(k, x + d / 2.0, b.cy(), d, 1.0); if words { self.t(s, x + d + 0.16 * u, b.cy(), tw + 4.0, 0.4, 600, Al::L, WHITE); } }); self.hit(b, a);
        }
        let v = tiles(m); let n = v.len().min(5).max(3); let step = (q.w - 1.0 * u) / n as f32;
        for (i, (a, s, ic, on)) in v.into_iter().enumerate() {
            let cx = q.x + 0.5 * u + step * ((i % n) as f32 + 0.5); let y = q.y + (1.95 + 2.52 * (i / n) as f32) * u; let d = ICON * u; let l = self.lit(a); let b = r(cx - d / 2.0, y, d, d);
            p.squeezed(b, m.jelly(b), || { p.rr(b, 0.45 * u, if on { BLUE } else { WHITE.a(0.1 + 0.07 * l) }); self.mark(ic, b.cx(), b.cy(), 0.92 * u, 1.0); });
            let k = (0.37 * (step - 0.1 * u) / self.w(&s, 0.37).max(1.0)).min(0.37); self.t(&s, cx - step / 2.0, y + d + 0.36 * u, step, k, 600, Al::M, WHITE); self.hit(r(cx - step / 2.0, y - 0.1 * u, step, 2.4 * u), a);
        }
    }
    /// picture, name, message and time; the same place on the pill and on the open card
    pub(crate) fn msg_head(&self, q: R, a: f32, open: bool) {
        let (u, m, p) = (self.u, self.m, self.p); let Some(k) = &m.x.msg else { return }; let d = 1.2 * u; let e = (1.95 * u - d) / 2.0; let b = r(q.x + e + 0.06 * u, q.y + e, d, d); let small = 0.5 * u; let c = r(b.x + d - small * 0.78, b.y + d - small * 0.78, small, small);
        let app = |z: R, round: f32| match &k.icon { Some(i) => p.image(i, z, z.w * round, a), None => { p.rr(z, z.w * round, m.toast_c.a(a)); p.text(&k.app.chars().next().unwrap_or('•').to_uppercase().to_string(), z, Fam::Round, z.w * 0.55, 700, Al::M, WHITE.a(a)); } };
        match &k.face { Some(f) => { p.image_fit(f, b, d / 2.0, a); p.rr(c.inset(-0.05 * u), 0.17 * u, BLACK.a(a)); app(c, 0.24); } None => app(b, 0.24) }
        let x = b.x + d + 0.36 * u; let x1 = q.x + q.w - 0.62 * u; let mins = ((m.now - k.at) / 60.0) as i64; let when = if mins < 1 { tr("now").to_string() } else { format!("{mins} min") }; let ww = self.w(&when, 0.38); self.t(&when, x1 - ww - 2.0, q.y + 0.62 * u, ww + 4.0, 0.38, 500, Al::L, GREY.a(a));
        let (t, s) = if k.title.is_empty() { (k.app.as_str(), k.text.as_str()) } else { (k.title.as_str(), k.text.as_str()) }; self.t(t, x, q.y + 0.64 * u, x1 - ww - 0.3 * u - x, 0.42, 700, Al::L, WHITE.a(a));
        if open { p.para(s, r(x, q.y + 1.06 * u, x1 - x, 0.52 * 4.0 * u), Fam::Text, 0.4 * u, 400, Al::L, C(0.72, 0.72, 0.74, a)); } else { self.t(&s.replace('\n', "  "), x, q.y + 1.3 * u, x1 - x, 0.4, 400, Al::L, C(0.72, 0.72, 0.74, a)); }
    }
    fn msg_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); self.msg_head(q, 1.0, true); let Some(k) = &m.x.msg else { return };
        if let Some((_, _, hint)) = &k.back.reply {
            let y = q.y + q.h - 0.68 * u; if let Some((_, ok)) = m.x.sent { let s = tr(if ok { "Sent" } else { "Copied. Paste it in the app" }); let w = self.w(s, 0.42); let x = q.cx() - w / 2.0; p.icon(if ok { 0xE73E } else { 0xE8C8 }, x - 0.4 * u, y, 0.42 * u, if ok { GREEN } else { AMBER }); self.t(s, x, y, w + 4.0, 0.42, 600, Al::L, WHITE); return; }
            let d = 0.84 * u; let f = r(q.x + 0.45 * u, y - d / 2.0, q.w - 0.9 * u - d - 0.18 * u, d); p.rr(f, d / 2.0, WHITE.a(0.13 + 0.04 * self.lit(Act::Field))); let i = r(f.x + 0.36 * u, f.y, f.w - 0.72 * u, d); let s = &m.x.draft.s;
            if s.is_empty() { self.t(if hint.is_empty() { tr("Reply") } else { hint }, i.x, y, i.w, 0.4, 400, Al::L, GREY); }
            // a long line shows the part around the caret
            let w = p.g.text_w(s, Fam::Text, 0.4 * u, 500); let c = p.g.text_w(&s[..m.x.draft.at], Fam::Text, 0.4 * u, 500); let x = i.x - (c + 0.1 * u - i.w).max(0.0); p.clip(i, || { self.t(s, x, y, w + 4.0, 0.4, 500, Al::L, WHITE); if m.x.typing { p.rr(r(x + c + 0.02 * u, y - 0.25 * u, 0.05 * u, 0.5 * u), 0.02 * u, BLUE); } });
            let on = !s.trim().is_empty(); self.button(q.x + q.w - 0.45 * u - d / 2.0, y, d / 2.0, Act::Send, 0xE74A, if on { BLUE } else { WHITE.a(0.14) }, WHITE); self.hit(f, Act::Field);
        }
        self.hit(q, Act::OpenMsg);
    }
    /// the sign of a place moves while a file hangs over it: the sheet drops into the tray, the rings go out from their point, the bin opens its lid
    fn moving(&self, n: &str, x: f32, y: f32, d: f32, i: usize, a: f32) {
        use crate::anim::{atf, E::*}; let (m, p) = (self.m, self.p); let ms = (m.now - m.x.zone_at) * 1000.0; let on = m.x.zone == Some(i); let s = d / 256.0;
        // 0 = at rest, 1 = open. It goes back when the file leaves
        let open = |from: f64, ms_: f64| if on { atf(ms, &[(from, 0.0, Lin), (from + ms_, 1.0, Pop)]) } else if m.x.zone_was == Some(i) { atf(ms, &[(0.0, 1.0, Lin), (220.0, 0.0, Out)]) } else { 0.0 };
        match n {
            "uninstall" => { let k = open(0.0, 420.0); self.mark("bin1", x, y, d, a); let hinge = (x - 84.0 * s, y - 60.0 * s); p.turned(-32.0 * k, 1.0, 1.0, hinge.0, hinge.1, || self.mark("bin2", x, y - 6.0 * s * k, d, a)); }
            "share" => { self.mark("share1", x, y, d * (1.0 + 0.1 * open(0.0, 300.0)), a); for (n, from) in [("share2", 70.0), ("share3", 160.0)] { let k = if on { atf(ms, &[(from, 0.0, Lin), (from + 420.0, 1.0, Pop)]) } else { 1.0 }; self.mark(n, x, y, d * (0.55 + 0.45 * k), a * k.clamp(0.0, 1.0)); } }
            _ => { let k = open(0.0, 460.0); let seen = k.clamp(0.0, 1.0); self.mark("tray", x, y + 14.0 * s * seen, d, a); if seen > 0.0 { self.mark("arrow", x, y + (-52.0 + 26.0 * k) * s, d * 0.8, a * seen); } }
        }
    }
    /// the places to let a file go: keep it, send it, or take it off this PC
    fn drop_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; let v = zones(m); let g = 0.2 * u; let w = (q.w - 2.0 * e - g * (v.len() - 1) as f32) / v.len() as f32;
        for (n, (i, s, ic)) in v.into_iter().enumerate() { let k = r(q.x + e + n as f32 * (w + g), q.y + e, w, q.h - 2.0 * e); let on = m.x.zone == Some(i); p.rr(k, 0.55 * u, WHITE.a(if on { 0.24 } else { 0.1 })); self.moving(ic, k.cx(), k.cy() - 0.34 * u, 1.1 * u, i, if on { 1.0 } else { 0.85 }); self.t(tr(s), k.x, k.cy() + 0.72 * u, k.w, 0.42, 600, Al::M, if on { WHITE } else { INK }); self.hit(k, Act::Zone(i)); }
    }
    /// ready: Start, Import and Set up, with the length of the script. While it runs: pause, from the start, stop, and the speed
    fn prompt_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let y = k.y + 0.4 * u; let t = &m.x.prompt; let on = t.run.is_some(); let going = on || t.pos > 0.0; let mut x = k.x; let some = !t.text.is_empty(); let h = 0.8 * u; let gap = 0.18 * u;
        let mut v: Vec<(Act, u32, &str, (C, C))> = vec![]; if t.set || !some { v.extend([(Act::PPaste, 0, tr("Paste"), GREYS), (Act::PFile, 0, tr("Import"), GREYS)]); } else if !going { v.extend([(Act::PPlay, 0xF5B0, tr("Start"), (C::rgb(0x23402A), C::rgb(0xDCE8DE))), (Act::PFile, 0, tr("Import"), GREYS), (Act::PSet, 0, tr("Set up"), GREYS)]); }
        for (a, i, s, c) in v { let w = self.cap_w(i, s); self.cap(r(x, k.y, w, h), a, i, s, c); x += w + gap; }
        if going && !t.set { for (a, i, fg) in [(Act::PPlay, if on { 0xF8AE } else { 0xF5B0 }, GREEN), (Act::PBack, 0xE777, WHITE), (Act::PStop, 0xE711, WHITE)] { self.button(x + h / 2.0, y, h / 2.0, a, i, GREYS.0, fg); x += h + gap; } }
        if some && (going || t.set) {
            // how fast, and what is left of it
            let mut x1 = k.x + k.w; if t.set { let w = self.cap_w(0, tr("Done")); self.cap(r(x1 - w, k.y, w, h), Act::PSet, 0, tr("Done"), tinted(BLUE)); x1 -= w + 0.3 * u; } else { self.t(&mmss((t.all() - t.at(m.now)).ceil()), k.x, y, k.w, 0.44, 600, Al::R, GREEN); x1 -= self.w("00:00", 0.44) + 0.3 * u; }
            self.button(x1 - h / 2.0, y, h / 2.0, Act::PSpeed(10), 0xE710, GREYS.0, WHITE); let w = self.w("000 wpm", 0.38) + 0.2 * u; self.t(&format!("{} wpm", t.wpm), x1 - h - w, y, w, 0.38, 600, Al::M, INK); self.button(x1 - 1.5 * h - w, y, h / 2.0, Act::PSpeed(-10), 0xE738, GREYS.0, WHITE);
        } else if some { let n = t.words(); let s = if crate::lang::zh() { format!("{n} 字 · {}", mmss(t.all().ceil())) } else { format!("{n} words · {}", mmss(t.all().ceil())) }; self.t(&s, k.x, y, k.w, 0.42, 600, Al::R, WHITE); }
        let f = r(k.x, k.y + 1.15 * u, k.w, q.y + q.h - 0.35 * u - k.y - 1.15 * u); if !some { p.icon(0xE77F, f.cx(), f.cy() - 0.5 * u, 0.7 * u, GREY); return self.t(tr("Copy your script, then press Paste"), f.x, f.cy() + 0.4 * u, f.w, 0.42, 500, Al::M, GREY); }
        let (px, tx) = (0.5 * u, f.x + 0.34 * u); let Some(l) = p.g.layout(&t.text, Fam::Text, px, 600, f.w - 0.4 * u, true) else { return }; let line = p.g.layout("A", Fam::Text, px, 600, f.w, false).map_or(0.7 * u, |l| layout_h(&l)); let run = (layout_h(&l) - line).max(0.0) * (t.at(m.now) / t.all().max(0.01)) as f32; let y0 = f.y + if going { 0.75 } else { 0.42 } * u; let read = y0 - run + (run / line).round() * line;
        // the lines you have read are grey, the one at the mark is white
        p.clip(f, || p.faded(r(f.x, f.y - if going { 0.0 } else { 0.8 * u }, f.w, f.h + if going { 0.0 } else { 0.8 * u }), 0.8 * u, || { p.lay(&l, tx, y0 - run, if going { WHITE } else { WHITE.a(0.72) }); if going { p.rr(r(f.x, f.y - u, f.w, (read - f.y + u).max(0.0)), 0.0, BLACK.a(0.62)); } }));
        if going { let my = y0 + line * 0.52; p.path(&[(f.x, my - 0.12 * u), (f.x + 0.19 * u, my), (f.x, my + 0.12 * u)], true, None, GREEN); } self.hit(f, Act::PPlay);
    }
    fn wipe_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let w = &m.x.wipe;
        if let Some(end) = w.end { let left = (end - m.now).max(0.0); let d = 1.35 * u; let c = (k.x + d, k.cy()); p.ring(c.0, c.1, d - 0.12 * u, 0.2 * u, AMBER.a(0.22)); p.arc(c.0, c.1, d - 0.12 * u, 0.0, (left / w.secs.max(1) as f64) as f32, 0.2 * u, AMBER); self.t(&format!("{:.0}", left.ceil()), c.0 - d, c.1, 2.0 * d, 0.95, 600, Al::M, AMBER);
            let x = k.x + 2.0 * d + 0.5 * u; self.t(tr("Clean now"), x, k.cy() - 0.45 * u, k.x + k.w - x, 0.5, 700, Al::L, WHITE); self.t(tr(if w.mouse { "Unlocks by itself" } else { "Keys are locked" }), x, k.cy() + 0.2 * u, k.x + k.w - x, 0.38, 500, Al::L, GREY); if !w.mouse { self.chip(x, k.cy() + 0.95 * u, tr("Stop"), Act::WipeGo, None); } return; }
        let cw = (k.w - 0.4 * u) / 3.0; for (i, (n, ic, on)) in [("Keyboard", 0xE765, w.keys), ("Touchpad", 0xEFA5, w.mouse), ("Screen", 0xE7F4, w.black)].into_iter().enumerate() { let b = r(k.x + i as f32 * (cw + 0.2 * u), k.y, cw, 1.32 * u); let a = Act::WipeKind(i); p.squeezed(b, m.jelly(b), || { p.rr(b, 0.45 * u, if on { AMBER.a(0.28 + 0.06 * self.lit(a)) } else { WHITE.a(0.1 + 0.05 * self.lit(a)) }); p.icon(ic, b.cx(), b.y + 0.46 * u, 0.54 * u, if on { AMBER } else { INK }); self.t(tr(n), b.x, b.y + 0.98 * u, b.w, 0.38, 600, Al::M, if on { AMBER } else { GREY }); }); self.hit(b, a); }
        let s = SECS.map(|s| if crate::lang::zh() { format!("{s} 秒") } else { format!("{s} s") }); let s: Vec<&str> = s.iter().map(|s| s.as_str()).collect(); self.segment(Seg::Secs, k.x, k.y + 1.94 * u, k.w, &s, Some(AMBER));
        let any = w.keys || w.mouse || w.black; let n = if any { 1.0 } else { 0.4 }; self.cap(r(k.x, k.y + k.h - 0.86 * u, k.w, 0.86 * u), Act::WipeGo, 0, tr("Start cleaning"), (AMBER.a(0.28 * n), AMBER.a(n)));
    }
    fn trans_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let t = &m.x.tr; let y = k.y + 0.4 * u;
        if t.pick { let (cw, rh) = (k.w / 4.0, (k.h + 0.1 * u) / 6.0); for (i, l) in LANGS.iter().enumerate() { let b = r(k.x + (i % 4) as f32 * cw, k.y + (i / 4) as f32 * rh, cw - 0.12 * u, rh - 0.1 * u); let on = l.0 == t.to; let b = r(b.x, b.y, cw - if i % 4 == 3 { 0.0 } else { 0.12 * u }, b.h); self.cap(b, Act::TTo(i), 0, l.1, if on { tinted(BLUE) } else { GREYS }); } return; }
        // the four you use, then all of them
        let other = LANGS.iter().position(|l| l.0 == t.to).map_or(false, |i| i > 3); let s = [LANGS[0].1, LANGS[1].1, LANGS[2].1, LANGS[3].1, if other { lang_name(&t.to) } else { "···" }]; self.segment(Seg::Lang, k.x, y, k.w, &s, Some(BLUE));
        let f = r(k.x, k.y + 1.0 * u, k.w, 1.0 * u); p.rr(f, 0.35 * u, WHITE.a(0.09 + 0.03 * self.lit(Act::Field))); self.field(&t.from.clone(), r(f.x + 0.3 * u, f.y + 0.24 * u, f.w - 0.6 * u, f.h - 0.4 * u), 0.38, tr("Type, or select text and press Ctrl+Alt+T"), m.x.typing.then_some(BLUE), 0.0, Act::Field); self.hit(f, Act::Field);
        let o = r(k.x + 0.05 * u, k.y + 2.15 * u, k.w - 0.1 * u, k.h - 3.05 * u); if t.busy { let a = 0.45 + 0.35 * (m.now * 5.0).sin() as f32; self.t(tr("Translating"), o.x, o.y + 0.35 * u, o.w, 0.46, 600, Al::L, WHITE.a(a)); } else if t.bad { self.t(tr("No answer. Check the internet"), o.x, o.y + 0.35 * u, o.w, 0.42, 500, Al::L, RED2); } else { let mut s = 0.5; while s > 0.38 && !p.g.fits(&t.out, Fam::Text, s * u, 600, o.w, o.h) { s -= 0.03; } p.clip(o, || p.para(&t.out, o, Fam::Text, s * u, 600, Al::L, WHITE)); }
        let y = k.y + k.h - 0.4 * u; if !t.out.is_empty() && !t.busy { if t.cut() || !t.src.is_empty() { self.t(if t.cut() { tr("Only the first 4,500 letters") } else { lang_name(&t.src) }, k.x + 0.05 * u, y, if t.cut() { 6.0 } else { 3.0 } * u, 0.37, 500, Al::L, GREY); } let a = self.cap_w(0, tr("Copy")); let b = self.cap_w(0, tr("Replace")); if t.whole().is_some() { self.chip(k.x + k.w - b, y, tr("Replace"), Act::TUse, Some(BLUE)); self.chip(k.x + k.w - b - a - 0.16 * u, y, tr("Copy"), Act::TCopy, None); } else { self.chip(k.x + k.w - a, y, tr("Copy"), Act::TCopy, None); } }
    }
    fn notes_page(&mut self, q: R) {
        let (u, m) = (self.u, self.m); let k = q.inset(EDGE * u); self.t(tr("Notes"), k.x, k.y + 0.36 * u, k.w, 0.46, 700, Al::L, C::rgb(0xFFD60A)); if !m.x.notes.s.is_empty() { let w = self.cap_w(0, tr("Copy")); self.chip(k.x + k.w - w, k.y + 0.4 * u, tr("Copy"), Act::NCopy, None); }
        self.field(&m.x.notes.clone(), r(k.x, k.y + 0.95 * u, k.w, k.h - 0.95 * u), 0.44, tr(if m.x.shut { "Your notes cannot be read now. Trying again…" } else { "Write something down" }), m.x.typing.then_some(C::rgb(0xFFD60A)), m.x.scroll, Act::Field);
    }
    fn rings(&mut self, q: R, k: f32) {
        let (u, m, p) = (self.u, self.m, self.p); let w = q.w / 3.0;
        for (i, (n, _, ic, c, goal, _)) in CARE.into_iter().enumerate() { let cx = q.x + w * (i as f32 + 0.5); let d = k * 1.12 * u; let cy = q.y + d; let t = (m.x.care.done[i] as f32 / goal as f32).min(1.0); let b = r(cx - d, cy - d, 2.0 * d, 2.0 * d); p.squeezed(b, m.jelly(b), || { p.ring(cx, cy, d - 0.1 * u, 0.18 * u, c.a(0.22)); if t > 0.0 { p.arc(cx, cy, d - 0.1 * u, 0.0, t, 0.18 * u, c); } sign(p, ic, cx, cy, 0.62 * k * u, c, BLACK); }); self.hit(b, Act::Care(i));
            self.t(tr(n), cx - w / 2.0, cy + d + 0.32 * u, w, 0.38, 600, Al::M, WHITE); self.t(&format!("{} / {goal}", m.x.care.done[i]), cx - w / 2.0, cy + d + 0.78 * u, w, 0.37, 500, Al::M, GREY); }
    }
    /// what comes next and when, one button for it, the counts of today as rings, and the week. A click on the name shows the next kind, one on a count turns that kind on or off
    fn care_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let c = &m.x.care; let i = c.shown(m.now); let (_, _, ic, hue, _, every) = CARE[i]; let (title, _) = BREAKS[i]; let zh = crate::lang::zh(); let y = k.y + 0.4 * u;
        let l = self.lit(Act::CareNext); sign(p, ic, k.x + 0.32 * u, y, 0.46 * u, INK.mix(WHITE, l), BLACK); let w = self.w(tr(title), 0.42); self.t(tr(title), k.x + 0.74 * u, y, w + 4.0, 0.42, 600, Al::L, INK.mix(WHITE, l)); p.icon(0xE76C, k.x + 0.96 * u + w, y, 0.24 * u, GREY); self.hit(r(k.x, y - 0.4 * u, w + 1.2 * u, 0.8 * u), Act::CareNext);
        let n = c.streak(); if n > 0 { let s = if zh { format!("连续 {n} 天") } else { format!("{n}-day streak") }; let w = self.w(&s, 0.38) + 0.98 * u; let b = r(q.cx() - w / 2.0, y - 0.32 * u, w, 0.64 * u); p.rr(b, b.h / 2.0, AMBER.a(0.17)); sign(p, FLAME, b.x + 0.42 * u, y - 0.01 * u, 0.38 * u, AMBER, C::rgb(0x2B1B02)); self.t(&s, b.x + 0.7 * u, y, w, 0.38, 600, Al::L, AMBER); }
        self.button(k.x + k.w - 0.4 * u, y, 0.4 * u, Act::CareHold, if c.hold { 0xF5B0 } else { 0xF8AE }, GREYS.0, WHITE);
        let (rx, ry) = (k.x + 1.06 * u, k.y + 2.12 * u); for (j, (_, _, _, h, goal, _)) in CARE.into_iter().enumerate() { let d = (0.97 - 0.235 * j as f32) * u; let t = (c.done[j] as f32 / goal as f32).min(1.0); let h = if c.on[j] || c.done[j] > 0 { h } else { WHITE.a(0.4) }; p.ring(rx, ry, d, 0.18 * u, h.a(0.2)); if t > 0.0 { p.arc(rx, ry, d, 0.0, t, 0.18 * u, h); } }
        let all: u32 = c.done.iter().sum(); let goal: u32 = CARE.iter().map(|c| c.4).sum(); self.t(&all.to_string(), rx - u, ry, 2.0 * u, 0.52, 700, Al::M, WHITE);
        let b = r(k.x + k.w - 2.75 * u, ry - 0.62 * u, 2.75 * u, 0.96 * u); let x = rx + 1.4 * u; let w = b.x - 0.25 * u - x; let on = c.on[i];
        self.cap(b, if on { Act::Care(i) } else { Act::CareOn(i) }, 0, tr(if on { "Break now" } else { "Turn on" }), (hue.a(0.56), WHITE)); self.t(&if zh { format!("今天 {all} / {goal}") } else { format!("{all} of {goal} today") }, b.x - u, ry + 0.7 * u, b.w + u, 0.38, 600, Al::R, INK);
        self.t(tr(if !on { "Off" } else if c.hold { "Paused" } else { "Next break" }), x, ry - 0.64 * u, w, 0.38, 500, Al::L, C(0.72, 0.72, 0.74, 1.0));
        // "Eye rest in 21 min": the time is what you look for
        let left = (c.last[i] + every - m.now).clamp(0.0, every); let mins = format!("{:.0} {}", if on && !c.hold { (left / 60.0).ceil() } else { every / 60.0 }, if zh { "分钟" } else { "min" }); let a = if !on || c.hold { if zh { format!("{} · 每", tr(title)) } else { format!("{title} every") } } else if zh { tr(title).to_string() } else { format!("{title} in") }; let z = (0.48 * w / (self.w(&a, 0.48) + self.w(&mins, 0.64) + 0.14 * u)).min(0.48);
        let aw = self.w(&a, z); self.t(&a, x, ry + 0.06 * u, aw + 4.0, z, 600, Al::L, WHITE); self.t(&if zh && on && !c.hold { format!("{mins}后") } else { mins }, x + aw + 0.14 * u, ry + 0.02 * u, w - aw, z * 1.33, 600, Al::L, hue);
        let mut s = [0u32; 3]; for d in c.day - 7..c.day { for (a, b) in s.iter_mut().zip(c.of(d)) { *a += b; } } let mut last: Vec<String> = (0..3).filter(|j| s[*j] > 0).map(|j| if zh { format!("{} {} 次", tr(CARE[j].0), s[j]) } else { format!("{} {}", s[j], BREAKS[j].1) }).collect();
        // only as many as fit
        let line = loop { let l = if last.is_empty() { tr(CARE[i].1).to_string() } else if zh { format!("过去一周：{}", last.join("，")) } else { format!("Last week: {}", last.join(", ")) }; if last.len() < 2 || self.w(&l, 0.38) <= w { break l; } last.pop(); }; self.t(&line, x, ry + 0.7 * u, w, 0.38, 500, Al::L, C(0.72, 0.72, 0.74, 1.0));
        // the week, today at its end
        let b = r(k.x, k.y + k.h - 0.8 * u, k.w, 0.8 * u); p.rr(b, 0.34 * u, WHITE.a(0.1)); let cy = b.cy(); for j in 0..7 { let d = c.day - 6 + j; let n: u32 = c.of(d).iter().sum(); let x = b.x + (0.3 + if zh { 0.58 } else { 0.47 } * j as f32) * u; let now = j == 6; let part = (n as f32 / goal as f32).min(1.0); p.rr(r(x, cy - 0.2 * u, 0.08 * u, 0.4 * u), 0.04 * u, if now { CARE[0].3 } else if n > 0 { WHITE.a(0.5 + 0.5 * part) } else { WHITE.a(0.2) }); self.t(crate::lang::day1((d + 3).rem_euclid(7) as usize), x + 0.13 * u, cy, 0.4 * u, 0.37, 600, Al::L, if now { WHITE } else { C(0.72, 0.72, 0.74, 1.0) }); }
        let mut x = b.x + b.w - 0.28 * u; for j in (0..3).rev() { let on = c.on[j]; let s = format!("{}/{}", c.done[j], CARE[j].4); let w = self.w(&s, 0.37); let a = Act::CareOn(j); self.t(&s, x - w, cy, w + 4.0, 0.37, 600, Al::L, if on { WHITE } else { GREY }); let dx = x - w - 0.32 * u; sign(p, CARE[j].2, dx, cy, 0.4 * u, if on { CARE[j].3 } else { GREY }, C::rgb(0x1A1A1A)); self.hit(r(dx - 0.24 * u, b.y, w + 0.66 * u, b.h), a); x = dx - 0.5 * u; }
    }
    /// the break itself: what to do, and two buttons of one size
    pub(crate) fn pause_page(&mut self, q: R) { let Some(i) = self.m.x.care.asked else { return }; let c = CARE[i]; self.heading(q, c.2, c.3, tr(BREAKS[i].0), tr(c.1)); self.choices(q, &[(Act::Care(i), tr("Done"), BLUE), (Act::CareLater, tr("Snooze"), WHITE)]); }
    /// the text on one soft panel; Copy is glass that floats over it
    fn ocr_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let k = q.inset(EDGE * u); let y = k.y + 0.4 * u; let some = !m.x.ocr.is_empty() && !m.x.reading; if some { self.segment(Seg::Text, k.x, y, k.w, &[tr("Plain"), "MD"], None); } else { self.t(tr("Text Capture"), k.x + 0.1 * u, y, k.w, 0.46, 700, Al::L, WHITE); }
        let mut x = k.x + k.w - 0.4 * u; for (a, i, on) in [(Act::Close, 0xE711, true), (Act::OTrans, 0xF2B7, some && m.x.has("translate")), (Act::Scan, 0xE722, true)] { if on { self.button(x, y, 0.4 * u, a, i, GREYS.0, WHITE); x -= 0.98 * u; } }
        let f = r(k.x, k.y + 1.05 * u, k.w, k.h - 1.05 * u); if !some { p.rr(f, 0.6 * u, WHITE.a(0.06)); return self.t(tr(if m.x.reading { "Reading" } else { "No text found" }), f.x, f.cy(), f.w, 0.44, 500, Al::M, GREY); }
        let t = m.x.read(); let i = r(f.x + 0.34 * u, f.y + 0.28 * u, f.w - 0.68 * u, f.h - 0.5 * u); let mut s = 0.48; while s > 0.38 && !p.g.fits(&t, Fam::Text, s * u, 500, i.w, i.h) { s -= 0.02; }
        // whole lines only
        let line = p.g.layout("A", Fam::Text, s * u, 500, i.w, false).map_or(0.6 * u, |l| layout_h(&l)); let i = r(i.x, i.y, i.w, (i.h / line).floor().max(1.0) * line + 1.0);
        let w = self.cap_w(0xE8C8, tr("Copy")); let b = r(f.x + f.w - 0.26 * u - w, f.y + f.h - 1.06 * u, w, 0.8 * u); self.frosted(b, Act::OCopy, PAGES, tr("Copy"), |p| { p.rr(f, 0.6 * u, WHITE.a(0.06)); p.clip(i, || p.para(&t, i, Fam::Text, s * u, 500, Al::L, INK)); });
    }
    /// the words beside a number: how it is, and two facts
    fn facts(&self, k: K) -> (String, String, String) {
        let s = &self.m.x.stats[KINDS.iter().position(|x| *x == k).unwrap_or(0)]; let how = tr(if s.now > 85.0 { "High" } else if s.now > 60.0 { "Busy" } else { "Normal" }).to_string(); let free = (s.total - s.used).max(0.0);
        match k { K::Cpu | K::Gpu => (how, format!("{} {:.0}%", tr("Peak"), s.peak()), format!("{} {:.0}%", tr("Average"), s.avg())), K::Ram | K::Disk => (how, format!("{} {}", tr("Used"), gb(s.used)), format!("{} {}", tr("Free"), gb(free))), K::Net => (tr("Now").into(), format!("↓ {}", speed(s.down)), format!("↑ {}", speed(s.up))), K::Battery => (tr(if self.m.battery.map_or(false, |b| b.1) { "Charging" } else { "On battery" }).into(), String::new(), String::new()) }
    }
    fn stat(&mut self, i: usize, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let kind = m.x.show[i]; let (n, ic, c) = kind.face(); let s = m.x.stats[KINDS.iter().position(|x| *x == kind).unwrap_or(0)].clone(); let (how, a, b) = self.facts(kind); let act = Act::Stat(i);
        p.rr(q, 0.55 * u, WHITE.a(0.07 + 0.03 * self.lit(act))); let k = q.inset(0.36 * u); p.icon(ic, k.x + 0.22 * u, k.y + 0.2 * u, 0.44 * u, c); self.t(tr(n), k.x + 0.6 * u, k.y + 0.2 * u, k.w, 0.42, 600, Al::L, c); self.t(&how, k.x, k.y + 0.2 * u, k.w, 0.37, 500, Al::R, GREY);
        let big = if kind == K::Net { speed(s.down + s.up) } else { format!("{:.0}", s.now) }; let z = if kind == K::Net { 0.72 } else { 1.05 }; self.t(&big, k.x, k.y + 1.12 * u, k.w, z, 600, Al::L, WHITE); if kind != K::Net { let w = p.g.text_w(&big, Fam::Text, z * u, 600); self.t("%", k.x + w + 0.06 * u, k.y + 1.28 * u, u, 0.5, 500, Al::L, GREY); }
        let (gy, gh) = (k.y + 1.82 * u, k.h - 1.82 * u - 0.55 * u);
        match kind {
            K::Ram | K::Disk | K::Battery => { let n = 26; let step = k.w / n as f32; let lit = (s.now / 100.0 * n as f32).round() as usize; for i in 0..n { p.rr(r(k.x + i as f32 * step, gy + gh * 0.28, step * 0.68, gh * 0.44), 0.06 * u, if i < lit { c } else { WHITE.a(0.12) }); } }
            _ => { let (cols, rows) = (PAST, 5); let (sx, sy) = (k.w / cols as f32, gh / rows as f32); let top = if kind == K::Net { s.peak().max(1.0) } else { 100.0 }; let skip = cols - s.past.len().min(cols); for x in 0..cols { let v = if x < skip { 0.0 } else { s.past[x - skip] / top * rows as f32 }; for y in 0..rows { let on = v > y as f32 + 0.15 || (y == 0 && v > 0.0); p.rr(r(k.x + x as f32 * sx, gy + gh - (y + 1) as f32 * sy, sx * 0.68, sy * 0.68), 0.05 * u, if on { if x + 1 == cols { WHITE } else { c } } else { WHITE.a(0.07) }); } } }
        }
        let y = k.y + k.h - 0.12 * u; self.t(&a, k.x, y, k.w, 0.37, 500, Al::L, GREY); self.t(&b, k.x, y, k.w, 0.37, 500, Al::R, GREY); self.hit(q, act);
    }
    fn stat_small(&mut self, i: usize, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let kind = m.x.show[i]; let (n, _, c) = kind.face(); let s = m.x.stats[KINDS.iter().position(|x| *x == kind).unwrap_or(0)].clone(); let d = 0.95 * u; let (cx, cy) = (q.cx(), q.y + 0.25 * u + d);
        let t = if kind == K::Net { (s.now / s.peak().max(1.0)).min(1.0) } else { s.now / 100.0 }; p.ring(cx, cy, d - 0.1 * u, 0.2 * u, c.a(0.2)); p.arc(cx, cy, d - 0.1 * u, 0.0, t.clamp(0.0, 1.0), 0.2 * u, c); let v = if kind == K::Net { speed(s.down + s.up).replace(" KB/s", "K").replace(" MB/s", "M") } else { format!("{:.0}%", s.now) }; self.t(&v, cx - d, cy, 2.0 * d, 0.48, 600, Al::M, WHITE);
        self.t(tr(n), q.x, cy + d + 0.38 * u, q.w, 0.4, 600, Al::M, c); let f = self.facts(kind); self.t(if f.1.is_empty() { &f.0 } else { &f.1 }, q.x, cy + d + 0.86 * u, q.w, 0.37, 500, Al::M, GREY); self.hit(q, Act::Tab(View::Stats));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_caret_stays_on_whole_letters() {
        let mut e = Edit::default(); e.put("你好 ab", 80); e.go(0x24); assert_eq!(e.at, 0); e.go(0x27); assert_eq!(e.at, 3); e.del(); assert_eq!(e.s, "你 ab"); e.back(); assert_eq!((e.s.as_str(), e.at), (" ab", 0)); e.back(); e.go(0x25); assert_eq!(e.at, 0);
        e.set("one\r\ntwo three"); assert_eq!(e.s, "one\ntwo three"); e.back_word(); assert_eq!(e.s, "one\ntwo "); e.back_word(); assert_eq!(e.s, "one\n"); e.put("你", 80); e.back_word(); assert_eq!(e.s, "one\n"); e.set("a😀b"); e.from_utf16(3); assert_eq!(e.at, 5); e.put("xyz", 5); assert_eq!(e.s, "a😀xyb");
    }
    #[test] fn home_keeps_the_old_page_until_you_choose() {
        let home = |s: &Value, c, room| super::home(s, c, room).into_iter().map(|w| w.0).collect::<Vec<_>>(); let wide = super::home(&serde_json::json!({ "home": ["stats:1.25", "notes:9", "timer:x", "files:NaN"] }), false, 99.0); assert_eq!(wide.iter().map(|w| w.1).collect::<Vec<_>>(), [1.25, 1.25, 1.0, 1.0]);
        let j = |s: &str| serde_json::from_str::<Value>(s).unwrap(); assert_eq!(home(&j("{}"), true, 40.0), [W::Player, W::Calendar]); assert_eq!(home(&j("{}"), false, 40.0), [W::Player]); assert!(home(&j(r#"{"home":[]}"#), true, 40.0).is_empty());
        assert_eq!(home(&j(r#"{"home":["stats","x","stats","notes"]}"#), true, 40.0), [W::Stats, W::Notes]); assert_eq!(home(&j(r#"{"home":["player","notes","stats"]}"#), true, 17.0), [W::Player, W::Notes]);
    }
    #[test] fn the_script_keeps_its_place_when_the_speed_changes() { let mut p = Prompt { text: "a b c d ".repeat(35), wpm: 140, ..Default::default() }; assert_eq!(p.all(), 60.0); p.play(0.0); assert_eq!(p.at(30.0), 30.0); p.speed(-70, 30.0); assert_eq!((p.all(), p.at(30.0)), (120.0, 60.0)); p.play(40.0); assert_eq!(p.at(99.0), 70.0); assert_eq!(Prompt { text: "你好 world".into(), wpm: 60, ..Default::default() }.words(), 3); }
    #[test] fn breaks_wait_for_a_call_and_count_a_rest() { let mut c = Care { on: [true, false, false], ..Default::default() }; assert_eq!(c.due(100.0, false, false), None); assert_eq!(c.due(1300.0, false, true), None); assert_eq!(c.due(1301.0, false, false), Some(0)); assert_eq!(c.due(1302.0, false, false), None); assert_eq!(c.due(2600.0, true, false), None); c.done = [3; 3]; c.today(5); assert_eq!(c.done, [0; 3]); }
    #[test] fn a_streak_counts_days_in_a_row_and_survives_a_restart() {
        let mut c = Care::default(); c.today(100); c.done = [1, 0, 0]; c.today(101); c.done = [0, 2, 0]; assert_eq!(c.streak(), 2); c.today(102); assert_eq!((c.streak(), c.of(101), c.of(99)), (2, [0, 2, 0], [0; 3])); c.today(103); assert_eq!(c.streak(), 0, "a day without a break ends it");
        let mut t = Tools::default(); t.care = c; t.care.hold = true; t.md = true; let mut o = Tools::default(); o.load(&t.save()); assert_eq!((o.care.past.clone(), o.care.hold, o.md), (t.care.past, true, true)); o.load(&json!({ "day": 5, "done": [1, 1, 1] })); assert_eq!(o.care.day, 5); let mut old = Tools::default(); old.load(&json!({ "done": [3, 2, 1], "day": 7 })); assert!(old.care.past.is_empty() && !old.care.hold);
    }
    #[test] fn the_next_break_is_the_one_that_comes_first() { let mut c = Care { on: [true, true, false], last: [0.0, 0.0, 0.0], ..Default::default() }; assert_eq!(c.next(200.0), Some((0, 1000.0))); assert_eq!(c.shown(200.0), 0); c.look = Some(2); assert_eq!(c.shown(200.0), 2); c.hold = true; assert_eq!(c.due(9999.0, false, false), None); c.on = [false; 3]; assert_eq!(c.next(1.0), None); }
    #[test] fn text_becomes_markdown() {
        assert_eq!(markdown("Launch review\nThursday, 10:00\n\nAgenda\n• The film\n· Release notes"), "# Launch review\nThursday, 10:00\n\n## Agenda\n- The film\n- Release notes"); assert_eq!(markdown("One line"), "One line"); assert_eq!(markdown(""), ""); assert_eq!(markdown("This is a whole sentence that is far too long for a title.\nMore"), "This is a whole sentence that is far too long for a title.\nMore"); assert_eq!(markdown("# Done\n-"), "# Done\n-");
    }
    /// the drop slides on the page you see, waits under the hand that holds it, and comes to rest
    #[test] fn a_set_of_choices_slides_and_rests() {
        let mut t = Tools::default(); t.step(0.0, View::Idle); assert_eq!(t.segs[Seg::Focus as usize].pos.x, 0.0); t.rest = true; let k = Seg::Focus as usize; assert!(t.step(0.02, View::Home) && t.segs[k].pos.x < 0.9); let mut n = 0; while t.step(1.0 / 144.0, View::Home) { n += 1; assert!(n < 400, "never rests"); } assert_eq!((t.segs[k].pos.x, t.segs[k].lift.x), (1.0, 0.0));
        t.rest = false; t.step(0.01, View::Notes); assert_eq!(t.segs[k].pos.x, 0.0, "nobody saw it: it is just there"); t.held = Some(Seg::Focus); t.segs[k].press(); t.segs[k].drag(0.6); for _ in 0..200 { t.step(0.01, View::Home); } assert!((t.segs[k].pos.x - 0.6).abs() < 0.01); t.step(0.01, View::Notes); assert_eq!(t.held, None);
    }
    #[test] fn only_the_whole_selection_is_replaced() {
        let mut t = Trans::default(); let mut take = |t: &mut Trans, s: &str| { let g = Got::new(Default::default(), s); t.from.set(&g.text); t.got = Some(g); }; take(&mut t, "  one\r\ntwo \n"); assert_eq!((t.from.s.as_str(), t.whole().unwrap().edge.clone()), ("one\ntwo", ("  ".into(), " \n".into())));
        t.from.put("x", 99); assert!(t.whole().is_none(), "edited by hand"); t.from.back(); assert!(t.whole().is_some());
        take(&mut t, &"é".repeat(LONG)); assert!(t.whole().is_some() && !t.cut()); take(&mut t, &"é".repeat(LONG + 1)); assert!(t.whole().is_none() && t.cut() && t.from.s.chars().count() == LONG);
    }
    #[test] fn the_two_cards_never_show_the_same() { let mut t = Tools::default(); for _ in 0..12 { t.swap(0); assert_ne!(t.show[0], t.show[1]); t.swap(1); assert_ne!(t.show[0], t.show[1]); } let mut o = Tools::default(); o.load(&t.save()); assert_eq!(o.show, t.show); }
}
