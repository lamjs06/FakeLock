//! What the tools need from Windows and the web: answering a notification, numbers of the PC, translation, text in pictures, locked keys.
use crate::{events::*, util::*};
use std::{path::PathBuf, sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, SystemInformation::GetTickCount64}, UI::{Input::KeyboardAndMouse::*, Notifications::*, WindowsAndMessaging::*}}};

// ---- notifications: what they carry besides their text ----
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Back { pub aumid: String, /// what the app wants back after a click, and whether that is an address to open
    pub launch: String, pub url: bool, /// the program that listens
    pub clsid: String, /// field, arguments, hint
    pub reply: Option<(String, String, String)>, /// the picture of the sender
    pub face: Option<PathBuf> }
fn plain(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#10;", "\n").replace("&#xA;", "\n").replace("&amp;", "&") }
fn attr(tag: &str, name: &str) -> Option<String> { let mut from = 0; while let Some(i) = tag[from..].find(name).map(|i| i + from) { let rest = &tag[i + name.len()..]; let own = tag[..i].ends_with(|c: char| c.is_whitespace()); let r = rest.trim_start(); if own && r.starts_with('=') { let r = r[1..].trim_start(); let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?; return r[1..].find(q).map(|e| plain(&r[1..1 + e])); } from = i + name.len(); } None }
/// the parts of a toast this app uses; `home`: the folder of the app's own data
pub fn payload(xml: &str, home: &std::path::Path) -> Back {
    // a '>' inside an attribute is written &gt; by every serializer Windows accepts
    let tags: Vec<&str> = xml.split('<').skip(1).filter_map(|t| t.split('>').next()).collect(); let is = |t: &str, n: &str| t.strip_prefix(n).map_or(false, |r| r.is_empty() || r.starts_with(|c: char| c.is_whitespace() || c == '/')); let mut b = Back::default();
    if let Some(t) = tags.iter().find(|t| is(t, "toast")) { b.launch = attr(t, "launch").unwrap_or_default(); b.url = attr(t, "activationType").as_deref() == Some("protocol"); }
    let field = tags.iter().find(|t| is(t, "input") && attr(t, "type").as_deref() == Some("text")).and_then(|t| Some((attr(t, "id")?, attr(t, "placeHolderContent").unwrap_or_default())));
    if let Some((id, hint)) = field { let acts: Vec<&&str> = tags.iter().filter(|t| is(t, "action") && !matches!(attr(t, "activationType").as_deref(), Some("protocol" | "system"))).collect(); if let Some(a) = acts.iter().find(|t| attr(t, "hint-inputId").as_deref() == Some(&id)).or(if acts.len() == 1 { acts.first() } else { None }) { b.reply = Some((id, attr(a, "arguments").unwrap_or_default(), hint)); } }
    b.face = tags.iter().find(|t| is(t, "image") && attr(t, "placement").as_deref() == Some("appLogoOverride")).and_then(|t| attr(t, "src")).and_then(|s| { if let Some(r) = s.strip_prefix("ms-appdata:///") { let (d, f) = r.split_once('/')?; let d = match d.to_lowercase().as_str() { "local" => "LocalState", "temp" => "TempState", "roaming" => "RoamingState", _ => return None }; if f.contains("..") { return None; } Some(home.join(d).join(f)) } else { let f = s.strip_prefix("file:///").unwrap_or(&s); let f = f.replace("%20", " "); (f.get(1..2) == Some(":")).then(|| PathBuf::from(f)) } });
    b
}
#[link(name = "winsqlite3", kind = "raw-dylib")]
extern "system" { fn sqlite3_open_v2(f: *const u8, db: *mut isize, flags: i32, vfs: *const u8) -> i32; fn sqlite3_prepare_v2(db: isize, q: *const u8, n: i32, st: *mut isize, t: *mut isize) -> i32; fn sqlite3_bind_text16(st: isize, i: i32, t: *const u16, n: i32, d: isize) -> i32; fn sqlite3_step(st: isize) -> i32; fn sqlite3_column_blob(st: isize, i: i32) -> *const u8; fn sqlite3_column_bytes(st: isize, i: i32) -> i32; fn sqlite3_finalize(st: isize) -> i32; fn sqlite3_close(db: isize) -> i32; fn sqlite3_busy_timeout(db: isize, ms: i32) -> i32; }
/// Windows keeps the full notification in its own database; the listener gives only the text. Only this very one: another of the same app belongs to another chat
fn stored(aumid: &str, id: u32) -> Option<String> { unsafe {
    let f = format!("{}\\Microsoft\\Windows\\Notifications\\wpndatabase.db\0", std::env::var("LOCALAPPDATA").ok()?); let (mut db, mut st, mut out) = (0, 0, None); let who = wide(aumid);
    let q = format!("select n.Payload from Notification n join NotificationHandler h on h.RecordId = n.HandlerId where h.PrimaryId = ?1 collate nocase and n.Type = 'toast' and n.Id = {id} limit 1\0");
    if sqlite3_open_v2(f.as_ptr(), &mut db, 1, std::ptr::null()) == 0 { sqlite3_busy_timeout(db, 300); if sqlite3_prepare_v2(db, q.as_ptr(), -1, &mut st, std::ptr::null_mut()) == 0 { sqlite3_bind_text16(st, 1, who.as_ptr(), -1, -1); if sqlite3_step(st) == 100 { let (p, n) = (sqlite3_column_blob(st, 0), sqlite3_column_bytes(st, 0)); if !p.is_null() && n > 0 { out = Some(String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned()); } } sqlite3_finalize(st); } }
    sqlite3_close(db); out
} }
fn listener(aumid: &str, manifest: Option<PathBuf>) -> String {
    if let Some(s) = manifest.and_then(|p| std::fs::read_to_string(p).ok()) { return s.find("ToastActivatorCLSID").and_then(|i| attr(&format!(" {}", &s[i..]), "ToastActivatorCLSID")).unwrap_or_default(); }
    unsafe { use windows::Win32::System::Registry::*; for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] { let mut b = [0u16; 64]; let mut n = 128u32; if RegGetValueW(root, &HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{aumid}")), w!("CustomActivator"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() { return String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]); } } } String::new()
}
pub fn back(aumid: &str, id: u32, folder: Option<PathBuf>) -> Back {
    let fam = aumid.split('!').next().unwrap_or(""); let home = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Packages").join(fam); let mut b = stored(aumid, id).map(|x| payload(&x, &home)).unwrap_or_default(); b.aumid = aumid.into(); b.clsid = listener(aumid, folder.map(|f| f.join("AppxManifest.xml"))).trim_matches(['{', '}']).to_string();
    // without a listener there is nobody to give the words to
    if b.clsid.is_empty() { b.reply = None; } b
}
fn activate(b: &Back, args: &str, input: Option<(&str, &str)>) -> Result<()> { unsafe {
    let id = CLSIDFromString(&HSTRING::from(format!("{{{}}}", b.clsid)))?; let _ = AllowSetForegroundWindow(u32::MAX); let c: INotificationActivationCallback = CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER)?;
    let (who, args) = (HSTRING::from(&b.aumid), HSTRING::from(args)); let (k, v) = input.map_or((HSTRING::new(), HSTRING::new()), |i| (HSTRING::from(i.0), HSTRING::from(i.1))); let d = [NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }];
    c.Activate(&who, &args, if input.is_some() { &d } else { &[] })
} }
/// opens the app at what the notification is about
pub fn open_from(b: Back) { small_thread("open app", move || {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } if b.url && !b.launch.is_empty() { return open(&b.launch); }
    if !b.clsid.is_empty() { match activate(&b, &b.launch, None) { Ok(()) => return, Err(e) => log(&format!("notification: the app did not take the click: {e}")) } } if !b.aumid.is_empty() { open(&format!("shell:AppsFolder\\{}", b.aumid)); }
}); }
pub fn reply(b: Back, text: String) { small_thread("reply", move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let ok = b.reply.as_ref().map_or(false, |r| activate(&b, &r.1, Some((&r.0, &text))).map_err(|e| log(&format!("notification: the app did not take the reply: {e}"))).is_ok()); send(Ev::Sent(ok)); }); }

