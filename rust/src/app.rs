//! Windows and the main loop. The thread sleeps in MsgWait until an event, a deadline, or a running animation needs it.
use crate::{auth, events::*, gfx::*, island::*, lock::*, media, model::*, needs::Need, online, spring::*, sys, util::*, views::*};
use std::{cell::RefCell, collections::HashMap, io::Write, path::PathBuf, sync::atomic::Ordering::Relaxed, sync::mpsc::Receiver, time::*};
use windows::{core::*, Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*, Win32::System::Ole::*, Win32::System::Power::*, Win32::System::RemoteDesktop::*, Win32::System::SystemServices::*, Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId}, Win32::UI::Accessibility::*, Win32::UI::Controls::WM_MOUSELEAVE, Win32::UI::HiDpi::*, Win32::UI::Input::KeyboardAndMouse::*, Win32::UI::Shell::*, Win32::UI::WindowsAndMessaging::*};
#[derive(Default, Clone)]
pub struct Opts { pub logon: bool, pub demo: Option<f64>, pub bench: Option<String> }
struct Geo { mon: RECT, u: f32, top: f32 }
/// how long the tick of a finished copy stays, s
/// how long a finished one stays
fn done(p: &Prog, got: bool) -> f64 { if p.id != "qs" { 1.6 } else if got { 6.0 } else { 3.4 } }
/// The island slides off the top edge while a window lies under it, so a tab or a title is never covered. It comes back for news, for the
/// mouse resting at the top edge and for a dragged file. With a menu bar (WacOS) no window gets there.
/// `under`: a window lies there; `out`: stay visible until then; `check`: look again then; `peek`: the mouse came to the edge, show it then
struct Tuck { up: Spring, under: bool, out: f64, check: Option<f64>, peek: Option<f64>, last: (View, String) }
struct App { /// a code of BitChord is on the island; the song whose cover was looked up
    pair: bool, asked: String, /// drawing time of each frame, for the benchmark
    slow: Vec<f32>, /// the tools are saved then; the reply on its way; the black window of KeyWipe; the numbers are read; our own copy, no message for it
    keep: Option<f64>, sending: Option<String>, look_on: bool, hush: f64, /// what was on the clipboard before we copied; the notes could not be read, so they are not written; a share that never starts is forgotten then
    held: Option<crate::clip::What>, spot: crate::work::Spot, /// which selection is asked for, and until when a slow program may still hand it over
    pick: u32, slow_until: f64, no_script: bool, sent_at: Option<f64>,
    g: Gfx, rx: Receiver<Ev>, t0: Instant, m: Model, i: Island, l: Lock, style: serde_json::Value, geo: Geo,
    /// the next picture for the window where you arrange Home; the files of the shelf under a button that is down
    pics: Option<usize>, /// when to look next whether a bar lies over the island, and how often it was put back on top
    top_at: f64, tops: u32, lifted: Option<Vec<PathBuf>>, vis: HWND, inp: HWND, lockw: HWND, blanks: Vec<HWND>, isurf: Option<Surface>, see: Option<crate::behind::Behind>, /// no new try before this
    see_at: f64, shot_at: f64, /// the blur behind an open page; Some(None) = this Windows cannot
    blur: Option<Option<crate::blur::Blur>>, lsurf: Option<Surface>, engine: Option<crate::glass::Engine>, /// the glass of this lock, and since when
    glass: Option<(crate::glass::Glass, f64)>, rect: RECT, moving: bool, last: Instant, dirty: bool,
    locked: bool, full: bool, leave: Option<f64>, down: Option<(f32, f32)>, /// how clear the bottom of an open page should be, and when to look again
    clear: f32, look_at: f64, trim: Option<f64>, wall_stamp: String, art: Option<Vec<u8>>, face: Option<(auth::Face, f64)>, opened: Option<View>,
    rec: Option<(std::process::Child, PathBuf, Option<String>)>, muted: Option<bool>, power0: (bool, bool), real: Option<u32>, low: u8, demo: Option<f64>, frames: Vec<f32>, quiet: Option<f64>, /// the mouse rests on a pill until then; last wheel step; next ring of the timer
    rest: Option<f64>, /// check again then that the lock has the keyboard
    grab: Option<f64>, /// open the music app after the unlock; a song picked from the list: its title, presses of Next left, give up then
    then_music: bool, goal: Option<(String, usize, f64)>, ask: f64, wheel: f64, chime: f64, track: bool, paused_at: f64, miss: bool, /// a face was asked for to look at a request, not to open the PC
    review: bool, /// test only: when to break the glass engine
    broken: Option<f64>, relook: Option<f64>, tuck: Tuck, stat: Option<([u32; 3], f64)>, nonces: HashMap<String, f64>, /// the window that had the keyboard before the reminder page; half a character that came first
    back: Option<isize>, half: u16, /// the second of the last look, since when you work without a break, the last reminder that rang
    look_s: f64, work: f64, rang: i64, /// meetings that were opened or put away
    joined: Vec<(i64, String)>,
    /// when the island writes hello after Windows started; never while locked
    hello: Option<f64>,
}
/// the lock window is on screen, also while it opens
static COVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; static LATE: RefCell<Vec<(HWND, u32, WPARAM, LPARAM)>> = const { RefCell::new(vec![]) }; }
/// a message that arrives while the app is busy (Windows calls back into us from SetWindowPos and similar) waits its turn
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn lp(l: LPARAM) -> (f32, f32) { ((l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32) }

unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => { // other shells push top windows below their bar: keep ours where we put it
            let p = &mut *(l.0 as *mut WINDOWPOS); if let Some(Some(y)) = with(|a| (h == a.vis).then_some(a.geo.mon.top)) { if !p.flags.contains(SWP_NOMOVE) { p.y = y; } } return LRESULT(0) }
        WM_MOUSEACTIVATE => return LRESULT(if with(|a| h == a.lockw).unwrap_or(false) { MA_ACTIVATE } else { MA_NOACTIVATE } as isize),
        WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_ARROW).unwrap_or_default()); return LRESULT(1) }
        WM_CLOSE => return LRESULT(0),
        WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => { let s = &*(l.0 as *const POWERBROADCAST_SETTING); let (g, v) = (s.PowerSetting, s.Data[0] as u32); if with(|a| a.power(g, v)).is_none() { with_later(h, msg, w, l); } return LRESULT(1) }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_CHAR | WM_KEYDOWN | WM_CLIPBOARDUPDATE | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_POWERBROADCAST | WM_WTSSESSION_CHANGE | WM_ENDSESSION | WM_MOUSEWHEEL | WM_ACTIVATE => {
            if with(|a| a.message(h, msg, w, l)).is_none() { with_later(h, msg, w, l); } if msg != WM_KEYDOWN && msg != WM_ACTIVATE { return LRESULT(0); }
        }
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
fn with_later(h: HWND, m: u32, w: WPARAM, l: LPARAM) { if !matches!(m, WM_POWERBROADCAST | WM_SETTINGCHANGE) { LATE.with(|q| q.borrow_mut().push((h, m, w, l))) } }
/// hear when the window in front is maximized, moved or made full screen; only its own thread, the whole PC would wake us all the time
fn follow(h: HWND) { thread_local!(static H: std::cell::Cell<[isize; 2]> = const { std::cell::Cell::new([0; 2]) }); unsafe {
    for o in H.get() { if o != 0 { let _ = UnhookWinEvent(HWINEVENTHOOK(o as _)); } } let mut pid = 0; let t = GetWindowThreadProcessId(h, Some(&mut pid)); if t == 0 { return H.set([0; 2]); }
    // moved or sized; closed or hidden (nothing else may come to the front then)
    H.set([(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE)].map(|(a, b)| SetWinEventHook(a, b, None, Some(front), pid, t, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS).0 as isize));
} }
/// foreground window or its size changed: check for a fullscreen app
unsafe extern "system" fn front(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) { if ev == EVENT_SYSTEM_FOREGROUND { follow(h); } let gone = (ev == EVENT_OBJECT_HIDE || ev == EVENT_OBJECT_DESTROY) && child == 0 && GetAncestor(h, GA_PARENT) == GetDesktopWindow(); if obj == 0 && (gone || ev == EVENT_SYSTEM_FOREGROUND || h == GetForegroundWindow()) { with(|a| { a.check_full(); a.top_at = a.top_at.min(a.t0.elapsed().as_secs_f64() + 0.15); let t = a.t0.elapsed().as_secs_f64() + 0.12; if a.tuck.check.map_or(true, |c| c > t) { a.tuck.check = Some(t); } }); } }

/// files dropped on the island
#[implement(IDropTarget)]
struct Drop_;
fn files(d: &windows::Win32::System::Com::IDataObject) -> Vec<PathBuf> { unsafe {
    let f = windows::Win32::System::Com::FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 }; let Ok(mut s) = d.GetData(&f) else { return vec![] }; let h = HDROP(s.u.hGlobal.0);
    let n = DragQueryFileW(h, u32::MAX, None); let v = (0..n).map(|i| { let mut b = [0u16; 1024]; let k = DragQueryFileW(h, i, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..k as usize])) }).collect(); ReleaseStgMedium(&mut s); v } }
impl IDropTarget_Impl for Drop__Impl {
    /// what comes off the shelf does not go back on it
    fn DragEnter(&self, d: Option<&windows::Win32::System::Com::IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let some = !DRAGS.load(Relaxed) && d.map_or(false, |d| !files(d).is_empty()); unsafe { *e = if some { DROPEFFECT_COPY } else { DROPEFFECT_NONE }; } if some { let at = *at; with(|a| { a.leave = None; a.m.drag = true; a.m.x.zone = None; a.open(View::Drop); a.over_zone(at); }); } Ok(()) }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let at = *at; unsafe { *e = if with(|a| { a.over_zone(at); a.m.drag }).unwrap_or(true) { DROPEFFECT_COPY } else { DROPEFFECT_NONE }; } Ok(()) }
    fn DragLeave(&self) -> Result<()> { with(|a| { a.m.drag = false; a.leave = Some(a.m.now + 0.6) }); Ok(()) }
    fn Drop(&self, d: Option<&windows::Win32::System::Com::IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { *e = DROPEFFECT_COPY; } if let Some(d) = d { let (f, at) = (files(d), *at); with(|a| { a.over_zone(at); a.m.drag = false; a.dirty = true; let z = a.m.x.zone.take(); if z == Some(1) { a.share(&f); a.opened = None; } else if z == Some(2) { a.remove(&f); } else { for p in f { a.m.tray.retain(|x| *x != p); a.m.tray.push(p); } a.open(View::Tray); a.leave = Some(a.m.now + 2.0); } }); } Ok(()) }
}
/// Windows keeps the thread that drags until the other program has taken the file, a large copy included. So it has a thread of its own, and the island goes on. The two share the mouse and the keys while it lasts, or Windows would not see the button
static DRAGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn drag(files: Vec<PathBuf>, inp: isize) { if DRAGS.swap(true, Relaxed) { return; } let me = unsafe { GetCurrentThreadId() }; std::thread::spawn(move || unsafe { let _ = OleInitialize(None); let my = GetCurrentThreadId(); let _ = AttachThreadInput(my, me, true); drag_now(&files); let _ = AttachThreadInput(my, me, false); OleUninitialize(); DRAGS.store(false, Relaxed);
    // Windows does not say that the mouse left while it carried a file: without this the page would stay open
    let mut c = POINT::default(); let _ = GetCursorPos(&mut c); let h = HWND(inp as _); if WindowFromPoint(c) != h { let _ = PostMessageW(h, WM_MOUSELEAVE, WPARAM(0), LPARAM(0)); } }); }
fn drag_now(files: &[PathBuf]) { unsafe { let r = (|| -> Result<()> { let ids: Vec<_> = files.iter().filter_map(|p| id_list(p)).collect(); let v: Vec<*const windows::Win32::UI::Shell::Common::ITEMIDLIST> = ids.iter().map(|p| *p as _).collect(); let got = SHCreateShellItemArrayFromIDLists(&v).and_then(|a| a.BindToHandler::<_, windows::Win32::System::Com::IDataObject>(None, &BHID_DataObject)); for p in &ids { windows::Win32::System::Com::CoTaskMemFree(Some(*p as _)); } SHDoDragDrop(None, &got?, None, DROPEFFECT_COPY | DROPEFFECT_LINK)?; Ok(()) })(); if let Err(e) = r { log(&format!("drag out: {e}")); } } }
unsafe fn id_list(p: &std::path::Path) -> Option<*mut windows::Win32::UI::Shell::Common::ITEMIDLIST> { let mut id = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(p), None, &mut id, 0, None).ok()?; (!id.is_null()).then_some(id) }

