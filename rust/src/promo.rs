//! The film set of the promo. Only in test builds, never in the app. It draws the real lock and island off screen, with made-up data, into videos:
//!   set PROMO_DIR to a folder and draw the pictures into it with `python promo/wall.py <folder>`, then
//!   cargo test --release promo_ -- --ignored --test-threads 1
use crate::{gfx::*, island::*, lock::*, model::*, views::*};
use std::{io::Write, path::PathBuf, process::*};
struct Film { p: Child, w: u32, h: u32 }
impl Film {
    fn new(name: &str, w: u32, h: u32) -> Film {
        let s = format!("-loglevel error -y -f rawvideo -pix_fmt bgra -s {w}x{h} -r 60 -i - -vf scale=out_color_matrix=bt709:out_range=tv,format=yuv420p -c:v h264_nvenc -preset p5 -cq 15 -b:v 0 -g 30 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -movflags +faststart");
        Film { p: Command::new("ffmpeg").args(s.split(' ')).arg(dir().join(format!("{name}.mp4"))).stdin(Stdio::piped()).spawn().unwrap(), w, h }
    }
    fn frame(&mut self, g: &Gfx, draw: impl FnOnce(&Pen)) {
        let c = g.ctx().unwrap(); let t = g.target(&c, self.w, self.h).unwrap();
        unsafe { c.SetTarget(&t); c.BeginDraw(); c.Clear(None); draw(&Pen::new(g, &c)); c.EndDraw(None, None).unwrap(); }
        let px = g.pixels(&c, &t).unwrap().2; self.p.stdin.as_mut().unwrap().write_all(&px).unwrap();
    }
    fn end(mut self) { drop(self.p.stdin.take()); assert!(self.p.wait().unwrap().success()); }
}
fn dir() -> PathBuf { std::env::var_os("PROMO_DIR").expect("PROMO_DIR").into() }
fn gfx() -> Gfx { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } Gfx::new().unwrap() }
fn cast(g: &Gfx) -> Model {
    let mut m = crate::shots::demo(g, Some(&dir().join("cover.png"))); m.call = None; m.agents.clear(); m.events.clear(); m.clear = 0.0; m.cal_on = false;
    let k = m.media.as_mut().unwrap(); k.title = "First Light".into(); k.artist = "Demo Artist".into(); k.pos = 55.4; k.shuffle = Some(false); k.repeat = Some(0);
    let line = |t: f64, s: &str| { let (mut at, mut k) = (0, t); let words = s.split_inclusive(' ').map(|x| { let n = x.encode_utf16().count() as u32; let o = (k, k + 0.36, at, n); at += n; k += 0.36; o }).collect(); Line { t, end: t + 2.3, text: s.into(), words } };
    m.lines = ["City lights are waking slow", "Golden sky, the day lets go", "Every color finds its place", "Hold the moment, slow the pace", "Stay until the stars come out", "Let the evening sing it loud"].iter().enumerate().map(|(i, s)| line(55.0 + 2.4 * i as f64, s)).collect(); m
}
fn claude(m: &Model, n: usize) -> Agent {
    let all = ["Read the design notes", "Edit Island.rs", "Run 84 tests"]; Agent { id: "claude".into(), name: "Claude".into(), since: m.now - 42.0, steps: all.iter().take(n + 1).enumerate().map(|(i, s)| (s.to_string(), i < n)).collect(), file: (n > 0).then(|| ("Island.rs".into(), 24, 6)), saving: n == 1, ..Default::default() }
}
const LW: u32 = 3840; const LH: u32 = 2160;
/// the background of the film, #F5F5F7
const STAGE: C = C(0.9608, 0.9608, 0.9686, 1.0);
fn ease(t: f64, a: f64, n: f64) -> f64 { let t = ((t - a) / n).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// a value that glides to its goal without overshoot: the camera
struct Glide { x: f64, v: f64 }
impl Glide { fn step(&mut self, to: f64, w: f64, dt: f64) { let d = self.x - to; let e = (-w * dt).exp(); let k = self.v + w * d; self.x = to + (d + k * dt) * e; self.v = (self.v - w * k * dt) * e; } }
type Act = (f64, Box<dyn Fn(&mut Model, &mut Island)>);
fn at(t: f64, f: impl Fn(&mut Model, &mut Island) + 'static) -> Act { (t, Box::new(f)) }
fn go(t: f64, v: View) -> Act { at(t, move |m, i| { i.go(v, m); }) }
/// one take of the island on an empty stage. `zoom`: from when, how large. `pull`: when the drop of glass is dragged. `dive`: when the camera flies into the cover
fn island(name: &str, (w, h): (u32, u32), secs: f64, acts: Vec<Act>, zoom: &[(f64, f64)], pull: f64, dive: f64) {
    let g = gfx(); let c = g.ctx().unwrap(); let mut m = cast(&g); m.now = 100.0; m.media.as_mut().unwrap().at = 100.0; let n = || "Buds4 Pro".to_string();
    m.buds = g.load(&c, std::path::Path::new("../buds.png"), Some((512, 512))).ok(); m.buds_power = Some((n(), [Some(92), Some(95), Some(80)])); m.buds_on = Some((n(), Some(92), 0.0)); m.buds_mode = Some((n(), 1, None, 0.0)); m.ear = crate::drop::Knob::at(crate::ears::slot(&n(), 1)); m.tray = vec!["Keynote.key".into(), "Notes.pdf".into(), "Photo.jpg".into()]; m.ruler.p = 5.0; m.ruler.to = 5.0;
    let mut i = Island::new(); i.go(View::Idle, &m); for _ in 0..900 { i.step(1.0 / 180.0, &m); }
    let (mut u, mut x, mut y) = (Glide { x: zoom[0].1.ln(), v: 0.0 }, Glide { x: 0.0, v: 0.0 }, Glide { x: 0.5, v: 0.0 }); let mut film = Film::new(name, w, h); let mut next = 0; let mut low = Glide { x: 0.0, v: 0.0 };
    for f in 0..(secs * 60.0) as usize { let t = f as f64 / 60.0; while next < acts.len() && acts[next].0 <= t { (acts[next].1)(&mut m, &mut i); next += 1; }
        if t >= pull && t < pull + 0.1 { i.held = true; i.tab.press(); } if t >= pull + 0.2 && t < pull + 2.8 { i.tab.drag(3.0 * ease(t, pull + 0.2, 1.3) - 2.0 * ease(t, pull + 1.7, 1.0)); } if t >= pull + 2.8 && i.held { i.held = false; i.tab.let_go(1.0); i.go(View::Tray, &m); }
        for _ in 0..4 { let dt = 1.0 / 240.0; m.now += dt; m.knob.step(dt); m.ear.step(dt); m.ruler.step(dt); i.step(dt, &m);
            let q = i.rect(0.0, 0.0, 1.0); let near = t >= pull - 0.5 && t < pull + 2.7; low.step(if i.busy_view().tabs() { 1.2 } else { 0.0 }, 6.0, dt); let z = zoom.iter().rev().find(|z| z.0 <= t).unwrap().1;
            if t < dive { u.step(z.ln(), 4.6, dt); x.step(0.0, 5.0, dt); y.step(if near { q.h as f64 + 0.35 } else { (q.h as f64 + low.x) / 2.0 }, 14.0, dt); } }
        let (mut uu, mut xx, mut yy) = (u.x, x.x, y.x);
        if t >= dive { let k = { let k = ((t - dive) / 1.5).clamp(0.0, 1.0); if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (2.0 - 2.0 * k).powi(3) / 2.0 } }; let to = (h.max(w) as f64 * 1.25 / 1.65).ln(); uu += (to - uu) * k; let near = ((uu.exp() - u.x.exp()) / (to.exp() - u.x.exp())) * to.exp() / uu.exp(); xx += (-3.275 - xx) * near; yy += (1.425 - yy) * near; }
        // a page may grow faster than the camera steps back: it never leaves the frame
        let fit = if t >= dive || (t >= pull - 0.5 && t < pull + 3.6) { f64::MAX } else { w as f64 * 0.93 / i.rect(0.0, 0.0, 1.0).w as f64 };
        let (uu, mid) = (uu.exp().min(fit), h as f64 * 0.42 + h as f64 * 0.08 * if t >= dive { ease(t, dive, 1.2) } else { 0.0 });
        film.frame(&g, |p| { p.rr(r(0.0, 0.0, w as f32, h as f32), 0.0, STAGE); i.draw(p, &m, (w as f64 / 2.0 - xx * uu) as f32, (mid - yy * uu) as f32, uu as f32); }); }
    film.end();
}
fn timer(t: f64) -> Vec<Act> { vec![go(t, View::TimerSet), at(t + 0.6, |m, _| m.ruler.go(25.0)), at(t + 2.0, |m, i| { m.timer = Some((m.now + 1500.0, 1500.0)); m.timer_total = 1500.0; m.track(&[Live::Timer]); i.go(View::Timer, m); })] }
fn agent(t: f64, gap: f64) -> Vec<Act> { vec![at(t, |m, i| { m.agents = vec![claude(m, 0)]; i.go(View::Agents, m); }), at(t + gap, |m, _| m.agents = vec![claude(m, 1)]), at(t + 2.0 * gap, |m, _| m.agents = vec![claude(m, 2)])] }
fn code(t: f64) -> Vec<Act> { vec![at(t, |m, i| { m.timer = None; m.rec = None; m.live.clear(); m.code = Some(("123456".into(), m.now + 30.0)); i.go(View::Need, m); }), at(t + 1.5, |m, i| { m.code = None; m.note = Some(Shown::new(Note::Copied(Copied::Text), m.now, 9.0)); i.go(View::Note, m); })] }
#[test] #[ignore] fn promo_island_wide() {
    let mut a = vec![go(2.6, View::Music), go(5.2, View::Player), go(8.4, View::Lyrics)]; a.extend(agent(19.0, 1.7)); a.push(at(23.9, |m, i| { m.agents.clear(); i.go(View::Buds, m); })); a.push(go(27.6, View::Idle)); a.extend(timer(28.6)); a.push(at(33.0, |m, i| { m.rec = Some(m.now); m.track(&[Live::Timer, Live::Rec]); i.go(View::Rec, m); })); a.extend(code(36.2)); a.push(at(39.2, |m, i| { m.note = None; i.go(View::Music, m); })); a.push(go(40.4, View::Player));
    island("isle_L", (1920, 1080), 44.3, a, &[(0.0, 170.0), (2.6, 190.0), (5.0, 118.0), (12.6, 300.0), (15.7, 118.0), (18.9, 106.0), (23.8, 118.0), (27.6, 170.0), (28.5, 128.0), (30.4, 150.0), (39.0, 180.0), (40.2, 118.0)], 13.0, 42.5);
}
#[test] #[ignore] fn promo_island_tall() {
    let mut a = vec![go(2.0, View::Music), go(4.0, View::Player), go(6.4, View::Lyrics)]; a.extend(agent(15.0, 1.3)); a.push(at(18.8, |m, i| { m.agents.clear(); i.go(View::Buds, m); })); a.push(go(21.6, View::Idle)); a.extend(timer(22.4)); a.extend(code(26.2)); a.push(at(29.0, |m, i| { m.note = None; i.go(View::Music, m); })); a.push(go(30.0, View::Player));
    island("isle_P", (1080, 1920), 34.3, a, &[(0.0, 170.0), (2.0, 200.0), (3.8, 104.0), (9.4, 190.0), (12.5, 104.0), (14.9, 78.0), (18.7, 104.0), (21.5, 170.0), (22.3, 104.0), (24.3, 140.0), (28.8, 200.0), (29.8, 104.0)], 9.8, 32.5);
}
/// one take of the lock with its glass: the cover, the menu, the cards, the clock, Face ID and the desktop
#[test] #[ignore] fn promo_lock() {
    let g = gfx(); let c = g.ctx().unwrap(); let mut m = cast(&g); let wall = dir().join("wallL.png"); let (w, h) = (LW as f32, LH as f32); let mut l = Lock::new(); l.wall = g.load(&c, &wall, Some((LW, LH))).ok(); l.blur = l.wall.as_ref().and_then(|b| blurred_copy(&g, b, LW / 4, LH / 4, 14.0).ok()); l.art = m.art.as_ref().and_then(|a| artwork(&g, a, LW, LH).ok()); l.name = "Jamie".into(); l.avatar = g.load(&c, &dir().join("cover.png"), Some((256, 256))).ok();
    l.outs = vec![("Speakers".into(), String::new(), true), ("Buds4 Pro".into(), String::new(), false)]; m.awake = Some(-2500.0); m.timer = Some((1470.0, 1500.0)); m.agents = vec![claude(&m, 1)]; m.progs = vec![Prog { id: "a".into(), title: "Downloading".into(), sub: String::new(), t: Some(0.62), done: false, at: -9.0, from: 0.0 }]; m.track(&[Live::Ai, Live::Prog]);
    let mut gl = crate::glass::now(&g, LW, LH).expect("glass").on(&g, l.wall.as_ref()); gl.sheet.a = 1.0; let back = g.load(&c, &wall, Some((LW, LH))).unwrap(); let mut i = Island::new(); l.show_art(true);
    let mut step = |l: &mut Lock, m: &mut Model, i: &mut Island, n: usize| for _ in 0..n { m.now += 1.0 / 240.0; l.step(1.0 / 240.0, m); i.go(View::Lock, m); i.step(1.0 / 240.0, m); }; step(&mut l, &mut m, &mut i, 900); l.ui = crate::spring::Fade::at(0.0); let mut film = Film::new("lock", LW, LH);
    for f in 0..(24.0 * 60.0) as usize { let now = m.now; match f { 30 => l.ui.go(1.0, 500.0, 0.0), 180 => { if let Some(h) = l.hits.iter().find(|h| h.1 == LAct::More) { m.press = Some(Press { up: Some(now + 0.12), ..Press::new(h.0.cx(), h.0.cy(), now) }); } l.menu.go(1.0, 130.0, 0.0); } 330 => l.menu.go(0.0, 100.0, 0.0), 390 => l.show_art(false),
            480 | 508 | 536 | 564 => l.wheel(-1.0, now), 690 | 712 | 734 | 756 => l.wheel(1.0, now), 1080 => { m.scan(Scan::Wait); l.big = Big::In(now); } 1160 => m.scan(Scan::Seen), 1195 => { m.scan(Scan::Yes); l.close_big(now, false); l.unlock(700.0); } 1285 => m.scan(Scan::Open), _ => {} }
        if let Some(t) = &mut m.progs[0].t { *t = 0.62 + f as f32 * 0.0002; } step(&mut l, &mut m, &mut i, 4);
        let t = g.target(&c, LW, LH).unwrap(); let list = record(&g, &c, &t, &mut gl, |p| { l.draw(p, &m, w, h); l.draw_big(p, &m, w / 2.0, 12.0, 66.0); i.draw(p, &m, w / 2.0, 12.0, 66.0); l.back(&m, w, h) }).unwrap().expect("glass"); unsafe { c.SetTarget(None) };
        film.frame(&g, |p| { p.image(&back, r(0.0, 0.0, w, h), 0.0, 1.0); p.replay(&list) }); }
    film.end();
}