// ---- numbers of this PC, once a second and only while somebody looks ----
static GEN: AtomicU32 = AtomicU32::new(0);
pub fn stats_end() { GEN.fetch_add(1, Relaxed); }
#[derive(Clone, Copy, Default, Debug)]
pub struct Numbers { pub cpu: f32, pub gpu: f32, pub ram: (f64, f64), pub disk: (f64, f64), pub net: (f64, f64) }
/// the thread ends with `stats_end`
pub fn stats() {
    let g = GEN.fetch_add(1, Relaxed) + 1;
    small_thread("stats", move || unsafe {
        use windows::Win32::{NetworkManagement::IpHelper::*, Storage::FileSystem::GetDiskFreeSpaceExW, System::{Performance::*, SystemInformation::*, Threading::GetSystemTimes}};
        let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; let cpu = || { let (mut i, mut k, mut u) = Default::default(); let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)); (t(i), t(k) + t(u)) };
        let net = || { let mut p: *mut MIB_IF_TABLE2 = std::ptr::null_mut(); let mut s = (0u64, 0u64); if GetIfTable2(&mut p).is_ok() && !p.is_null() { let n = (*p).NumEntries as usize; for r in std::slice::from_raw_parts((*p).Table.as_ptr(), n) { if r.InterfaceAndOperStatusFlags._bitfield & 3 == 1 { s.0 += r.InOctets; s.1 += r.OutOctets; } } FreeMibTable(p as _); } s };
        let (mut q, mut c) = (0isize, 0isize); let gpu = PdhOpenQueryW(None, 0, &mut q) == 0 && PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) == 0; if gpu { PdhCollectQueryData(q); }
        let (mut a, mut n, mut at) = (cpu(), net(), std::time::Instant::now());
        loop {
            std::thread::sleep(std::time::Duration::from_millis(if at.elapsed().as_secs() > 5 { 1000 } else { 700 })); if GEN.load(Relaxed) != g { break; } let (b, m) = (cpu(), net()); let dt = at.elapsed().as_secs_f64().max(0.1); at = std::time::Instant::now(); let mut o = Numbers::default();
            let (i, all) = (b.0.saturating_sub(a.0) as f32, b.1.saturating_sub(a.1) as f32); if all > 0.0 { o.cpu = (100.0 * (1.0 - i / all)).clamp(0.0, 100.0); } o.net = (m.0.saturating_sub(n.0) as f64 / dt, m.1.saturating_sub(n.1) as f64 / dt); a = b; n = m;
            let mut s = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; if GlobalMemoryStatusEx(&mut s).is_ok() { o.ram = ((s.ullTotalPhys - s.ullAvailPhys) as f64, s.ullTotalPhys as f64); }
            let (mut free, mut total) = (0, 0); if GetDiskFreeSpaceExW(&HSTRING::from(std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\"), None, Some(&mut total), Some(&mut free)).is_ok() { o.disk = ((total - free) as f64, total as f64); }
            if gpu && PdhCollectQueryData(q) == 0 { let (mut len, mut k) = (0, 0); PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut len, &mut k, None); if len > 0 { let mut v = vec![0u64; len as usize / 8 + 1]; if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut len, &mut k, Some(v.as_mut_ptr() as _)) == 0 { let all: f64 = std::slice::from_raw_parts(v.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, k as usize).iter().filter(|x| x.FmtValue.CStatus == 0).map(|x| x.FmtValue.Anonymous.doubleValue).sum(); o.gpu = all.clamp(0.0, 100.0) as f32; } } }
            send(Ev::Stats(o));
        }
        if q != 0 { PdhCloseQuery(q); }
    });
}