pub fn run(o: Opts) -> Result<()> { unsafe {
    let t0 = Instant::now(); let _ = START.set(t0); let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = OleInitialize(None);
    let rx = channel(); let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: w!("FakeLockWindow"), ..Default::default() });
    let mk = |ex: WINDOW_EX_STYLE, n: PCWSTR| CreateWindowExW(ex | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("FakeLockWindow"), n, WS_POPUP, 0, 0, 10, 10, None, None, inst, None);
    let lockw = mk(WS_EX_NOREDIRECTIONBITMAP, w!("FakeLock"))?; let vis = mk(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE, w!("FakeLock Island"))?; let inp = mk(WS_EX_LAYERED | WS_EX_NOACTIVATE, w!("FakeLock Input"))?;
    // no input method on the lock: a Chinese keyboard would keep the letters for itself
    let _ = windows::Win32::UI::Input::Ime::ImmAssociateContext(lockw, windows::Win32::UI::Input::Ime::HIMC::default());
    SetLayeredWindowAttributes(vis, COLORREF(0), 255, LWA_ALPHA)?; SetLayeredWindowAttributes(inp, COLORREF(0), 1, LWA_ALPHA)?; MAIN.store(vis.0 as isize, Relaxed);
    let g = Gfx::new()?; let style = read_json(&data_dir().join("style.json")).unwrap_or_default(); crate::lang::set(&style); let geo = geometry(&style);
    let mut a = App::new(g, rx, t0, style, geo, (vis, inp, lockw), o.demo);
    a.clock(); let mut sp = SYSTEM_POWER_STATUS::default(); if GetSystemPowerStatus(&mut sp).is_ok() && sp.BatteryLifePercent <= 100 { a.m.battery = Some((sp.BatteryLifePercent, sp.ACLineStatus == 1)); }
    a.m.weather = online::saved_weather(online::place(&a.style)); a.m.cal_on = online::calendar_on(); crate::needs::load(&mut a.m); a.m.rem_on = a.on("reminders", true); sys::REMIND.store(a.m.rem_on, Relaxed); a.load_tools();
    // the lock comes first; everything else starts after its first frame is on screen
    if (o.logon && a.on("logonLock", false) && a.on("lockScreen", true)) || o.demo.is_some() { a.lock("start"); log(&format!("lock on screen after {} ms", t0.elapsed().as_millis())); }
    if o.logon { a.hello = Some(if a.locked { f64::INFINITY } else { 1.5 }); }
    sys::ISLAND.store(a.on("notch", true), Relaxed); a.place(); watchdog(a.vis.0 as isize); if a.on("glass", true) && o.bench.is_none() { crate::glass::load(&a.g); }
    for id in [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS] { let _ = RegisterPowerSettingNotification(vis, &id, DEVICE_NOTIFY_WINDOW_HANDLE); }
    let _ = WTSRegisterSessionNotification(vis, NOTIFY_FOR_THIS_SESSION); let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(vis); let _ = RegisterDragDrop(inp, &IDropTarget::from(Drop_));
    SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); follow(GetForegroundWindow());
    let _ = windows::Win32::System::Recovery::RegisterApplicationRestart(w!("--restarted"), windows::Win32::System::Recovery::REGISTER_APPLICATION_RESTART_FLAGS(0));
    a.show_island(true); APP.with(|c| *c.borrow_mut() = Some(a)); crate::discord::tidy(&data_dir());
    if o.bench.is_none() { sys::keys(); sys::language(); crate::lenovo::start(); crate::mouse::start(); } sys::volume(); sys::privacy(); if o.bench.is_none() { crate::agents::serve(); } if std::env::var_os("FAKELOCK_NOMEDIA").is_none() { media::start(t0); } crate::agents::start(); sys::toasts(); sys::bluetooth(); sys::downloads(); sys::quick_share(); sys::windows_shown(); sys::network(); if o.bench.is_none() { crate::needs::watch(); } online::weather(); online::calendar();
    watch_dir(data_dir(), false, 120, || { if data_dir().join("request.txt").exists() || STYLE.swap(style_time(), Relaxed) != style_time() { send(Ev::Key(Key::Saved)); } }); STYLE.store(style_time(), Relaxed);
    log(&format!("ready after {} ms", t0.elapsed().as_millis()));
    if let Some(k) = std::env::var_os("FAKELOCK_HANG") { if k == "panic" { panic!("test: crash on purpose"); } log("test: hanging on purpose"); loop { std::thread::sleep(Duration::from_secs(60)); } }
    let mut bench = o.bench.map(|b| Bench { out: b, at: 2.5, step: 0, rows: String::new() });
    loop {
        let mut msg = MSG::default(); while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { if msg.message == WM_QUIT { return Ok(()); } let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
        for (h, m, w, l) in LATE.with(|q| std::mem::take(&mut *q.borrow_mut())) { with(|a| a.message(h, m, w, l)); }
        let wait = with(|a| { if let Some(b) = &mut bench { b.run(a); } let w = a.turn(); if a.see.is_some() && w > 0.0 { w.min(1.0 / 60.0) } else { w } }).unwrap_or(0.01); if wait < 0.0 { return Ok(()); }
        if wait > 0.0 { MsgWaitForMultipleObjectsEx(None, (wait * 1000.0).ceil().min(60_000.0) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
    }
} }
static STYLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// one turn of the wheel is one step. A touchpad sends many small ones: its next step waits for a rest of the fingers
fn turn(d: i16, now: f64, last: &mut f64) -> bool { let fine = d.abs() < 120; if now < *last + if fine { 0.5 } else { 0.22 } { if fine { *last = last.max(now - 0.25); } return false; } *last = now; true }
#[test]
fn wheel_turns() {
    let mut l = -9.0; assert!(turn(-120, 0.0, &mut l) && !turn(-120, 0.1, &mut l) && turn(-120, 0.3, &mut l));
    let mut l = -9.0; let n = (0..100).filter(|i| turn(-20, *i as f64 * 0.01, &mut l)).count(); assert_eq!(n, 1); assert!(turn(-20, 1.3, &mut l));
}
fn style_time() -> u64 { std::fs::metadata(data_dir().join("style.json")).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64) }
/// the scale of the main screen now; GetDpiForSystem keeps the one from the start of the program
fn dpi() -> f32 { unsafe { let (mut x, mut y) = (0, 0); if GetDpiForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() && x > 0 { x as f32 } else { GetDpiForSystem() as f32 } } }
fn geometry(st: &serde_json::Value) -> Geo { unsafe {
    let mon = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }; let sc = dpi() / 96.0; let mut r = RECT::default();
    let h = match FindWindowW(w!("ShellBarraDeMenus"), None) { Ok(b) if GetWindowRect(b, &mut r).is_ok() && r.bottom - r.top > 10 && r.bottom - r.top < 120 => (r.bottom - r.top) as f32, _ => 32.0 * sc };
    let gap = (h * 0.11).round(); let u = ((h - 2.0 * gap) * st["islandHeight"].as_f64().unwrap_or(100.0) as f32 / 100.0).round(); Geo { mon, u, top: gap + st["islandOffset"].as_f64().unwrap_or(0.0) as f32 * sc }
} }
struct Bench { out: String, at: f64, step: usize, rows: String }
impl Bench { fn run(&mut self, a: &mut App) {
    // self-driven open/close, for the frame-time check; the second round comes after the Home page was changed and the island was away for a moment
    if a.m.now < self.at { return; } let v = [View::Home, View::Music, View::Grid, View::Music, View::Stats, View::Music, View::Calendar, View::Music]; let n = v.len() + 1; let (round, k) = (self.step / n, self.step % n);
    if k == 0 { a.frames.clear(); a.slow.clear(); if round == 1 { if data_dir().join("FakeLock.exe").exists() { a.act(Act::EditHome, 0.0); self.at = a.m.now + 6.0; self.step += 1; return; } let _ = std::fs::write(data_dir().join("style.json"), r#"{"home":["player","stats","notes"]}"#); a.settings(); a.show_island(false); a.full = true; } }
    if k == 0 && round == 1 && a.full { a.full = false; a.show_island(true); self.at = a.m.now + 0.5; self.step += 1; return; }
    if round > 1 { let _ = std::fs::write(&self.out, &self.rows); unsafe { PostQuitMessage(0); } self.at = 1e9; return; }
    if k < v.len() { a.i.go(v[k], &a.m); a.opened = v[k].big().then_some(v[k]); a.dirty = true; a.leave = None; self.step += 1; self.at = a.m.now + 0.9; }
    else { let mut f = a.frames.clone(); f.sort_by(f32::total_cmp); let n = f.len().max(1); let mut w = a.slow.clone(); w.sort_by(f32::total_cmp); if f.is_empty() { f.push(0.0); w.push(0.0); } self.rows += &format!("round {round}: frames {} mean {:.2} p50 {:.2} p99 {:.2} max {:.2} over 10.4 ms {} | drawing alone p50 {:.2} p99 {:.2} max {:.2}\n", f.len(), f.iter().sum::<f32>() / n as f32, f[n / 2], f[n * 99 / 100], f[n - 1], f.iter().filter(|x| **x > 10.4).count(), w[n / 2], w[n * 99 / 100], w[n - 1]); self.step += 1; }
} }
impl App {
    fn new(g: Gfx, rx: std::sync::mpsc::Receiver<Ev>, t0: Instant, style: serde_json::Value, geo: Geo, (vis, inp, lockw): (HWND, HWND, HWND), demo: Option<f64>) -> App {
        App { pics: None, top_at: 0.0, tops: 0, lifted: None, pair: false, asked: String::new(), slow: vec![], keep: None, sending: None, look_on: false, hush: 0.0, held: None, spot: Default::default(), pick: 0, slow_until: 0.0, no_script: false, sent_at: None, g, rx, t0, m: Model::default(), i: Island::new(), l: Lock::new(), style, geo, vis, inp, lockw, blanks: vec![], isurf: None, see: None, see_at: 0.0, shot_at: 0.0, blur: None, lsurf: None, engine: None, glass: None, rect: RECT::default(), moving: false, last: t0, dirty: true, locked: false, full: false, leave: None, down: None, clear: 0.0, look_at: 0.0, trim: Some(6.0), wall_stamp: String::new(), art: None, face: None, opened: None, rec: None, muted: sys::get_volume().map(|v| v.1), power0: (false, false), real: None, low: 0, demo, grab: None, then_music: false, goal: None, ask: 0.0, frames: vec![], quiet: None, paused_at: 0.0, rest: None, wheel: 0.0, chime: 0.0, track: false, miss: false, review: false, broken: std::env::var("FAKELOCK_GLASS_BREAK").ok().and_then(|s| s.parse().ok()), relook: None, tuck: Tuck { up: Spring::at(0.0), under: false, out: 4.0, check: Some(0.0), peek: None, last: (View::Idle, String::new()) }, stat: std::env::var_os("FAKELOCK_STATS").map(|_| ([0; 3], 0.0)), nonces: HashMap::new(), back: None, half: 0, look_s: 0.0, work: 0.0, rang: 0, joined: vec![], hello: None }
    }
    fn on(&self, k: &str, d: bool) -> bool { self.style["enabled"].as_bool().unwrap_or(true) && self.style[k].as_bool().unwrap_or(d) }
    fn clock(&mut self) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; self.m.clock = Clock { y: t.wYear as i32, mo: t.wMonth as u32, d: t.wDay as u32, h: t.wHour as u32, mi: t.wMinute as u32, s: t.wSecond as u32, wd: (t.wDayOfWeek as u32 + 6) % 7 }; self.m.unix = unix() as i64; }
    /// one pass: events, deadlines, drawing. Returns how long to sleep (0 = draw again now, below 0 = quit)
    fn turn(&mut self) -> f64 {
        self.m.now = self.t0.elapsed().as_secs_f64(); while let Ok(e) = self.rx.try_recv() { if matches!(e, Ev::Quit) { return -1.0; } self.event(e); } let now = self.m.now;
        if let Some((c, t)) = &mut self.stat { c[0] += 1; if self.dirty { c[1] += 1; } if self.m.now > *t + 5.0 { log(&format!("stats: {} wakes, {} dirty, {} draws, view {:?}", c[0], c[1], c[2], self.i.cur)); *c = [0; 3]; *t = self.m.now; } }
        self.clock(); self.deadlines(now); self.widget_pictures(); self.end_try(now, false); self.stay_on_top(now); let v = self.pick(); if self.i.go(v, &self.m) { self.dirty = true; } self.tuck(v, now);
        let hidden = !self.locked && self.full; if hidden { self.moving = false; return self.next(now, 60.0); }
        let dt = if self.moving { self.last.elapsed().as_secs_f64().min(0.034) } else { 1.0 / 144.0 }; let was = self.moving;
        if self.i.cur == View::TimerSet { let r = &mut self.m.ruler; let on = r.step(dt); let n = r.minute(); if n != r.shown { r.shown = n; crate::sys::tick(); } if on { self.dirty = true; } }
        // an open page is darker over something bright, so its text stays readable
        self.look_behind(now);
        if self.i.cur.glassy() && now >= self.look_at { self.look_at = now + 0.95; if self.blur.is_none() { self.blur = Some(crate::blur::Blur::new(self.vis).map(|b| { log("island glass ready"); b }).map_err(|e| log(&format!("island glass failed: {e}"))).ok()); }
            // without the blur the text behind would shine through, so the page is black
            if self.see.is_none() && (!matches!(self.blur, Some(Some(_))) || !crate::blur::allowed()) { self.clear = 0.0; } else { let q = self.i.cur.size(&self.m); let (u, r) = (self.geo.u, self.rect); let (c, y) = ((r.left + r.right) / 2, r.top + (self.geo.top + q.1 * u * 0.6) as i32); let (w, h) = ((q.0 * u / 2.0) as i32 + 6, (q.1 * u * 0.4) as i32); std::thread::spawn(move || send(Ev::Behind(sys::bright(c - w - 24, y, 24, h).max(sys::bright(c + w, y, 24, h))))); } }
        let tick = if self.locked { self.l.tick(&self.m) } else if self.i.alive(&self.m) { if matches!(self.i.cur, View::Lyrics | View::Prompt) { 1.0 / 60.0 } else { 1.0 / 30.0 } } else if matches!(self.i.cur, View::Timer | View::TimerX | View::Rec | View::Duo | View::DuoX) || self.i.cur.big() || matches!(self.i.cur, View::Call) { 1.0 - (now.fract()) } else { 60.0 - self.m.clock.s as f64 };
        // a video under glass: each of its frames is a new page
        let film = if self.locked { self.lsurf.as_mut().map_or((false, false), |s| s.roll()) } else { (false, false) }; self.dirty |= film.0; let tick = if film.1 { tick.min(self.last.elapsed().as_secs_f64() + 1.0 / 120.0) } else { tick };
        // the resting artwork page: only the picture moves, 12 times a second
        if !was && !self.dirty && self.locked && self.l.under { let (x, go) = self.l.sway(&self.m, self.geo.mon.right as f32); let left = tick - self.last.elapsed().as_secs_f64(); if go && left > 0.001 { if let Some(s) = &self.lsurf { s.slide_under(x); } return self.next(now, left.min(1.0 / 12.0)); } }
        if !was && !self.dirty && self.last.elapsed().as_secs_f64() + 0.001 < tick { return self.next(now, tick - self.last.elapsed().as_secs_f64()); }
        if let Some((c, _)) = &mut self.stat { c[2] += 1; } self.last = Instant::now(); let quick = if sys::calm() { 10.0 } else { dt }; let mut on = self.i.step(quick, &self.m) | self.tuck.up.step(quick) | self.m.knob.step(dt) | self.m.ear.step(dt) | self.m.x.step(quick, self.i.cur) | (self.i.cur == View::TimerSet && self.m.ruler.v != 0.0); if self.i.cur.big() { let d = self.clear - self.m.clear; if d.abs() > 0.004 { self.m.clear += d * (1.0 - (-7.0 * dt as f32).exp()); on = true; } } else { self.m.clear = self.clear; } if self.locked { on |= self.l.step(dt, &self.m); } if let Some(p) = &mut self.m.press { if p.step(quick, self.m.now) { on = true } else if p.up.is_some() { self.m.press = None } } if self.m.now < busy() || self.i.hover.is_some() && self.m.now - self.m.hover_at < LIVELY { on = true; } if (self.i.cur == View::Clips && self.m.x.roll.v != 0.0 || self.i.cur == View::Tray && self.m.x.shelf.v != 0.0) && self.track { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } self.i.hover = self.i.at((p.x - self.rect.left) as f32, (p.y - self.rect.top) as f32).map(|h| h.act); } self.dirty = false; let ft = Instant::now();
        if self.locked { self.draw_lock(); if self.l.unlocking && self.l.out.x <= 0.0 { self.end_lock(); on = true; } } else { self.draw_island(); }
        if was && on { let f = ft.elapsed().as_secs_f32() * 1000.0; if self.frames.len() < 20_000 { self.frames.push(f.max(dt as f32 * 1000.0)); self.slow.push(f); } }
        self.moving = on; self.input_rect(); if on { 0.0 } else { self.next(now, if film.1 { 1.0 / 120.0 } else { tick }) }
    }
    fn tuck(&mut self, v: View, now: f64) {
        if self.locked || self.full { self.tuck.peek = None; if self.tuck.check.map_or(false, |t| now >= t) { self.tuck.check = Some(now + 10.0); } return; }
        if self.tuck.check.map_or(false, |t| now >= t) { let (r, u) = (self.rect, self.geo.u); let was = self.tuck.under; self.tuck.under = sys::covered((r.left + r.right) / 2, r.top + (self.geo.top + u * 0.5) as i32); if self.tuck.under != was { log(if was { "nothing under the island" } else { "a window under the island" }); if !was { self.tuck.out = self.tuck.out.max(now + 0.4); } }
            self.tuck.check = self.tuck.under.then_some(now + 10.0); } // in case a window left without a word
        // a new song or another activity shows itself for a moment
        let k = (v, self.m.media.as_ref().filter(|m| m.playing).map_or(String::new(), |m| m.title.clone())); if k != self.tuck.last { if !matches!(v, View::Idle | View::Glance) { self.tuck.out = now + 3.5; } self.tuck.last = k; }
        let edge = || unsafe { let mut c = POINT::default(); let _ = GetCursorPos(&mut c); c.y <= self.rect.top + 2 && (c.x - (self.rect.left + self.rect.right) / 2).abs() < (self.geo.u * 2.5) as i32 && GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 };
        if let Some(t) = self.tuck.peek { if !edge() { self.tuck.peek = None; self.dirty = true; } else if now >= t { self.tuck.peek = None; self.tuck.out = now + 1.5; } }
        if self.i.over { self.tuck.out = self.tuck.out.max(now + 0.7); }
        let away = self.on("tuck", false) && self.tuck.under && self.opened.is_none() && v.rests() && self.m.timer_done.is_none() && !self.m.agent().map_or(false, |a| matches!(a.work, Work::Approval | Work::Input)) && now >= self.tuck.out; let to = if away { 1.0 } else { 0.0 };
        if to != self.tuck.up.to { self.tuck.up.go_auto(to); if away { self.tuck.up.kind = COLLAPSE; } self.dirty = true; self.moving = true; }
    }
    /// Another shell puts its bar on top of all windows again after a full-screen app, a menu or a window that closes. Nothing tells us, so this looks soon after another window came to the front, and else every 4 seconds: a few windows, a few microseconds
    fn stay_on_top(&mut self, now: f64) { if now < self.top_at { return; } self.top_at = now + 4.0; if self.locked || self.full || !self.on("notch", true) || !(sys::bar_over(self.vis, self.geo.mon) || sys::bar_over(self.inp, self.geo.mon)) { return; }
        self.tops += 1; if self.tops < 20 || self.tops % 100 == 0 { log(&format!("a bar lay over the island ({}): back on top", self.tops)); } unsafe { for h in [self.vis, self.inp] { let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } self.top_at = now + 1.0; }
    /// the window where you arrange Home needs a picture of every widget: one in each turn, together they take a fifth of a second. Then it opens
    fn widget_pictures(&mut self) { let Some(i) = self.pics else { return }; let more = crate::tools::picture(&self.g, &self.m, &data_dir().join("widgets"), i).unwrap_or_else(|e| { log(&format!("pictures of the widgets: {e}")); false }); self.pics = more.then_some(i + 1); if !more { std::thread::spawn(|| { let _ = std::process::Command::new(data_dir().join("FakeLock.exe")).arg("--home").spawn().map_err(|e| log(&format!("the Home editor did not start: {e}"))); }); } }
    /// where the top of the pill is now; the balls beside it go along
    fn top(&self) -> f32 { self.geo.top - self.tuck.up.x as f32 * (self.geo.top + 1.6 * self.geo.u) }
    fn next(&self, now: f64, tick: f64) -> f64 { let mut t = tick; for d in [(!self.locked && !self.full).then_some(self.top_at), self.pics.map(|_| now), self.leave, self.keep, self.sent_at, self.m.x.wipe.end, (self.m.x.tr.grab > 0.0).then_some(self.m.x.tr.grab), self.m.code.as_ref().map(|c| c.1), self.m.reminders.iter().find(|r| r.at > self.m.unix).map(|r| now + r.at as f64 - unix() + 0.01), self.relook, self.tuck.check, self.tuck.peek.map(|_| now + 0.05), (self.tuck.under && self.tuck.up.to == 0.0 && self.tuck.out > now).then_some(self.tuck.out), self.m.note.as_ref().map(|n| n.until), self.trim, self.grab, self.goal.as_ref().map(|g| g.2), self.unlocked(), self.quiet, self.demo, self.face.as_ref().map(|f| f.1), self.m.enroll.as_ref().map(|e| e.end.map_or(e.at + 45.0, |x| { let t = x.1 + if x.0 { 2.5 } else { 1.3 }; if self.m.now < t { t } else { t + 0.8 } } + 0.001)), self.m.timer.map(|t| t.0), self.m.call.as_ref().filter(|c| c.phase != Phase::Active).map(|c| c.since + if c.phase == Phase::Ended { 2.2 } else { 45.0 }), self.m.progs.iter().filter(|p| p.done).map(|p| p.at + done(p, !self.m.x.got.is_empty())).reduce(f64::min), self.m.progs.iter().filter(|p| p.done).map(|p| p.at + 0.52).filter(|t| *t > now).reduce(f64::min), self.m.fold, self.m.toast, self.m.glance.filter(|_| self.glancing()).map(|g| g.2 + crate::glance::STAY), self.rest, self.hello, self.m.timer_done.map(|_| self.chime)].into_iter().flatten() { t = t.min(d - now); } t.max(0.002) }
    /// the small facts are on screen, so it is worth to change them
    fn glancing(&self) -> bool { self.i.cur == View::Glance && !self.locked && !self.full && self.tuck.up.to == 0.0 }
    fn deadlines(&mut self, now: f64) {
        if !self.on("glance", true) { if self.m.glance.take().is_some() { self.dirty = true; } } else { let late = self.glancing() && self.m.glance.map_or(false, |g| now >= g.2 + crate::glance::STAY); if self.m.next_glance(late, (now * 1000.0) as usize / 7) { self.dirty = true; } }
        self.needs(now); let due = |x: Option<f64>| x.map_or(false, |t| now >= t);
        let see = self.opened == Some(View::Stats) || self.opened == Some(View::Home) && self.m.x.home.iter().any(|w| w.0 == crate::tools::W::Stats); if see != self.look_on { self.look_on = see; if see { crate::work::stats(); } else { crate::work::stats_end(); } }
        if due(self.keep) { self.save_tools(); } if due(self.sent_at) { self.sent_at = None; if self.m.sharing().is_none() { self.forget_share(); } } if due(self.m.x.wipe.end) { self.wipe_over(); }
        // nothing was selected: the page asks for the words
        if self.m.x.tr.grab > 0.0 && now >= self.m.x.tr.grab { self.m.x.tr.grab = 0.0; self.m.x.tr.got = None; self.m.x.tr.from = Default::default(); self.m.x.tr.out.clear(); self.open(View::Trans); self.write_in(); }
        // still playing after the end of the song: the player did not say what comes now, ask it
        if self.m.media.as_ref().map_or(false, |k| k.playing && k.end > 0.0 && k.pos + (now - k.at) * k.rate > k.end + 1.0) && now > self.ask { self.ask = now + 2.0; media::cmd(media::Cmd::Refresh); }
        if due(self.goal.as_ref().map(|g| g.2)) { self.goal = None; self.l.picked = None; self.find_queue(); }
        if due(self.relook) { self.relook = None; if self.locked && !self.l.unlocking && self.face.is_none() && !self.m.ready { self.look(false); } }
        if due(self.grab) { self.grab = None; self.focus_lock(); }
        // once after Windows started: on the desktop, not over the lock or another message
        if due(self.hello) { self.hello = if self.locked { Some(f64::INFINITY) } else if let Some(n) = &self.m.note { Some(n.until.max(now) + 0.4) } else { self.note(Note::Hello, Note::Hello.hold()); None }; }
        if self.m.enroll.is_some() { self.leave = None; self.enroll_step(now); }
        if due(self.leave) { self.leave = None; self.opened = None; } if due(self.m.note.as_ref().map(|n| n.until)) { self.m.note = None; self.pair = false; } if due(self.quiet) { self.quiet = None; } if due(self.demo) { self.demo = None; self.start_unlock("demo"); }
        if due(self.m.toast) { self.m.toast = None; self.dirty = true; } if due(self.m.fold) { self.m.fold = None; if let Some(k) = self.m.pinned { self.expand(k); } self.dirty = true; }
        // the mouse rests on a pill for a second: it opens
        if due(self.rest) { self.rest = None; if self.i.over && self.opened.is_none() { if let Some(k) = self.i.cur.live() { self.expand(k); } else if matches!(self.m.note.as_ref().map(|n| &n.n), Some(Note::Light(_))) { self.click_pill(); } else if matches!(self.m.note.as_ref().map(|n| &n.n), Some(Note::Toast(..))) { self.m.note = None; self.m.x.draft = Default::default(); self.m.x.sent = None; self.open(View::Msg); } } }
        if self.m.timer_done.is_some() && now >= self.chime { if self.m.timer_done.map_or(false, |t| now - t > 60.0) { self.act(Act::TimerStop, 0.0); } else { sound("timer-alert.wav"); self.chime = now + 2.4; } }
        if due(self.face.as_ref().map(|f| f.1)) { self.face = None; self.l.close_big(now, true); if self.l.say == Say::Face { self.l.say = Say::Hint; self.dirty = true; } if self.locked && !self.l.unlocking { self.m.scan(Scan::Rest); } }
        // what is thrown away has to be fetched again: never while the island is in use
        if due(self.trim) && !self.full && (self.opened.is_some() || self.i.over || self.moving) { self.trim = Some(now + 5.0); }
        if due(self.trim) { self.trim = None; unsafe { if let Ok(d) = self.g.d3d.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() { d.Trim(); } let _ = windows::Win32::System::Threading::SetProcessWorkingSetSize(windows::Win32::System::Threading::GetCurrentProcess(), usize::MAX, usize::MAX); } }
        // ran out: it takes the island and rings until it is stopped, at most a minute
        if self.m.timer.map_or(false, |t| now >= t.0) { self.m.timer = None; self.m.timer_done = Some(now); self.m.x.rest = !self.m.x.rest; self.chime = now; self.m.live.retain(|l| l.0 != Live::Timer); self.m.pinned = None; if self.opened == Some(View::TimerSet) { self.opened = None; } self.dirty = true; log("timer: done"); return self.deadlines(now); }
        if let Some(c) = &self.m.call { if (c.phase == Phase::Ended && now >= c.since + 2.2) || (c.phase == Phase::Ringing && now >= c.since + 45.0) { self.m.was_call = self.m.call.take(); if self.opened == Some(View::CallCard) { self.opened = None; } } }
        // a finished message stays while the mouse is on it. A transfer that says nothing for two minutes is over: Quick Share was closed
        let n = self.m.progs.len(); let got = !self.m.x.got.is_empty(); let stay = got && self.i.over && self.i.cur == View::ProgDone; let old = |p: &Prog| if p.done { !stay && now >= p.at + done(p, got) } else { p.id == "qs" && now - p.at > 120.0 };
        if self.m.sharing().map_or(false, old) { self.forget_share(); } self.m.progs.retain(|p| !old(p)); if n != self.m.progs.len() { self.dirty = true; }
        if self.m.duo().is_none() && self.opened == Some(View::DuoX) || self.m.progs.is_empty() && self.opened == Some(View::ProgX) || !self.m.timing() && self.opened == Some(View::TimerX) { self.opened = None; self.dirty = true; }
        let mut on = vec![]; if self.m.rec.is_some() { on.push(Live::Rec); } if self.on("agents", true) && self.m.agent().map_or(false, |a| a.work != Work::Done) { on.push(Live::Ai); } if self.on("progress", true) && self.m.prog().is_some() { on.push(Live::Prog); } if self.m.timing() { on.push(Live::Timer); } if self.m.duo().is_some() { on.push(Live::Duo); }
        if self.on("media", true) && self.m.media.as_ref().map_or(false, |k| k.playing || now - self.paused_at < 20.0) { on.push(Live::Media); } let was = self.m.order(); self.m.track(&on); if was != self.m.order() { self.dirty = true; if !was.is_empty() && self.i.slide == 0.0 { self.i.slide = 1.0; } }
    }
    /// once a second: a meeting that starts, a reminder that is due, a break after 50 minutes
    fn needs(&mut self, now: f64) {
        if self.m.code.as_ref().map_or(false, |c| now >= c.1) { self.m.code = None; self.dirty = true; }
        // the keyboard goes back to where you were
        if self.opened != Some(View::Remind) && !(self.m.x.typing && matches!(self.opened, Some(View::Msg | View::Trans | View::Notes))) { self.m.x.typing = false; if let Some(h) = self.back.take() { unsafe { if GetForegroundWindow() == self.inp { let _ = SetForegroundWindow(HWND(h as _)); } } } }
        if now - self.look_s < 1.0 { return; } let slept = now - self.look_s > 300.0; self.look_s = now; let t = self.m.local();
        let meet = if !self.on("meetings", true) { None } else { let j = &self.joined; self.m.events.iter().filter(|e| !e.all_day && e.start - crate::needs::MEET <= t && t < e.start + crate::needs::MEET).find_map(|e| Some((e.start, e.link.clone()?)).filter(|x| !j.contains(x))) }; if meet != self.m.meet { self.m.meet = meet; self.dirty = true; }
        if let Some(at) = self.m.reminders.iter().take_while(|r| r.at <= self.m.unix).map(|r| r.at).last().filter(|at| *at > self.rang && !self.locked && !self.full && self.m.rem_on) { self.rang = at; self.dirty = true; sound("timer-alert.wav"); }
        // breaks; five minutes without a key or the mouse are one
        let rest = self.locked || slept || crate::needs::idle() > 300.0; let busy = self.full || self.locked || self.m.call.is_some() || self.opened.is_some(); let day = self.m.today(); self.m.x.care.today(day);
        if self.on("breather", true) { if self.m.x.care.due(now, rest, busy).is_some() && self.on("notch", true) { self.open(View::Pause); self.leave = Some(now + 15.0); } }
    }
    /// the reminder page needs the keyboard, which the island never takes otherwise
    fn write(&mut self) { if self.locked || self.full || !self.m.rem_on || !self.on("notch", true) || self.opened == Some(View::Remind) { return; } self.leave = None; if self.take_keys() { self.m.x.typing = false; self.opened = Some(View::Remind); self.dirty = true; } }
    /// the same for a text field of the page that is open
    fn write_in(&mut self) { if !self.m.x.typing && self.take_keys() { self.m.x.typing = true; self.leave = None; } self.dirty = true; }
    fn take_keys(&mut self) -> bool { unsafe {
        let h = GetForegroundWindow(); self.half = 0; self.input_rect(); let _ = SetForegroundWindow(self.inp);
        // after a click Windows allows it, after a shortcut only with a tap on Alt
        if GetForegroundWindow() != self.inp { keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0); let _ = SetForegroundWindow(self.inp); }
        let _ = SetFocus(self.inp); if GetForegroundWindow() != self.inp { log("text field: Windows did not give the keyboard"); return false; }
        if h != self.inp { self.back = Some(h.0 as isize); } true
    } }
    /// a letter for a note, a reply or a text to translate
    fn typed_in(&mut self, c: u16) {
        self.dirty = true; let v = self.opened; let x = &mut self.m.x; let (e, most) = match v { Some(View::Msg) => (&mut x.draft, 1000), Some(View::Trans) => (&mut x.tr.from, crate::tools::LONG), Some(View::Notes) => (&mut x.notes, 20_000), _ => return };
        match c {
            8 => e.back(), 127 => e.back_word(), 27 => { self.opened = None; return; }
            22 => if let Some(crate::clip::What::Text(t)) = crate::clip::read() { e.put(&if v == Some(View::Msg) { t.replace(['\r', '\n'], " ") } else { t }, most) },
            13 if v == Some(View::Notes) => e.put("\n", most), 13 => return if v == Some(View::Msg) { self.act(Act::Send, 0.0) } else { self.translate() },
            0..=31 => {} 0xD800..=0xDBFF => self.half = c, _ => { let u = if (0xDC00..=0xDFFF).contains(&c) { vec![self.half, c] } else { vec![c] }; e.put(&String::from_utf16_lossy(&u), most); }
        }
        if v == Some(View::Notes) { self.keep = Some(self.m.now + 1.0); }
    }
    fn arrow(&mut self, vk: u16) {
        self.dirty = true; let v = self.opened; let x = &mut self.m.x; let e = match v { Some(View::Msg) => &mut x.draft, Some(View::Trans) => &mut x.tr.from, Some(View::Notes) => &mut x.notes, _ => return }; let was = e.s.len(); if e.go(vk) { if e.s.len() != was && v == Some(View::Notes) { self.keep = Some(self.m.now + 1.0); } return; }
        if v == Some(View::Notes) && matches!(vk, 0x26 | 0x28) { self.caret(|_, y, h| (None, y + if vk == 0x26 { -0.5 * h } else { 1.5 * h })); }
    }
    /// puts the caret of the note where `to` says; it gets the place of the caret and the height of a line
    fn caret(&mut self, to: impl FnOnce(f32, f32, f32) -> (Option<f32>, f32)) {
        let z = View::Notes.base(&self.m); let u = self.geo.u * View::Notes.zoom(&self.m); let e = &mut self.m.x.notes; let Some(l) = self.g.layout(&e.s, Fam::Text, 0.44 * u, 400, (z.0 - 2.0 * EDGE) * u, true) else { return };
        unsafe { let (mut x, mut y) = (0.0, 0.0); let mut h = windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS::default(); let n = e.s[..e.at].encode_utf16().count() as u32; if l.HitTestTextPosition(n, false, &mut x, &mut y, &mut h).is_err() { return; } let off = (y + h.height - (z.1 - 2.0 * EDGE - 0.95) * u).max(0.0); let (a, b) = to(x, y, h.height); let b = if a.is_some() { b + if self.m.x.typing { off } else { 0.0 } } else { b };
            let (mut t, mut i) = (BOOL(0), BOOL(0)); if l.HitTestPoint(a.unwrap_or(x), b.max(0.0), &mut t, &mut i, &mut h).is_ok() { e.from_utf16(h.textPosition + if t.as_bool() { h.length } else { 0 }); } } self.dirty = true;
    }
    fn translate(&mut self) { let t = &mut self.m.x.tr; let s: String = t.from.s.trim().chars().take(crate::tools::LONG).collect(); if s.is_empty() { return; } t.n += 1; t.busy = true; t.bad = false; t.pick = false; crate::work::translate(s, t.to.clone(), t.n); self.dirty = true; self.moving = true; }
    /// the drop zone under the file
    fn over_zone(&mut self, at: POINTL) { let (x, y) = ((at.x - self.rect.left) as f32, (at.y - self.rect.top) as f32); let z = self.i.hits.iter().find(|h| matches!(h.act, Act::Zone(_)) && h.q.has(x, y)).and_then(|h| if let Act::Zone(i) = h.act { Some(i) } else { None }); if z != self.m.x.zone { self.m.x.zone_was = self.m.x.zone; self.m.x.zone_at = self.m.now; self.m.x.zone = z; self.dirty = true; self.moving = true; } }
    /// the Uninstall page looks at what you dropped or chose. Nothing goes before you press its button
    fn remove(&mut self, f: &[PathBuf]) {
        let r = &mut self.m.x.remove; if !r.busy() || r.step == crate::remove::Step::Open { r.n += 1; let [p] = f else { r.item = crate::remove::Item { name: crate::lang::tr("More than one").into(), ..Default::default() }; r.step = crate::remove::Step::No("Drop one app or folder at a time"); return self.open(View::Remove) }; r.step = crate::remove::Step::Looking; r.item = crate::remove::Item { path: p.clone(), name: crate::remove::name(p), ..Default::default() }; let n = r.n; self.icon(p.to_string_lossy().into()); crate::remove::look(p.clone(), n); }
        self.open(View::Remove); self.leave = Some(self.m.now + 12.0); self.moving = true;
    }
    fn forget_share(&mut self) { self.m.x.file = None; self.m.x.thumb = None; for f in std::mem::take(&mut self.m.x.got) { if !self.m.tray.contains(&f) { self.m.files.remove(&f); } } }
    /// hands files to Quick Share; there you choose the device
    fn share(&mut self, f: &[PathBuf]) { let q = quick_share_exe(); if f.is_empty() || !q.exists() { return; } match std::process::Command::new(q).args(f).spawn() { Ok(_) => { self.sent_at = Some(self.m.now + 180.0); self.forget_share(); self.m.x.file = f.first().cloned(); self.m.x.thumb = None; crate::work::thumb(f[0].clone()); } Err(e) => log(&format!("Quick Share: {e}")) } }
    fn load_tools(&mut self) {
        // a file that is there but cannot be read is put aside, never written over
        use crate::needs::*; let at = |n: &str| data_dir().join(n); let get = |n: &str| match fetch(&at(n), 5) { Ok(b) => b.map(|b| String::from_utf8(b).map_err(|_| "not UTF-8".to_string())).transpose(), Err(e) => Err(e.to_string()) };
        let j = match get("tools.json").and_then(|s| s.map_or(Ok(None), |s| serde_json::from_str(&s).map(Some).map_err(|e| e.to_string()))) { Ok(j) => j, Err(e) => { aside(&at("tools.json"), &e); None } }; if j.is_none() { self.m.x.care.on[1] = self.on("breaks", false); } let j = j.unwrap_or(serde_json::Value::Null); self.m.x.load(&j);
        // older versions kept the script readable in tools.json, and the notes in notes.txt
        let wrote = |n: &str| private(&meanwhile(&at(n)), 5).ok().flatten().filter(|t| !t.trim().is_empty());
        let (mut s, mut a, shut) = unpack(&at("script.dat"), j["script"].as_str()); if let Some(t) = wrote("script.dat") { s = if shut { t } else { a = true; unpack(&at("script.dat"), Some(&t)).0 }; } self.m.x.prompt.text = s; self.no_script = shut;
        let (plain, held) = match fetch(&at("notes.txt"), 5).map(|b| b.map(String::from_utf8)) { Ok(Some(Ok(s))) => (Some(s), false), Ok(Some(Err(_))) => (None, !aside(&at("notes.txt"), "not UTF-8")), Ok(None) => (None, false), Err(_) => (None, true) };
        let (mut s, mut b, shut) = unpack(&at("notes.dat"), plain.as_deref().map(|s| s.trim_start_matches('\u{feff}'))); if let Some(t) = wrote("notes.dat") { s = join(&s, &t); b = !shut; } self.m.x.notes.set(&s); self.m.x.shut = shut || held; let old = a || b && !held; if self.no_script || self.m.x.shut { self.keep = Some(self.m.now + 10.0); }
        self.m.x.prompt.wpm = self.m.x.prompt.wpm.max(60); if old { self.save_tools(); } self.set_tools();
    }
    /// what style.json says about them
    /// the preview from Settings is over after 20 seconds, but not while you look at its page. It never counts as a lesson
    fn end_try(&mut self, now: f64, at_once: bool) { if self.m.duo_try.map_or(false, |t| at_once || now > t + 20.0 && self.opened != Some(View::DuoX)) { self.m.duo_try = None; if self.m.pinned == Some(Live::Duo) { self.m.pinned = None; } self.dirty = true; } }
    /// your own pictures instead of Pip; read again each time they are needed, so new ones count at once
    fn figure(&mut self) { self.m.figure = crate::pip::load(&self.g, &data_dir().join("figure")); }
    fn set_tools(&mut self) {
        self.figure();
        self.m.duo_at = self.on("duolingo", false).then(|| crate::needs::duo_time(self.style["duoAt"].as_str())); crate::drop::glass_off(!self.on("glass", true)); self.m.x.off = ["teleprompter", "keywipe", "translate", "notes", "breather", "ocr", "stats", "reminders", "uninstall"].into_iter().filter(|k| !self.on(k, true)).collect(); sys::TRANSLATE.store(self.m.x.has("translate"), Relaxed); sys::SCAN.store(self.m.x.has("ocr"), Relaxed);
        self.m.x.zoom = self.style["pageSize"].as_f64().map_or(crate::tools::PAGE, |n| n as f32 / 100.0).clamp(1.0, 1.7); let room = ((self.geo.mon.right - self.geo.mon.left) as f32 / self.geo.u.max(1.0) - 1.5) / self.m.x.zoom; self.m.x.home = crate::tools::home(&self.style, self.m.cal_on, room);
    }
    fn save_tools(&mut self) {
        self.keep = None; let put = |n: &str, s: String| { let (f, t) = (data_dir().join(n), data_dir().join(format!("{n}.tmp"))); if std::fs::write(&t, s).and_then(|_| std::fs::rename(&t, &f)).is_err() { log(&format!("{n} could not be saved")); } };
        let seal = |n: &str, s: &str| { let f = data_dir().join(n); s.is_empty() && !f.exists() || crate::needs::seal(&f, s.as_bytes()) && crate::needs::unseal(&f).as_deref() == Some(s.as_bytes()) };
        // could not be read before: once it can, what you wrote in the meantime comes after it
        use crate::needs::{fetch, unpack}; if self.no_script { let (s, _, shut) = unpack(&data_dir().join("script.dat"), Some(&self.m.x.prompt.text)); if !shut { self.no_script = false; self.m.x.prompt.text = s; } }
        if self.m.x.shut { if let Ok(Ok(p)) = fetch(&data_dir().join("notes.txt"), 1).map(|b| b.map(String::from_utf8).transpose()) { let (s, _, shut) = unpack(&data_dir().join("notes.dat"), p.as_deref()); if !shut { self.m.x.shut = false; let all = crate::needs::join(&s, &self.m.x.notes.s); if all != self.m.x.notes.s.trim_end() { self.m.x.notes.set(&all); } self.dirty = true; } } }
        // while the file is shut the text goes beside it, and from there into the file later. The script is never written readable: if nothing can be
        // encrypted, tools.json stays as it is, for an old one can hold the only copy
        let store = |n: &str, s: &str, shut: bool| { let new = crate::needs::meanwhile(&data_dir().join(n)); if !shut { let ok = seal(n, s); if ok { let _ = std::fs::remove_file(new); } ok } else if s.trim().is_empty() { let _ = std::fs::remove_file(new); true } else { seal(&format!("{n}.new"), s) } };
        let kept = store("script.dat", &self.m.x.prompt.text, self.no_script); if kept { put("tools.json", self.m.x.save().to_string()); } else { log("the script could not be encrypted, it is tried again"); }
        if self.m.x.shut && !store("notes.dat", &self.m.x.notes.s, true) { log("the notes could not be encrypted, they are tried again"); }
        if !kept || self.no_script || self.m.x.shut { self.keep = Some(self.m.now + 30.0); }
        if !self.m.x.shut { let f = data_dir().join("notes.txt"); if store("notes.dat", &self.m.x.notes.s, false) { let _ = std::fs::remove_file(f); } else { log("the notes could not be encrypted"); put("notes.txt", self.m.x.notes.s.clone()); } }
    }
    fn wipe_over(&mut self) { crate::work::wipe_end(); self.m.x.wipe.end = None; if self.opened == Some(View::Wipe) { self.opened = None; } self.dirty = true; }
    fn typed(&mut self, c: u16) {
        if self.m.x.typing { return self.typed_in(c); } if self.opened != Some(View::Remind) { return; } self.dirty = true;
        match c {
            8 => { self.m.typed.pop(); } 127 => { let s = self.m.typed.trim_end(); let n = s.rfind(' ').map_or(0, |i| i + 1); self.m.typed.truncate(n); }
            27 => { self.m.typed.clear(); self.opened = None; }
            13 => if let Some((text, at)) = crate::needs::remind(&self.m.typed, self.m.local()) { let s = crate::needs::when(at, self.m.local()); let at = at - self.m.off(); self.m.reminders.push(crate::needs::Reminder { at, text }); self.m.reminders.sort_by_key(|r| r.at); crate::needs::save(&self.m); self.m.typed.clear(); self.opened = None; self.note(Note::Text(0xEA8F, ORANGE, s, String::new()), 3.0); }
            0..=31 => {} 0xD800..=0xDBFF => self.half = c,
            _ => { let u = if (0xDC00..=0xDFFF).contains(&c) { vec![self.half, c] } else { vec![c] }; if self.m.typed.chars().count() < 80 { self.m.typed.extend(char::decode_utf16(u).flatten()); } }
        }
    }
    /// what the island shows now. A call always wins; the rest comes back when it ends
    /// the island plays its unlock to the end, over the desktop
    fn unlocked(&self) -> Option<f64> { let t = self.m.scan.1; match self.m.scan.0 { Scan::Open => Some(t + 0.6), _ => None }.filter(|t| self.m.now < *t) }
    fn pick(&self) -> View {
        if self.unlocked().is_some() || self.l.unlocking { return View::Lock; }
        if let Some(c) = &self.m.call { if self.opened == Some(View::CallCard) || c.phase == Phase::Ringing && !c.quiet { return View::CallCard; } if self.opened.is_none() { return if self.m.note.is_some() { View::Note } else { View::Call }; } }
        if let Some(v) = self.opened { return if v == View::ProgX && self.m.prog().is_none() && self.m.progs.iter().any(|p| p.done && self.m.now >= p.at + 0.52) { View::ProgDoneX } else { v }; } let level = self.m.note.as_ref().map_or(false, |n| n.n.level().is_some()); if !self.locked && !level && self.m.timer_done.is_none() && self.on("progress", true) { if let Some(p) = self.m.sharing() { return if p.done { View::ProgDone } else { View::Prog }; } } if self.m.note.is_some() { return View::Note; } if self.locked { return View::Lock; } if self.m.need().is_some() && self.m.timer_done.is_none() { return View::Need; }
        if self.on("agents", true) && self.m.agent().map_or(false, |a| matches!(a.work, Work::Approval | Work::Input)) { return View::Agent; } if self.on("progress", true) && self.m.progs.iter().any(|p| p.done) { return View::ProgDone; }
        self.m.order().first().map_or(if self.m.glance.is_some() { View::Glance } else { View::Idle }, |k| match k { Live::Rec => View::Rec, Live::Ai => View::Agent, Live::Prog => View::Prog, Live::Timer => View::Timer, Live::Media => View::Music, Live::Duo => View::Duo })
    }
    fn home(&self) -> View { let busy = self.m.agent().map_or(false, |a| a.work != Work::Done); if busy && !self.m.media.as_ref().map_or(false, |k| k.playing) { View::Agents } else { View::Home } }
    fn open(&mut self, v: View) { if self.locked { return; } if v == View::Remind { return self.write(); } if v == View::Notes { self.opened = Some(v); self.dirty = true; return self.write_in(); } if v == View::Agents { crate::agents::refresh_usage(); } if v == View::DuoX { self.figure(); } if v == View::Clips { self.small_clips(); self.m.x.sort = 0; self.m.x.roll = crate::spring::Spring::at(0.0); } if matches!(v, View::Tray | View::Home) { for f in self.m.tray.clone() { if v == View::Home { self.icon(f.to_string_lossy().into()); } else if !self.m.files.contains_key(&f) { self.m.files.insert(f.clone(), (None, String::new())); crate::work::file(f); } } if v == View::Tray { self.m.x.shelf = crate::spring::Spring::at(0.0); } } if v == View::Breathe { self.m.x.care.look = None; } if v == View::Calendar { self.m.day = None; self.m.month = 0; } if let (View::Buds | View::Power, Some(b)) = (v, &self.m.buds_mode) { crate::buds::battery(&b.0); } self.opened = Some(v); self.dirty = true; }
    /// a live activity opens into its page; an agent and a recording have none, they only take the middle
    fn expand(&mut self, k: Live) { match k { Live::Media => { let v = self.home(); self.open(v) } Live::Timer => self.open(View::TimerX), Live::Prog => self.open(View::ProgX), Live::Duo => self.open(View::DuoX), Live::Ai | Live::Rec => {} } }
    /// Face ID setup, in the island
    fn enroll(&mut self) {
        if self.locked || self.m.enroll.is_some() { return; } let Some(f) = auth::Face::enroll(&auth::camera(&self.style)) else { return log("Face ID setup: the helper did not start") };
        self.face = Some((f, self.m.now + 45.0)); self.m.enroll = Some(Enroll { at: self.m.now, ..Default::default() }); self.opened = Some(View::Enroll); self.place(); self.moving = true;
    }
    fn enroll_step(&mut self, now: f64) {
        let Some(e) = &mut self.m.enroll else { return };
        match e.end {
            // closed by a click, the lock or another page
            None if self.opened != Some(View::Enroll) => { log("Face ID setup: cancelled"); self.face = None; e.end = Some((false, now - 2.0)); self.moving = true; }
            None if now > e.at + 45.0 => { log("Face ID setup: no face in 45 s"); self.face = None; e.end = Some((false, now)); self.moving = true; }
            Some((ok, t)) => { let hold = if ok { 2.5 } else { 1.3 }; if now > t + hold && self.opened == Some(View::Enroll) { self.opened = None; self.moving = true; } if now > t + hold + 0.8 { self.m.enroll = None; self.place(); } } _ => {}
        }
    }
    /// the mode is not known any more: its page goes too
    /// the small pictures of the shelf, made only when the page is there to show them
    fn small_clips(&mut self) { let Ok(c) = self.g.ctx() else { return }; for k in self.m.clips.iter_mut().filter(|k| k.small.is_none()) { if let crate::clip::What::Picture(d) = &k.what { k.small = crate::clip::bmp(d).and_then(|b| self.g.decode(&c, &b, Some((480, 480))).ok()); } }
        for f in self.m.clips.iter().map(|k| k.exe.clone()).filter(|f| !f.is_empty()).collect::<Vec<_>>() { self.icon(f); } }
    /// asks once for the picture of a program or a file
    fn icon(&mut self, f: String) { if !self.m.icons.contains_key(&f) { self.m.icons.insert(f.clone(), None); crate::work::icon(f); } }
    fn no_mode(&mut self) { self.m.buds_mode = None; self.m.ear_held = false; if self.opened == Some(View::Buds) { self.opened = Some(if crate::ears::has_power(&self.m) { View::Power } else { View::Home }); } self.moving = true; }
    fn buds_picture(&mut self) { if self.m.buds.is_none() { self.m.buds = self.g.ctx().ok().and_then(|c| self.g.load(&c, &data_dir().join("buds.png"), Some((160, 160))).ok()); } }
    fn note(&mut self, n: Note, s: f64) {
        // the switches of the Settings app
        let k = match &n { Note::Volume(..) | Note::Brightness(_) | Note::Silent(_) | Note::Mic(_) => "volume", Note::Buds(..) | Note::Hear(..) | Note::Text(0xE702, ..) | Note::MouseLow(_) => "devices", Note::Battery(..) | Note::Mode(_) | Note::Refresh(..) => "battery", Note::Net(..) | Note::Online(_) => "network", Note::Copied(_) => "clipboard", Note::Toast(..) => "notifications", Note::Done(_) => "agents", Note::Hello => "hello", Note::Text(..) => "notch", _ => "keyboard" };
        if let Note::Buds(n, b, on) = &n { let since = self.m.buds_on.as_ref().filter(|o| o.0 == *n).map_or(self.m.now, |o| o.2); self.m.buds_on = (*on && self.on("devices", true)).then(|| (n.clone(), self.m.buds_power.as_ref().filter(|o| o.0 == *n).and_then(|o| crate::ears::low(&o.1)).or(*b), since)); if *on { self.buds_picture(); } else { self.m.buds_power.take_if(|o| o.0 == *n); if self.m.buds_mode.as_ref().map_or(false, |o| o.0 == *n) { self.no_mode(); } } }
        // the network always comes up while the hello is written
        if matches!(n, Note::Net(..) | Note::Online(_)) && self.m.note.as_ref().map_or(false, |o| o.n == Note::Hello) { return; }
        // Quick Share changes the Wi-Fi by itself; its progress matters more
        if matches!(n, Note::Net(..) | Note::Online(_)) && self.m.progs.iter().any(|p| p.id == "qs") { return; }
        if !self.on("notch", true) || !self.on(k, true) || self.pair { return; } self.dirty = true; let now = self.m.now;
        match &mut self.m.note { Some(o) if o.n.same(&n) => o.update(n, now, s), _ => self.m.note = Some(Shown::new(n, now, s)) }
    }
    fn event(&mut self, e: Ev) {
        let now = self.m.now; self.dirty = true;
        match e {
            Ev::Media(x, new) => { let was = self.m.media.as_ref().map_or(false, |k| k.playing); if was && !x.as_ref().map_or(false, |k| k.playing) { self.paused_at = now; }
                if new { self.m.lines.clear(); if let Some(k) = x.clone() { small_thread("lyrics", move || { let l = crate::lyrics::find(&k.title, &k.artist, &k.album, k.end); send(Ev::Lines(format!("{}|{}", k.title, k.artist), l)); }); } } if x.is_none() { self.m.art = None; self.art = None; self.l.set_art(None); } self.m.media = x;
                if new && self.m.media.as_ref().map_or(false, |k| k.app.to_lowercase().contains("bitchord")) { crate::connect::song(); }
                if new { let t = self.m.media.as_ref().map_or(String::new(), |k| k.title.clone()); match self.goal.take() { Some((g, n, _)) if g != t && n > 0 => { self.goal = Some((g, n - 1, now + 10.0)); media::cmd(media::Cmd::Next) } _ => self.find_queue() } } }
            Ev::Video => self.dirty = true,
            Ev::Glass => { self.engine = crate::glass::take(); if self.locked { self.make_glass(self.m.now); } }
            Ev::Queue(t, v) => if self.locked && self.m.media.as_ref().map_or(false, |k| k.title == t) { let c = self.g.ctx().ok(); let old = std::mem::take(&mut self.m.queue);
                let new: Vec<Next> = v.into_iter().map(|(k, b)| { let art = b.and_then(|b| self.g.decode(c.as_ref()?, &b, Some((128, 128))).ok()).or_else(|| old.iter().find(|o| o.title == k.title && o.artist == k.artist)?.art.clone()); Next { title: k.title, artist: k.artist, art } }).collect(); self.l.set_queue(old, &new); self.m.queue = new; self.moving = true; }
            Ev::Art(b) => { self.art = b; self.asked.clear(); let Ok(c) = self.g.ctx() else { return }; self.m.old_art = self.m.art.take(); self.m.art = self.art.as_ref().and_then(|b| self.g.cover(&c, b, (256, 256)).ok()); self.m.flip_at = now; self.m.accent = self.m.art.as_ref().map_or(WHITE, |b| accent(&self.g, b)); self.moving = true; if self.locked { self.lock_art(); }
                // a thumbnail is a blur on the whole screen: look for the real one, once for each song
                self.large_art(); }
            Ev::Cover(key, b) => if self.m.media.as_ref().map_or(false, |k| format!("{}|{}", k.title, k.artist) == key) { let Ok(c) = self.g.ctx() else { return }; if let Ok(a) = self.g.cover(&c, &b, (256, 256)) { self.m.art = Some(a); self.art = Some(b); if self.locked { self.lock_art(); } self.moving = true; } }
            Ev::Upcoming => { self.find_queue(); self.large_art(); }
            Ev::Pair(Some(c)) => { self.pair = true; self.m.note = Some(Shown::new(Note::Text(0xE8D6, C::rgb(0xFF375F), format!("{} {}", &c[..3], &c[3..]), crate::lang::tr("Same number in BitChord? Click").into()), now, 85.0)); }
            Ev::Pair(None) => { if std::mem::take(&mut self.pair) { self.m.note = None; } if crate::connect::paired() { self.note(Note::Text(0xE73E, GREEN, crate::lang::tr("BitChord is connected").into(), String::new()), 3.0); } }
            Ev::Lines(k, l) => if self.m.media.as_ref().map_or(false, |m| format!("{}|{}", m.title, m.artist) == k) { self.m.lines = l; },
            Ev::Agents(mut a) => { let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()); for x in &mut a { x.since = now - (unix - x.since).max(0.0); } let find = |v: &[Agent], id: &str| v.iter().find(|x| x.id == id).map(|x| x.work); for n in &a { let old = find(&self.m.agents, &n.id); if old.is_some() && old != Some(n.work) { match n.work { Work::Done => { self.note(Note::Done(n.id.clone()), 10.0); sound("chime.wav"); } Work::Approval | Work::Input => sound("chime.wav"), _ => {} } } } self.m.agents = a; }
            Ev::Hear(n, h) => {
                use crate::buds::Heard; let ours = self.m.buds_mode.as_ref().map_or(false, |b| b.0 == n); if !self.on("devices", true) { if ours { self.no_mode(); } return; }
                let (k, first) = match h {
                    Heard::Mode(k, first) => (k, first), Heard::Gone => { if ours { self.no_mode(); } return; } Heard::No => { if let (true, Some((_, k, ..))) = (ours, self.m.buds_mode.clone()) { self.m.ear.go(crate::ears::slot(&n, k)); self.m.ear_no = now; self.moving = true; } return; }
                    Heard::Power(mut p) => {
                        // buds out of their case no longer know its battery: keep what they said last
                        if let Some((_, old)) = self.m.buds_power.as_ref().filter(|o| o.0 == n) { p[2] = p[2].or(old[2]); }
                        // connected before the app started: no news, so no card on the lock screen (it shows for 300 s)
                        if let Some(b) = crate::ears::low(&p) { match &mut self.m.buds_on { Some(o) if o.0 == n => o.1 = Some(b), None => self.m.buds_on = Some((n.clone(), Some(b), now - 300.0)), _ => {} } }
                        self.m.buds_power = Some((n, p)); self.dirty = true; return;
                    }
                };
                let to = crate::ears::slot(&n, k); let old = self.m.buds_mode.take().filter(|o| o.0 == n);
                if old.is_none() { self.m.ear = crate::drop::Knob::at(to); self.buds_picture(); } else if !self.m.ear_held { self.m.ear.go(to); } self.moving = true;
                let was = old.as_ref().map(|o| o.1); if was == Some(k) { self.m.buds_mode = old; return; }
                self.m.buds_mode = Some((n.clone(), k, was, now)); if first || self.opened == Some(View::Buds) { return; }
                let b = self.m.buds_on.as_ref().filter(|o| o.0 == n).and_then(|o| o.1); self.note(Note::Hear(n, k, b), 3.0);
            }
            Ev::Mouse(b) => { let b = b.filter(|_| self.on("devices", true)); let old = std::mem::replace(&mut self.m.mouse, b.map(|b| b.0)); if let Some((b, c)) = b { if crate::mouse::runs_low(old, b, c) { self.note(Note::MouseLow(b), 3.5); } } }
            // our own copies: a picture to read
            Ev::Shot(Some(crate::clip::What::Picture(d))) => { self.m.x.reading = true; self.m.x.ocr.clear(); self.m.x.ocr_n += 1; crate::work::ocr(d, self.m.x.ocr_n); self.open(View::Ocr); } Ev::Shot(_) => { log("text in a picture: the picture could not be read"); self.note(Note::Text(0xE7BA, ORANGE, crate::lang::tr("No picture to read").into(), String::new()), 3.0); }
            Ev::Picked(n, w, copy) => {
                if n != self.pick { return; } self.pick += 1; self.slow_until = 0.0; let old = self.held.take();
                // back to what you had copied, unless something else was copied since
                if let Some(o) = old.filter(|_| crate::clip::number() == copy) { self.hush = now + 0.6; crate::clip::put(&o, self.inp, true); }
                // a picture or a file: there is nothing to translate, the page asks for the words. After the page came you may have begun to type
                let Some(crate::clip::What::Text(s)) = w else { if self.m.x.tr.grab > 0.0 { self.m.x.tr.grab = now; } return }; if std::mem::take(&mut self.m.x.tr.grab) <= 0.0 && !self.m.x.tr.from.s.is_empty() { return; } let g = crate::tools::Got::new(self.spot.clone(), &s); self.m.x.tr.from.set(&g.text); self.m.x.tr.got = Some(g); self.m.x.tr.out.clear(); self.open(View::Trans); if !self.m.x.typing { self.leave = Some(now + 12.0); } self.translate();
            }
            Ev::Icon(f, h) => { let b = self.g.ctx().ok().and_then(|c| self.g.from_hbitmap(&c, h).ok()); self.m.icons.insert(f, b); }
            Ev::File(f, h, s) => { let b = self.g.ctx().ok().filter(|_| h != 0).and_then(|c| self.g.from_hbitmap(&c, h).ok()); if self.m.tray.contains(&f) || self.m.x.got.first() == Some(&f) { self.m.files.insert(f, (b, s)); } }
            Ev::Chosen(p) => self.remove(&[p]),
            Ev::Remove(n, step, item) => { use crate::remove::Step::*; if n != self.m.x.remove.n { return; } if let Some(i) = item { self.icon(i.path.to_string_lossy().into()); self.m.x.remove.item = *i; } self.m.x.remove.step = step; self.moving = true; let name = self.m.x.remove.item.name.clone();
                // the page is closed: a short message instead
                if self.opened != Some(View::Remove) { let tr = |s: &str| crate::lang::tr(s).to_string(); let ok = C::rgb(0x30D158); let k = match &self.m.x.remove.step { Gone => Some((0xE73E, ok, "Uninstalled")), Moved(_) => Some((0xE73E, ok, "In the Recycle Bin")), Stuck => Some((0xE7BA, ORANGE, "Did not close")), No(_) => Some((0xE7BA, ORANGE, "Not removed")), NoBack(_) => Some((0xE7BA, ORANGE, "Not put back")), _ => None }; if let Some((i, c, s)) = k { self.note(Note::Text(i, c, tr(s), name), 3.0); } } }
            Ev::Clip(w, exe, name) => if self.on("clipboard", true) { let at = self.m.local(); crate::clip::push(&mut self.m.clips, crate::clip::Clip { exe, name, at, ..w.into() }); if self.opened == Some(View::Clips) { self.small_clips(); } }
            Ev::Hung(h) => { self.m.hung = h.filter(|_| self.on("frozen", true)); self.m.hung_sure = false; if self.opened == Some(View::Hung) { self.opened = None; } self.dirty = true; }
            Ev::Weather(w) => self.m.weather = Some(w), Ev::Events(v) => { self.m.events = v; if !self.m.cal_on { self.m.cal_on = true; self.set_tools(); self.place(); } }
            Ev::Note(n, s) => { if matches!(&n, Note::Text(_, _, a, _) if a.starts_with("Claude ·")) { return; } if let Note::Net(true, up, _) = &n { self.m.vpn = *up; } self.note(n, s) }
            Ev::Toast(app, title, text, icon, pic, back) => { let c = self.g.ctx().ok(); let pic = c.as_ref().filter(|_| pic != 0).and_then(|c| self.g.from_hbitmap(c, pic).ok()); if self.locked || app.is_empty() || app == "Claude" { return; } if let Some(c) = crate::needs::code(&format!("{title}\n{text}")).filter(|_| self.on("codes", true)) { self.m.code = Some((c, now + crate::needs::CODE)); self.dirty = true; return; } self.m.toast_icon = pic.or_else(|| self.g.decode(c.as_ref()?, &icon?, Some((96, 96))).ok());
                self.m.toast_app = app.clone(); let hues = [0x30D158, 0x0A84FF, 0xFF9F0A, 0xFF375F, 0xBF5AF2, 0x64D2FF]; self.m.toast_c = self.m.toast_icon.as_ref().map_or_else(|| C::rgb(hues[app.bytes().map(|b| b as usize).sum::<usize>() % 6]), |b| accent(&self.g, b)); if self.m.toast_icon.is_some() { self.moving = true; }
                if !self.on("notifications", true) { return; }
                // you are answering the one before: only the icon, or your words would go to somebody else
                if self.opened == Some(View::Msg) { self.m.toast = Some(now + 3.0); return; }
                let face = back.face.as_ref().filter(|f| std::fs::metadata(f).map_or(false, |m| m.len() < 8 << 20)).and_then(|f| std::fs::read(f).ok()).and_then(|b| self.g.cover(c.as_ref()?, &b, (128, 128)).ok());
                self.m.x.msg = Some(crate::tools::Msg { app: app.clone(), title: title.clone(), text: text.clone(), back, icon: self.m.toast_icon.clone(), face, at: now }); if self.i.over { self.rest = Some(now + 0.6); }
                self.note(Note::Toast(app, title, text), 5.0) }
            Ev::Sent(ok) => { let s = self.sending.take(); self.m.x.sent = Some((now, ok)); self.m.x.typing = false; self.leave = Some(now + 1.6); log(if ok { "notification: reply sent" } else { "notification: reply not sent" }); if ok { self.m.x.draft = Default::default(); } else if let Some(s) = s { self.hush = now + 0.6; crate::clip::put(&crate::clip::What::Text(s), self.inp, false); if let Some(k) = &self.m.x.msg { crate::work::open_from(k.back.clone()); } } }
            Ev::Stats(n) => { let b = self.m.battery.map_or(0.0, |b| b.0 as f32); let pc = |x: (f64, f64)| if x.1 > 0.0 { (100.0 * x.0 / x.1) as f32 } else { 0.0 }; let s = &mut self.m.x.stats; for (i, v) in [n.cpu, pc(n.ram), n.gpu, pc(n.disk), (n.net.0 + n.net.1) as f32, b].into_iter().enumerate() { s[i].push(v); } (s[1].used, s[1].total) = n.ram; (s[3].used, s[3].total) = n.disk; (s[4].down, s[4].up) = n.net; }
            Ev::Translated(n, a) => { let t = &mut self.m.x.tr; if n == t.n { t.busy = false; match a { Some((s, src, _)) => { t.out = s; t.src = src; } None => { t.bad = true; t.out.clear(); } } } }
            Ev::NotPasted(there) => self.note(Note::Text(0xE7BA, ORANGE, crate::lang::tr("Not replaced").into(), crate::lang::tr(if there { "Paste it with Ctrl + V" } else { "Something else was copied" }).into()), 4.0),
            Ev::Read(n, s) => if n == self.m.x.ocr_n { self.m.x.reading = false; self.m.x.ocr = s; }
            Ev::Script(s) => { self.m.x.prompt.text = s; self.m.x.prompt.pos = 0.0; self.m.x.prompt.run = None; self.keep = Some(now); self.open(View::Prompt); }
            Ev::Thumb(b) => self.m.x.thumb = self.g.ctx().ok().and_then(|c| self.g.from_hbitmap(&c, b).ok()),
            Ev::Behind(b) => { self.clear = if self.m.behind.is_some() { 0.95 - 0.2 * b } else { 0.54 - 0.24 * b }; self.dirty = true; }
            Ev::Mute(m, v) => { let mine = self.locked && self.l.grab == Some(Grab::Volume); if !mine { self.l.volume = v; } // our own slider answers late
                let was = self.muted.replace(m); if was.is_some_and(|w| w != m) { self.note(Note::Silent(m), 3.0) } else if self.m.seek.is_none() && !mine { self.note(Note::Volume(v, m), 3.0); } }
            Ev::Privacy { cam, mic, screen, place, call } => { self.m.cam = cam; self.m.mic = mic; let c = if cam { Some(C::rgb(0x30D158)) } else if mic { Some(C::rgb(0xFF9F0A)) } else if screen { Some(C::rgb(0xFF453A)) } else if place { Some(C::rgb(0x0A84FF)) } else { None }; if c != self.m.private.map(|p| p.0) { self.m.private = c.map(|c| (c, now)); } self.call_state(call); }
            Ev::RingEnd => if self.m.call.as_ref().map_or(false, |c| c.phase == Phase::Ringing) { log("call: stopped ringing"); if let Some(c) = &mut self.m.call { c.phase = Phase::Ended; c.since = now; } if self.opened == Some(View::CallCard) { self.opened = None; } self.dirty = true; },
            Ev::Ring(app, who) => if self.m.call.as_ref().map_or(true, |c| c.phase == Phase::Ended || c.phase == Phase::Ringing && !who.ends_with(" call")) { log("call: incoming"); self.m.call = Some(Call { app, who, phase: Phase::Ringing, since: now, muted: false, can_mute: false, can_end: false, can_answer: false, quiet: false }); },
            Ev::Call(i) => if let Some(c) = &mut self.m.call { if let Some(w) = i.who { c.who = w; } c.muted = i.muted; c.can_mute = true; c.can_end = true; },
            Ev::Record => if self.rec.is_none() { self.record() },
            Ev::Prog(mut p) => { p.at = now; p.from = self.m.progs.iter().find(|x| x.id == p.id).and_then(|x| x.shown(now)).unwrap_or(0.0); let ex = self.m.progs.iter().position(|x| x.id == p.id); match ex { Some(i) => self.m.progs[i] = p, None => self.m.progs.push(p) } }
            Ev::Received(v) => { self.forget_share(); if let Some(f) = v.first() { self.m.x.file = Some(f.clone()); crate::work::file(f.clone()); } self.m.x.got = v; }
            Ev::ProgGone(id) => { if id == "qs" { self.forget_share(); } self.m.progs.retain(|p| p.id != id) }
            Ev::Key(Key::Lock) => if self.on("lockScreen", true) { self.lock("Win+L") } else { self.real_lock() }, Ev::Key(Key::Record) => self.record(),
            Ev::Key(Key::Remind) => self.write(),
            Ev::Key(Key::Translate) => if !self.locked && !self.full && self.on("notch", true) && self.m.x.tr.grab <= 0.0 { self.pick += 1; self.slow_until = now + 3.0; self.spot = crate::work::spot(unsafe { GetForegroundWindow() }); self.held = crate::clip::read(); self.m.x.tr.grab = now + 0.9; crate::work::copy_key(); },
            Ev::Key(Key::Scan) => if !self.locked && self.on("notch", true) { self.act(Act::Scan, 0.0) },
            Ev::Key(Key::Saved) => { self.settings(); }
            Ev::Key(Key::Usage) => { let v = if self.opened == Some(View::Agents) { None } else { Some(View::Agents) }; match v { Some(v) => { self.open(v); self.leave = Some(now + 6.0) } None => self.opened = None } }
            Ev::Face(_) if !self.locked || self.l.unlocking => {}
            Ev::Enroll(s, dirs, center, b) => if let Some(e) = self.m.enroll.as_mut().filter(|e| e.end.is_none()) {
                e.center = center; for (i, t) in e.dirs.iter_mut().enumerate() { if dirs >> i & 1 == 1 && t.is_none() { *t = Some(now); } } let side = auth::SIDE as u32;
                if !b.is_empty() { e.pic = self.g.ctx().ok().and_then(|c| self.g.raw(&c, &b, side, side).ok()); }
                if s == 5 { e.soft = e.pic.as_ref().and_then(|p| blurred_copy(&self.g, p, side, side, 16.0).ok()); log("Face ID set up"); e.end = Some((true, now)); } else if s == 9 { log("Face ID setup failed"); e.end = Some((false, now)); } if e.end.is_some() { self.face = None; } self.moving = true;
            },
            Ev::Ask(a) => if self.locked && !self.l.unlocking && self.on("agents", true) { log("Claude asks for a permission"); self.m.asks.push(a) } else { crate::agents::answer(a.id, None) },
            Ev::AskGone(id) => { self.m.asks.retain(|a| a.id != id); if self.m.asks.is_empty() { self.review = false; } }
            Ev::Face(s) => match s { 1 => self.m.scan(Scan::Wait), 2 => self.m.scan(Scan::Seen), 3 => { log("Face ID: matched"); if (self.on("faceAuto", true) && !std::mem::take(&mut self.review)) || self.l.big.scanning() { self.start_unlock("face") } else { self.face = None; self.m.ready = true; self.l.pw.clear(); self.l.say = Say::Open; self.m.scan(Scan::Yes); self.moving = true; log("waiting for a key"); } } 4 => { self.m.scan(Scan::No); if let Some(f) = &mut self.face { f.1 = now + 60.0; } self.l.say = Say::FaceNo; self.miss = true; if let Big::In(_) = self.l.big { self.l.big = Big::Fail(now); self.moving = true; } } 9 => { self.face = None; self.m.scan(Scan::Rest); self.l.say = Say::Hint; self.l.close_big(now, true); } _ => {} },
            Ev::Password(n, ok) => { if !self.l.answered(n) { return log("password: a late answer was dropped"); } if self.locked && !self.l.unlocking { if ok { if std::mem::take(&mut self.miss) { if let Some((f, _)) = &mut self.face { f.learn(); } } self.start_unlock("password") } else { self.l.trouble = auth::trouble(); log(self.l.trouble.unwrap_or("wrong password")); self.l.wrong(self.m.now); } } } Ev::Quit => {}
        }
    }
    /// request.txt from the Settings app, or a changed style.json. False = neither (it was the key)
    fn settings(&mut self) -> bool {
        let f = data_dir().join("request.txt"); if let Ok(t) = std::fs::read_to_string(&f) { let _ = std::fs::remove_file(&f); match self.request(t.trim()) { Some(a) => match a.as_str() { "lock" => self.lock("settings"), "editHome" => self.act(Act::EditHome, 0.0), "duoTry" if !self.locked => { self.figure(); self.opened = None; self.m.note = None; self.m.duo_try = Some(self.m.now); if !self.m.live.iter().any(|l| l.0 == Live::Duo) { self.m.live.insert(0, (Live::Duo, None)); } self.m.pinned = Some(Live::Duo); self.dirty = true; } "duoTry" => {} "bitchord" => { log("BitChord: pairing is open for 5 minutes"); crate::connect::start(true) } "timerSet" => if self.opened == Some(View::TimerSet) { self.opened = None } else { self.ruler(); self.leave = Some(self.m.now + 8.0) }, "faceSetup" if self.on("notch", true) => self.enroll(), "faceSetup" => { let _ = hidden(std::process::Command::new(data_dir().join("FaceHelper.exe")).arg(data_dir()).arg(&auth::camera(&self.style)).arg("setup")).spawn(); } "faceTest" => self.lock("face test"), "faceReset" => { let _ = std::fs::remove_file(data_dir().join("face.dat")); } a => if let Some(s) = a.strip_prefix("timer ").and_then(|s| s.parse().ok()) { self.act(Act::TimerSet(s), 0.0) } }, None => log("settings request rejected") } return true; }
        let s = read_json(&data_dir().join("style.json")).unwrap_or_default(); if s != self.style && s.is_object() { if online::place(&s) != online::place(&self.style) { self.m.weather = None; online::ask_again(); } let wall = ["wallpaper", "wallpaperFilm"].iter().any(|k| s[*k] != self.style[*k]); self.style = s; if wall { self.wall_ahead(); } crate::lang::set(&self.style); if !self.on("clipboard", true) { self.m.clips.retain(|c| c.pin); } self.m.rem_on = self.on("reminders", true); sys::REMIND.store(self.m.rem_on, Relaxed); if !self.on("codes", true) { self.m.code = None; } if !self.on("frozen", true) { self.m.hung = None; } self.m.cal_on = online::calendar_on(); if !self.m.cal_on { self.m.events.clear(); } online::calendar_again(); sys::ISLAND.store(self.on("notch", true), Relaxed); self.geo = geometry(&self.style); self.set_tools(); self.place(); return true; } false
    }
    fn ruler(&mut self) { let n = self.m.x.len[self.m.x.rest as usize] as f64; self.m.ruler = Ruler { p: n, to: n, shown: n as i32, ..Default::default() }; self.open(View::TimerSet) }
    fn request(&mut self, t: &str) -> Option<String> { let ok = |a: &str| matches!(a, "faceSetup" | "faceTest" | "faceReset" | "lock" | "timerSet" | "duoTry" | "editHome" | "bitchord") || a.strip_prefix("timer ").map_or(false, |n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())); if !auth::has_password() { return ok(t).then(|| t.to_string()); } let now = self.m.now; self.nonces.retain(|_, x| now - *x < 300.0); let a = auth::signed(t)?; if !ok(&a.0) || self.nonces.insert(a.1, now).is_some() { return None; } Some(a.0) }
    /// microphone use by Discord or WhatsApp = a running call
    fn call_state(&mut self, app: Option<String>) {
        let now = self.m.now; match (&mut self.m.call, app) {
            (Some(c), Some(_)) if c.phase != Phase::Active => { c.phase = Phase::Active; c.since = now; self.opened = None; log("call: active"); }
            (Some(c), None) if c.phase == Phase::Active => { c.phase = Phase::Ended; c.since = now; self.opened = None; log("call: ended"); }
            (None, Some(a)) => { log("call: active"); if a == "Discord" { crate::discord::start(); } self.m.call = Some(Call { who: format!("{a} call"), app: a, phase: Phase::Active, since: now, muted: false, can_mute: false, can_end: false, can_answer: false, quiet: false }); } _ => {}
        }
    }
    fn power(&mut self, g: GUID, v: u32) {
        if g == GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS { if std::mem::replace(&mut self.power0.0, true) && self.quiet.is_none() { self.note(Note::Brightness(v as f32 / 100.0), 3.0); } return; }
        let (b, ac) = self.m.battery.unwrap_or((100, false)); let n = if g == GUID_ACDC_POWER_SOURCE { (b, v == 0) } else { (v.min(100) as u8, ac) }; self.m.battery = Some(n); self.dirty = true;
        if g == GUID_ACDC_POWER_SOURCE && std::mem::replace(&mut self.power0.1, true) { self.quiet = Some(self.m.now + 3.0); self.note(Note::Battery(n.0, if n.1 { Power::Charging } else { Power::Unplugged }), 2.2); gpu(n.1); } if n.1 { self.low = 0; } else { for l in [20u8, 10] { if n.0 <= l && (self.low == 0 || self.low > l) { self.low = l; self.note(Note::Battery(n.0, Power::Low), 3.5); } } }
    }

    // ---- island window ----
    fn place(&mut self) { unsafe { let (u, m) = (self.geo.u, self.geo.mon); let (w, h) = crate::island::room(&self.m); let (w, h) = (((w * u).ceil() as i32).min(m.right - m.left), (self.geo.top + h * u).ceil() as i32); let r = RECT { left: (m.left + m.right - w) / 2, top: m.top, right: (m.left + m.right + w) / 2, bottom: m.top + h }; if r != self.rect { self.isurf = None; self.rect = r; } let _ = SetWindowPos(self.vis, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE); self.dirty = true; } }
    fn show_island(&mut self, on: bool) { unsafe { let on = on && self.on("notch", true); let _ = ShowWindow(self.vis, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }); let _ = ShowWindow(self.inp, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }); if !on { self.see = None; self.m.behind = None; self.isurf = None; self.away(); } else { let _ = SetWindowPos(self.vis, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); let _ = SetWindowPos(self.inp, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } self.dirty = true; } }
    /// Windows does not say that the mouse left a window that is hidden: without this the island waits for it for ever
    fn away(&mut self) { self.track = false; self.down = None; self.lifted = None; self.rest = None; self.leave = None; self.i.set_over(false); self.i.hover = None; self.i.held = false; self.m.ear_held = false; self.m.x.held = None; self.m.seek = None; self.m.press = None; self.m.ruler.drag = None; self.m.drag = false; self.m.x.zone = None; self.wheel = 0.0; if self.opened.is_some() && self.opened != Some(View::Enroll) && self.m.x.wipe.end.is_none() { self.opened = None; } self.blur = None; self.last = Instant::now(); }
    /// a picture of the desktop while a page is open, for its glass. Any error means the plain blur for a while
    fn look_behind(&mut self, now: f64) {
        let want = self.i.cur.glassy() && !self.locked && !self.full && self.on("glass", true) && self.on("bend", true) && self.m.rec.is_none() && crate::blur::allowed(); // in our own recording the island is there, with the plain blur
        if self.see.is_some() && now >= self.shot_at { self.shot_at = now + 0.2; if crate::behind::takes_pictures(&unsafe { sys::exe_of(GetForegroundWindow()) }) { crate::behind::show(1500); } }
        if !want || self.see.as_ref().map_or(false, |s| s.rect != self.rect) { if self.see.take().is_some() | self.m.behind.take().is_some() { self.dirty = true; self.look_at = 0.0; } if !want { return; } }
        if self.see.is_none() { if now < self.see_at { return; } match crate::behind::Behind::new(&self.g, self.vis, self.rect) { Ok(s) => self.see = Some(s), Err(e) => { log(&format!("the desktop cannot be read: {e}")); self.see_at = now + 10.0; return; } } }
        match self.see.as_mut().map(|s| (s.look(), s.bmp.clone())) { Some((Ok(true), b)) => { if self.m.behind.is_none() { self.look_at = 0.0; } self.m.behind = Some(b); self.dirty = true; } Some((Err(e), _)) => { log(&format!("the desktop is gone: {e}")); self.see = None; self.m.behind = None; self.see_at = now + 1.0; self.dirty = true; } _ => {} }
    }
    fn draw_island(&mut self) {
        let r = self.rect; let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32); if self.isurf.is_none() { self.isurf = Surface::new(&self.g, self.vis, w, h).map_err(|e| log(&format!("island surface: {e}"))).ok(); } let Some(s) = &self.isurf else { return };
        let top = self.top(); let (i, m, u) = (&mut self.i, &self.m, self.geo.u); if let Err(e) = s.frame(&self.g, |p| i.draw(p, m, w as f32 / 2.0, top, u)) { self.lost(e); }
        if let Some(Some(b)) = &mut self.blur { for (n, (q, rad, a)) in self.i.glass.into_iter().enumerate() { b.set(n, q, rad, a); } }
    }
    /// driver update or GPU switch: make everything again
    fn lost(&mut self, e: Error) { log(&format!("graphics device lost: {e}")); self.see = None; self.m.behind = None; self.isurf = None; self.lsurf = None; self.glass = None; self.engine = None; if let Ok(g) = Gfx::new() { self.g = g; if self.on("glass", true) { crate::glass::load(&self.g); } self.m.old_art = None; self.m.art = None; self.set_tools(); self.l.wall = None; self.l.blur = None; self.l.art = None; self.l.old = None; self.l.film = None; self.l.avatar = None; for c in &mut self.m.clips { c.small = None; } self.m.icons.clear(); self.m.files.clear(); if self.opened == Some(View::Clips) { self.small_clips(); } if self.opened == Some(View::Tray) { self.open(View::Tray); } if let Some(b) = self.art.clone() { self.event(Ev::Art(Some(b))); } if self.locked { self.lock_images(); } } self.dirty = true; }
    fn input_rect(&mut self) { unsafe {
        if self.locked || self.full { return; } let u = self.geo.u; let q = self.i.rect((self.rect.right - self.rect.left) as f32 / 2.0, self.top(), u); let mut b = q.y + q.h; let (mut x, mut w) = (q.x, q.w); if self.i.cur.tabs() { let z = crate::island::bar_zoom(&self.m); b += 1.5 * u * z; let k = 5.4 * u * z; if w < k { x -= (k - w) / 2.0; w = k; } }
        let c = q.x + q.w / 2.0; let (l, k) = self.i.reach(); let (l, k) = ((c - l * u).min(x), (c + k * u).max(x + w)); x = l; w = k - l;
        let n = RECT { left: self.rect.left + x as i32, top: self.rect.top, right: self.rect.left + (x + w) as i32, bottom: self.rect.top + b as i32 }; // away: only the top 2 lines feel the mouse, and not while it is there: a click on a tab goes through
        let n = if self.tuck.up.to == 1.0 { let c = (self.rect.left + self.rect.right) / 2; let k = (u * 2.5) as i32; RECT { left: c - k, right: c + k, top: if self.tuck.peek.is_some() { self.rect.top - 9 } else { self.rect.top }, bottom: if self.tuck.peek.is_some() { self.rect.top - 7 } else { self.rect.top + 2 } } } else { n }; let mut o = RECT::default(); let _ = GetWindowRect(self.inp, &mut o); if o != n { let _ = SetWindowPos(self.inp, HWND_TOPMOST, n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOACTIVATE); }
    } }
    fn check_full(&mut self) { unsafe {
        let h = GetForegroundWindow(); let mut r = RECT::default(); let m = self.geo.mon; let (mut c, _) = ([0u16; 64], 0); let n = GetClassNameW(h, &mut c); let c = String::from_utf16_lossy(&c[..n as usize]);
        let f = !h.0.is_null() && GetWindowRect(h, &mut r).is_ok() && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && !matches!(c.as_str(), "Progman" | "WorkerW") && !c.starts_with("Shell") && !c.starts_with("FakeLock") && IsWindowVisible(h).as_bool() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 && !sys::is_desktop(&sys::exe_of(h));
        if f != self.full { self.full = f; log(if f { "fullscreen app: island paused" } else { "island back" }); if !self.locked { self.show_island(!f); } self.trim = f.then_some(self.m.now + 20.0); }
    } }

    // ---- lock ----
    /// The picture or video chosen in Settings, where it lies ("wallpaperFilm": its copy with 60 pictures a second). Without one (or when its drive is gone) a copy that an older Settings made here
    fn picked(&self) -> Option<PathBuf> { ["wallpaperFilm", "wallpaper"].into_iter().filter_map(|k| self.style[k].as_str().map(PathBuf::from)).chain(["wallpaper.mp4", "wallpaper.jpg"].map(|n| data_dir().join(n))).find(|p| p.is_file()) }
    fn wallpaper(&self) -> Option<PathBuf> { match self.picked() { Some(p) if !crate::video::playable(&p) => return Some(p), Some(p) => if let Some(f) = crate::video::still(&p) { return Some(f); }, None => {} } let mut b = [0u16; 512]; unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 512, Some(b.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } let p = PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)])); if p.is_file() { return Some(p); } let t = PathBuf::from(std::env::var("APPDATA").ok()?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper"); t.exists().then_some(t) }
    /// The screen-sized copy on disk. Its name carries the wallpaper's path, date and size, so an old picture is never used.
    fn wall_file(&self) -> Option<(PathBuf, PathBuf, String)> { let p = self.wallpaper()?; let m = std::fs::metadata(&p).ok()?; let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis(); let s = format!("{}|{t}|{}|{}x{}", p.display(), m.len(), self.geo.mon.right, self.geo.mon.bottom); Some((p, data_dir().join("cache"), s)) }
    /// another wallpaper: its copy is made now, so the next lock does not wait for it
    fn wall_ahead(&mut self) { if !self.locked && self.wall_file().map_or(false, |f| f.2 != self.wall_stamp) { self.lock_images(); self.l.wall = None; self.l.blur = None; self.trim = Some(self.m.now + 1.0); } }
    fn lock_images(&mut self) {
        let Ok(c) = self.g.ctx() else { return }; let (w, h) = (self.geo.mon.right as u32, self.geo.mon.bottom as u32); let Some((src, dir, stamp)) = self.wall_file() else { return };
        if self.l.wall.is_none() || self.wall_stamp != stamp {
            let ok = std::fs::read_to_string(dir.join("wall.txt")).map_or(false, |s| s == stamp); let hit = ok.then(|| self.g.load(&c, &dir.join("wall.bmp"), None).ok()).flatten(); let fresh = hit.is_none(); self.l.wall = hit.or_else(|| self.g.load(&c, &src, Some((w, h))).map_err(|e| log(&format!("wallpaper: {e}"))).ok());
            if fresh { if let Some(b) = &self.l.wall { log("wallpaper copy made"); if let Ok(t) = self.g.target(&c, w, h) { unsafe { c.SetTarget(&t); c.BeginDraw(); Pen::new(&self.g, &c).image(b, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); let _ = c.EndDraw(None, None); c.SetTarget(None); } let _ = std::fs::create_dir_all(&dir); let _ = std::fs::remove_file(dir.join("wall.txt")); if self.g.save(&c, &t, &dir.join("wall.bmp"), true).is_ok() { let _ = std::fs::write(dir.join("wall.txt"), &stamp); if std::env::var_os("FAKELOCK_DATA").is_none() { sys::sign_in_picture(src.clone()); } } self.l.wall = Some(t); } } }
            self.l.blur = self.l.wall.as_ref().and_then(|b| blurred_copy(&self.g, b, w / 4, h / 4, 14.0).ok()); self.wall_stamp = stamp;
        }
        if self.l.avatar.is_none() { self.l.avatar = self.g.load(&c, &data_dir().join("avatar.jpg"), Some((160, 160))).ok(); }
        self.l.name = std::fs::read_to_string(data_dir().join("name.txt")).ok().map(|s| s.trim_start_matches('\u{feff}').trim().to_string()).filter(|s| !s.is_empty()).or_else(|| std::env::var("USERNAME").ok()).unwrap_or_default();
        self.l.font = (match self.style["font"].as_str() { Some("Display") => Fam::Display, Some("Serif") => Fam::Serif, Some("Slab") => Fam::Slab, Some("Rail") => Fam::Display, Some("Mono") => Fam::Mono, _ => Fam::Round }, match self.style["weight"].as_str().unwrap_or("SemiBold").to_lowercase().as_str() { "heavy" => 800, "bold" => 700, "medium" => 500, "regular" => 400, "light" => 300, "thin" => 200, _ => 600 });
        self.l.color = match self.style["color"].as_str() { Some("White") => Some(0xFFFFFF), Some("Pink") => Some(0xFF7AB8), Some("Orange") => Some(0xFFA24D), Some("Yellow") => Some(0xFFD95A), Some("Green") => Some(0x63E68C), Some("Blue") => Some(0x64BCFF), Some("Purple") => Some(0xBC94FF), _ => None }.map(C::rgb); self.l.shape = match self.style["font"].as_str() { Some("Stencil") => crate::digits::Shape::Stencil, Some("Rail") => crate::digits::Shape::Rail, _ => crate::digits::Shape::Plain }; self.l.clock = self.style["clock"].as_bool().unwrap_or(true); self.l.boxed = match self.style["box"].as_str() { Some("Clear") => Boxed::Clear, Some("Dark") => Boxed::Dark, Some("Frosted") => Boxed::Frosted, _ => Boxed::Glass };
    }
    fn lock_art(&mut self) { let (w, h) = (self.geo.mon.right as u32, self.geo.mon.bottom as u32); let b = self.g.ctx().ok().and_then(|c| self.g.cover(&c, self.art.as_ref()?, (h, h)).ok()).and_then(|a| artwork(&self.g, &a, w, h).ok()); self.l.set_art(b); }
    fn lock(&mut self, why: &str) { unsafe {
        if why != "start" { self.demo = None; } // the timer of --lock-demo must never open a lock the user made
        // locked again (wake from sleep) while it stood open: closed, and Face ID starts over
        if self.locked && !self.l.unlocking && std::mem::take(&mut self.m.ready) { self.l.say = Say::Hint; self.m.scan(Scan::Rest); self.moving = true; log(&format!("closed again ({why})")); return self.look(false); }
        if self.locked { if self.l.unlocking { self.end_lock() } else { return } } let t = Instant::now(); self.geo.mon.right = GetSystemMetrics(SM_CXSCREEN); self.geo.mon.bottom = GetSystemMetrics(SM_CYSCREEN); self.l.reset(); self.lock_images(); if self.art.is_some() { self.lock_art(); self.l.swap = Fade::at(1.0); self.l.old = None; }
        // locked in the middle of Face ID setup: setup ends first, and the scan waits until it let go of the camera
        if self.m.enroll.take().map_or(false, |e| e.end.is_none()) { log("Face ID setup: cancelled"); self.face = None; self.relook = Some(self.m.now + 2.0); self.place(); }
        self.miss = false; self.m.ready = false; self.l.forget(); self.locked = true; COVER.store(true, Relaxed); self.m.scan = (Scan::Rest, self.m.now, Scan::Rest, self.m.now); self.opened = None; self.rest = None; self.m.fold = None; self.leave = None; self.trim = None; sys::LOCKED.store(true, Relaxed); if let Some((v, _)) = sys::get_volume() { self.l.volume = v; }
        let m = self.geo.mon; let _ = SetWindowPos(self.lockw, HWND_TOPMOST, 0, 0, m.right, m.bottom, SWP_NOACTIVATE); if self.lsurf.is_none() { self.lsurf = Surface::new(&self.g, self.lockw, m.right as u32, m.bottom as u32).map_err(|e| log(&format!("lock surface: {e}"))).ok(); }
        // never lock with a window that cannot draw
        if self.lsurf.is_none() { self.locked = false; sys::LOCKED.store(false, Relaxed); COVER.store(false, Relaxed); return; }
        if self.glass.is_none() { self.make_glass(self.m.now - 1.0); } self.l.step(0.0, &self.m); self.draw_lock(); let _ = ShowWindow(self.lockw, SW_SHOW); self.show_island(false); self.cover_others();
        self.play_film();
        keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0); let _ = SetForegroundWindow(self.lockw); let _ = SetFocus(self.lockw); self.dirty = true; sys::release_win(); log(&format!("locked ({why}) in {} ms", t.elapsed().as_millis()));
        self.l.face = auth::Face::enrolled(); self.then_music = false; self.goal = None; self.find_queue(); if self.relook.is_none() { self.look(false); } self.grab = Some(self.m.now + 0.2);
    } }
    /// the lock window must have the keyboard, or no password can be typed: asks again until it has
    fn focus_lock(&mut self) { unsafe { if !self.locked || self.l.unlocking || (GetForegroundWindow() == self.lockw && GetFocus() == self.lockw) { return; } keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0); let _ = SetForegroundWindow(self.lockw); let _ = SetFocus(self.lockw); self.grab = Some(self.m.now + 0.4); } }
    /// what plays next, only while the lock shows it
    /// looks for a large cover if the player gave only a small one, once for each song, and once more when BitChord has told its list: that has the address of the cover
    fn large_art(&mut self) { if let (Some(k), Some(b)) = (&self.m.media, &self.art) { let Ok(c) = self.g.ctx() else { return }; let n = self.g.decode(&c, b, None).map_or(0, |b| unsafe { b.GetPixelSize().height }); let key = format!("{}|{}|{}", k.title, k.artist, crate::connect::cover_of(&k.title).is_some()); if n < crate::covers::SMALL && self.asked != key { self.asked = key; crate::covers::find(k.title.clone(), k.artist.clone(), k.end); } } }
    fn find_queue(&mut self) { if self.locked { if let Some(k) = &self.m.media { crate::queue::look(&k.app, &k.title); } } }
    /// brings the music app to the front, or starts it
    fn open_music(&self) { let Some(k) = &self.m.media else { return }; match sys::player_window(&k.app, &k.title) { Some(h) => unsafe { let h = HWND(h as _); let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW }); let _ = SetForegroundWindow(h); } None => open(&format!("shell:AppsFolder\\{}", k.app)) } }
    /// matched, and the setting says to wait: the lock stands open until a key or a click
    fn open_ready(&mut self) -> bool { if self.m.ready { self.start_unlock("face"); } self.m.ready }
    /// starts Face ID, if there is a saved face. `asked` = by a click or Space, also when it does not start by itself
    fn look(&mut self, asked: bool) { if auth::Face::enrolled() && (asked || self.on("faceId", true)) { if let Some(f) = auth::Face::start(&auth::camera(&self.style)) { self.face = Some((f, self.m.now + 12.0)); self.l.say = Say::Face; self.m.scan(Scan::Wait); } } }
    /// other screens go black
    fn cover_others(&mut self) { unsafe {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL { let mut i = MONITORINFO { cbSize: 40, ..Default::default() }; if GetMonitorInfoW(m, &mut i).as_bool() && i.dwFlags & 1 == 0 { (*(l.0 as *mut Vec<RECT>)).push(*r); } TRUE }
        let mut v: Vec<RECT> = vec![]; let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)); for h in self.blanks.drain(..) { let _ = DestroyWindow(h); }
        for r in v { if let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP | WS_VISIBLE | WINDOW_STYLE(4), r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, None, None) { self.blanks.push(h); } }
    } }
    /// `since`: when it starts to cover the black cards
    fn make_glass(&mut self, since: f64) { if !self.on("glass", true) { return; } let Some(e) = &self.engine else { return }; match crate::glass::Glass::new(&self.g, e, self.geo.mon.right as u32, self.geo.mon.bottom as u32) { Ok(x) => { self.glass = Some((x.on(&self.g, self.l.wall.as_ref()), since)); self.dirty = true; } Err(e) => { log(&format!("glass off: {e}")); self.engine = None; } } }
    /// on the charger the glass bends the video itself, which costs a third of a core. On battery the video plays below the page for free, and the cards are frosted
    fn play_film(&mut self) {
        let want = self.glass.is_some() && self.m.battery.map_or(true, |b| b.1); if self.lsurf.as_ref().map_or(true, |s| s.film == Some(want)) { return; } let live = self.on("liveWallpaper", true); let film = self.picked().filter(|p| crate::video::playable(p)); let Some(s) = self.lsurf.as_mut().filter(|s| s.film != Some(want)) else { return }; s.film = Some(want);
        if let Some(f) = film.filter(|_| live) { s.play(&self.g, &f, (self.geo.mon.right as u32, self.geo.mon.bottom as u32), want); }
    }
    fn draw_lock(&mut self) {
        // another resolution: new glass
        if self.glass.as_ref().map_or(false, |x| x.0.size != (self.geo.mon.right as u32, self.geo.mon.bottom as u32)) { self.glass = None; self.make_glass(self.m.now - 1.0); }
        if self.glass.is_some() && self.broken.map_or(false, |t| self.m.now > t) { self.broken = None; if let Some(x) = &self.glass { x.0.break_it(); } }
        // charger in or out, or the glass came or went
        if !self.l.unlocking && self.lsurf.as_ref().map_or(false, |s| s.film.is_some()) { self.play_film(); }
        let Some(s) = &mut self.lsurf else { return }; let (l, i, m, geo) = (&mut self.l, &mut self.i, &self.m, &self.geo); let (w, h) = (geo.mon.right as f32, geo.mon.bottom as f32);
        // while the artwork page rests, the graphics card moves the picture and nothing has to be drawn for it
        l.live = s.video(l.out.x as f32, l.settled()); let live = l.live; l.film = s.film_frame(); l.still = m.battery.map_or(false, |b| !b.1); l.under = if let (true, Some(a)) = (l.settled(), l.art.clone()) { let d = l.sway(m, w).0; let up = s.put_under(&self.g, &a, ((1.545 * w) as u32, (1.03 * h) as u32, -0.015 * h), d).unwrap_or(false); if !up { self.dirty = true; } up } else { s.cover_under(); false }; 
        let mut page = |p: &Pen| { l.draw(p, m, w, h); l.draw_big(p, m, w / 2.0, geo.top, geo.u); i.draw(p, m, w / 2.0, geo.top, geo.u); l.back(m, w, h) };
        // no glass over a video below the page: it could only show the first frame
        let e = match &mut self.glass { Some((x, t)) if !live => { x.sheet.a = ((m.now - *t) / 0.3).clamp(0.0, 1.0) as f32; if x.sheet.a < 1.0 { self.dirty = true; } s.frame_glass(&self.g, x, &mut page) } _ => s.frame(&self.g, |p| { page(p); }).map(|_| true) };
        match e { Ok(true) => {} Ok(false) => { self.glass = None; self.engine = None; self.dirty = true; } Err(e) => self.lost(e) }
    }
    fn start_unlock(&mut self, how: &str) { if !self.locked || self.l.unlocking { return; } log(&format!("unlock ({how})")); self.l.forget(); self.l.fails = 0; self.l.until = 0.0; self.face = None; self.m.scan(Scan::Yes); // a password plays the same as Face ID
        self.l.close_big(self.m.now, false); self.l.unlock(if self.m.ready { 0.0 } else { 700.0 }); for h in self.blanks.drain(..) { unsafe { let _ = DestroyWindow(h); } } sys::LOCKED.store(false, Relaxed); self.dirty = true; self.moving = true; self.last = Instant::now(); }
    fn end_lock(&mut self) {
        // the island window shows the same island before the lock window goes, so it never blinks
        // a slider still in your hand must not keep the mouse
        if self.l.grab.take().is_some() { self.l.seek = None; unsafe { let _ = ReleaseCapture(); } }
        self.locked = false; if self.hello.is_some() { self.hello = Some(self.m.now + 1.0); } self.m.ready = false; self.m.scan(Scan::Open); self.full = false; self.show_island(true); self.place(); if self.on("notch", true) { self.draw_island(); } unsafe { let _ = ShowWindow(self.lockw, SW_HIDE); } sys::LOCKED.store(false, Relaxed); COVER.store(false, Relaxed);
        if let Some((x, _)) = self.glass.take() { log(&format!("glass drawn {} times", x.drawn)); } self.lsurf = None; self.l.art = None; self.l.old = None; self.l.wall = None; self.l.blur = None; self.l.reset(); self.m.queue.clear(); self.m.asks.clear(); self.review = false; self.check_full(); self.trim = Some(self.m.now + 1.5); if std::mem::take(&mut self.then_music) { self.open_music(); } }
    /// the real Windows lock: allowed for a moment, put back after sign-in
    fn real_lock(&mut self) { unsafe {
        use windows::Win32::System::Registry::*; let k = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System"); let (mut v, mut z) = (0u32, 4u32); let had = RegGetValueW(HKEY_CURRENT_USER, k, w!("DisableLockWorkstation"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut z)).is_ok() && v == 1;
        if had { let n = 0u32; let _ = RegSetKeyValueW(HKEY_CURRENT_USER, k, w!("DisableLockWorkstation"), REG_DWORD.0, Some(&n as *const u32 as _), 4); self.real = Some(1); } sys::REAL_LOCK.store(true, Relaxed); if let Err(e) = windows::Win32::System::Shutdown::LockWorkStation() { log(&format!("Windows lock: {e}")); self.real_done(); }
    } }
    fn real_done(&mut self) { sys::REAL_LOCK.store(false, Relaxed); if self.real.take().is_some() { unsafe { let n = 1u32; let _ = windows::Win32::System::Registry::RegSetKeyValueW(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System"), w!("DisableLockWorkstation"), windows::Win32::System::Registry::REG_DWORD.0, Some(&n as *const u32 as _), 4); } } }

    // ---- input ----
    fn message(&mut self, h: HWND, msg: u32, w: WPARAM, l: LPARAM) {
        self.m.now = self.t0.elapsed().as_secs_f64(); let now = self.m.now;
        match msg {
            WM_CLIPBOARDUPDATE => if now > 3.0 && !self.locked {
                // the selection we asked for. After the page came it can only be a slow program, as long as the keys go to us: then nobody copies there by hand
                let mine = self.m.x.tr.grab > 0.0 || now < self.slow_until && unsafe { GetForegroundWindow() } == self.inp;
                if mine && crate::work::copied_from(&self.spot, unsafe { windows::Win32::System::DataExchange::GetClipboardOwner() }.map_or(0, crate::needs::pid)) { self.hush = now + 0.6; let n = self.pick; crate::clip::take(move |w, c| Ev::Picked(n, w, c)); }
                else if now < self.m.x.ocr_wait && unsafe { windows::Win32::System::DataExchange::IsClipboardFormatAvailable(8).is_ok() } && shot_by(&copier(), unsafe { windows::Win32::System::DataExchange::IsClipboardFormatAvailable(15).is_ok() }, || sys::processes().iter().any(|p| crate::behind::takes_pictures(&p.2))) { self.m.x.ocr_wait = 0.0; self.hush = now + 0.6; crate::clip::take(|w, _| Ev::Shot(w)); } else if now >= self.hush && self.on("clipboard", true) { self.copied() } },
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => { let was = (self.geo.mon, self.geo.u); self.geo = geometry(&self.style); if msg == WM_DISPLAYCHANGE || was.1 != self.geo.u { self.place(); } if self.locked && was.0 != self.geo.mon { self.lsurf = None; let m = self.geo.mon; unsafe { let _ = SetWindowPos(self.lockw, HWND_TOPMOST, 0, 0, m.right, m.bottom, SWP_NOACTIVATE); } self.lsurf = Surface::new(&self.g, self.lockw, m.right as u32, m.bottom as u32).ok(); self.lock_images(); self.cover_others(); } else { self.wall_ahead(); } self.dirty = true; }
            WM_POWERBROADCAST => if w.0 as u32 == PBT_APMRESUMEAUTOMATIC { log("wake from sleep"); if self.on("lockScreen", true) { self.lock("wake"); } },
            WM_WTSSESSION_CHANGE => if w.0 as u32 == WTS_SESSION_UNLOCK { self.real_done(); self.check_full(); self.show_island(!self.full && !self.locked); },
            WM_ENDSESSION => if w.0 != 0 { self.stop_rec(true); self.save_tools(); self.real_done(); },
            _ if h == self.lockw => self.lock_input(msg, w, l),
            WM_CHAR if h == self.inp => self.typed(w.0 as u16), WM_KEYDOWN if h == self.inp && self.m.x.typing => self.arrow(w.0 as u16),
            // you clicked somewhere else
            WM_ACTIVATE if h == self.inp => if w.0 & 0xffff == 0 && (self.opened == Some(View::Remind) || self.m.x.typing) { self.m.x.typing = false; self.back = None; self.opened = None; self.dirty = true; },
            WM_MOUSEWHEEL if h == self.inp => {
                let d = (w.0 >> 16) as i16; if self.i.cur == View::TimerSet { let r = &mut self.m.ruler; r.go(r.to - (d as f64 / 120.0).round()); self.moving = true; return; }
                if self.i.cur == View::Prompt { self.m.x.prompt.seek(d as f64 / -40.0, now); self.dirty = true; return; } if self.i.cur == View::Notes { return self.arrow(if d > 0 { 0x26 } else { 0x28 }); }
                // the wheel over the cards of the clipboard: the next card
                if self.i.cur == View::Clips && (self.i.hover.and_then(clip_of).is_some() || matches!(self.i.hover, Some(Act::ClipRoll(_)))) && clip_most(&self.m) > 0.0 { if turn(d, now, &mut self.wheel) { let to = (self.m.x.roll.to - d.signum() as f64).clamp(0.0, clip_most(&self.m)); self.m.x.roll.go(to, crate::spring::GROW); self.moving = true; } return; }
                if self.i.cur == View::Tray && matches!(self.i.hover, Some(Act::TrayItem(_) | Act::TrayOff(_) | Act::TrayRoll(_))) && shelf_most(&self.m) > 0.0 { if turn(d, now, &mut self.wheel) { let to = (self.m.x.shelf.to - d.signum() as f64).clamp(0.0, shelf_most(&self.m)); self.m.x.shelf.go(to, crate::spring::GROW); self.moving = true; } return; }
                // the wheel over an open page: the next tab
                if self.i.cur.tabs() { let (has, at) = (self.i.has(), tab_of(self.i.cur)); let n = if d < 0 { (at + 1..6).find(|n| has[*n]) } else { (0..at).rev().find(|n| has[*n]) }; if let Some(n) = n.filter(|_| turn(d, now, &mut self.wheel)) { self.i.tab.let_go(n as f64); self.moving = true; self.act(Act::Tab(TABS[n]), 0.0); } return; }
                // the wheel over a pill: the next activity takes the middle
                self.rest = self.rest.map(|_| now + 1.0); if now < self.wheel + 0.28 || self.i.cur.live().is_none() { return; } self.wheel = now; let up = d < 0; let v: Vec<Live> = self.m.live.iter().filter(|l| l.1.is_none()).map(|l| l.0).collect(); if v.len() < 2 { return; }
                let i = v.iter().position(|k| Some(*k) == self.m.order().first().copied()).unwrap_or(0); self.m.pinned = Some(v[(i + if up { 1 } else { v.len() - 1 }) % v.len()]); self.i.slide = if up { 1.0 } else { -1.0 }; self.dirty = true;
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSELEAVE if h == self.inp => {
                let mut o = RECT::default(); unsafe { let _ = GetWindowRect(self.inp, &mut o); } let (x, y) = lp(l); let (x, y) = (x + (o.left - self.rect.left) as f32, y + (o.top - self.rect.top) as f32); let u = self.geo.u;
                let pill = self.i.rect((self.rect.right - self.rect.left) as f32 / 2.0, self.top(), u); let inside = (x >= pill.x && x < pill.x + pill.w) || self.i.cur.tabs();
                let holds = self.lifted.is_some() || self.i.held || self.m.ear_held || self.m.seek.is_some() || self.m.x.held.is_some() || self.m.press.map_or(false, |p| p.up.is_none() && p.on.is_some());
                // the button went up somewhere we could not see
                let msg = if msg == WM_MOUSEMOVE && w.0 & 1 == 0 && holds { WM_LBUTTONUP } else { msg };
                // a slider keeps the mouse until the button is up; outside the window the page then closes as usual
                if msg == WM_LBUTTONUP && holds { unsafe { let _ = ReleaseCapture(); let mut o = RECT::default(); let _ = GetClientRect(self.inp, &mut o); let q = lp(l); if q.0 < 0.0 || q.1 < 0.0 || q.0 >= o.right as f32 || q.1 >= o.bottom as f32 { let _ = PostMessageW(self.inp, WM_MOUSELEAVE, WPARAM(0), LPARAM(0)); } } }
                match msg {
                    WM_MOUSELEAVE if holds => self.track = false,
                    WM_MOUSELEAVE => { self.track = false; self.i.set_over(false); self.i.hover = None; self.down = None; self.rest = None; self.m.let_go(); if self.m.seek.take().is_some() { self.m.knob.let_go(0.0); } if std::mem::take(&mut self.i.held) { self.i.tab.let_go(tab_of(self.i.cur) as f64); } if std::mem::take(&mut self.m.ear_held) { let k = self.m.buds_mode.as_ref().map_or(0.0, |b| crate::ears::slot(&b.0, b.1)); self.m.ear.let_go(k); } self.let_go(now); if self.opened.is_some() && self.opened != Some(View::Remind) && !self.m.x.typing && !(self.opened == Some(View::Prompt) && self.m.x.prompt.run.is_some()) && self.m.x.wipe.end.is_none() { self.leave = Some(now + if self.opened == Some(View::Qr) { 20.0 } else { 0.45 }); } self.moving = true; }
                    _ if self.tuck.up.to == 1.0 => { if self.tuck.peek.is_none() && msg != WM_MOUSELEAVE { self.tuck.peek = Some(now + 0.3); self.dirty = true; } self.track = false; }
                    WM_MOUSEMOVE => {
                        if !self.track { self.track = true; unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: 24, dwFlags: TME_LEAVE, hwndTrack: self.inp, dwHoverTime: 0 }); } } if inside != self.i.over { self.i.set_over(inside); self.rest = inside.then_some(now + if matches!(self.m.note.as_ref().map(|n| &n.n), Some(Note::Toast(..))) { 0.2 } else { 1.0 }); self.moving = true; }
                        if let Some((a, b)) = self.down { let h = self.i.bar.h.max(1.0); if self.i.held { self.i.tab.tug((x - a) / h, (y - b) / h); } if let Some(s) = self.m.x.held { let h = self.i.hits.iter().find(|h| matches!(h.act, Act::Pick(t, _) if t == s)).map_or(h, |h| h.q.h).max(1.0); self.m.x.segs[s as usize].tug((x - a) / h, (y - b) / h); } }
                        if self.i.held { let t = self.i.tab_at(x) as f64; if (t - self.i.tab.pos.to).abs() > 0.12 { self.i.tab.drag(t); } self.moving = true; }
                        if let Some(s) = self.m.x.held { if let Some(t) = self.seg_at(s, x) { let k = &mut self.m.x.segs[s as usize]; if (t - k.pos.to).abs() > 0.03 { k.drag(t); } } self.moving = true; }
                        if self.m.ear_held { if let Some(t) = self.ear_at(x) { if (t - self.m.ear.pos.to).abs() > 0.03 { self.m.ear.drag(t); } } self.moving = true; }
                        if let Some(p) = &mut self.m.press { if p.up.is_none() && p.on.is_some() { p.to = (x, y); self.moving = true; return; } }
                        // a file that is pulled a little way leaves the shelf
                        if let Some((a, b)) = self.down.filter(|_| self.lifted.is_some()) { if (x - a).abs().max((y - b).abs()) < 4.0 { return; } let f = self.lifted.take().unwrap_or_default(); self.down = None; self.m.press = None; self.track = false; self.moving = true; unsafe { let _ = ReleaseCapture(); } return drag(f, self.inp.0 as isize); }
                        self.leave = None; let hv = self.i.at(x, y).map(|h| h.act); if hv != self.i.hover { self.i.hover = hv; self.m.hover_at = now; self.moving = true; self.dirty = true; }
                        if let Some((x0, p0)) = self.m.ruler.drag { let z = View::TimerSet.zoom(&self.m); let r = &mut self.m.ruler; r.p = p0 - (x as f64 - x0) / (crate::live::RULER * u * z / crate::live::SPAN) as f64; r.path.retain(|k| now - k.0 < 0.1); r.path.push((now, r.p)); self.dirty = true; return; }
                        if let (Some(_), Some(h)) = (self.m.seek, self.i.hits.iter().find(|h| matches!(h.act, Act::Seek(_) | Act::KbLight(_)))) { let t = ((x - h.q.x) / h.q.w).clamp(0.0, 1.0); let live = matches!(h.act, Act::KbLight(_)); self.m.seek = Some(t); self.dirty = true; if live { self.act(Act::KbLight(t), 0.0); } }
                    }
                    WM_LBUTTONDOWN => { self.down = Some((x, y)); self.lifted = self.i.at(x, y).map(|h| h.act).and_then(|a| self.grabbed(a)); self.m.press = Some(Press::new(x, y, now)); if let (Some(h), Some(p)) = (self.i.at(x, y), &mut self.m.press) { if h.act.pulls() && !(self.i.cur.tabs() && self.i.bar.has(x, y)) { p.on = Some((h.act, h.q)); unsafe { SetCapture(self.inp); } } } self.moving = true; self.dirty = true; if self.i.cur.tabs() && self.i.bar.has(x, y) { let t = self.i.tab_near(x) as f64; self.i.held = true; self.i.tab.press(); self.i.tab.drag(t); self.moving = true; } if let Some(h) = self.i.at(x, y) { let t = (x - h.q.x) / h.q.w; if matches!(h.act, Act::Seek(_) | Act::KbLight(_)) { self.m.knob = crate::drop::Knob::at(t as f64); self.m.knob.press(); self.moving = true; } match h.act { Act::Seek(_) => self.m.seek = Some(t), Act::KbLight(_) => { self.m.seek = Some(t); self.act(Act::KbLight(t), 0.0) } Act::Ear(_) => { self.m.ear_held = true; self.m.ear.press(); if let Some(t) = self.ear_at(x) { self.m.ear.drag(t); } self.moving = true; } Act::Pick(s, i) => { self.m.x.held = Some(s); let k = &mut self.m.x.segs[s as usize]; k.press(); k.drag(i as f64); self.moving = true; } Act::Ruler => { let r = &mut self.m.ruler; r.v = 0.0; r.drag = Some((x as f64, r.p)); r.path = vec![(now, r.p)]; } _ => {} } } if self.i.held || self.m.ear_held || self.m.seek.is_some() || self.m.x.held.is_some() || self.lifted.is_some() { unsafe { SetCapture(self.inp); } } }
                    // right button: an agent shows its page, everything else the timer
                    WM_RBUTTONUP => if inside && !self.locked { if self.i.cur == View::Agent { self.open(View::Agents) } else if self.i.cur == View::Need { self.put_away() } else if self.i.cur == View::CallCard { if let Some(c) = &mut self.m.call { c.quiet = true; } self.opened = None; self.dirty = true; } else { self.act(Act::Tab(View::TimerSet), 0.0) } },
                    _ => {
                        self.lifted = None; self.m.let_go(); if self.down.take().is_none() { return; } if self.m.ruler.drag.is_some() { self.let_go(now); return; } if std::mem::take(&mut self.i.held) { let n = self.i.tab_near(x); self.i.tab.let_go(n as f64); self.moving = true; self.act(Act::Tab(TABS[n]), 0.0); return; } if let Some(s) = self.m.x.held.take() { let k = self.m.x.segs[s as usize].pos.to; let n = self.seg_at(s, x).unwrap_or(k).round(); self.m.x.segs[s as usize].let_go(n); self.moving = true; self.act(Act::Pick(s, n as usize), 0.0); return; } if std::mem::take(&mut self.m.ear_held) { let n = self.ear_at(x).unwrap_or(self.m.ear.pos.to).round(); self.m.ear.let_go(n); self.moving = true; self.act(Act::Ear(n as f32), 0.0); return; } if let Some(t) = self.m.seek.take() { self.m.knob.let_go(0.0); self.moving = true; if self.i.cur != View::Keys { self.act(Act::Seek(t), 0.0); } return; }
                        // a button that was pulled still counts when it is let go close by; let go farther away nothing happens, and never the button that lies there
                        let hit = match self.m.press.and_then(|p| p.on) { Some((a, q)) => { let k = q.inset(-0.8 * u); if !k.has(x, y) || !self.i.hits.iter().any(|h| h.act == a) { return; } Some((a, q)) } None => self.i.at(x, y).map(|h| (h.act, h.q)) };
                        match hit { Some((Act::Field, q)) if self.opened == Some(View::Notes) => { self.write_in(); self.caret(|_, _, _| (Some(x - q.x), y - q.y)); } Some((a, _)) => self.act(a, 0.0), None if self.i.cur == View::Enroll => if self.m.enroll_end().is_none() { self.opened = None; }, None => if inside && !self.i.cur.big() && !self.i.cur.page() { self.click_pill() } }
                    }
                }
            }
            _ => {}
        }
    }
    /// the ruler runs on with the speed of the hand and lands on a whole minute
    fn let_go(&mut self, now: f64) { let r = &mut self.m.ruler; if r.drag.take().is_none() { return; } r.path.retain(|k| now - k.0 < 0.1); r.v = match (r.path.first(), r.path.last()) { (Some(a), Some(b)) if b.0 - a.0 > 0.005 => (b.1 - a.1) / (b.0 - a.0), _ => 0.0 }; r.go(r.p + r.v * 0.2); self.moving = true; }
    /// what you drag off the shelf: all chosen files if this is one of them, else only this one
    fn grabbed(&self, a: Act) -> Option<Vec<PathBuf>> { let (Act::TrayItem(i) | Act::TrayOpen(i)) = a else { return None }; let f = self.m.tray.iter().rev().nth(i).cloned()?; Some(if self.m.x.picked.contains(&f) { self.m.x.picked.clone() } else { vec![f] }) }
    /// the files the buttons of the shelf work on
    fn chosen(&self) -> Vec<PathBuf> { if self.m.x.picked.is_empty() { self.m.tray.clone() } else { self.m.x.picked.clone() } }
    fn take_off(&mut self, f: &[PathBuf]) { self.m.tray.retain(|x| !f.contains(x)); self.m.x.picked.retain(|x| !f.contains(x)); for x in f { self.m.files.remove(x); } let most = shelf_most(&self.m); if self.m.x.shelf.to > most { self.m.x.shelf.go(most, crate::spring::GROW); } self.moving = true; }
    /// files, a picture from a screenshot tool, or text
    fn copied(&mut self) { use windows::Win32::System::DataExchange::*; let has = |f: u32| unsafe { IsClipboardFormatAvailable(f).is_ok() }; let k = if has(15) { Copied::File } else if has(2) || has(8) {
        let who = copier(); if shot_by(&who, false, || false) { Copied::Screenshot } else { Copied::Text } } else if has(13) || has(1) { Copied::Text } else { return }; if k != Copied::File { let of = |h| Some(sys::path_of(h)).filter(|s| !s.is_empty()); crate::clip::fetch(unsafe { GetClipboardOwner().ok().and_then(of).or_else(|| of(GetForegroundWindow())) }.unwrap_or_default()); } self.note(Note::Copied(k), 3.0) }
    /// the place on a set of choices under `x`: 0 is the first one, 0.5 between it and the next
    fn seg_at(&self, s: Seg, x: f32) -> Option<f64> {
        let mut c: Vec<(usize, f32)> = self.i.hits.iter().filter_map(|h| match h.act { Act::Pick(t, i) if t == s => Some((i, h.q.cx())), _ => None }).collect(); c.sort_by_key(|c| c.0); c.dedup_by_key(|c| c.0); let n = c.len(); if n < 2 { return None; }
        let i = c.iter().skip(1).take(n - 2).filter(|c| x > c.1).count(); let (a, b) = (c[i].1, c[i + 1].1); Some((i as f64 + ((x - a) / (b - a)) as f64).clamp(0.0, n as f64 - 1.0))
    }
    /// the place on the mode slider under `x`: 0 to 3
    fn ear_at(&self, x: f32) -> Option<f64> { let h = self.i.hits.iter().find(|h| matches!(h.act, Act::Ear(_)))?; let n = crate::ears::order(&self.m.buds_mode.as_ref()?.0).len() as f32; Some((((x - h.q.x) / h.q.w * n - 0.5) as f64).clamp(0.0, n as f64 - 1.0)) }
    /// the right button on what waits: a code or a meeting is not wanted
    fn put_away(&mut self) { self.dirty = true; match self.m.need() { Some(Need::Code) => self.m.code = None, Some(Need::Meet) => self.joined.extend(self.m.meet.take()), Some(Need::Remind) => self.open(View::Due), Some(Need::Hung) => self.open(View::Hung), None => {} } }
    fn need(&mut self) { match self.m.need() {
        Some(Need::Code) => if let Some(c) = self.m.code.as_ref().map(|c| crate::clip::What::Text(c.0.clone())) { if crate::clip::put(&c, self.inp, true) { self.m.code = None; } else { log("clipboard: another program holds it"); } },
        Some(Need::Meet) => if let Some(j) = self.m.meet.take() { open(&j.1); self.joined.push(j); }, _ => self.put_away(),
    } self.dirty = true; }
    fn click_pill(&mut self) {
        if self.pick() == View::Need { return self.need(); }
        // what came with Quick Share: its folder, with the file marked
        if self.pick() == View::ProgDone { if let Some(f) = self.m.x.got.first() { let _ = std::os::windows::process::CommandExt::raw_arg(&mut std::process::Command::new("explorer.exe"), format!("/select,\"{}\"", f.display())).spawn(); self.m.progs.retain(|p| p.id != "qs"); self.forget_share(); return; } }
        let note = if self.pick() == View::Note { self.m.note.take().map(|n| n.n) } else { None };
        if self.pair && matches!(note, Some(Note::Text(0xE8D6, ..))) { self.pair = false; crate::connect::answer(true); log("BitChord: the number was accepted"); return; }
        if let Some(Note::Toast(..)) = &note { return self.act(Act::OpenMsg, 0.0); }
        
        let v = match (&note, self.pick()) { (Some(Note::Light(_)), _) => match crate::lenovo::light() { Some(l) => { self.m.light = Some(l); View::Keys } None => return }, (Some(Note::Text(_, _, a, _)), _) if a.starts_with("Claude") || a.starts_with("Copilot") => View::Agents, (Some(Note::Hear(..) | Note::Buds(_, _, true)), _) if self.m.buds_mode.is_some() => View::Buds, (None, View::Lock) => return, (None, View::Call | View::CallCard) => View::CallCard, (None, View::Agent) => View::Agents, (None, View::Timer | View::TimerX) => { if self.m.timer_done.is_some() { return self.act(Act::TimerStop, 0.0); } View::TimerX } (None, View::Prog) => View::ProgX, (_, View::Duo) => View::DuoX, (None, View::Glance) if matches!(self.m.glance, Some((crate::glance::Glance::Date | crate::glance::Glance::Next, ..))) => View::Calendar, (None, View::Rec) => return self.record(), _ => self.home() }; self.open(v);
    }
    fn act(&mut self, a: Act, _: f32) {
        self.dirty = true; let now = self.m.now;
        match a {
            Act::Prev => media::cmd(media::Cmd::Prev), Act::Next => media::cmd(media::Cmd::Next), Act::Toggle => media::cmd(media::Cmd::Toggle),
            Act::Shuffle => if let Some(on) = self.m.media.as_ref().and_then(|k| k.shuffle) { media::cmd(media::Cmd::Shuffle(!on)) }, Act::Repeat => if let Some(n) = self.m.media.as_ref().and_then(|k| k.repeat) { media::cmd(media::Cmd::Repeat([2, 0, 1][n as usize % 3])) },
            Act::Seek(t) => if let Some(k) = &mut self.m.media { if k.end > 0.0 { let p = t.clamp(0.0, 1.0) as f64 * k.end; k.pos = p; k.at = now; media::cmd(media::Cmd::Seek(p)); } },
            Act::Tab(View::Home) => { let v = self.home(); self.open(v) } Act::Tab(View::TimerSet) => if self.m.timing() { self.open(View::TimerX) } else { self.ruler() }, Act::Tab(View::Trans) => { self.m.x.tr.got = None; self.m.x.tr.pick = false; self.open(View::Trans) } Act::Tab(View::Remove) => { use crate::remove::Step::*; let r = &mut self.m.x.remove; if matches!(r.step, Moved(_) | Back | Gone | No(_) | NoBack(_)) { r.step = Start; } self.open(View::Remove) } Act::Tab(v) => self.open(v), Act::Lyrics => self.open(View::Lyrics), Act::Output => open("ms-settings:sound"), Act::Close => self.opened = None,
            Act::OpenAgent => { let id = self.m.agent().map(|a| a.id.clone()); if let Some(id) = id { focus(match id.as_str() { "claude" => &["claude.exe", "windowsterminal.exe", "code.exe"], "copilot" => &["copilot.exe", "windowsterminal.exe", "code.exe"], _ => &["antigravity.exe"] }); } self.opened = None }
            Act::OpenCall => { let w = self.m.call.as_ref().map_or(false, |c| c.app.contains("WhatsApp")); focus(if w { &["whatsapp.root.exe", "whatsapp.exe"] } else { &["discord.exe"] }); if let Some(c) = &mut self.m.call { c.quiet = true; } self.opened = None }
            Act::Mute => crate::discord::mute(!self.m.call.as_ref().map_or(false, |c| c.muted)), Act::Hang => crate::discord::leave(), Act::Answer | Act::Decline => {}
            Act::NewEvent => { open("https://calendar.google.com/calendar/r/eventedit"); self.opened = None } Act::Month(n) => { self.m.month = (self.m.month + n).clamp(-1, 11); self.m.day = None; } Act::Day(d) => self.m.day = if self.m.day == Some(d) || d == self.m.today() { None } else { Some(d) }, Act::Volume => {}
            Act::TimerSet(s) => { if s == 0 { let n = self.m.ruler.minute(); self.m.x.len[self.m.x.rest as usize] = n; self.keep = Some(now); } let s = if s == 0 { self.m.ruler.minute() as u32 * 60 } else { s } as f64; self.m.timer = Some((now + s, s)); self.m.timer_total = s; self.m.timer_paused = None; self.m.timer_done = None; self.m.live.retain(|l| l.0 != Live::Timer); self.opened = if self.i.over { Some(View::TimerX) } else { None }; }
            Act::TimerPause => match (self.m.timer.take(), self.m.timer_paused.take()) { (Some(t), _) => self.m.timer_paused = Some((t.0 - now).max(0.0)), (_, Some(l)) => self.m.timer = Some((now + l, l)), _ => {} }, Act::TimerStop => { self.m.timer = None; self.m.timer_paused = None; self.m.timer_done = None; if self.opened == Some(View::TimerX) { self.opened = None; } }
            Act::Pin(i) => if crate::clip::pin(&mut self.m.clips, i) { crate::needs::save(&self.m); }
            Act::ClipOpen(i) | Act::ClipQr(i) => if let Some(crate::clip::What::Text(s)) = self.m.clips.get(i).map(|c| c.what.clone()) { if let Some(l) = crate::needs::link(&s) { if a == Act::ClipOpen(i) { open(l); self.opened = None; } else if let Some(q) = crate::needs::qr(l) { self.m.qr = Some(q); self.open(View::Qr); } } }
            Act::Done | Act::Later => if self.m.due().is_some() { let mut r = self.m.reminders.remove(0); if a == Act::Later { r.at = self.m.unix + 600; self.m.reminders.push(r); self.m.reminders.sort_by_key(|r| r.at); } crate::needs::save(&self.m); if self.m.due().is_none() { self.opened = None; } }
            Act::Forget(i) => if i < self.m.reminders.len() { self.m.reminders.remove(i); crate::needs::save(&self.m); }
            Act::Wait => { if !std::mem::take(&mut self.m.hung_sure) { self.m.hung = None; } self.opened = None; }
            Act::End => if !self.m.hung_sure { self.m.hung_sure = true; } else { self.m.hung_sure = false; self.opened = None; if let Some(h) = self.m.hung.take() { if crate::needs::end(&h) { log("a program that hung was closed"); } else { log("the program that hung was not closed: it answers again, or Windows said no"); self.note(Note::Text(0xE7BA, ORANGE, crate::lang::tr("Couldn't close").into(), String::new()), 3.0); } } }
            Act::OpenMusic => { unsafe { let _ = AllowSetForegroundWindow(u32::MAX); } self.open_music(); self.opened = None; }
            Act::OpenMsg => { if let Some(k) = &self.m.x.msg { crate::work::open_from(k.back.clone()); } self.m.note = None; self.opened = None; }
            Act::Field => self.write_in(), Act::Zone(_) => {}
            Act::Send => { let s = self.m.x.draft.s.trim().to_string(); if s.is_empty() || self.sending.is_some() { return; } if let Some(k) = &self.m.x.msg { crate::work::reply(k.back.clone(), s.clone()); self.sending = Some(s); } }
            Act::EditHome => { self.pics = Some(0); self.opened = None; }
            Act::Scan => { crate::behind::show(12_000); self.m.x.ocr_wait = now + 90.0; self.opened = None; open("ms-screenclip:"); }
            Act::DuoOpen => { open("https://www.duolingo.com/learn"); self.opened = None; } Act::DuoDone => { self.opened = None; if self.m.duo_try.is_some() { return self.end_try(now, true); } self.m.x.duo_done = self.m.today(); self.save_tools(); }
            Act::RmPick(folder) => { self.opened = None; crate::remove::pick(folder); } Act::RmBin => { open("shell:RecycleBinFolder"); self.opened = None; } Act::RmList => { open("ms-settings:appsfeatures"); self.opened = None; }
            // an answer that is still on its way is not wanted any more
            Act::RmNew => { let r = &mut self.m.x.remove; r.n += 1; r.step = Default::default(); r.item = Default::default(); }
            Act::RmEnd | Act::RmForce | Act::RmGo => { use crate::remove::*; let r = &mut self.m.x.remove; if r.busy() { return; } r.n += 1; let (i, n) = (r.item.clone(), r.n); r.step = if a != Act::RmGo { Step::Ending } else if i.app.is_some() { Step::Open } else { Step::Moving }; if a == Act::RmGo { go(i, n) } else { end(i, a == Act::RmForce, n) } self.moving = true; }
            Act::RmBack => { let r = &mut self.m.x.remove; if let crate::remove::Step::Moved(b) = r.step.clone() { r.n += 1; r.step = crate::remove::Step::Moving; crate::remove::back(b, r.item.path.clone(), r.n); } }
            Act::ClipRoll(n) => { let (n, r) = (n as f64, self.m.x.roll.to); let to = if n < r { n } else { n - (CARDS - 1) as f64 }; self.m.x.roll.go(to.clamp(0.0, clip_most(&self.m)), crate::spring::GROW); self.moving = true; }
            Act::Pick(Seg::Clips, i) => { self.m.x.sort = i; self.m.x.roll = crate::spring::Spring::at(0.0); }
            Act::Pick(Seg::Text, i) => { self.m.x.md = i == 1; self.keep = Some(now); } Act::Pick(Seg::Secs, i) => self.m.x.wipe.secs = crate::tools::SECS[i.min(2)], Act::Pick(Seg::Lang, i) => if i < 4 { if self.m.x.at(Seg::Lang) != i { self.act(Act::TTo(i), 0.0) } } else { self.m.x.tr.pick = true },
            // the time you set on Home is the one of the other choice
            Act::Pick(Seg::Focus, 2) => self.act(Act::Tab(View::Remind), 0.0),
            Act::Pick(Seg::Focus, i) if self.opened == Some(View::Remind) => { if !self.m.timing() { self.m.x.rest = i == 1; } self.act(Act::Tab(View::TimerSet), 0.0) }
            Act::Pick(Seg::Focus, i) => if self.m.x.rest != (i == 1) { self.m.x.rest = i == 1; if self.opened == Some(View::TimerSet) { let n = self.m.x.len[self.m.x.rest as usize] as f64; self.m.ruler.go(n); self.moving = true; } }
            Act::PPlay => { self.m.x.prompt.set = false; self.m.x.prompt.play(now); self.moving = true; } Act::PBack => { let p = &mut self.m.x.prompt; p.pos = 0.0; if p.run.is_some() { p.run = Some(now); } } Act::PStop => { let p = &mut self.m.x.prompt; p.pos = 0.0; p.run = None; p.set = false; } Act::PSet => self.m.x.prompt.set = !self.m.x.prompt.set, Act::PFile => crate::work::script(), Act::PSpeed(d) => { self.m.x.prompt.speed(d, now); self.keep = Some(now + 1.0); }
            Act::PPaste => if let Some(crate::clip::What::Text(s)) = crate::clip::read() { let p = &mut self.m.x.prompt; p.text = crate::work::text_of(s.as_bytes()); p.pos = 0.0; p.run = None; p.set = false; self.keep = Some(now); }
            Act::WipeKind(i) => { let w = &mut self.m.x.wipe; match i { 0 => w.keys = !w.keys, 1 => w.mouse = !w.mouse, _ => w.black = !w.black } }
            Act::WipeGo => if self.m.x.wipe.end.is_some() { self.wipe_over() } else if self.m.x.wipe.keys || self.m.x.wipe.mouse || self.m.x.wipe.black { let w = self.m.x.wipe.clone(); self.m.x.wipe.end = Some(now + w.secs as f64); if !crate::work::wipe(w.keys, w.mouse, w.black, w.secs) { self.wipe_over(); return self.note(Note::Text(0xE7BA, ORANGE, crate::lang::tr("Cleaning did not start").into(), crate::lang::tr("Windows did not allow it").into()), 4.0); } self.leave = None;
                if w.black { self.show_island(true); } self.moving = true; }
            Act::TTo(i) => { self.m.x.tr.to = crate::tools::LANGS[i].0.into(); self.m.x.tr.pick = false; self.keep = Some(now); self.translate(); } Act::TPick => self.m.x.tr.pick = true,
            Act::TCopy | Act::NCopy | Act::OCopy => { let s = match a { Act::TCopy => self.m.x.tr.out.clone(), Act::NCopy => self.m.x.notes.s.clone(), _ => self.m.x.read() }; if crate::clip::put(&crate::clip::What::Text(s), self.inp, false) { self.m.x.typing = false; self.opened = None; } else { log("clipboard: another program holds it"); } }
            Act::TUse => if let Some(g) = self.m.x.tr.whole().cloned() { let s = format!("{}{}{}", g.edge.0, self.m.x.tr.out.trim(), g.edge.1); self.hush = now + 0.6; if crate::clip::put(&crate::clip::What::Text(s), self.inp, false) { self.m.x.typing = false; self.back = None; self.opened = None; crate::work::paste_into(g.spot, crate::clip::number()); } else { log("clipboard: another program holds it"); self.note(Note::Text(0xE7BA, ORANGE, crate::lang::tr("Not replaced").into(), crate::lang::tr("Another program holds the clipboard").into()), 3.0); } }
            Act::OTrans => { let s = self.m.x.ocr.clone(); self.m.x.tr.from.set(&s); self.m.x.tr.got = None; self.m.x.tr.out.clear(); self.open(View::Trans); self.translate(); }
            Act::Care(i) => { let c = &mut self.m.x.care; c.done[i] += 1; c.last[i] = now; c.asked = None; c.look = None; if self.opened == Some(View::Pause) { self.opened = None; } self.keep = Some(now); }
            Act::CareNext => { let c = &mut self.m.x.care; c.look = Some((c.shown(now) + 1) % 3); } Act::CareHold => { let c = &mut self.m.x.care; c.hold = !c.hold; if !c.hold { c.last = [now; 3]; } self.keep = Some(now); }
            // five more minutes
            Act::CareLater => { let c = &mut self.m.x.care; if let Some(i) = c.asked.take() { c.last[i] = now - crate::tools::CARE[i].5 + 300.0; } self.opened = None; }
            Act::CareOn(i) => { let c = &mut self.m.x.care; c.on[i] = !c.on[i]; c.last[i] = now; self.keep = Some(now); } Act::Stat(i) => { self.m.x.swap(i); self.keep = Some(now); }
            Act::Ruler => {} Act::Ball(k) => { self.m.pinned = Some(k); self.i.slide = -1.0; self.m.fold = Some(now + 0.26); self.opened = None; }
            Act::Awake => { self.m.awake = if self.m.awake.is_some() { None } else { Some(now) }; unsafe { SetThreadExecutionState(if self.m.awake.is_some() { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }); } }
            Act::Record => self.record(), Act::Lock => { self.opened = None; self.lock("button") } Act::Settings => open(&data_dir().join("FakeLock.exe").to_string_lossy()),
            Act::Ear(n) => if let Some(b) = &self.m.buds_mode { if let Some(k) = crate::ears::order(&b.0).get(n as usize).filter(|k| **k != b.1) { crate::buds::set(&b.0, *k); } }
            Act::KbLight(t) => if let Some(l) = &mut self.m.light { let b = (t.clamp(0.0, 1.0) * 9.0).round() as u8; if b != l.1 { l.1 = b; crate::lenovo::set_light(b); } }
            Act::TrayOpen(i) => if let Some(f) = self.m.tray.iter().rev().nth(i) { open(&f.to_string_lossy()) },
            // one press chooses it or lets it go, a second one right after opens it
            Act::TrayItem(i) => if let Some(f) = self.m.tray.iter().rev().nth(i).cloned() { if self.m.x.tap.take().map_or(false, |t| t.0 == i && now - t.1 < 0.4) { open(&f.to_string_lossy()); } else { self.m.x.tap = Some((i, now)); } if self.m.x.picked.contains(&f) { self.m.x.picked.retain(|x| *x != f); } else { self.m.x.picked.push(f); } }
            Act::TrayOff(i) => if let Some(f) = self.m.tray.iter().rev().nth(i).cloned() { self.take_off(&[f]); }, Act::TrayAll => self.m.x.picked = if self.m.x.picked.len() == self.m.tray.len() { vec![] } else { self.m.tray.clone() },
            Act::TrayRoll(n) => { let (n, r) = (n as f64, self.m.x.shelf.to); let to = if n < r { n } else { n - (FILES - 1) as f64 }; self.m.x.shelf.go(to.clamp(0.0, shelf_most(&self.m)), crate::spring::GROW); self.moving = true; }
            Act::TrayShare => { let f = self.chosen(); self.share(&f); self.opened = None } Act::TrayClear => { let f = self.chosen(); self.take_off(&f); } Act::ClipClear => { self.m.clips.retain(|c| c.pin); self.m.x.sort = 0; self.m.x.roll = crate::spring::Spring::at(0.0); } Act::Clip(i) => if let Some(w) = self.m.clips.get(i).map(|c| c.what.clone()) { if crate::clip::put(&w, self.inp, false) { crate::clip::push(&mut self.m.clips, w); } else { log("clipboard: another program holds it"); } self.opened = None },
        }
    }
    fn lock_input(&mut self, msg: u32, w: WPARAM, l: LPARAM) {
        // the button went up somewhere we could not see
        let msg = if msg == WM_MOUSEMOVE && w.0 & 1 == 0 && self.l.grab.is_some() { WM_LBUTTONUP } else { msg };
        if msg == WM_LBUTTONUP { self.m.let_go(); } if self.l.unlocking { return; } if msg == WM_MOUSEMOVE && self.l.grab.is_none() { if let Some(p) = self.m.press.as_mut().filter(|p| p.up.is_none()) { p.to = lp(l); self.moving = true; } return; } self.dirty = true;
        match msg {
            WM_MOUSEWHEEL => { self.l.wheel((w.0 >> 16) as i16 as f64 / 120.0, self.m.now); self.moving = true; }
            // a slider in your hand
            WM_MOUSEMOVE => { let t = self.l.along(lp(l).0); self.moving = true; match self.l.grab { Some(Grab::Volume) => { self.l.volume = t; sys::set_volume(t); } Some(Grab::Seek) => self.l.seek = Some(t), Some(Grab::Tabs(was, moved)) => if moved || (t as f64 - self.l.spot.pos.to).abs() > 0.12 { self.l.grab = Some(Grab::Tabs(was, true)); self.l.spot.drag(t as f64); } None => {} } }
            WM_LBUTTONUP => { let Some(g) = self.l.grab else { return }; let t = self.l.along(lp(l).0); unsafe { let _ = ReleaseCapture(); } self.l.grab = None; self.moving = true;
                match g { Grab::Volume => self.l.knob.let_go(0.0), Grab::Seek => { self.l.knob.let_go(0.0); if let Some(t) = self.l.seek.take() { self.act(Act::Seek(t), 0.0); } }
                    // a click on the open page closes it; after a drag the nearest page opens
                    Grab::Tabs(was, moved) => { let tab = self.l.tab; let to = if moved { t.round() as u8 } else { tab }; self.l.spot.let_go(to as f64); if moved { self.l.side(to) } else if was == tab { self.l.side(0) } } } }
            WM_ACTIVATE => if w.0 & 0xffff == 0 && self.locked { self.grab = Some(self.m.now + 0.05); },
            WM_KEYDOWN | WM_CHAR if !matches!(VIRTUAL_KEY(w.0 as u16), VK_SHIFT | VK_CONTROL | VK_MENU | VK_CAPITAL | VK_NUMLOCK) && self.open_ready() => {}
            WM_KEYDOWN => if w.0 as u16 == VK_ESCAPE.0 { self.l.close_big(self.m.now, true); if self.l.full.to > 0.0 { self.l.pw.clear(); self.l.show_art(false) } else { self.l.clear(self.m.now) } },
            WM_CHAR => { if self.m.now < self.l.asked { return; } self.l.typed = self.m.now; let c = char::from_u32(w.0 as u32).unwrap_or('\0'); if c == '\u{1b}' { return; } if self.l.full.to > 0.0 { self.l.show_art(false); }
                // Space on an empty password box: the big Face ID. Space again, or any other key, brings the password back
                if self.l.big.scanning() { self.l.close_big(self.m.now, true); self.moving = true; if c == ' ' { self.face = None; self.m.scan(Scan::Rest); self.l.say = Say::Hint; return; } }
                else if c == ' ' && self.l.pw.is_empty() { if !auth::has_password() { self.start_unlock("no password set"); return; } if self.face.is_none() || self.l.say == Say::FaceNo { self.face = None; self.look(true); } if self.face.is_some() { self.l.big = Big::In(self.m.now); self.moving = true; } return; }
                match c { '\r' => { if !auth::has_password() { self.start_unlock("no password set") } else if let Some(p) = self.l.enter(self.m.now) { auth::check(p, self.l.ask_n) } } '\u{8}' => { self.l.pw.pop(); } '\u{7f}' => self.l.pw.clear(), c if !c.is_control() && self.l.pw.len() < 256 => { self.l.say = Say::Entry; self.l.pw.push(c) } _ => {} } }
            WM_LBUTTONDOWN => { self.focus_lock(); let (x, y) = lp(l); let hit = self.l.at(x, y); self.m.press = Some(Press::new(x, y, self.m.now)); self.dirty = true; if hit.map_or(true, |h| h.1 == LAct::Entry) && self.open_ready() { return; }
                // the island: scan (again)
                let q = self.i.rect(self.geo.mon.right as f32 / 2.0, self.geo.top, self.geo.u); if q.has(x, y) && (self.face.is_none() || self.l.say == Say::FaceNo) { self.face = None; self.look(true); return; }
                let Some((q, a)) = hit else { return }; let t = ((x - q.x) / q.w).clamp(0.0, 1.0);
                if self.l.full.to >= 0.5 { let g = match a { LAct::V(Act::Seek(_)) => Some(Grab::Seek), LAct::Volume => Some(Grab::Volume), LAct::Lyrics | LAct::Queue => Some(Grab::Tabs(self.l.tab, false)), _ => None }; if let Some(g) = g { unsafe { SetCapture(self.lockw); } self.moving = true; match a { LAct::Lyrics => self.l.side(1), LAct::Queue => { self.find_queue(); self.l.side(2) } LAct::Volume => { self.l.volume = t; sys::set_volume(t) } _ => {} } self.l.take(g, t); return; } }
                match a { LAct::V(Act::Seek(_)) => self.act(Act::Seek(t), 0.0), LAct::V(a) => self.act(a, 0.0),
                    // a request shows itself only to a face that matched; without Face ID the password opens the PC and Claude asks there
                    LAct::Ask => { if self.l.face { self.review = true; if self.face.is_none() || self.l.say == Say::FaceNo { self.face = None; self.look(true); } } log(if self.face.is_some() { "request: looking for your face" } else { "request: no camera, password" }); if self.face.is_none() { self.review = false; self.l.say = Say::Entry; } }
                    LAct::Answer(id, ok) => if self.m.ready && self.l.read(id, self.m.now) && self.m.asks.iter().any(|a| a.id == id) { log(if ok { "Claude: allowed" } else { "Claude: denied" }); crate::agents::answer(id, Some(ok)); self.m.asks.retain(|a| a.id != id); }
                    LAct::Artwork => self.l.show_art(true), LAct::Home => self.l.show_art(false), LAct::Lyrics => { self.l.show_art(true); self.l.toggle(1) } LAct::Queue => { self.find_queue(); self.l.toggle(2) }
                    LAct::Pick(i) => if let (None, Some(k)) = (&self.goal, self.m.queue.get(i)) { self.goal = Some((k.title.clone(), i, self.m.now + 10.0)); self.l.picked = Some(i); media::cmd(media::Cmd::Next) },
                    LAct::Out => { self.l.show_art(true); if self.l.full.to > 0.0 { self.l.outs = sys::speakers(); self.l.menu.go(1.0, 130.0, 216.0); } }
                    LAct::More => if self.l.menu.to > 0.0 { self.l.menu.go(0.0, 100.0, 0.0) } else { self.l.outs = sys::speakers(); self.l.menu.go(1.0, 130.0, 0.0) },
                    LAct::Speaker(i) => { if let Some(k) = self.l.outs.get(i) { sys::use_speaker(&k.1); } self.l.menu.go(0.0, 100.0, 250.0); for (n, k) in self.l.outs.iter_mut().enumerate() { k.2 = n == i; } }
                    // needs an open lock: the app comes to the front right after
                    LAct::OpenApp => { self.then_music = true; self.l.menu.go(0.0, 100.0, 0.0); if !self.open_ready() { self.l.show_art(false); if self.face.is_none() { self.look(false); } } } LAct::Volume => { self.l.volume = t; sys::set_volume(t) } LAct::AwakeOff => self.act(Act::Awake, 0.0),
                    LAct::Entry => { self.l.say = Say::Entry; self.l.close_big(self.m.now, true); if self.face.is_none() { self.look(false); } } } self.moving = true; }
            _ => {}
        }
    }

    // ---- recorder ----
    fn record(&mut self) {
        if self.rec.is_some() { self.stop_rec(false); return; } if ENC.lock().unwrap().is_none() { return find_encoder(); } let t = self.m.clock; let dir = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Videos\\Recordings"); let _ = std::fs::create_dir_all(&dir); let f = dir.join(format!("Screen Recording {:04}-{:02}-{:02} at {:02}.{:02}.{:02}.mp4", t.y, t.mo, t.d, t.h, t.mi, t.s));
        let Some(e) = *ENC.lock().unwrap() else { return };
        let s = if self.on("recSound", true) { crate::sound::start() } else { None }; let r = grab(e, s.as_ref(), &f); let s = s.map(|s| s.0);
        match r { Ok(c) => { self.rec = Some((c, f, s)); self.m.rec = Some(self.m.now); self.opened = None; } Err(_) => self.note(Note::Text(0xE783, RED, crate::lang::tr("Recording needs ffmpeg").into(), String::new()), 3.0) } self.dirty = true;
    }
    /// ffmpeg finishes the file itself when it reads "q"; a killed one would be unplayable
    fn stop_rec(&mut self, wait: bool) { let Some((mut c, f, s)) = self.rec.take() else { return }; self.m.rec = None; if !wait { self.note(Note::Saved, 0.9); } if let Some(mut i) = c.stdin.take() { let _ = i.write_all(b"q"); } let mut end = move || { for _ in 0..60 { if matches!(c.try_wait(), Ok(Some(_))) { break; } std::thread::sleep(Duration::from_millis(100)); } let _ = c.kill(); if let Some(s) = &s { crate::sound::release(s); } if f.exists() { log(&format!("recording saved: {}", f.display())); } else { *ENC.lock().unwrap() = None; send(Ev::Note(Note::Text(0xE783, RED, crate::lang::tr("Recording failed").into(), String::new()), 3.0)); } }; if wait { end() } else { small_thread("rec-end", end) } }
}
/// starts ffmpeg on the whole screen, with the sound from this pipe. ffmpeg drops pictures while the sound is 0.1 s behind them, and live sound always is: it counts 0.3 s ahead until it is written
fn grab(e: &str, sound: Option<&(String, u128)>, f: &std::path::Path) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new("ffmpeg"); c.args("-loglevel error -nostats -y -f lavfi -i".split(' '));
    // both on one clock: the first picture stands from the start of the sound, the next ones come at their own time
    let place = sound.map_or(String::new(), |s| format!(",setpts='if(eq(N,0),0*st(0,RTCTIME),PTS-STARTPTS+(ld(0)-{})/1000000/TB)'", s.1)); c.arg(format!("ddagrab=framerate=60,hwdownload,format=bgra{place}"));
    if let Some((s, _)) = sound { c.args("-itsoffset 0.3 -thread_queue_size 1024 -probesize 32 -analyzeduration 0 -f wav -ignore_length 1 -max_size 1024 -i".split(' ')).arg(s).args("-c:a aac -b:a 192k -bsf:a setts=ts=TS-0.3/TB".split(' ')); }
    c.arg("-c:v").args(e.split(' ')).args("-movflags +frag_keyframe+empty_moov -frag_duration 1000000".split(' ')).arg(f);
    let r = hidden(&mut c).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); if let (Err(_), Some((s, _))) = (&r, sound) { crate::sound::release(s); } r
}
/// Video encoders, the best first: NVIDIA, AMD, Intel, then the processor
const ENCODERS: [&str; 4] = ["h264_nvenc -preset p4 -cq 21 -pix_fmt yuv420p -rc-lookahead 0 -bf 0 -surfaces 4 -delay 0", "h264_amf -quality speed -rc cqp -qp_i 21 -qp_p 21 -pix_fmt yuv420p", "h264_qsv -preset veryfast -global_quality 21 -pix_fmt nv12", "libx264 -preset ultrafast -crf 21 -pix_fmt yuv420p"];
static ENC: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);
fn works(e: &str) -> bool { hidden(std::process::Command::new("ffmpeg").args("-loglevel error -f lavfi -i color=black:s=640x360:r=30 -frames:v 3 -c:v".split(' ')).args(e.split(' ')).args(["-f", "null", "-"])).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map_or(false, |s| s.success()) }
/// tries them once, at the first recording, and starts it with the first that works
fn find_encoder() { small_thread("encoder", || match ENCODERS.iter().find(|e| works(e)) { Some(e) => { log(&format!("recording with {}", e.split(' ').next().unwrap_or(""))); *ENC.lock().unwrap() = Some(e); send(Ev::Record) } None => send(Ev::Note(Note::Text(0xE783, RED, crate::lang::tr("Recording needs ffmpeg").into(), String::new()), 3.0)) }); }
#[cfg(test)]
/// which encoders work on this PC: cargo test --release encoders -- --ignored --nocapture
#[test] #[ignore] fn encoders() { for e in ENCODERS { println!("{}: {}", e.split(' ').next().unwrap(), works(e)); } assert!(works(ENCODERS[3])); }
#[cfg(test)]
/// records the screen for 8 seconds into %TEMP%\rec-on.mp4 and rec-off.mp4: cargo test --release grabs -- --ignored --nocapture
#[test] #[ignore] fn grabs() {
    let e = ENCODERS.iter().find(|e| works(e)).unwrap();
    for on in [true, false] {
        let f = std::env::temp_dir().join(if on { "rec-on.mp4" } else { "rec-off.mp4" }); let s = if on { crate::sound::start() } else { None }; let mut c = grab(e, s.as_ref(), &f).unwrap();
        std::thread::sleep(Duration::from_secs(8)); c.stdin.take().unwrap().write_all(b"q").unwrap(); let t = std::time::Instant::now(); assert!(c.wait().unwrap().success()); println!("{}: closed in {:?}", f.display(), t.elapsed()); assert!(t.elapsed().as_secs() < 5);
    }
}
/// end now: a normal exit waits for DLLs and other threads, and can hang with the lock still on screen
pub fn die() -> ! { unsafe { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 2); } std::process::abort() }
/// start again after a crash, unlocked; not when it failed right after its start, so it can never loop
pub fn come_back() { if restarts() { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--restarted").env_remove("FAKELOCK_HANG").spawn(); } } }
/// if this thread ever hangs while locked, the process ends, and the fake lock with it
fn watchdog(h: isize) { small_thread("watchdog", move || { let mut bad = 0; loop { std::thread::sleep(Duration::from_secs(2)); // a PC that signs in slowly can stop us for many seconds. In the first minute nothing would start the app again, so the lock stays
    if !COVER.load(Relaxed) || !restarts() { bad = 0; std::thread::sleep(Duration::from_secs(3)); continue; } let mut o = 0usize; let ok = unsafe { SendMessageTimeoutW(HWND(h as _), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1500, Some(&mut o)) }.0 != 0; bad = if ok { 0 } else { bad + 1 }; if bad >= 3 { log("watchdog: the app stopped answering while locked; closing it"); come_back(); unsafe { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 3); } } } }); }
/// the program that has the clipboard; empty if Windows does not say, for example when it has ended
fn copier() -> String { unsafe { windows::Win32::System::DataExchange::GetClipboardOwner() }.map(sys::exe_of).unwrap_or_default() }
/// does a picture from this program show the screen? Explorer has the PrintScreen key, but it also copies files. A snipping program can close its window
/// before anybody asks who copied: then one of them must at least still run (`snips`)
fn shot_by(exe: &str, files: bool, snips: impl Fn() -> bool) -> bool { !files && if exe.is_empty() { snips() } else { exe.eq_ignore_ascii_case("explorer.exe") || crate::behind::takes_pictures(exe) } }
fn restarts() -> bool { std::env::var_os("FAKELOCK_HANG").is_some() || START.get().map_or(false, |t| t.elapsed().as_secs() > 60) }
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
pub fn quick_share_exe() -> PathBuf { PathBuf::from(std::env::var("ProgramFiles").unwrap_or_default()).join("Google\\NearbyShare\\nearby_share.exe") }
fn sound(f: &str) { use windows::Win32::Media::Audio::*; unsafe { let _ = PlaySoundW(&HSTRING::from(data_dir().join("agents").join(f).as_path()), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT); } }
fn focus(names: &[&str]) { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 { (*(l.0 as *mut Vec<HWND>)).push(h); } TRUE }
    let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)); let all: Vec<_> = v.iter().map(|h| (*h, sys::exe_of(*h).to_lowercase())).collect();
    for n in names { if let Some((h, _)) = all.iter().find(|x| x.1 == *n) { if IsIconic(*h).as_bool() { let _ = ShowWindow(*h, SW_RESTORE); } keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0); let _ = SetForegroundWindow(*h); return; } }
} }
/// plugged in: WacOS and Wallpaper Engine prefer the NVIDIA GPU, on battery the AMD one (applies when they next start)
fn gpu(ac: bool) { small_thread("gpu", move || unsafe {
    use windows::Win32::System::Registry::*; let v = wide(if ac { "GpuPreference=2;" } else { "GpuPreference=1;" }); let dir = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs\\WacOS\\bin");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().map_or(false, |x| x == "exe")) { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\DirectX\\UserGpuPreferences"), &HSTRING::from(e.path().as_path()), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2); }
}); }
/// what the test below starts as another process: "crash" waits to be killed, "hang" never answers again. By itself everything ends after 10 and 3 seconds
#[test] #[ignore]
fn keywipe_child() { let Ok(k) = std::env::var("FAKELOCK_WIPE") else { return }; sys::keys(); let hang = k == "hang"; crate::work::wipe(true, true, true, if hang { 3 } else { 10 }); std::thread::sleep(Duration::from_secs(if hang { 9 } else { 12 })); }
#[cfg(test)]
fn child(k: &str) -> std::process::Child { hidden(std::process::Command::new(std::env::current_exe().unwrap()).args(["app::keywipe_child", "--exact", "--ignored"])).env("FAKELOCK_WIPE", k).env("FAKELOCK_DATA", std::env::temp_dir()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap() }
/// KeyWipe is killed in the middle, and then the whole app hangs behind it: black screen, keys and mouse come back both times.
/// Your screen goes black for about 2 and 3 seconds: cargo test keywipe_lets_go -- --ignored
#[test] #[ignore]
fn keywipe_lets_go_when_the_app_dies_or_hangs() { unsafe {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { let f = &mut *(l.0 as *mut (u32, bool)); let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); let mut q = RECT::default(); let _ = GetWindowRect(h, &mut q); if p == f.0 && IsWindowVisible(h).as_bool() && q.right - q.left >= GetSystemMetrics(SM_CXSCREEN) { f.1 = true; } TRUE }
    let black = |p: u32| { let mut f = (p, false); let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize)); f.1 }; let until = |p: u32, on: bool, secs: u64| { let t = Instant::now(); while black(p) != on && t.elapsed().as_secs() < secs { std::thread::sleep(Duration::from_millis(5)); } t.elapsed() };
    // F24 does nothing in any program; a blocked press never counts as held
    let key = || { keybd_event(VK_F24.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); std::thread::sleep(Duration::from_millis(60)); let on = GetAsyncKeyState(VK_F24.0 as i32) < 0; keybd_event(VK_F24.0 as u8, 0, KEYEVENTF_KEYUP, 0); on };
    let mouse = || { let (mut a, mut b) = (POINT::default(), POINT::default()); let _ = GetCursorPos(&mut a); mouse_event(MOUSEEVENTF_MOVE, if a.x > 200 { -40 } else { 40 }, 0, 0, 0); std::thread::sleep(Duration::from_millis(60)); let _ = GetCursorPos(&mut b); /* with a screen scale the place is rounded, so 1 is no move */ (a.x - b.x).abs() > 10 };
    assert!(key() && mouse(), "both work before");
    for k in ["crash", "hang"] {
        let mut c = child(k); until(c.id(), true, 8); std::thread::sleep(Duration::from_millis(500)); let during = (black(c.id()), key(), mouse()); if k == "crash" { let _ = c.kill(); let _ = c.wait(); }
        let took = until(c.id(), false, 8); std::thread::sleep(Duration::from_millis(150)); let after = (black(c.id()), key(), mouse()); let alive = c.try_wait().unwrap().is_none(); let _ = c.kill(); let _ = c.wait(); println!("{k}: black, key, mouse: during {during:?}, after {after:?}, the screen was back in {took:?}, the app still there: {alive}");
        assert_eq!((during, after, alive), ((true, false, false), (false, true, true), k == "hang"));
    }
} }
/// the tools as you use them, without a screen: what comes in, a click, letters. No window is shown and no other program is asked
#[test]
fn the_tools_work_together() { unsafe {
    let d = std::env::temp_dir().join("fakelock-tools-test"); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); std::env::set_var("FAKELOCK_DATA", &d); if data_dir() != d { return eprintln!("skipped: another test chose the folder first; run this one alone"); } std::fs::write(d.join("style.json"), r#"{"home":["stats","notes"],"keywipe":false}"#).unwrap();
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let win = || CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
    let (_t, rx) = std::sync::mpsc::channel(); let style = read_json(&d.join("style.json")).unwrap(); let geo = geometry(&style); let mut a = App::new(Gfx::new().unwrap(), rx, Instant::now(), style, geo, (win(), win(), win()), None); a.load_tools();
    // the wallpaper: the 60 fps copy, then the file itself, then what an older Settings copied here
    for n in ["wallpaper.mp4", "a.MOV", "film.mov"] { std::fs::write(d.join(n), "x").unwrap(); } let name = |a: &App| a.picked().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).unwrap(); let full = |n: &str| serde_json::json!(d.join(n).to_str().unwrap());
    assert_eq!(name(&a), "wallpaper.mp4"); a.style["wallpaper"] = full("a.MOV"); a.style["wallpaperFilm"] = "".into(); assert_eq!(name(&a), "a.MOV"); a.style["wallpaperFilm"] = full("film.mov"); assert_eq!(name(&a), "film.mov"); std::fs::remove_file(d.join("film.mov")).unwrap(); std::fs::remove_file(d.join("a.MOV")).unwrap(); assert_eq!(name(&a), "wallpaper.mp4"); std::fs::remove_file(d.join("wallpaper.mp4")).unwrap();
    use crate::tools::W; assert_eq!(a.m.x.home, [(W::Stats, 1.0), (W::Notes, 1.0)]); assert!(!a.m.x.has("keywipe") && !crate::tools::tiles(&a.m).iter().any(|t| t.0 == Act::Tab(View::Wipe)));
    // a notification shows itself, opens under the pointer, and a second one never takes the place of the one you answer
    let toast = |s: &str| Ev::Toast("Chat".into(), s.into(), "Hi".into(), None, 0, crate::work::Back { reply: Some(("r".into(), "x".into(), String::new())), ..Default::default() });
    a.m.now = 10.0; a.event(toast("Sam")); assert_eq!(a.pick(), View::Note); a.i.over = true; a.rest = Some(10.2); a.deadlines(10.3); assert_eq!(a.pick(), View::Msg); a.m.x.typing = true; for c in "Yes 👍!".encode_utf16() { a.typed(c); } a.typed(8); assert_eq!(a.m.x.draft.s, "Yes 👍");
    a.event(toast("Kim")); assert_eq!(a.m.x.msg.as_ref().unwrap().title, "Sam"); a.sending = Some("Yes".into()); a.event(Ev::Sent(true)); assert!(a.m.x.draft.s.is_empty() && !a.m.x.typing && a.leave.is_some()); a.m.now = 13.0; a.deadlines(13.0); assert_eq!(a.opened, None);
    // it goes by itself when nobody looks
    a.i.over = false; a.m.toast = None; a.m.now = 20.0; a.event(toast("Kim")); a.deadlines(24.0); assert!(a.m.note.is_some()); a.deadlines(25.1); assert!(a.m.note.is_none());
    // notes: lines, the arrows, and they are still there after a restart
    a.opened = Some(View::Notes); a.m.x.typing = true; for c in "one\rtwo".encode_utf16() { a.typed(c); } a.arrow(0x26); a.typed(b'X' as u16); assert_eq!(a.m.x.notes.s, "oneX\ntwo"); a.save_tools(); let notes = || String::from_utf8(crate::needs::unseal(&d.join("notes.dat")).unwrap()).unwrap(); assert!(notes() == "oneX\ntwo" && !d.join("notes.txt").exists()); std::fs::write(d.join("notes.txt"), "\u{feff}an old note").unwrap(); a.load_tools(); assert!(a.m.x.notes.s == "an old note" && notes() == "an old note" && !d.join("notes.txt").exists()); a.m.x.notes.set("oneX\ntwo"); a.save_tools(); a.m.x.notes = Default::default(); a.load_tools(); assert_eq!(a.m.x.notes.s, "oneX\ntwo"); a.typed(27); assert_eq!(a.opened, None);
    // the number of BitChord stays over other messages, and a click says yes
    a.opened = None; a.m.note = None; a.event(Ev::Pair(Some("034826".into()))); a.note(Note::Volume(0.5, false), 3.0); assert!(matches!(&a.m.note, Some(n) if matches!(&n.n, Note::Text(_, _, s, _) if s == "034 826"))); a.click_pill(); assert!(!a.pair && crate::connect::answered()); a.m.note = None;
    // the island was hidden under the pointer: nothing waits for the mouse any more
    a.track = true; a.i.over = true; a.opened = Some(View::Home); a.away(); assert!(!a.track && !a.i.over && a.opened.is_none() && a.rest.is_none());
    // the script is private: an old readable one is encrypted at the next start, and one that cannot be read is kept
    { let (j, f) = (d.join("tools.json"), d.join("script.dat")); std::fs::write(&j, r#"{"wpm":150,"script":"my secret film"}"#).unwrap(); a.load_tools(); let clear = |f: &PathBuf| String::from_utf8_lossy(&std::fs::read(f).unwrap()).contains("secret"); assert!(a.m.x.prompt.text == "my secret film" && a.m.x.prompt.wpm == 150 && !clear(&j) && !clear(&f));
      a.m.x.prompt.text.clear(); a.load_tools(); assert_eq!(a.m.x.prompt.text, "my secret film"); a.m.x.prompt.text.clear(); a.save_tools(); a.load_tools(); assert_eq!(a.m.x.prompt.text, ""); std::fs::write(&f, "broken").unwrap(); a.load_tools(); a.save_tools(); assert_eq!(std::fs::read(d.join("script.dat.bad")).unwrap(), b"broken"); }
    // another program holds the files: nothing is lost, and what you wrote in the meantime comes after it
    { use std::os::windows::fs::OpenOptionsExt; let hold = |n: &str| std::fs::OpenOptions::new().read(true).share_mode(0).open(d.join(n)).unwrap(); a.m.x.notes.set("before"); a.m.x.prompt.text = "a script".into(); a.save_tools();
      let h = (hold("notes.dat"), hold("script.dat")); a.load_tools(); assert!(a.m.x.shut && a.no_script && a.m.x.notes.s.is_empty() && a.keep.is_some()); a.m.x.notes.set("after"); a.m.x.prompt.text = "secret new script".into(); a.save_tools(); assert!(a.m.x.shut && a.keep.is_some());
      // closed now: both are beside the files, encrypted, and there again at the next start
      let raw = |n: &str| String::from_utf8_lossy(&std::fs::read(d.join(n)).unwrap()).to_string(); assert!(!raw("tools.json").contains("secret") && !raw("script.dat.new").contains("secret") && !raw("notes.dat.new").contains("after")); a.m.x.notes.set(""); a.m.x.prompt.text.clear(); a.load_tools(); assert_eq!((a.m.x.notes.s.as_str(), a.m.x.prompt.text.as_str()), ("after", "secret new script")); a.m.x.prompt.text = "a script".into(); drop(h); a.save_tools(); assert!(!a.m.x.shut && !a.no_script); assert_eq!((a.m.x.notes.s.as_str(), a.m.x.prompt.text.as_str()), ("before\n\nafter", "a script")); assert!(!d.join("notes.dat.new").exists() && !d.join("script.dat.new").exists());
      let h = hold("notes.dat"); a.load_tools(); a.m.x.notes.set("last"); a.save_tools(); drop(h); a.m.x.notes.set(""); a.load_tools(); assert_eq!(a.m.x.notes.s, "before\n\nafter\n\nlast", "the next start takes them in too"); assert!(!d.join("notes.dat.new").exists()); a.m.x.notes.set("before\n\nafter"); a.save_tools();
      // the readable file is the one that is held, or the other one is: the same text is not there twice
      for (held, plain) in [("notes.txt", ""), ("notes.dat", "newer")] { a.m.x.notes.set("mine"); a.save_tools(); std::fs::write(d.join("notes.txt"), plain).unwrap(); let h = hold(held); a.load_tools(); assert!(a.m.x.shut); a.save_tools(); drop(h); a.save_tools(); assert!(!a.m.x.shut && !d.join("notes.txt").exists()); assert_eq!(a.m.x.notes.s, if plain.is_empty() { "mine" } else { plain }); }
      a.m.x.notes.set("before\n\nafter"); a.save_tools(); std::fs::write(d.join("notes.txt"), "").unwrap(); std::fs::write(d.join("tools.json"), r#"{"script":""}"#).unwrap(); a.load_tools(); assert_eq!((a.m.x.notes.s.as_str(), a.m.x.prompt.text.as_str()), ("before\n\nafter", "a script")); assert!(!d.join("notes.txt").exists()); }
    // a note that cannot be read is kept, not written over
    std::fs::write(d.join("notes.txt"), [0xFF, 0xD8, 0x41]).unwrap(); a.m.x.notes = Default::default(); a.load_tools(); a.save_tools(); assert_eq!(std::fs::read(d.join("notes.txt.bad")).unwrap(), [0xFF, 0xD8, 0x41]); assert!(!d.join("notes.txt").exists()); std::fs::write(d.join("notes.dat"), "broken").unwrap(); a.load_tools(); a.save_tools(); assert_eq!(std::fs::read(d.join("notes.dat.bad")).unwrap(), b"broken");
    // an old answer of the translator does not replace a newer one
    // the selection to translate. Only the answer to the last question counts; a picture asks for words; a late one never takes what you type. Nothing is copied here
    { let pick = |a: &mut App, n: u32, s: Option<&str>| a.event(Ev::Picked(n, s.map(|s| crate::clip::What::Text(s.into())), 0)); a.opened = None; a.m.x.typing = false; a.held = Some(crate::clip::What::Text("before".into())); a.pick = 5; a.m.x.tr.grab = a.m.now + 0.9; a.m.x.tr.from.set(""); pick(&mut a, 4, Some("old")); assert!(a.m.x.tr.grab > 0.0 && a.held.is_some() && a.m.x.tr.from.s.is_empty());
      pick(&mut a, 5, None); assert!(a.m.x.tr.grab == a.m.now && a.held.is_none() && a.opened.is_none()); a.deadlines(a.m.now); assert!(a.opened == Some(View::Trans) && a.m.x.tr.got.is_none()); pick(&mut a, 5, Some("twice")); assert!(a.m.x.tr.from.s.is_empty(), "one answer for one question");
      a.m.x.tr.from.set("typed"); a.pick = 6; pick(&mut a, 6, Some("late")); assert_eq!(a.m.x.tr.from.s, "typed"); a.m.x.tr.from.set(""); a.m.x.tr.grab = 0.0; a.opened = None; a.m.x.typing = false; }
    // two pictures in a row: the answer to the first one is not shown
    a.m.x.ocr_n = 2; a.m.x.reading = true; a.event(Ev::Read(1, "first".into())); assert!(a.m.x.reading && a.m.x.ocr != "first"); a.event(Ev::Read(2, "second".into())); assert!(!a.m.x.reading && a.m.x.ocr == "second"); a.m.x.ocr.clear(); let by = |e: &str, files, snips| shot_by(e, files, || snips); assert!(by("SnippingTool.exe", false, false) && by("Explorer.EXE", false, false) && by("", false, true)); assert!(!by("", false, false) && !by("explorer.exe", true, true) && !by("iexplorer-tool.exe", false, true) && !by("chrome.exe", false, true)); a.m.note = None; a.event(Ev::Shot(None)); assert!(a.m.note.take().is_some());
    a.m.x.tr.n = 2; a.m.x.tr.busy = true; a.event(Ev::Translated(1, Some(("old".into(), "en".into(), "de".into())))); assert!(a.m.x.tr.busy); a.event(Ev::Translated(2, None)); assert!(a.m.x.tr.bad && !a.m.x.tr.busy);
    // Focus and Break keep their own length; after Focus comes Break
    a.m.x.typing = false; a.act(Act::Tab(View::TimerSet), 0.0); assert_eq!(a.m.ruler.minute(), 25); a.act(Act::Pick(Seg::Focus, 1), 0.0); a.m.ruler.p = 7.0; a.act(Act::TimerSet(0), 0.0); assert_eq!(a.m.x.len, [25, 7]); assert!(a.m.x.rest); a.m.timer = Some((30.0, 1.0)); a.m.now = 31.0; a.deadlines(31.0); assert!(!a.m.x.rest); a.act(Act::TimerStop, 0.0);
    // the reminder is the third sign of the same page, and the other two lead back from it
    a.opened = Some(View::Remind); a.act(Act::Pick(Seg::Focus, 1), 0.0); assert!(a.opened == Some(View::TimerSet) && a.m.x.rest); a.opened = Some(View::Remind); a.act(Act::Pick(Seg::Focus, 0), 0.0); assert!(a.opened == Some(View::TimerSet) && !a.m.x.rest); a.i.go(View::TimerSet, &a.m); for _ in 0..400 { a.i.step(1.0 / 144.0, &a.m); } let (w, tab) = (a.i.rect(0.0, 0.0, 1.0).w, a.i.tab.pos.to); a.i.go(View::Remind, &a.m); assert!(a.i.busy_view() == View::Remind && (a.i.rect(0.0, 0.0, 1.0).w - w).abs() < 0.01 && tab == 1.0, "no new island");
    // every page of Tools has the way back, and the shelf stands last
    for t in crate::tools::tiles(&a.m) { if let Act::Tab(v) = t.0 { assert!(v.deep(), "{v:?} has no way back"); } } assert!(View::TimerX.deep() && !View::Grid.deep() && !View::Home.deep()); assert_eq!(TABS, [View::Home, View::Grid, View::Buds, View::Power, View::Clips, View::Tray]); for (i, v) in TABS.into_iter().enumerate() { assert_eq!(tab_of(v), i); }
    // the memory is never emptied under your hands
    let n = a.m.now; a.full = false; a.opened = Some(View::Grid); a.trim = Some(n - 1.0); a.deadlines(n); assert_eq!(a.trim, Some(n + 5.0)); a.trim = None; a.opened = None;
    // files: the sign under the pointer, kept or sent; what was sent goes away again
    a.m.note = None; a.opened = Some(View::Drop); a.i.hits = vec![Hit { q: r(0.0, 0.0, 50.0, 50.0), act: Act::Zone(0) }, Hit { q: r(60.0, 0.0, 50.0, 50.0), act: Act::Zone(1) }]; a.over_zone(POINTL { x: a.rect.left + 70, y: a.rect.top + 10 }); assert_eq!(a.m.x.zone, Some(1)); a.over_zone(POINTL { x: a.rect.left + 55, y: a.rect.top + 10 }); assert_eq!(a.m.x.zone, None);
    a.opened = None; a.m.x.file = Some("C:/a.jpg".into()); a.event(Ev::Prog(Prog { id: "qs".into(), title: "Quick Share".into(), sub: String::new(), t: Some(1.0), done: true, at: 0.0, from: 0.0 })); assert_eq!(a.pick(), View::ProgDone); assert!(View::ProgDone.size(&a.m).0 > 9.0); a.m.now = 35.0; a.deadlines(35.0); assert!(a.m.progs.is_empty() && a.m.x.file.is_none());
    // the script runs on when the mouse leaves; breaks count
    a.event(Ev::Script("a b c".into())); assert_eq!(a.opened, Some(View::Prompt)); a.act(Act::PPlay, 0.0); assert!(a.m.x.prompt.run.is_some()); a.act(Act::Care(2), 0.0); assert_eq!(a.m.x.care.done[2], 1);
    // a break asks by itself, and goes again when nobody looks; five more minutes, and a pause for all of them
    a.opened = None; a.m.note = None; a.m.x.care.on = [true, false, false]; a.m.x.care.last = [0.0; 3]; a.m.x.care.asked = Some(0); a.open(View::Pause); a.leave = Some(a.m.now + 15.0); assert_eq!(a.pick(), View::Pause); let t = a.m.now + 16.0; a.m.now = t; a.deadlines(t); assert_ne!(a.opened, Some(View::Pause)); a.m.x.care.asked = Some(0); a.act(Act::CareLater, 0.0); assert_eq!(a.m.x.care.next(t), Some((0, 300.0))); a.act(Act::CareHold, 0.0); assert!(a.m.x.care.hold); a.act(Act::CareHold, 0.0); assert_eq!(a.m.x.care.last, [t; 3]); a.act(Act::CareNext, 0.0); assert_eq!(a.m.x.care.shown(t), 1);
    // the sets of choices: a press between two of them goes to the nearer one
    a.i.hits = vec![Hit { q: r(0.0, 0.0, 40.0, 20.0), act: Act::Pick(Seg::Secs, 0) }, Hit { q: r(40.0, 0.0, 40.0, 20.0), act: Act::Pick(Seg::Secs, 1) }, Hit { q: r(80.0, 0.0, 40.0, 20.0), act: Act::Pick(Seg::Secs, 2) }]; assert_eq!([-9.0, 20.0, 50.0, 100.0, 300.0].map(|x| a.seg_at(Seg::Secs, x).unwrap()), [0.0, 0.0, 0.75, 2.0, 2.0]); assert_eq!(a.seg_at(Seg::Lang, 1.0), None);
    a.act(Act::Pick(Seg::Secs, 2), 0.0); assert_eq!(a.m.x.wipe.secs, 60); a.m.x.ocr = "Title\n• one".into(); a.act(Act::Pick(Seg::Text, 1), 0.0); assert_eq!(a.m.x.read(), "# Title\n- one"); a.act(Act::Pick(Seg::Lang, 4), 0.0); assert!(a.m.x.tr.pick); a.m.x.tr.pick = false;
    a.act(Act::PSet, 0.0); assert!(a.m.x.prompt.set); a.m.x.prompt.run = None; a.act(Act::PPlay, 0.0); assert!(!a.m.x.prompt.set && a.m.x.prompt.run.is_some(), "it runs with its own buttons"); a.m.x.care.look = Some(2); a.open(View::Breathe); assert_eq!(a.m.x.care.look, None); a.act(Act::PSet, 0.0); a.act(Act::PStop, 0.0); assert!(!a.m.x.prompt.set && a.m.x.prompt.run.is_none() && a.m.x.prompt.pos == 0.0);
    // the clipboard page: the program stays with its clip, the filter counts, and a new filter starts at the first card
    a.m.clips.clear(); for n in 0..7 { a.event(Ev::Clip(crate::clip::What::Text(format!("text {n}")), "".into(), "Notepad".into())); } a.event(Ev::Clip(crate::clip::What::Text("#1219ED".into()), "".into(), "Paint".into())); assert_eq!((a.m.clips.len(), a.m.clips[0].name.as_str()), (8, "Paint")); a.open(View::Clips); assert_eq!(clip_most(&a.m), 5.0); a.act(Act::ClipRoll(3), 0.0); assert_eq!(a.m.x.roll.to, 1.0); a.act(Act::ClipRoll(0), 0.0); assert_eq!(a.m.x.roll.to, 0.0); a.m.x.roll.go(4.0, crate::spring::ROLL);
    a.act(Act::Pick(Seg::Clips, 1), 0.0); assert_eq!((clip_most(&a.m), a.m.x.roll.to, crate::clip::shown(&a.m.clips, 1)), (0.0, 0.0, vec![0])); a.act(Act::Pin(0), 0.0); a.act(Act::ClipClear, 0.0); assert_eq!((a.m.clips.len(), a.m.x.sort), (1, 0)); a.m.clips.clear();
    // Quick Share stays in front: a message, Claude who starts again and a new song do not push it away. What came is shown with its file, stays under the mouse, and goes by itself
    { let qs = |t: f32, done: bool| Ev::Prog(Prog { id: "qs".into(), title: "Quick Share".into(), sub: String::new(), t: Some(t), done, at: 0.0, from: 0.0 }); let claude = |w: Work| Agent { id: "claude".into(), name: "Claude".into(), work: w, ..Default::default() }; a.opened = None; a.m.note = None; a.m.agents = vec![claude(Work::Working)]; a.deadlines(a.m.now); assert_eq!(a.pick(), View::Agent);
      a.event(qs(0.1, false)); a.deadlines(a.m.now); assert_eq!(a.pick(), View::Prog); a.note(Note::Caps(true), 3.0); assert_eq!(a.pick(), View::Prog); a.m.agents = vec![claude(Work::Done)]; a.deadlines(a.m.now); a.m.agents = vec![claude(Work::Approval)]; a.deadlines(a.m.now); assert_eq!((a.pick(), a.m.order()[0]), (View::Prog, Live::Prog)); a.note(Note::Volume(0.5, false), 1.0); assert_eq!(a.pick(), View::Note, "the volume shows for its moment"); a.m.note = None; a.m.timer_done = Some(a.m.now); a.deadlines(a.m.now); assert_ne!(a.pick(), View::Prog, "an alarm can always be stopped"); a.m.timer_done = None; a.m.live.clear(); a.m.agents = vec![claude(Work::Approval)]; a.deadlines(a.m.now);
      let f = d.join("photo.jpg"); std::fs::write(&f, "x").unwrap(); a.event(Ev::Received(vec![f.clone()])); a.event(qs(1.0, true)); let at = a.m.now; assert_eq!(a.pick(), View::ProgDone); let big = View::ProgDone.size(&a.m); assert!(big.1 > 2.5); a.m.now = at + 5.0; a.deadlines(a.m.now); assert_eq!(a.pick(), View::ProgDone); a.m.now = at + 6.5; a.i.over = true; a.i.cur = View::ProgDone; a.deadlines(a.m.now); assert_eq!(a.pick(), View::ProgDone, "you look at it"); a.i.over = false; a.deadlines(a.m.now); assert!(a.pick() == View::Agent && a.m.x.got.is_empty() && a.m.x.file.is_none());
      a.event(qs(0.5, false)); a.m.now += 119.0; a.deadlines(a.m.now); assert_eq!(a.pick(), View::Prog); a.m.now += 2.0; a.deadlines(a.m.now); assert_eq!(a.pick(), View::Agent, "Quick Share was closed"); a.m.agents.clear(); a.m.live.clear(); }
    // the lesson of Duolingo: from the time you chose until it is done, and behind everything else
    { a.style.as_object_mut().unwrap().remove("duolingo"); a.set_tools(); assert_eq!(a.m.duo_at, None, "off until you turn it on"); a.style["duolingo"] = true.into(); a.style["duoAt"] = "19:30".into(); a.set_tools(); let was = a.m.clock; a.m.clock = Clock { h: 19, mi: 29, s: 59, ..was }; assert_eq!(a.m.duo(), None); a.m.clock = Clock { h: 22, mi: 0, s: 0, ..was }; assert_eq!(a.m.duo(), Some(7200)); a.deadlines(a.m.now); assert_eq!(a.m.order(), [Live::Duo]); a.m.agents = vec![Agent { id: "claude".into(), work: Work::Working, ..Default::default() }]; a.deadlines(a.m.now); assert_eq!(a.m.order(), [Live::Ai, Live::Duo]); a.m.agents.clear();
      a.act(Act::DuoDone, 0.0); a.deadlines(a.m.now); assert!(a.m.duo().is_none() && a.m.order().is_empty()); let j = a.m.x.save(); let mut t = crate::tools::Tools::default(); t.load(&j); assert_eq!(t.duo_done, a.m.today()); a.m.duo_try = Some(a.m.now); a.m.x.duo_done = 0; a.style["duolingo"] = false.into(); a.set_tools(); assert!(a.m.duo().is_some()); a.deadlines(a.m.now); assert_eq!(a.m.order(), [Live::Duo]); a.act(Act::DuoDone, 0.0); assert!(a.m.duo().is_none() && a.m.x.duo_done == 0, "a preview is no lesson"); a.m.duo_try = Some(a.m.now); a.opened = Some(View::DuoX); a.end_try(a.m.now + 60.0, false); assert!(a.m.duo_try.is_some()); a.opened = None; a.end_try(a.m.now + 60.0, false); assert!(a.m.duo_try.is_none()); a.deadlines(a.m.now); a.m.x.duo_done = a.m.today(); a.style["duolingo"] = false.into(); a.set_tools(); a.m.x.duo_done = 0; assert_eq!(a.m.duo(), None); a.m.clock = was; a.m.live.clear(); a.m.note = None; assert_eq!([Some("7:05"), Some("25:00"), Some("x"), None].map(crate::needs::duo_time), [25500, 72000, 72000, 72000]); }
    // a button acts when it is let go on it or close by; pulled far away nothing acts, also not the button that lies there
    { a.opened = Some(View::Prompt); a.i.cur = View::Prompt; let mut o = RECT::default(); let _ = GetWindowRect(a.inp, &mut o); let (dx, dy) = (a.rect.left - o.left, a.rect.top - o.top); let u = a.geo.u; let two = vec![Hit { q: r(0.0, 0.0, 3.0 * u, u), act: Act::PSet }, Hit { q: r(3.2 * u, 0.0, 3.0 * u, u), act: Act::CareHold }]; let mut go = |a: &mut App, to: (f32, f32)| { a.i.hits = two.clone(); a.m.x.prompt.set = false; a.m.x.care.hold = false; a.m.press = None; let at = |x: f32, y: f32| LPARAM(((x as i32 + dx) as u16 as isize) | (((y as i32 + dy) as u16 as isize) << 16)); let h = a.inp;
        a.message(h, WM_LBUTTONDOWN, WPARAM(1), at(1.5 * u, 0.5 * u)); assert!(a.m.press.unwrap().on.is_some()); a.i.hits = two.clone(); a.message(h, WM_MOUSEMOVE, WPARAM(1), at(to.0, to.1)); a.i.hits = two.clone(); a.message(h, WM_LBUTTONUP, WPARAM(0), at(to.0, to.1)); (a.m.x.prompt.set, a.m.x.care.hold) };
      assert_eq!(go(&mut a, (1.5 * u, 0.5 * u)), (true, false)); assert_eq!(go(&mut a, (3.4 * u, 0.5 * u)), (true, false), "close by it still counts"); assert_eq!(go(&mut a, (4.7 * u, 0.5 * u)), (false, false), "never the other button"); assert_eq!(go(&mut a, (1.5 * u, 6.0 * u)), (false, false)); a.m.press = None;
      // pulled out of the window and let go there, then the island is hidden and shown again, as the window where you arrange Home does: nothing is left over, and the next press works
      for hide in [false, true] { a.opened = Some(View::Prompt); assert_eq!(go(&mut a, (900.0 * u, 700.0)), (false, false)); a.message(a.inp, WM_MOUSELEAVE, WPARAM(0), LPARAM(0)); assert!(a.leave.is_some() && !a.i.over); if hide { a.show_island(false); assert!(a.m.press.is_none() && a.opened.is_none()); a.show_island(true); }
        for _ in 0..300 { a.m.now += 0.01; let n = a.m.now; if let Some(p) = &mut a.m.press { if !p.step(0.01, n) && p.up.is_some() { a.m.press = None; } } } assert!(a.m.press.is_none() && a.down.is_none() && a.lifted.is_none() && !a.i.held && a.m.x.held.is_none() && a.m.seek.is_none()); a.opened = Some(View::Prompt); a.leave = None; assert_eq!(go(&mut a, (1.5 * u, 0.5 * u)), (true, false), "the next press works"); }
      // a file under the button: a press chooses it, and the window is not held up
      { let f = d.join("lifted.txt"); std::fs::write(&f, "x").unwrap(); a.m.tray = vec![f.clone()]; a.m.x.picked.clear(); a.opened = Some(View::Tray); a.i.cur = View::Tray; a.i.bar = r(0.0, 500.0, 1.0, 1.0); a.i.hits = vec![Hit { q: r(0.0, 0.0, 3.0 * u, u), act: Act::TrayItem(0) }]; let at = LPARAM(((1.5 * u) as i32 + dx) as u16 as isize | ((((0.5 * u) as i32 + dy) as u16 as isize) << 16)); let h = a.inp; a.message(h, WM_LBUTTONDOWN, WPARAM(1), at); assert_eq!(a.lifted, Some(vec![f.clone()])); a.message(h, WM_MOUSEMOVE, WPARAM(1), at); assert!(a.down.is_some()); a.message(h, WM_LBUTTONUP, WPARAM(0), at); assert!(a.lifted.is_none() && a.m.x.picked == [f]); a.m.tray.clear(); a.m.x.picked.clear(); a.m.x.tap = None; }
      a.m.press = None; a.i.hits.clear(); a.i.cur = View::Idle; a.opened = None; }
    // the shelf: choose one, two and all, take a single one off, and the buttons work on the chosen ones only
    { let f: Vec<PathBuf> = (0..6).map(|n| d.join(format!("shelf {n}.txt"))).collect(); for x in &f { std::fs::write(x, "x").unwrap(); } a.m.tray = f.clone(); a.open(View::Tray); assert_eq!(shelf_most(&a.m), 2.0); a.act(Act::TrayItem(0), 0.0); assert_eq!(a.m.x.picked, [f[5].clone()]); a.m.now += 1.0; a.act(Act::TrayItem(0), 0.0); assert!(a.m.x.picked.is_empty());
      a.m.now += 1.0; a.act(Act::TrayItem(1), 0.0); a.act(Act::TrayItem(2), 0.0); assert_eq!(a.chosen(), [f[4].clone(), f[3].clone()]); a.act(Act::TrayOff(1), 0.0); assert_eq!((a.m.tray.len(), a.m.x.picked.clone()), (5, vec![f[3].clone()])); a.act(Act::TrayRoll(4), 0.0); assert_eq!(a.m.x.shelf.to, 1.0);
      a.act(Act::TrayClear, 0.0); assert_eq!(a.m.tray, [f[0].clone(), f[1].clone(), f[2].clone(), f[5].clone()]); assert_eq!(a.m.x.shelf.to, 0.0); assert!(a.m.x.picked.is_empty() && f[3].exists(), "only off the shelf, never deleted"); a.act(Act::TrayAll, 0.0); assert_eq!(a.m.x.picked.len(), 4); a.act(Act::TrayAll, 0.0); assert!(a.m.x.picked.is_empty()); a.act(Act::TrayClear, 0.0); assert!(a.m.tray.is_empty() && a.m.files.is_empty()); }
    // the Uninstall page, from the drop to the way back, with a folder and a program of this test
    { use crate::remove::Step; let ev = channel(); let t = std::env::temp_dir().join(format!("playisland-app-test-{}", std::process::id())); std::fs::create_dir_all(&t).unwrap(); std::fs::copy(PathBuf::from(std::env::var("WINDIR").unwrap()).join(r"System32\ping.exe"), t.join("sleeper.exe")).unwrap(); let mut c = hidden(&mut std::process::Command::new(t.join("sleeper.exe"))).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
      let wait = |a: &mut App| while a.m.x.remove.busy() { a.event(ev.recv_timeout(Duration::from_secs(20)).expect("an answer")); }; let step = |a: &App| a.m.x.remove.step.clone();
      a.remove(&[t.clone(), d.clone()]); assert!(matches!(step(&a), Step::No(_))); a.remove(&[t.clone()]); assert_eq!((a.opened, step(&a)), (Some(View::Remove), Step::Looking)); wait(&mut a); assert_eq!((step(&a), a.m.x.remove.item.run.len()), (Step::Ready, 1));
      a.act(Act::RmGo, 0.0); wait(&mut a); assert!(step(&a) == Step::Ready && t.exists(), "nothing goes while it runs"); a.act(Act::RmEnd, 0.0); wait(&mut a); let _ = c.wait(); assert_eq!((step(&a), a.m.x.remove.item.run.len()), (Step::Ready, 0));
      a.act(Act::RmNew, 0.0); assert_eq!(step(&a), Step::Start); assert!(t.exists()); a.remove(&[t.clone()]); wait(&mut a); a.act(Act::RmGo, 0.0); a.opened = None; a.m.note = None; wait(&mut a); assert!(matches!(step(&a), Step::Moved(_)) && !t.exists()); assert!(a.m.note.is_some(), "the page is closed: a message says it");
      a.act(Act::RmBack, 0.0); wait(&mut a); assert!(step(&a) == Step::Back && t.join("sleeper.exe").exists()); std::fs::remove_dir_all(&t).unwrap(); a.remove(&[PathBuf::from(std::env::var("USERPROFILE").unwrap())]); wait(&mut a); assert!(matches!(step(&a), Step::No(_)), "never the folder of the user"); a.m.note = None; }
    // every tool can be drawn from an empty start
    let c = a.g.ctx().unwrap(); let b = a.g.target(&c, 1200, 600).unwrap(); a.m.x = Default::default(); for v in [View::Home, View::Grid, View::Msg, View::Drop, View::Prompt, View::Wipe, View::Trans, View::Notes, View::Breathe, View::Ocr, View::Stats, View::Pause, View::Remove, View::Clips] { c.SetTarget(&b); c.BeginDraw(); let mut i = Island::new(); i.go(v, &a.m); for _ in 0..90 { i.step(0.02, &a.m); } i.draw(&Pen::new(&a.g, &c), &a.m, 600.0, 4.0, 36.0); c.EndDraw(None, None).unwrap(); }
    a.look_on = false; crate::work::stats_end(); let _ = std::fs::remove_dir_all(&d);
} }
