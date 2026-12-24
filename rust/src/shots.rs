//! `fakelock --shots <dir>`: draws scenes off screen to PNG, for comparing with the references. Never shows a window.
use crate::{gfx::*, island::*, model::*, views::*};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
pub fn demo(g: &Gfx, art: Option<&std::path::Path>) -> Model {
    let c = g.ctx().unwrap(); let b = art.and_then(|a| g.load(&c, a, Some((512, 512))).ok());
    let w = |t: f64, s: &str| { let mut at = 0; let mut k = t; let words = s.split_inclusive(' ').map(|x| { let n = x.encode_utf16().count() as u32; let o = (k, k + 0.35, at, n); at += n; k += 0.35; o }).collect(); Line { t, end: t + 4.0, text: s.into(), words } };
    Model { clock: Clock { y: 2026, mo: 11, d: 25, h: 9, mi: 41, s: 0, wd: 2 }, accent: b.as_ref().map_or(BLUE, |b| accent(g, b)), art: b,
        media: Some(Media { app: "ytm-rs".into(), title: "Test song".into(), artist: "Test artist".into(), playing: true, pos: 57.0, end: 175.0, at: 0.0, rate: 1.0, ..Default::default() }),
        lines: vec![w(50.0, "The first line of this test"), w(56.0, "A second line that is being sung"), w(60.0, "Here comes line number three"), w(64.0, "Line four waits its turn"), w(68.0, "And the last one")],
        agents: vec![Agent { id: "claude".into(), name: "Claude".into(), steps: vec![("Read ReleaseNotes.md".into(), true), ("Edit Hero.swift".into(), false)], file: Some(("Source.swift".into(), 24, 6)), saving: true, ..Default::default() }],
        call: Some(Call { app: "WhatsApp".into(), who: "Launch review".into(), phase: Phase::Active, since: -65.0, muted: false, can_mute: true, can_end: true, can_answer: false, quiet: false }), cal_on: true,
        events: { let d = days(2026, 11, 25) * 86400; vec![Event { start: d + 54000, end: d + 56700, title: "Design sync".into(), all_day: false, link: None }, Event { start: d + 57600, end: d + 61200, title: "Launch review".into(), all_day: false, link: None }] },
        weather: Some(Weather { temp: 31.0, code: 2, text: "Partly cloudy".into(), aqi: Some(28), sunset: "19:12".into(), rain: Some(60.0) }), battery: Some((80, false)), ..Default::default() }
}
/// empty space round what is drawn on a page, in px: left, top, right, bottom. The four should be the same
fn gaps(g: &Gfx, c: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext, b: &Bmp, q: R, rad: f32) -> [i32; 4] {
    let (w, _, px) = g.pixels(c, b).unwrap(); let (x0, y0, x1, y1) = (q.x.round() as i32, q.y.round() as i32, (q.x + q.w).round() as i32, (q.y + q.h).round() as i32); let mut o = [i32::MAX; 4];
    // the rounded corners show the background: leave out what is outside the shape
    let rad = rad.min(q.h / 2.0); for y in y0 + 2..y1 - 2 { for x in x0 + 2..x1 - 2 { let (dx, dy) = ((q.x + rad - x as f32).max(x as f32 - q.x - q.w + rad).max(0.0), (q.y + rad - y as f32).max(y as f32 - q.y - q.h + rad).max(0.0)); if dx * dx + dy * dy > (rad - 3.0) * (rad - 3.0) { continue; } let i = (y as u32 * w + x as u32) as usize * 4; if px[i].max(px[i + 1]).max(px[i + 2]) > 24 { o = [o[0].min(x - x0), o[1].min(y - y0), o[2].min(x1 - 1 - x), o[3].min(y1 - 1 - y)]; } } } o
}
pub fn canvas(g: &Gfx, w: u32, h: u32, path: &std::path::Path, bg: (f32, f32, f32), draw: impl FnOnce(&Pen)) {
    let c = g.ctx().unwrap(); let t = g.target(&c, w, h).unwrap();
    unsafe { c.SetTarget(&t); c.BeginDraw(); c.Clear(Some(&D2D1_COLOR_F { r: bg.0, g: bg.1, b: bg.2, a: 1.0 })); draw(&Pen::new(g, &c)); if let Err(e) = c.EndDraw(None, None) { eprintln!("draw: {e}"); } }
    g.save(&c, &t, path, false).unwrap();
}
pub fn lock(g: &Gfx, dir: &std::path::Path, wall: &std::path::Path, art: Option<&std::path::Path>, glass: bool) {
    use crate::lock::*; std::fs::create_dir_all(dir).unwrap(); let mut m = demo(g, art); let c = g.ctx().unwrap(); let (w, h) = std::env::var("FAKELOCK_SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1920u32, 1080u32)); let mut l = Lock::new();
    l.wall = g.load(&c, wall, Some((w, h))).ok(); l.blur = l.wall.as_ref().and_then(|b| blurred_copy(g, b, w / 4, h / 4, 14.0).ok()); l.art = m.art.as_ref().and_then(|a| artwork(g, a, w, h).ok()); l.name = "Test".into(); l.avatar = art.and_then(|a| g.load(&c, a, Some((128, 128))).ok());
    let gl = std::cell::RefCell::new(if glass { crate::glass::now(g, w, h).map(|x| x.on(g, l.wall.as_ref())) } else { None });
    let settle = |l: &mut Lock, m: &Model| for _ in 0..300 { l.step(1.0 / 144.0, m); }; let shot = |l: &mut Lock, m: &Model, n: &str| { let (ww, hh) = (w as f32, h as f32); let mut gl = gl.borrow_mut(); let Some(gl) = gl.as_mut() else { return canvas(g, w, h, &dir.join(n), (0.0, 0.0, 0.0), |p| l.draw(p, m, ww, hh)) };
        let t = g.target(&c, w, h).unwrap(); let list = record(g, &c, &t, gl, |p| { l.draw(p, m, ww, hh); l.back(m, ww, hh) }).unwrap().expect("glass"); unsafe { c.SetTarget(None) }; canvas(g, w, h, &dir.join(n), (0.0, 0.0, 0.0), |p| p.replay(&list)); };
    // FAKELOCK_FILM: 60 pictures a second of cards and buttons in motion instead of single pages
    if std::env::var_os("FAKELOCK_FILM").is_some() {
        m.call = None; m.awake = Some(-2500.0); m.timer = Some((1470.0, 1500.0)); m.agents = vec![Agent { id: "claude".into(), name: "Claude".into(), since: m.now - 65.0, ..Default::default() }]; m.progs = vec![Prog { id: "a".into(), title: "Downloading".into(), sub: String::new(), t: Some(0.62), done: false, at: -9.0, from: 0.0 }]; m.track(&[Live::Ai, Live::Prog]); settle(&mut l, &m); m.queue = ["Cruel Test", "Levitating Test", "A song with a very long name that cannot fit in one row of the list", "Four", "Five", "Six", "Seven", "Eight"].iter().enumerate().map(|(i, s)| Next { title: s.to_string(), artist: "Test artist".into(), art: if i % 2 == 0 { m.art.clone() } else { None } }).collect(); let part: Vec<usize> = std::env::var("FAKELOCK_FILM").unwrap().split('-').filter_map(|n| n.parse().ok()).collect();
        for f in 0..720usize {
            if let Some(x) = gl.borrow_mut().as_mut() { x.sheet.a = ((f as f32 - 40.0) / 18.0).clamp(0.0, 1.0); }
            let mut hit = |l: &Lock, m: &mut Model, a: LAct| if let Some(h) = l.hits.iter().find(|h| h.1 == a) { m.press = Some(Press { x: h.0.cx(), y: h.0.cy(), at: m.now, up: Some(m.now + 0.12) }); };
            match f { 90 | 120 | 150 | 180 => l.wheel(-1.0, m.now), 240 => hit(&l, &mut m, LAct::V(Act::TimerPause)), 285 => { hit(&l, &mut m, LAct::AwakeOff); m.awake = None; } 330 | 350 | 370 | 390 => l.wheel(1.0, m.now), 440 => l.show_art(true), 510 => hit(&l, &mut m, LAct::V(Act::Toggle)), 550 => { hit(&l, &mut m, LAct::More); l.outs = vec![("Speakers (Realtek Audio)".into(), String::new(), true)]; l.menu.go(1.0, 130.0, 0.0); } 610 => l.menu.go(0.0, 100.0, 0.0), 640 => { l.side(1); l.take(Grab::Tabs(0, false), 1.0); } 660..=679 => { l.grab = Some(Grab::Tabs(1, true)); l.spot.drag(1.0 + (f - 660) as f64 / 19.0); } 688 => { l.grab = None; l.spot.let_go(2.0); l.side(2); } 480 => l.take(Grab::Volume, l.volume), 481..=500 => l.volume = (l.volume - 0.012).max(0.2), 505 => { l.grab = None; l.knob.let_go(0.0); } _ => {} }
            m.now += 1.0 / 60.0; l.step(1.0 / 60.0, &m); if (part[0]..part[1]).contains(&f) { shot(&mut l, &m, &format!("f{f:03}.png")); } else { let c = g.ctx().unwrap(); let t = g.target(&c, 8, 8).unwrap(); unsafe { c.SetTarget(&t); c.BeginDraw(); l.draw(&Pen::new(g, &c), &m, w as f32, h as f32); let _ = c.EndDraw(None, None); } }
        }
        return;
    }
    m.mouse = Some(90); m.call = None; settle(&mut l, &m); shot(&mut l, &m, "lock1.png"); m.awake = Some(-2500.0); m.timer = Some((1470.0, 1500.0)); l.say = Say::Entry; l.pw = "12345".into(); settle(&mut l, &m); shot(&mut l, &m, "lock2.png"); let keep = m.now; m.agents = vec![Agent { id: "claude".into(), name: "Claude".into(), since: m.now - 65.0, ..Default::default() }]; m.progs = vec![Prog { id: "a".into(), title: "Downloading".into(), sub: String::new(), t: Some(0.62), done: false, at: -9.0, from: 0.0 }]; m.rec = Some(m.now - 12.0); m.track(&[Live::Ai, Live::Prog, Live::Rec]); settle(&mut l, &m); shot(&mut l, &m, "stack0.png"); for n in [1, 2, 3, 4] { l.wheel(-1.0, m.now); settle(&mut l, &m); if n != 4 { shot(&mut l, &m, &format!("stack{n}.png")); } } m.buds_on = Some(("Buds3 Pro".into(), Some(82), m.now)); settle(&mut l, &m); l.fold.set(0.0); settle(&mut l, &m); shot(&mut l, &m, "lock5.png");
    l.fold.set(6.5); shot(&mut l, &m, "tuck0.png"); l.fold.set(7.0); shot(&mut l, &m, "tuck1.png"); l.fold.set(6.0); l.face = true; m.asks = vec![Ask { id: 1, tool: "Bash".into(), what: "npm run build -- --production && git status --short".into()}]; settle(&mut l, &m); shot(&mut l, &m, "ask0.png"); m.ready = true; settle(&mut l, &m); shot(&mut l, &m, "ask1.png"); m.asks[0].what = "cp C:/Users/test/projects/some-long-folder-name/target/release/fakelock.exe D:/backup-of-everything/fakelock-new.exe".into(); shot(&mut l, &m, "ask3.png"); m.asks[0].what = "cp target/release/build-output/fakelock-something-long/bin/fakelock.exe ".repeat(3); l.fold.set(0.0); settle(&mut l, &m); shot(&mut l, &m, "ask2.png"); m.ready = false; m.asks.clear(); m.buds_on = None; settle(&mut l, &m); l.big = Big::In(m.now); m.now += 0.5; shot(&mut l, &m, "lock6.png"); l.big = Big::Off; m.now = keep;
    // every password box and clock colour of Settings, and the open lock that waits for a key
    { let mut o = Model { scan: (Scan::Yes, m.now - 1.0, Scan::Seen, m.now - 2.0), ready: true, clock: m.clock, now: m.now, ..Default::default() }; let (say, pw) = (l.say, std::mem::take(&mut l.pw)); l.say = Say::Open; settle(&mut l, &o); shot(&mut l, &o, "open.png"); o.ready = false; o.scan = (Scan::Rest, 0.0, Scan::Rest, 0.0); l.say = Say::Entry; l.pw = "1234".into();
      for (n, (b, c, flat)) in [(Boxed::Glass, None, false), (Boxed::Frosted, None, true), (Boxed::Clear, Some(C::rgb(0xFF7AB8)), false), (Boxed::Dark, Some(C::rgb(0xFFD95A)), false)].into_iter().enumerate() { l.boxed = b; l.color = c; l.flat = flat; settle(&mut l, &o); shot(&mut l, &o, &format!("style{n}.png")); }
      l.boxed = Boxed::Glass; l.color = None; l.flat = false; l.say = say; l.pw = pw; }
    l.show_art(true); settle(&mut l, &m); shot(&mut l, &m, "lock3.png"); l.toggle(1); settle(&mut l, &m); shot(&mut l, &m, "lock4.png");
    m.queue = ["Cruel Test", "Levitating Test", "A song with a very long name that cannot fit in one row of the list", "Four", "Five", "Six", "Seven", "Eight"].iter().enumerate().map(|(i, s)| Next { title: s.to_string(), artist: "Test artist".into(), art: if i % 2 == 0 { m.art.clone() } else { None } }).collect(); if let Some(k) = &mut m.media { k.shuffle = Some(true); k.repeat = Some(0); }
    l.toggle(2); settle(&mut l, &m); shot(&mut l, &m, "queue.png"); l.toggle(0); l.outs = vec![("Speakers (Realtek Audio)".into(), String::new(), true), ("Headphones (Buds)".into(), String::new(), false)]; l.menu.go(1.0, 130.0, 0.0); settle(&mut l, &m); shot(&mut l, &m, "menu.png"); l.menu = crate::spring::Fade::at(0.0); l.show_art(false); settle(&mut l, &m);
    // the list moves up by two; a card comes out from under the player; a digit rolls
    canvas(g, 1200, 1100, &dir.join("motion.png"), (0.0, 0.0, 0.0), |p| { let crop = |p: &Pen, l: &mut Lock, m: &Model, n: usize, x: f32, y: f32, ww: f32, hh: f32, at: (f32, f32)| p.moved(at.0 + n as f32 * ww, at.1, || p.clip(r(0.0, 0.0, ww, hh), || p.moved(-x, -y, || l.draw(p, m, w as f32, h as f32))));
        l.show_art(true); l.side(2); settle(&mut l, &m); let old = m.queue.clone(); m.queue.drain(..2); l.set_queue(old, &m.queue); for n in 0..4 { for _ in 0..12 { l.step(1.0 / 144.0, &m); } crop(p, &mut l, &m, n, 1060.0, 60.0, 300.0, 500.0, (0.0, 0.0)); }
        l.show_art(false); m.awake = None; m.timer = None; m.live.clear(); settle(&mut l, &m); m.timer = Some((m.now + 1500.0, 1500.0)); for n in 0..3 { for _ in 0..9 { l.step(1.0 / 144.0, &m); m.now += 1.0 / 144.0; } crop(p, &mut l, &m, n, 780.0, 640.0, 360.0, 260.0, (0.0, 510.0)); }
        settle(&mut l, &m); for n in 0..3 { m.timer = Some((m.now + 1460.98 - n as f64 * 0.05, 1500.0)); crop(p, &mut l, &m, n, 780.0, 640.0, 360.0, 260.0, (0.0, 800.0)); } });
}
/// the date pages with no event and with one, the file drop zone, and the big Face ID: scanning, not recognised, gone
fn few(g: &Gfx, dir: &std::path::Path, d: &Model) {
    // Face ID setup: start, two directions done, rings, tick
    let pic = d.art.clone(); canvas(g, 1700, 500, &dir.join("enroll.png"), (0.06, 0.04, 0.82), |p| { let u = 31.0; let mut e = Model { now: 100.0, ..Default::default() }; for (n, (dirs, end)) in [(0, None), (3, None), (15, Some(0.7)), (15, Some(2.0))].into_iter().enumerate() { e.enroll = Some(Enroll { at: 0.0, pic: pic.clone(), soft: pic.as_ref().and_then(|a| blurred_copy(g, a, 270, 270, 16.0).ok()), dirs: std::array::from_fn(|i| (dirs >> i & 1 == 1).then_some(1.0)), center: n > 0, end: end.map(|t| (true, 100.0 - t)) }); let q = r(20.0 + 420.0 * n as f32, 20.0, 11.85 * u, 14.2 * u); crate::material::paint(p, q, 1.55 * u, crate::material::Kind::Island, 1.0); let mut h = vec![]; Ui { p, m: &e, u, hits: &mut h, hover: None, note: None, age: 9999.0 }.draw(View::Enroll, q); } });
    let u = 62.0; canvas(g, 2160, 1500, &dir.join("few.png"), (0.06, 0.04, 0.82), |p| {
        for n in 0..2 { for (k, v) in [View::Home, View::Calendar, View::Tray].into_iter().enumerate() { let mut m = Model { media: d.media.clone(), art: d.art.clone(), accent: d.accent, clock: d.clock, events: d.events.iter().take(n).cloned().collect(), ..Default::default() }; m.cal_on = true; m.drag = n == 1; let mut i = Island::new(); i.go(v, &m); for _ in 0..288 { m.now += 1.0 / 144.0; i.step(1.0 / 144.0, &m); } i.draw(p, &m, 540.0 + 1080.0 * n as f32, [20.0, 460.0, 1100.0][k], u); } }
    });
    use crate::lock::*; let mut m = Model::default(); m.scan = (Scan::Wait, 0.0, Scan::Rest, 0.0); let mut l = Lock::new(); l.name = "Test".into(); canvas(g, 1600, 400, &dir.join("big.png"), (0.1, 0.2, 0.3), |p| for (n, (b, t)) in [(Big::In(0.0), 0.05), (Big::In(0.0), 0.15), (Big::In(0.0), 0.4), (Big::In(0.0), 1.1), (Big::Fail(0.0), 0.07), (Big::Fail(0.0), 0.15), (Big::Fail(0.0), 0.5), (Big::Out(0.0, 1.0, true), 0.08)].into_iter().enumerate() { l.big = b; m.now = t; l.draw_big(p, &m, 100.0 + 200.0 * n as f32, 0.0, 80.0); });
}
/// a long song title, and notifications: real app icons, no icon, a long name
fn said(g: &Gfx, dir: &std::path::Path, d: &Model) {
    let u = 62.0; let c = g.ctx().unwrap(); canvas(g, 1800, 700, &dir.join("said.png"), (0.06, 0.04, 0.82), |p| {
        let mut m = Model { media: d.media.clone().map(|k| Media { title: "Say Something (Official Video)".into(), artist: "A Great Big World, Christina Aguilera".into(), ..k }), art: d.art.clone(), accent: d.accent, clock: d.clock, ..Default::default() };
        for (n, t) in ["Say Something (Official Video)", "A Much Longer Song Title That Cannot Fit"].into_iter().enumerate() { m.media.as_mut().unwrap().title = t.into(); let mut i = Island::new(); i.go(View::Player, &m); for _ in 0..288 { m.now += 1.0 / 144.0; i.step(1.0 / 144.0, &m); } i.draw(p, &m, 450.0 + 900.0 * n as f32, 10.0, u); }
        for (n, (app, id)) in [("WhatsApp", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), ("Settings", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"), ("Discord", ""), ("Windows Security and Virus Protection", "")].into_iter().enumerate() {
            let pic = if id.is_empty() { 0 } else { crate::sys::app_icon(&id.into()) }; let icon = if pic != 0 { g.from_hbitmap(&c, pic).ok() } else { None }; let col = icon.as_ref().map_or(C::rgb(0xBF5AF2), |b| accent(g, b));
            let mut m = Model { toast_c: col, toast_icon: icon, ..Default::default() }; m.note = Some(Shown::new(Note::Toast(app.into(), "Sender".into(), "Text".into()), 0.0, 9.0)); let mut i = Island::new();
            for f in 0..90 { m.now = f as f64 / 144.0; i.go(View::Note, &m); i.step(1.0 / 144.0, &m); if f == 45 { i.draw(p, &m, 450.0 + 900.0 * (n % 2) as f32, 360.0 + 170.0 * (n / 2) as f32, u); } } }
    });
}
/// the side balls: music, then a timer, a recording, a notification, the microphone, and all of it leaving again
fn live(g: &Gfx, dir: &std::path::Path, d: &Model) {
    let mut m = Model { media: d.media.clone(), art: d.art.clone(), accent: d.accent, agents: vec![Agent { id: "claude".into(), name: "Claude".into(), since: -65.0, ..Default::default() }], ..Default::default() }; let mut i = Island::new(); let (u, w, h) = (40.0, 600u32, 56u32); let mut shots: Vec<(f64, usize)> = vec![];
    let steps: [(f64, u8); 9] = [(0.3, 0), (1.3, 1), (2.5, 2), (3.7, 3), (4.9, 4), (6.1, 5), (7.3, 6), (8.5, 7), (9.7, 8)]; for (n, s) in steps.iter().enumerate() { for ms in [0.06, 0.12, 0.2, 0.3, 0.45, 1.0] { shots.push((s.0 + ms, n)); } }
    canvas(g, w * 6, h * 9, &dir.join("live.png"), (0.06, 0.04, 0.82), |p| { let (mut k, mut next, mut on) = (0, 0, vec![Live::Media]);
        for f in 0..(11.0 * 144.0) as i32 { m.now = f as f64 / 144.0; while k < steps.len() && m.now >= steps[k].0 { match steps[k].1 { 0 => {} 1 => { m.timer = Some((m.now + 900.0, 900.0)); m.timer_total = 900.0; on.push(Live::Timer) } 2 => { m.rec = Some(m.now); on.push(Live::Rec) } 3 => on.push(Live::Ai), 4 => m.private = Some((ORANGE, m.now)), 5 => m.toast = Some(9.0), 6 => { m.toast = None; m.private = None; } 7 => { m.rec = None; on.retain(|k| *k != Live::Rec); } _ => on = vec![Live::Media] } k += 1; }
            m.track(&on); let v = match m.order()[0] { Live::Rec => View::Rec, Live::Ai => View::Agent, Live::Timer => View::Timer, _ => View::Music }; i.go(v, &m); i.step(1.0 / 144.0, &m);
            while next < shots.len() && m.now >= shots[next].0 { let (x, y) = ((next % 6) as f32 * w as f32, (next / 6) as f32 * h as f32); i.draw(p, &m, x + w as f32 / 2.0, y + 6.0, u); next += 1; } } });
    // a finished copy, small and open, and the ruler after a flick
    canvas(g, 600 * 6, 200, &dir.join("done.png"), (0.06, 0.04, 0.82), |p| for (j, open) in [false, true].into_iter().enumerate() { let mut m = Model { progs: vec![Prog { id: "a".into(), title: "Quick Share".into(), sub: String::new(), t: Some(1.0), done: true, at: 0.5, from: 0.9 }], ..Default::default() }; let mut i = Island::new(); let t = [0.6, 0.72, 0.85, 1.0, 1.3, 1.9]; let mut n = 0;
        for f in 0..288 { m.now = f as f64 / 144.0; i.go(if m.now < 0.5 { if open { View::ProgX } else { View::Prog } } else if open { View::ProgDoneX } else { View::ProgDone }, &m); i.step(1.0 / 144.0, &m); while n < 6 && m.now >= t[n] { i.draw(p, &m, n as f32 * 600.0 + 300.0, 8.0 + j as f32 * 60.0, u); n += 1; } } });
}
pub fn run(g: &Gfx, dir: &std::path::Path, art: Option<&std::path::Path>) {
    std::fs::create_dir_all(dir).unwrap(); let u = 62.0; let mut m = demo(g, art);
    // FAKELOCK_TOUR: the film of the welcome tour (installer/art.ps1): the island opens, the tab bar drops out, its glass drop is pulled about, and it closes
    if std::env::var_os("FAKELOCK_TOUR").is_some() {
        let c = g.ctx().unwrap(); let (w, h) = (1744, 690); let b = g.load(&c, std::path::Path::new(&std::env::var_os("FAKELOCK_WALL").unwrap()), Some((w, h))).unwrap(); let mut i = Island::new(); m.call = None; m.agents.clear(); m.clear = 0.6; m.cal_on = false; i.film = true;
        if let Some(k) = &mut m.media { k.title = "Golden Hour".into(); k.artist = "Any music app".into(); } i.go(View::Music, &m); for _ in 0..720 { i.step(1.0 / 180.0, &m); }
        let ease = |f: usize, a: usize, n: usize| { let t = ((f - a) as f64 / n as f64).min(1.0); t * t * (3.0 - 2.0 * t) };
        for f in 0..450 { match f { 36 => { i.go(View::Player, &m); } 128 => { i.held = true; i.tab.press(); } 134..=164 => i.tab.drag(ease(f, 134, 30) * 1.45), 165..=189 => i.tab.drag(1.45 - ease(f, 165, 24) * 1.1), 190..=219 => i.tab.drag(0.35 + ease(f, 190, 28) * 1.65), 224 => { i.held = false; i.tab.let_go(2.0); i.go(View::Grid, &m); } 300 => { i.tab.let_go(0.0); i.go(View::Player, &m); } 385 => { i.go(View::Music, &m); } _ => {} }
            for _ in 0..3 { m.now += 1.0 / 180.0; i.step(1.0 / 180.0, &m); } canvas(g, w, h, &dir.join(format!("i{f:03}.png")), (0.0, 0.0, 0.0), |p| { p.image(&b, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); i.draw(p, &m, w as f32 / 2.0, 32.0, 80.0); }); } return;
    }
    // FAKELOCK_FILM: 60 pictures a second of pages, tabs and sliders in motion, over the picture FAKELOCK_WALL
    if let Some(wall) = std::env::var_os("FAKELOCK_WALL") {
        let part: Vec<usize> = std::env::var("FAKELOCK_FILM").unwrap_or("0-420".into()).split('-').filter_map(|x| x.parse().ok()).collect(); let c = g.ctx().unwrap(); let b = g.load(&c, std::path::Path::new(&wall), Some((1200, 675))).unwrap(); let mut i = Island::new(); let u = 54.0; m.clear = std::env::var("FAKELOCK_CLEAR").ok().and_then(|x| x.parse().ok()).unwrap_or(0.6);
        for f in 0..420 { match f { 20 => { i.go(View::Home, &m); } 110 => { i.held = true; i.tab.press(); } 118..=139 => i.tab.drag((f - 118) as f64 / 21.0 * 3.0), 146 => { i.held = false; i.tab.let_go(3.0); i.go(View::Grid, &m); } 200 => { i.go(View::Tray, &m); } 250 => { i.go(View::Player, &m); } 300 => { m.knob = crate::drop::Knob::at(0.3); m.knob.press(); m.seek = Some(0.3); } 301..=335 => m.seek = Some(0.3 + (f - 300) as f32 * 0.012), 340 => { m.knob.let_go(0.0); m.seek = None; } 375 => { i.go(View::Idle, &m); } _ => {} }
            for _ in 0..3 { m.now += 1.0 / 180.0; i.step(1.0 / 180.0, &m); m.knob.step(1.0 / 180.0); } if (part[0]..part[1]).contains(&f) { canvas(g, 1200, 675, &dir.join(format!("i{f:03}.png")), (0.0, 0.0, 0.0), |p| { p.image(&b, r(0.0, 0.0, 1200.0, 675.0), 0.0, 1.0); i.draw(p, &m, 600.0, 8.0, u); }); } } return;
    }
    m.clock = Clock { y: 2026, mo: 12, d: 24, h: 18, mi: 0, s: 0, wd: 3 }; m.unix = m.local(); m.reminders = vec![crate::needs::Reminder { at: m.unix, text: "Call mom".into() }, crate::needs::Reminder { at: m.unix + 54000, text: "Hand in the lab report".into() }]; m.typed = "Buy milk 8pm".into(); m.hung = Some(crate::needs::Hung { hwnd: 0, pid: 0, name: "Microsoft Word".into() }); m.qr = crate::needs::qr("https://example.com/a/long/link?with=many");
    m.light = Some((2, 6)); let mut rows = String::new(); m.timer = Some((754.0, 900.0)); m.timer_total = 900.0; m.progs = vec![Prog { id: "a".into(), title: "Downloading".into(), sub: String::new(), t: Some(0.62), done: false, at: -9.0, from: 0.0 }]; for v in [View::TimerX, View::TimerSet, View::ProgX, View::Timer, View::Prog, View::Rec, View::Agent, View::Music, View::Player, View::Home, View::Lyrics, View::Agents, View::Calendar, View::CallCard, View::Grid, View::Tray, View::Clips, View::Note, View::Idle, View::Keys, View::Need, View::Due, View::Hung, View::Remind, View::Qr] {
        if v == View::Note { m.note = Some(Shown::new(Note::Volume(0.62, false), -5.0, 9.0)); }
        let mut i = Island::new(); i.go(v, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); }
        let q = i.rect(530.0, 20.0, u); let c = g.ctx().unwrap(); let b = g.target(&c, 1060, 640).unwrap(); unsafe { c.SetTarget(&b); c.BeginDraw(); c.Clear(Some(&D2D1_COLOR_F { r: 0.06, g: 0.04, b: 0.82, a: 1.0 })); i.draw(&Pen::new(g, &c), &m, 530.0, 20.0, u); let _ = c.EndDraw(None, None); }
        g.save(&c, &b, &dir.join(format!("{v:?}.png")), false).unwrap(); if v.big() || v.page() { rows.push_str(&format!("{v:?}: {:?}\n", gaps(g, &c, &b, q, v.size(&m).2 * u))); }
    }
    // what the empty island shows, and the change from one to the next
    canvas(g, 1500, 560, &dir.join("glance.png"), (0.06, 0.04, 0.82), |p| { use crate::glance::Glance::*; m.mouse = Some(90);
        for (n, k) in [Date, Weather, Umbrella, Sunset, Next, Laptop, Mouse].into_iter().enumerate() { m.glance = Some((k, None, -9.0)); let mut i = Island::new(); i.go(View::Glance, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, 200.0 + 360.0 * (n % 4) as f32, 30.0 + 110.0 * (n / 4) as f32, 68.0); }
        for (n, t) in [0.05, 0.12, 0.2, 0.3, 0.4, 0.5].into_iter().enumerate() { m.glance = Some((Weather, Some(Date), m.now - t)); let mut i = Island::new(); i.go(View::Glance, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, 200.0 + 360.0 * (n % 4) as f32, 290.0 + 110.0 * (n / 4) as f32, 68.0); } m.glance = None;
    });
    // the calendar: what comes next, a pressed day, another month
    { let mut m = Model { clock: Clock { y: 2026, mo: 12, d: 23, h: 19, mi: 0, s: 0, wd: 2 }, cal_on: true, ..Default::default() }; let t = m.today() * 86400; let e = |d: i64, h: i64, s: &str| Event { start: t + d * 86400 + h * 3600, end: t + d * 86400 + if h == 0 { 86400 } else { h * 3600 + 5400 }, title: s.into(), all_day: h == 0, link: None };
      m.events = vec![e(0, 0, "Lab week"), e(0, 20, "Homework"), e(1, 20, "Homework"), e(3, 9, "Strength test (torsion)"), e(5, 14, "Study group"), e(14, 0, "Holiday")];
      canvas(g, 2500, 560, &dir.join("calendar.png"), (0.06, 0.04, 0.82), |p| for (n, (d, mo)) in [(None, 0), (Some(3), 0), (None, 1)].into_iter().enumerate() { m.day = d.map(|d| m.today() + d); m.month = mo; let mut i = Island::new(); i.go(View::Calendar, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, 420.0 + 825.0 * n as f32, 20.0, 54.0); }); }
    // the tools beside a calendar, and without one
    canvas(g, 1500, 420, &dir.join("tools.png"), (0.06, 0.04, 0.82), |p| for (n, x) in [(1, 460.0), (0, 1200.0)] { m.cal_on = n == 1; let mut i = Island::new(); i.go(View::Grid, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, x, 20.0, 54.0); }); m.cal_on = false;
    // what waits for a click, and its pages with the longest texts
    canvas(g, 1500, 1000, &dir.join("needs.png"), (0.06, 0.04, 0.82), |p| { use crate::needs::*; let mut m = Model { clock: Clock { y: 2026, mo: 12, d: 24, h: 18, mi: 0, s: 0, wd: 3 }, ..Default::default() }; m.unix = m.local(); let t = m.unix;
        let mut one = |m: &Model, v: View, x: f32, y: f32| { let mut i = Island::new(); i.go(v, m); for _ in 0..400 { i.step(1.0 / 144.0, m); } i.draw(p, m, x, y, 48.0); };
        m.code = Some(("1".into(), 9.0)); one(&m, View::Need, 180.0, 20.0); m.code = None; m.meet = Some((t + 90, String::new())); one(&m, View::Need, 520.0, 20.0); m.meet = Some((t, String::new())); one(&m, View::Need, 860.0, 20.0); m.meet = None; m.hung = Some(Hung { hwnd: 0, pid: 0, name: "Adobe Photoshop 2026 Extended".into() }); one(&m, View::Need, 1220.0, 20.0);
        one(&m, View::Hung, 260.0, 110.0); m.hung_sure = true; one(&m, View::Hung, 740.0, 110.0); one(&m, View::Remind, 1220.0, 110.0); m.reminders = vec![Reminder { at: t, text: "Bring the laptop, the charger and all printed notes to lab".into() }]; one(&m, View::Need, 180.0, 280.0); one(&m, View::Due, 740.0, 280.0);
        m.typed = "call mom".into(); one(&m, View::Remind, 1220.0, 280.0); for k in 1..6 { m.reminders.push(Reminder { at: t + k * 70_000, text: "Bring the laptop, the charger and all notes".into() }); } m.typed = "Bring the laptop, the charger and all printed notes tomorrow 9am".into(); one(&m, View::Remind, 260.0, 480.0); m.qr = qr("https://example.com/a/long/link?with=many"); one(&m, View::Qr, 740.0, 480.0); });
    // the clipboard shelf, narrow and wide, and the dot in the idle pill and beside a song
    canvas(g, 1700, 640, &dir.join("clips.png"), (0.06, 0.04, 0.82), |p| {
        use crate::clip::*; m.cal_on = false; push(&mut m.clips, What::Text("https://example.com/a/long/link?with=many&parts=in-it".into())); push(&mut m.clips, What::Text("fn main() {\n    println!(\"hello\");\n}\n".into())); push(&mut m.clips, What::Text("Meet at the library at 3 pm. Bring the laptop, the charger and the printed notes for the group project.".into())); push(&mut m.clips, What::Picture(std::sync::Arc::new(test_picture(400, 200)))); let _ = pin(&mut m.clips, 3); m.clips.swap(0, 1);
        if let What::Picture(d) = &m.clips[0].what { let b = g.decode(p.c, &bmp(d).unwrap(), Some((480, 480))).unwrap(); m.clips[0].small = Some(b); }
        for (n, x) in [(0, 300.0), (1, 1120.0)] { m.cal_on = n == 1; let mut i = Island::new(); i.go(View::Clips, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, x, 20.0, 54.0); }
        for (n, c) in [0xFF9F0A, 0x30D158, 0xFF453A, 0x0A84FF].into_iter().enumerate() { m.private = Some((C::rgb(c), -9.0)); for (k, v) in [View::Idle, View::Music].into_iter().enumerate() { let mut i = Island::new(); i.go(v, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } i.draw(p, &m, 180.0 + 400.0 * n as f32, 400.0 + 110.0 * k as f32, 68.0); } }
        m.private = None; m.cal_on = false;
    });
    std::fs::write(dir.join("gaps.txt"), rows).unwrap(); live(g, dir, &m); few(g, dir, &m); said(g, dir, &m); m.timer = None; m.progs.clear();
    // one row per message, one picture per moment of its timeline
    if let Ok(c) = g.ctx() { m.buds = g.load(&c, std::path::Path::new("buds.png"), Some((160, 160))).ok(); } m.media = None; m.call = None; m.agents.clear();
    let all = vec![Note::Volume(0.62, false), Note::Brightness(0.4), Note::Caps(true), Note::Caps(false), Note::Num(true), Note::Num(false), Note::FnLock(true), Note::FnLock(false), Note::Touchpad(true), Note::Silent(true), Note::Silent(false), Note::Cam(true), Note::Cam(false), Note::Mic(true), Note::Mic(false), Note::Mode(1), Note::Mode(2), Note::Mode(3), Note::Mode(255), Note::Refresh(60, 144), Note::Refresh(144, 60), Note::Light(1), Note::Light(2), Note::Light(3), Note::Input("A".into(), "English – ABC".into()), Note::Input("拼".into(), "简体中文 – 拼音".into()),
        Note::Battery(62, Power::Charging), Note::Battery(18, Power::Low), Note::Battery(62, Power::Unplugged), Note::Net(false, true, "Test network".into()), Note::Net(true, true, String::new()), Note::Net(false, false, String::new()), Note::Online(false), Note::Online(true), Note::Copied(Copied::Text), Note::Copied(Copied::File), Note::Copied(Copied::Screenshot), Note::Buds("Galaxy Buds".into(), Some(80), true), Note::Buds("Galaxy Buds".into(), None, false), Note::MouseLow(20), Note::Text(0xEA8F, WHITE, "Test person".into(), "A message that is a little longer".into())];
    let u = 40.0; let times = [80.0, 200.0, 340.0, 560.0, 1000.0]; let (cw, ch) = (10.2 * u, 2.4 * u);
    for (n, part) in all.chunks(10).enumerate() {
        canvas(g, (cw * times.len() as f32) as u32, (ch * part.len() as f32) as u32, &dir.join(format!("notes{n}.png")), (0.06, 0.04, 0.82), |p| for (y, note) in part.iter().enumerate() {
            m.now = 100.0; m.note = Some(Shown::new(note.clone(), m.now, 9.0)); let mut i = Island::new(); i.go(View::Note, &m); let mut k = 0;
            for f in 0..=1000 { if k < times.len() && f as f64 >= times[k] { i.draw(p, &m, (k as f32 + 0.5) * cw, (y as f32) * ch + 0.2 * u, u); k += 1; } m.now += 0.001; i.step(0.001, &m); }
        });
    }
    // earbuds: a message for each mode, a switch from one to the next while it is up, and the page with its slider in the hand
    let bn = || "Buds4 Pro".to_string();
    canvas(g, (cw * 6.0) as u32, (ch * 8.0) as u32, &dir.join("ears.png"), (0.06, 0.04, 0.82), |p| for y in 0..8u8 {
        let k = y % 4; m.now = 100.0; m.note = Some(Shown::new(Note::Hear(bn(), k, (y != 2).then_some(80)), m.now, 9.0)); let mut i = Island::new(); i.go(View::Note, &m); let from = if y < 4 { 0 } else { 1600 };
        for f in 0..=3200 { if y > 3 && f == from { m.note.as_mut().unwrap().update(Note::Hear(bn(), (k + 1) % 4, Some(80)), m.now, 9.0); i.go(View::Note, &m); } if let Some(n) = [100, 220, 340, 480, 700, 1500].iter().position(|t| from + t == f) { i.draw(p, &m, (n as f32 + 0.5) * cw, y as f32 * ch + 0.2 * u, u); } m.now += 0.001; i.step(0.001, &m); }
    });
    canvas(g, 2300, 1050, &dir.join("ears_page.png"), (0.06, 0.04, 0.82), |p| for n in 0..6 { let bn = || ["Buds4 Pro", "Buds4 Pro", "Redmi Buds 5 Pro", "Redmi Buds 5 Pro", "Buds4 Pro", "soundcore Liberty 4 NC"][n].to_string(); let end = crate::ears::order(&bn()).len() as f64 - 1.0;
        m.now = 100.0; m.note = None; m.mouse = Some(90); m.buds_power = (n != 4).then(|| (bn(), [Some(99), Some(100), (n != 1).then_some(18)])); m.cal_on = n == 5; m.clear = if n == 4 { 0.6 } else { 0.0 }; m.buds_on = Some((bn(), Some(80), 0.0)); m.buds_mode = Some((bn(), 2, None, 0.0)); m.ear = crate::drop::Knob::at(1.0); m.ear_no = if n == 5 { 104.0 } else { 0.0 }; let mut i = Island::new(); i.go(View::Buds, &m); let u = 62.0;
        for f in 0..720 { if n > 0 && n < 5 { match f { 432 => m.ear.press(), 440..=500 if n < 3 => m.ear.drag(1.0 + (f - 440) as f64 / 60.0 * (end - 1.0)), 520 if n == 3 => { m.ear_held = false; m.ear.let_go(end); m.buds_mode = Some((bn(), 1, Some(2), m.now)); } _ => {} } } if f == [719, 470, 500, 560, 719, 719][n] { i.draw(p, &m, if n == 5 { 1790.0 } else { [350.0, 1050.0, 1750.0, 350.0, 1000.0][n] }, if n < 3 { 20.0 } else { 540.0 }, if n == 5 { 58.0 } else { u }); } m.now += 1.0 / 144.0; m.ear.step(1.0 / 144.0); i.step(1.0 / 144.0, &m); }
    });
    canvas(g, (cw * 3.0) as u32, (ch * 2.0) as u32, &dir.join("ears_makes.png"), (0.06, 0.04, 0.82), |p| for (n, name) in ["Buds4 Pro", "Redmi Buds 5 Pro", "soundcore Liberty 4 NC", "AirPods Pro", "WH-1000XM5", "Redmi Buds 5 Pro"].into_iter().enumerate() {
        m.now = 100.0; m.buds_mode = None; m.note = Some(Shown::new(Note::Buds(name.into(), Some(80), n < 5), m.now, 9.0)); let mut i = Island::new(); i.go(View::Note, &m); for _ in 0..1500 { m.now += 0.001; i.step(0.001, &m); } i.draw(p, &m, ((n % 3) as f32 + 0.5) * cw, (n / 3) as f32 * ch + 0.2 * u, u);
    });
    m.note = None; m.cal_on = false; m.clear = 0.0; m.buds_mode = None; m.buds_on = None; m.buds_power = None;
    // Face ID: a match, no match, and the password, one picture per moment
    for (name, end, times) in [("face_yes", Scan::Yes, [0.0, 90.0, 200.0, 300.0, 420.0, 600.0, 760.0, 900.0, 1160.0, 1700.0, 1950.0, 2210.0]), ("face_no", Scan::No, [0.0, 90.0, 200.0, 270.0, 340.0, 410.0, 560.0, 700.0, 940.0, 1100.0, 1250.0, 1500.0]), ("face_typed", Scan::Yes, [0.0, 90.0, 200.0, 300.0, 420.0, 600.0, 760.0, 900.0, 1160.0, 1700.0, 1950.0, 2210.0])] {
        canvas(g, (4.0 * 10.2 * u) as u32, (4.0 * 2.2 * u) as u32, &dir.join(format!("{name}.png")), (0.06, 0.04, 0.32), |p| {
            m.note = None; m.now = 100.0; m.scan = (Scan::Rest, 99.0, Scan::Rest, 99.0); let mut i = Island::new(); i.go(View::Lock, &m); let mut at = 0; let mut cell = |i: &mut Island, m: &Model| { i.draw(p, m, ((at % 4) as f32 + 0.5) * cw, (at / 4) as f32 * 2.2 * u + 0.2 * u, u); at += 1; };
            let run = |i: &mut Island, m: &mut Model, ms: i32| for _ in 0..ms { m.now += 0.001; i.go(View::Lock, m); i.step(0.001, m); };
            run(&mut i, &mut m, 700); cell(&mut i, &m); if name != "face_typed" { m.scan(Scan::Wait); run(&mut i, &mut m, 200); cell(&mut i, &m); run(&mut i, &mut m, 600); m.scan(Scan::Seen); run(&mut i, &mut m, 250); cell(&mut i, &m); run(&mut i, &mut m, 700); cell(&mut i, &m); } else { for _ in 0..3 { cell(&mut i, &m); } }
            m.scan(end); let mut last = 0; for t in times { run(&mut i, &mut m, t as i32 - last); last = t as i32; cell(&mut i, &m); }
        });
    }
    m = demo(g, art);
    // 100 % scaling: the pill is about 25 px high
    m.note = None; for v in [View::Music, View::Home, View::Agents] { let mut i = Island::new(); i.go(v, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); } canvas(g, 460, 190, &dir.join(format!("s100_{v:?}.png")), (0.06, 0.04, 0.82), |p| i.draw(p, &m, 230.0, 4.0, 25.0)); }
    // open and close, one picture per 60 Hz frame like the videos
    m.note = None; let mut i = Island::new(); i.go(View::Music, &m); for _ in 0..400 { i.step(1.0 / 144.0, &m); }
    let mut log = String::new();
    for f in 0..80 { if f == 2 { i.go(View::Player, &m); } if f == 40 { i.go(View::Music, &m); } i.step(1.0 / 60.0, &m); let q = i.rect(0.0, 0.0, 31.0); log += &format!("{f} W{:.0} H{:.0}\n", q.w, q.h); canvas(g, 420, 200, &dir.join(format!("anim{f:03}.png")), (0.06, 0.04, 0.82), |p| i.draw(p, &m, 210.0, 10.0, 31.0)); }
    std::fs::write(dir.join("anim.txt"), log).unwrap();
}
#[cfg(test)] mod tests {
    use super::*;
    /// a made-up call from the first ring to the end, over the picture FAKELOCK_WALL, 10 pictures a second in one sheet
    #[test] #[ignore] fn fake_call() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let g = Gfx::new().unwrap(); let dir = std::path::PathBuf::from(std::env::var_os("FAKELOCK_CALL").expect("a folder")); let c = g.ctx().unwrap(); let (w, h) = (640u32, 260u32); let b = std::env::var_os("FAKELOCK_WALL").and_then(|f| g.load(&c, std::path::Path::new(&f), Some((w, h))).ok());
        let mut m = demo(&g, None); m.call = None; m.agents.clear(); m.live.clear(); m.now = 100.0; m.clear = std::env::var("FAKELOCK_CLEAR").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0); let mut i = Island::new(); i.go(View::Idle, &m); let mut n = 0;
        let call = |p: Phase, at: f64| Some(Call { app: "WhatsApp".into(), who: "Ana Lim".into(), phase: p, since: at, muted: false, can_mute: false, can_end: false, can_answer: false, quiet: false });
        for f in 0..720 { match f { 30 => { m.call = call(Phase::Ringing, m.now); i.go(View::CallCard, &m); } 210 => { m.call = call(Phase::Active, m.now); i.go(View::Call, &m); } 360 => { i.go(View::CallCard, &m); } 480 => { i.go(View::Call, &m); } 540 => { m.call = call(Phase::Ended, m.now); } 660 => { m.was_call = m.call.take(); i.go(View::Idle, &m); } _ => {} }
            for _ in 0..3 { m.now += 1.0 / 180.0; i.step(1.0 / 180.0, &m); }
            if f % 6 == 0 && (24..120).contains(&f) || f % 6 == 0 && (204..264).contains(&f) || f % 6 == 0 && (354..420).contains(&f) || f % 6 == 0 && (474..720).contains(&f) { canvas(&g, w, h, &dir.join(format!("c{n:03}.png")), (0.9, 0.9, 0.9), |p| { if let Some(b) = &b { p.image(b, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); } i.draw(p, &m, 320.0, 8.0, 40.0); }); n += 1; } }
        m.call = None; m.agents = demo(&g, None).agents; m.agents[0].tokens = Some(31_200_000); m.agents[0].since = m.now - 754.0; let c = m.agents[0].clone();
        for (n, (v, w, k)) in [(View::Agent, Work::Working, 0), (View::Agent, Work::Approval, 0), (View::Agent, Work::Input, 0), (View::Agent, Work::Working, 1), (View::Agents, Work::Working, 0)].into_iter().enumerate() { m.agents = vec![Agent { work: w, tokens: c.tokens.filter(|_| k == 0), ..c.clone() }]; let mut i = Island::new(); i.go(v, &m); for _ in 0..600 { i.step(1.0 / 180.0, &m); } canvas(&g, 640, 300, &dir.join(format!("a{n}.png")), (0.1, 0.45, 0.5), |p| i.draw(p, &m, 320.0, 4.0, 40.0)); }
    }
}