// ---- translation: Google's free web service. Nothing is sent before you ask ----
pub fn read_answer(j: &serde_json::Value) -> Option<(String, String)> { let s: String = j[0].as_array()?.iter().filter_map(|p| p[0].as_str()).collect(); (!s.is_empty()).then(|| (s, j[2].as_str().unwrap_or("").to_string())) }
fn ask(text: &str, to: &str) -> Option<(String, String)> {
    let r = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).build().post(&format!("https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={to}&dt=t")).send_form(&[("q", text)]).map_err(|e| log(&format!("translate: {}", match e { ureq::Error::Status(c, _) => format!("status {c}"), _ => "no connection".into() }))).ok()?;
    use std::io::Read; let mut s = String::new(); r.into_reader().take(2 << 20).read_to_string(&mut s).ok()?; read_answer(&serde_json::from_str(&s).ok()?)
}
/// `n`: which question this is, an older answer is not shown. A text that is in the wanted language already goes the other way
pub fn translate(text: String, to: String, n: u32) { small_thread("translate", move || {
    let same = |a: &str, b: &str| a.split('-').next() == b.split('-').next(); let mut t = to.clone(); let mut a = ask(&text, &to); if let Some((_, src)) = &a { if same(src, &to) && (!src.starts_with("zh") || src == &to) { t = if same(&to, "en") { "zh-CN".into() } else { "en".into() }; a = ask(&text, &t); } } send(Ev::Translated(n, a.map(|(s, src)| (s, src, t))));
}); }

// ---- text in a picture, read by Windows on this PC ----
/// Windows puts a space between Chinese letters
pub fn close_up(s: &str) -> String { let c: Vec<char> = s.chars().collect(); let han = |c: char| (0x2E80..0xA000).contains(&(c as u32)) || (0xFF00..0xFFF0).contains(&(c as u32)); (0..c.len()).filter(|&i| !(c[i] == ' ' && i > 0 && i + 1 < c.len() && han(c[i - 1]) && han(c[i + 1]))).map(|i| c[i]).collect() }
pub fn read_text(bmp: Vec<u8>) -> Result<String> {
    use windows::{Globalization::Language, Graphics::Imaging::BitmapDecoder, Media::Ocr::OcrEngine, Storage::Streams::{DataWriter, InMemoryRandomAccessStream}};
    let s = InMemoryRandomAccessStream::new()?; let w = DataWriter::CreateDataWriter(&s)?; w.WriteBytes(&bmp)?; w.StoreAsync()?.get()?; w.DetachStream()?; s.Seek(0)?; let b = BitmapDecoder::CreateAsync(&s)?.get()?.GetSoftwareBitmapAsync()?.get()?;
    // the Chinese reader knows Latin letters too, the others know no Chinese
    let e = OcrEngine::AvailableRecognizerLanguages()?.into_iter().find(|l| l.LanguageTag().map_or(false, |t| t.to_string().starts_with("zh"))).and_then(|l: Language| OcrEngine::TryCreateFromLanguage(&l).ok()).map_or_else(OcrEngine::TryCreateFromUserProfileLanguages, Ok)?;
    Ok(e.RecognizeAsync(&b)?.get()?.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| close_up(&t.to_string())).collect::<Vec<_>>().join("\n"))
}
/// `n`: which picture this is, an older answer is not shown
pub fn ocr(dib: std::sync::Arc<Vec<u8>>, n: u32) { small_thread("text in a picture", move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let t = crate::clip::bmp(&dib).map(read_text); send(Ev::Read(n, match t { Some(Ok(s)) => s, Some(Err(e)) => { log(&format!("text in a picture: {e}")); String::new() } None => String::new() })); }); }

// ---- keys and mouse locked while you wipe ----
static KEYS: AtomicU64 = AtomicU64::new(0); static MOUSE: AtomicU64 = AtomicU64::new(0); static BLACK: AtomicU64 = AtomicU64::new(0);
/// the hooks look at the clock themselves, so nothing stays locked if this app hangs
pub fn keys_locked() -> bool { let e = KEYS.load(Relaxed); e != 0 && unsafe { GetTickCount64() } < e }
/// the black window belongs to this thread and goes by the same clock, so it goes in time too, whatever the rest of the app does. Comes back when all of it is there; false: a part did not work
pub fn wipe(keys: bool, mouse: bool, black: bool, secs: u32) -> bool {
    let end = unsafe { GetTickCount64() } + secs.min(60) as u64 * 1000; for (s, on) in [(&KEYS, keys), (&MOUSE, mouse), (&BLACK, black)] { s.store(if on { end } else { 0 }, Relaxed); }
    unsafe extern "system" fn still(n: i32, w: WPARAM, l: LPARAM) -> LRESULT { if n >= 0 && GetTickCount64() < MOUSE.load(Relaxed) { return LRESULT(1); } CallNextHookEx(None, n, w, l) }
    // until the time is up, or `wipe_end`. The mouse has a thread to itself: Windows passes over a hook that is busy, with a window for example
    unsafe fn stay(s: &AtomicU64) { SetTimer(None, 0, 50, None); let mut m = MSG::default(); while GetTickCount64() < s.load(Relaxed) && GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); } }
    let (up, ready) = std::sync::mpsc::channel(); let tell = up.clone(); if mouse { small_thread("wipe", move || unsafe { let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(still), windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default(), 0) else { let _ = tell.send(false); return log("wipe: the mouse could not be locked") }; let _ = tell.send(true); stay(&MOUSE); let _ = UnhookWindowsHookEx(h); }); }
    if black { small_thread("black", move || unsafe {
        let w = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP | WS_VISIBLE | WINDOW_STYLE(4), GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN), None, None, None, None); let _ = up.send(w.is_ok());
        let Ok(w) = w else { return log("wipe: no black screen") }; stay(&BLACK); let _ = DestroyWindow(w);
    }); }
    (0..mouse as usize + black as usize).all(|_| ready.recv_timeout(std::time::Duration::from_secs(1)).unwrap_or(false))
}
pub fn wipe_end() { for s in [&KEYS, &MOUSE, &BLACK] { s.store(0, Relaxed); } }

// ---- keys pressed for you ----
fn combo(vk: u8, more: KEYBD_EVENT_FLAGS) { unsafe { for k in [VK_MENU, VK_SHIFT, VK_T, VK_LWIN] { if GetAsyncKeyState(k.0 as i32) < 0 { keybd_event(0xE8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0); keybd_event(k.0 as u8, 0, KEYEVENTF_KEYUP, 0); } } let held = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0; if !held { keybd_event(VK_CONTROL.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); } keybd_event(vk, 0, more, 0); keybd_event(vk, 0, more | KEYEVENTF_KEYUP, 0); if !held { keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, 0); } } }
/// Ctrl + Insert: in a terminal Ctrl + C would stop the program that runs there
pub fn copy_key() { combo(VK_INSERT.0 as u8, KEYEVENTF_EXTENDEDKEY) }
/// does this copy come from there? `owner`: the program that has the clipboard, 0 = Windows does not say. The window of a Store app belongs to a frame, not to the app
pub fn copied_from(s: &Spot, owner: u32) -> bool { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(HWND(s.win as _), &mut b) } as usize; owner != std::process::id() && (owner == 0 || owner == s.pid || String::from_utf16_lossy(&b[..n]) == "ApplicationFrameWindow") }
/// a place in another program: its window, its title, and the field with the keyboard, as far as Windows knows it. A chat or a tab is mostly in the title.
/// shortcut: another field of the same page looks the same from here
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Spot { pub win: isize, pub pid: u32, title: String, focus: isize }
/// without what counts unread messages or marks unsaved text: "(3) Chat", "*Notes"
fn plain_title(s: &str) -> &str { let s = s.trim_start_matches(['*', '•', '●', ' ']); s.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'+')).map_or(s, |(_, r)| r).trim() }
pub fn spot(h: HWND) -> Spot { unsafe { let mut b = [0u16; 512]; let n = GetWindowTextW(h, &mut b) as usize; let mut g = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() }; let _ = GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g); Spot { win: h.0 as isize, pid: crate::needs::pid(h), title: plain_title(&String::from_utf16_lossy(&b[..n])).into(), focus: g.hwndFocus.0 as isize } } }
/// is it still the same place? `front`: it has the keyboard again, so its field can be compared too
fn same_spot(a: &Spot, b: &Spot, front: bool) -> bool { a.pid != 0 && (a.win, a.pid, &a.title) == (b.win, b.pid, &b.title) && (!front || a.focus == 0 || b.focus == 0 || a.focus == b.focus) }
/// back to the window the text came from, then Ctrl + V. If it is another place now, the text only stays on the clipboard and the island says so
/// `copy`: the number of our copy, so nothing else is pasted
pub fn paste_into(s: Spot, copy: u32) { small_thread("paste", move || unsafe { let h = HWND(s.win as _); let no = |why: &str| { log(&format!("translate: not replaced, {why}")); send(Ev::NotPasted(crate::clip::number() == copy)); }; if !same_spot(&s, &spot(h), false) { return no("the window is closed or shows something else"); } let _ = SetForegroundWindow(h); std::thread::sleep(std::time::Duration::from_millis(160)); if GetForegroundWindow() == h && same_spot(&s, &spot(h), true) && crate::clip::number() == copy { combo(b'V', KEYBD_EVENT_FLAGS(0)); } else { no("the window or its field did not come back, or something else was copied"); } }); }

// ---- files ----
pub fn text_of(b: &[u8]) -> String { let s = if b.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)).into_owned() }; s.replace("\r\n", "\n").chars().take(60_000).collect() }
pub fn script() { small_thread("script", || unsafe {
    use windows::Win32::UI::Controls::Dialogs::*; let mut f = [0u16; 1024]; let kinds: Vec<u16> = "Text\0*.txt;*.md\0\0".encode_utf16().collect(); let mut o = OPENFILENAMEW { lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32, lpstrFilter: PCWSTR(kinds.as_ptr()), lpstrFile: PWSTR(f.as_mut_ptr()), nMaxFile: 1024, Flags: OFN_FILEMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR, ..Default::default() };
    if GetOpenFileNameW(&mut o).as_bool() { let p = String::from_utf16_lossy(&f[..f.iter().position(|c| *c == 0).unwrap_or(0)]); match std::fs::read(&p) { Ok(b) => send(Ev::Script(text_of(&b))), Err(e) => log(&format!("script: {e}")) } }
}); }
/// the picture of a program, a shortcut or a folder, as Explorer shows it
pub fn icon(f: String) { small_thread("icon", move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } if let Some(b) = icon_of(&f) { send(Ev::Icon(f, b)); } }); }
/// the same at once, as an HBITMAP
pub fn icon_of(f: &str) -> Option<isize> { unsafe { use windows::Win32::UI::Shell::*; SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(f), None).and_then(|i| i.GetImage(SIZE { cx: 128, cy: 128 }, SIIGBF_ICONONLY)).ok().map(|b| b.0 as isize) } }
/// what the shelf shows of a file: its preview, or its icon, and "1.4 MB · 2400×1600"
pub fn file(f: PathBuf) { small_thread("file", move || { let (mut b, mut s) = file_of(&f); // a file that just came may still be held by the one who brought it
    if b == 0 { std::thread::sleep(std::time::Duration::from_millis(1500)); (b, s) = file_of(&f); } send(Ev::File(f, b, s)); }); }
pub fn file_of(f: &std::path::Path) -> (isize, String) { unsafe {
    use windows::Win32::UI::Shell::{*, PropertiesSystem::*}; let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let name = HSTRING::from(f); let b = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&name, None).and_then(|i| i.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_RESIZETOFIT)).map_or(0, |b| b.0 as isize);
    // System.Image.Dimensions; Windows writes marks for the writing direction around the numbers
    let key = PROPERTYKEY { fmtid: GUID::from_u128(0x6444048f_4c8b_11d1_8b70_080036b11a03), pid: 13 }; let size = SHCreateItemFromParsingName::<_, _, IShellItem2>(&name, None).and_then(|i| i.GetString(&key)).ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s.replace('x', "×").chars().filter(|c| c.is_ascii_digit() || *c == '×').collect::<String>().trim().to_string() }).filter(|s| !s.is_empty());
    let s = match std::fs::metadata(f) { Ok(m) if m.is_dir() => crate::lang::tr("Folder").to_string(), Ok(m) => { let b = crate::remove::size(m.len()); size.map_or(b.clone(), |d| format!("{b} · {d}")) } Err(_) => crate::lang::tr("Not found").into() }; (b, s)
} }
/// the picture Explorer shows for a file, as an HBITMAP
pub fn thumb(f: PathBuf) { small_thread("thumb", move || unsafe { use windows::Win32::UI::Shell::*; let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); if let Ok(b) = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(f.as_path()), None).and_then(|i| i.GetImage(SIZE { cx: 128, cy: 128 }, SIIGBF_RESIZETOFIT)) { send(Ev::Thumb(b.0 as isize)); } }); }

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = r#"<toast launch="open&amp;chat=1" activationType="background"><visual><binding template="ToastGeneric"><text>A</text><image placement="appLogoOverride" hint-crop="circle" src="ms-appdata:///temp/p/a%20b.png"/></binding></visual><actions><input id="reply" type="text" placeHolderContent="Type a message"/><action content="Send" hint-inputId="reply" activationType="background" arguments="send&amp;1"/><action content="Mark" activationType="background" arguments="read"/></actions></toast>"#;
    #[test] fn finds_the_reply_field_of_a_notification() {
        let b = payload(T, std::path::Path::new("C:/d")); assert_eq!(b.launch, "open&chat=1"); assert!(!b.url); assert_eq!(b.reply, Some(("reply".into(), "send&1".into(), "Type a message".into()))); assert_eq!(b.face, Some(PathBuf::from("C:/d").join("TempState").join("p/a%20b.png")));
        // two buttons and none of them says it belongs to the field: rather no reply than the wrong button
        assert_eq!(payload(&T.replace("hint-inputId", "x"), std::path::Path::new("")).reply, None); assert_eq!(payload("<toast><visual/></toast>", std::path::Path::new("")), Back::default()); assert_eq!(payload(&T.replace("ms-appdata:///temp/p/", "ms-appdata:///temp/../../"), std::path::Path::new("")).face, None);
    }
    #[test] fn joins_the_parts_of_an_answer() { let j = serde_json::from_str(r#"[[["Good ","好",null],["morning","早",null]],null,"zh-CN"]"#).unwrap(); assert_eq!(read_answer(&j), Some(("Good morning".into(), "zh-CN".into()))); assert_eq!(read_answer(&serde_json::Value::Null), None); }
    #[test] fn chinese_letters_stand_together() { assert_eq!(close_up("你 好 world 早 上"), "你好 world 早上"); }
    #[test] fn reads_both_kinds_of_text_files() { assert_eq!(text_of(b"\xEF\xBB\xBFa\r\nb"), "a\nb"); assert_eq!(text_of(&[0xFF, 0xFE, 0x60, 0x4F]), "你"); }
    #[test] #[ignore] fn real_translation() { println!("{:?}", ask("Good morning", "ms")); println!("{:?}", ask("Good morning", "zh-CN")); }
    #[test] #[ignore] fn real_numbers() { let r = channel(); stats(); for _ in 0..3 { if let Ok(Ev::Stats(n)) = r.recv() { println!("{n:?}"); } } stats_end(); }
    #[test] fn another_place_gets_nothing() { unsafe {
        let at = Spot { pid: 7, ..Default::default() }; assert!(copied_from(&at, 7) && copied_from(&at, 0) && !copied_from(&at, 8) && !copied_from(&Spot { pid: std::process::id(), ..at }, std::process::id()), "only what the asked program copied");
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!("(2) Chat with Sam"), WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap(); let s = spot(h); assert_eq!((s.pid, s.title.as_str()), (std::process::id(), "Chat with Sam")); assert!(same_spot(&s, &spot(h), true));
        let _ = SetWindowTextW(h, w!("(3) Chat with Sam")); assert!(same_spot(&s, &spot(h), true), "one more message"); let _ = SetWindowTextW(h, w!("Chat with Kim")); assert!(!same_spot(&s, &spot(h), false), "another chat"); let _ = SetWindowTextW(h, w!("Chat with Sam")); assert!(!same_spot(&s, &Spot { pid: s.pid + 1, ..s.clone() }, false));
        let f = |n| Spot { focus: n, ..s.clone() }; assert!(!same_spot(&f(5), &f(6), true) && same_spot(&f(5), &f(6), false) && same_spot(&f(5), &f(0), true)); DestroyWindow(h).unwrap(); assert!(!same_spot(&s, &spot(h), false) && !same_spot(&Spot::default(), &Spot::default(), false));
        assert_eq!(["*Notes", "(12) Mail", "(draft) Mail", "● a.rs", "(9+) X"].map(plain_title), ["Notes", "Mail", "(draft) Mail", "a.rs", "X"]);
    } }
    #[test] #[ignore] fn real_picture() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } println!("{:?}", read_text(std::fs::read(std::env::var("FAKELOCK_PIC").unwrap()).unwrap())); }
    /// the number the listener gives is the one in the database, and it is the same message; prints counts only
    #[test] #[ignore] fn real_ids() { use windows::UI::Notifications::{Management::*, *}; unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let l = UserNotificationListener::Current().unwrap(); let (mut all, mut found, mut same) = (0, 0, 0);
        for n in l.GetNotificationsAsync(NotificationKinds::Toast).unwrap().get().unwrap() { let Ok(id) = n.AppInfo().and_then(|a| a.AppUserModelId()) else { continue }; all += 1; let t = n.Notification().and_then(|n| n.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements()).ok().and_then(|e| e.into_iter().next()).and_then(|x| x.Text().ok()).map(|s| s.to_string()).unwrap_or_default(); if let Some(x) = stored(&id.to_string(), n.Id().unwrap()) { found += 1; if plain(&x).contains(&t) { same += 1; } } } println!("listed {all} found {found} same text {same}"); }
}
