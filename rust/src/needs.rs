//! What waits for a click: a login code to copy, a meeting to join, a reminder that is due, a program that hangs. One pill, and a
//! small page where a click needs one. The pill never says anything private; the text of a reminder shows only after a click.
use crate::{clip::What, events::*, gfx::*, lang::{self, tr}, model::*, util::*, views::*};
use std::time::Duration;
use windows::{core::*, Win32::Foundation::*, Win32::UI::WindowsAndMessaging::*};
/// what the pill is about, the most urgent first
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need { Code, Meet, Remind, Hung }
/// `at`: seconds since 1970, UTC
#[derive(Clone, PartialEq, Debug)]
pub struct Reminder { pub at: i64, pub text: String }
#[derive(Clone, PartialEq, Debug)]
pub struct Hung { pub hwnd: isize, pub pid: u32, pub name: String }
/// a meeting shows from this long before its start to this long after it, in seconds
pub const MEET: i64 = 120;
/// how long a login code can be copied, in seconds
pub const CODE: f64 = 30.0;
const AMBER: C = C::rgb(0xFF9F0A);
const BLUE: C = C::rgb(0x0A84FF);

// ---- links ----
/// one plain web address and nothing else
pub fn link(s: &str) -> Option<&str> { let s = s.trim(); let l = s.get(..8)?.to_ascii_lowercase(); ((l.starts_with("https://") || l.starts_with("http://")) && s.len() < 2000 && !s.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')).then_some(s) }
/// the first link to a video call in an event. An invitation can come from anybody, so only the known services count
pub fn meeting(text: &str) -> Option<String> {
    text.match_indices("https://").find_map(|(i, _)| {
        let u = text[i..].split(|c: char| c.is_whitespace() || c.is_control() || "\\\"<>),".contains(c)).next()?.replace("&amp;", "&"); let rest = &u[8..]; let (host, path) = rest.split_once('/')?; let host = host.to_ascii_lowercase();
        let ok = match host.as_str() { "meet.google.com" | "teams.live.com" => !path.is_empty(), "teams.microsoft.com" => path.starts_with("l/meetup-join/") || path.starts_with("meet/"), h => (h == "zoom.us" || h.ends_with(".zoom.us")) && ["j/", "my/", "s/", "w/"].iter().any(|k| path.starts_with(k)) };
        (ok && !host.contains(['@', ':'])).then_some(u)
    })
}

// ---- login codes ----
/// the code in a message such as "Your code is 123 456". Without a word that says so, a number is only a number
pub fn code(text: &str) -> Option<String> {
    let low = text.to_lowercase(); let mut plain = low.clone(); for k in ["zip code", "qr code", "area code", "promo code", "discount code", "coupon code", "error code", "source code", "postal code"] { plain = plain.replace(k, ""); }
    let word = |k: &str| plain.split(|c: char| !c.is_alphanumeric()).any(|w| w == k);
    if !(["code", "codes", "otp", "tac", "passcode", "pin"].iter().any(|k| word(k)) || ["verification", "one-time", "one time password", "验证码", "驗證碼", "校验码", "動態碼", "kod pengesahan"].iter().any(|k| plain.contains(k))) { return None; }
    let c: Vec<char> = text.chars().collect(); let mut best: Option<(usize, String)> = None; let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() { i += 1; continue; }
        let run = |a: usize| (a..c.len()).take_while(|k| c[*k].is_ascii_digit()).count(); let (from, mut n) = (i, run(i)); let mut s: String = c[i..i + n].iter().collect();
        // 123 456 and 123-456 are one code
        if n == 3 && c.get(i + 3).map_or(false, |x| *x == ' ' || *x == '-') && run(i + 4) == 3 { s.extend(&c[i + 4..i + 7]); n = 7; } i += n;
        // part of a longer thing: a price, a phone number, a time, a date, a word
        let (a, b) = (from.checked_sub(1).map(|k| c[k]), c.get(i).copied()); let (a2, b2) = (from.checked_sub(2).map(|k| c[k]), c.get(i + 1).copied()); let num = |x: Option<char>| x.map_or(false, |x| x.is_ascii_digit()); let joins = |x: Option<char>| x.map_or(false, |x| ".,:/- ".contains(x));
        let google = a == Some('-') && a2.map_or(false, |x| x == 'G') && s.len() == 6;
        if !google && (a.map_or(false, |x| x.is_ascii_alphanumeric() || "$€£¥+#*_".contains(x)) || a == Some('-') || a == Some(' ') && a2.map_or(false, |x| "$€£¥".contains(x)) || joins(a) && num(a2)) || b.map_or(false, |x| x.is_ascii_alphanumeric() || "%€£$_".contains(x)) || joins(b) && num(b2) { continue; }
        // RM 1200, USD 5000, at 1430, on 24122026
        let before: String = c[..from].iter().collect::<String>().trim_end().chars().rev().take(3).collect::<String>().chars().rev().collect::<String>().to_lowercase(); if before.ends_with("rm") || [" at", " on"].contains(&before.as_str()) || ["usd", "eur", "myr", "sgd"].contains(&before.as_str()) { continue; }
        let rank = match s.len() { 6 => 0, 4 if s.starts_with("19") || s.starts_with("20") => 3, 4 | 5 | 7 | 8 => 1, _ => continue }; if best.as_ref().map_or(true, |b| rank < b.0) { best = Some((rank, s)); }
    }
    best.map(|b| b.1)
}

// ---- reminders ----
/// "call mom 6pm": what to say and when, in local seconds. None = there is no time in it, or it is over
pub fn remind(text: &str, now: i64) -> Option<(String, i64)> {
    let text = crate::lang::times(text, now.div_euclid(86400))?; let w: Vec<&str> = text.split_whitespace().collect(); let l: Vec<String> = w.iter().map(|s| s.trim_end_matches([',', '.', '!']).to_lowercase()).collect(); let mut used = vec![false; w.len()]; let today = now.div_euclid(86400);
    let g = |i: usize| l.get(i).map_or("", |s| s.as_str());
    let unit = |s: &str| Some(match s { "m" | "min" | "mins" | "minute" | "minutes" => 60, "h" | "hr" | "hrs" | "hour" | "hours" => 3600, "d" | "day" | "days" => 86400, _ => return None });
    let split = |s: &str| { let n = s.bytes().take_while(u8::is_ascii_digit).count(); (s[..n].parse::<i64>().ok(), s[n..].to_string()) };
    let (mut at, mut day, mut tod) = (None, None, None); let mut i = 0;
    while i < w.len() {
        // in 20 min, in 2h, in an hour
        if g(i) == "in" && at.is_none() && tod.is_none() {
            let (n, rest) = if matches!(g(i + 1), "a" | "an") { (Some(1), String::new()) } else { split(g(i + 1)) }; let (u, len) = if rest.is_empty() { (unit(g(i + 2)), 3) } else { (unit(&rest), 2) };
            if let (Some(n), Some(u)) = (n.filter(|n| (1..=10_000).contains(n)), u) { at = Some(now + n * u); used[i..i + len].fill(true); i += len; continue; }
        }
        let lead = matches!(g(i), "at" | "@" | "by"); let k = i + lead as usize;
        if tod.is_none() && at.is_none() { if let Some((t, n)) = clock(g(k), g(k + 1), lead) { tod = Some(t); used[i..k + n].fill(true); i = k + n; continue; } }
        if day.is_none() {
            let on = matches!(g(i), "on" | "next"); let k = i + on as usize; const D: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
            let d = match g(k) { "today" | "tonight" => Some(0), "tomorrow" | "tmr" => Some(1), s => D.iter().position(|d| *d == s || on && s.len() == 3 && d.starts_with(s)).map(|p| { let n = (p as i64 - (today + 3)).rem_euclid(7); if n == 0 { 7 } else { n } }) };
            if let Some(d) = d { day = Some(d); used[i..=k].fill(true); i = k + 1; continue; }
        }
        i += 1;
    }
    // no other time in it: "tea 20 min", "in half an hour", and the evening for "tonight"
    if at.is_none() && day.is_none() && tod.is_none() { for i in 0..w.len() {
        let half = g(i) == "half" && matches!(g(i + 1), "an" | "a") && g(i + 2) == "hour"; let (n, rest) = split(g(i)); let (u, len) = if half { (Some(1800), 3) } else if rest.is_empty() { (unit(g(i + 1)), 2) } else { (unit(&rest), 1) };
        if let (Some(n), Some(u)) = (if half { Some(1) } else { n }.filter(|n| (1..=10_000).contains(n)), u.filter(|u| *u < 86400)) { at = Some(now + n * u); used[i..i + len].fill(true); if i > 0 && g(i - 1) == "in" { used[i - 1] = true; } break; }
    } }
    if tod.is_none() && day == Some(0) && l.iter().any(|s| s == "tonight") { tod = Some((20 * 3600, false)); }
    let at = match (at, day, tod) {
        (Some(t), ..) => t, (_, None, None) => return None, (_, Some(d), None) => (today + d) * 86400 + 9 * 3600,
        // 6 without am or pm: the next one that comes; on another day the usual one, 1 to 7 is the afternoon
        (_, d, Some((t, half))) => { let base = (today + d.unwrap_or(0)) * 86400 + t; let late = half && t < 43200; if late && d.unwrap_or(0) > 0 { if t < 8 * 3600 { base + 43200 } else { base } } else if base > now { base } else if late && base + 43200 > now { base + 43200 } else if d.is_none() { base + 86400 } else { return None } }
    };
    if at <= now { return None; }
    let s = w.iter().zip(&used).filter(|x| !x.1).map(|x| *x.0).collect::<Vec<_>>().join(" "); Some((if s.is_empty() { tr("Reminder").into() } else { s }, at))
}
/// a time of day in seconds, whether am or pm is missing, and how many words it took
fn clock(a: &str, b: &str, lead: bool) -> Option<((i64, bool), usize)> {
    if a == "noon" { return Some(((43200, false), 1)); }
    let n = a.bytes().take_while(|c| c.is_ascii_digit() || *c == b':').count(); let (t, tail) = a.split_at(n); let (h, m, colon) = match t.split_once(':') { Some((h, m)) if m.len() == 2 => (h, m, true), Some(_) => return None, None => (t, "0", false) }; if h.is_empty() || h.len() > 2 { return None; } let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?); if m > 59 { return None; }
    let (half, words) = match (tail, b) { ("am" | "pm", _) => (tail, 1), ("", "am" | "pm") => (b, 2), ("", _) => ("", 1), _ => return None };
    if !half.is_empty() { if !(1..=12).contains(&h) { return None; } return Some((((h % 12 + if half == "pm" { 12 } else { 0 }) * 3600 + m * 60, false), words)); }
    // a bare number is a time only after "at"
    if !(colon || lead) || h > 23 { return None; } Some(((h * 3600 + m * 60, (1..12).contains(&h) && !t.starts_with('0')), words))
}
/// "18:00", "Tomorrow 09:00", "Fri 26, 09:00"
pub fn when(at: i64, now: i64) -> String {
    let (d, t) = (at.div_euclid(86400), now.div_euclid(86400)); let hm = format!("{:02}:{:02}", at.rem_euclid(86400) / 3600, at.rem_euclid(3600) / 60);
    if d == t { hm } else if d == t + 1 { format!("{} {hm}", tr("Tomorrow")) } else { let (_, mo, day) = civil(d); if d > t && d < t + 7 { { let w = lang::day((d + 3).rem_euclid(7) as usize); if lang::zh() { format!("{w} {hm}") } else { format!("{w} {day}, {hm}") } } } else { format!("{}{} {hm}", lang::date2(mo, day), if lang::zh() { "" } else { "," }) } }
}

// ---- kept on the disk ----
/// pinned clips and reminders are private: only this Windows user can open the file
pub fn guard(b: &[u8], lock: bool) -> Option<Vec<u8>> { unsafe {
    use windows::Win32::Security::Cryptography::*; let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }; let mut o = CRYPT_INTEGER_BLOB::default();
    if lock { CryptProtectData(&i, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) }.ok()?;
    let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = LocalFree(HLOCAL(o.pbData as _)); Some(v)
} }
/// writes a private file. The old one stays until the new one is complete
pub fn seal(f: &std::path::Path, b: &[u8]) -> bool { let t = f.with_extension("tmp"); guard(b, true).map_or(false, |b| std::fs::write(&t, b).is_ok() && std::fs::rename(&t, f).is_ok()) }
pub fn unseal(f: &std::path::Path) -> Option<Vec<u8>> { guard(&std::fs::read(f).ok()?, false) }
/// a file, None if it is not there. A virus scanner can hold it for a moment, so it is tried more than once
pub fn fetch(f: &std::path::Path, tries: u32) -> std::io::Result<Option<Vec<u8>>> { let mut n = 1; loop { match std::fs::read(f) { Ok(b) => return Ok(Some(b)), Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None), Err(e) if n >= tries => return Err(e), _ => { n += 1; std::thread::sleep(std::time::Duration::from_millis(40)); } } } }
/// a private text. Err(true): this user cannot open it, Err(false): Windows does not hand it out now
pub fn private(f: &std::path::Path, tries: u32) -> std::result::Result<Option<String>, bool> { match fetch(f, tries) { Ok(None) => Ok(None), Ok(Some(b)) => guard(&b, false).and_then(|b| String::from_utf8(b).ok()).map(Some).ok_or(true), Err(_) => Err(false) } }
/// "notes.dat.bad", "notes.dat.bad2" and so on
fn beside(f: &std::path::Path, end: &'static str) -> impl Iterator<Item = std::path::PathBuf> { let f = f.to_string_lossy().to_string(); (1..100).map(move |i| format!("{f}.{end}{}", if i > 1 { i.to_string() } else { String::new() }).into()) }
/// puts a file that cannot be used beside its place. An older one there is not written over
pub fn aside(f: &std::path::Path, why: &str) -> bool { let ok = beside(f, "bad").find(|b| !b.exists()).map_or(false, |b| std::fs::rename(f, b).is_ok()); log(&format!("{} could not be read ({why}); {}", f.file_name().unwrap_or_default().to_string_lossy(), if ok { "it is now .bad" } else { "it stays as it is" })); ok }
/// the private text in `f`, whether it has to be saved, and whether `f` must not be written now. `plain`: what an older version left readable. It is newer,
/// so it wins, but not when it is blank, and what it replaces stays beside it, still encrypted
pub fn unpack(f: &std::path::Path, plain: Option<&str>) -> (String, bool, bool) {
    let blank = |s: &str| s.trim().is_empty(); let mut lost = false; let (mut s, shut) = match private(f, 5) { Ok(s) => { lost = s.is_none(); (s.unwrap_or_default(), false) } Err(true) => { lost = aside(f, "not encrypted for this user"); (String::new(), !lost) } Err(false) => { log(&format!("{} cannot be read now, it is tried again", f.file_name().unwrap_or_default().to_string_lossy())); (String::new(), true) } };
    // one that was put aside can be opened again: after the old Windows password is back, for example. A file that is there and empty was emptied by you
    if lost { if let Some((b, t)) = beside(f, "bad").take_while(|b| b.exists()).find_map(|b| private(&b, 1).ok()?.filter(|t| !blank(t)).map(|t| (b, t))) { if std::fs::rename(&b, f).is_ok() { log("a private file that was .bad can be read again"); s = t; } } }
    let Some(p) = plain else { return (s, false, shut) }; if blank(p) { return (s, !shut, shut); }
    if !shut && !blank(&s) && s != p { if let Some(o) = beside(f, "old").find(|o| !o.exists()) { let _ = std::fs::copy(f, o); } } (p.into(), !shut, shut)
}
/// what you write while `f` cannot be read is kept here, encrypted too
pub fn meanwhile(f: &std::path::Path) -> std::path::PathBuf { format!("{}.new", f.display()).into() }
/// the text of the file and what was written in the meantime, but nothing twice
pub fn join(s: &str, new: &str) -> String { let (s, new) = (s.trim_end(), new.trim_end()); if s.trim().is_empty() || new.contains(s) { new.into() } else if new.trim().is_empty() || s.contains(new) { s.into() } else { format!("{s}\n\n{new}") } }
pub fn save(m: &Model) {
    let pins: Vec<&str> = m.clips.iter().filter(|c| c.pin).filter_map(|c| match &c.what { What::Text(s) => Some(s.as_str()), _ => None }).collect(); let rem: Vec<_> = m.reminders.iter().map(|r| serde_json::json!({ "at": r.at, "text": r.text })).collect();
    let (f, tmp) = (data_dir().join("kept.dat"), data_dir().join("kept.tmp")); let ok = guard(serde_json::json!({ "pins": pins, "reminders": rem }).to_string().as_bytes(), true).map_or(false, |b| std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, &f).is_ok()); if !ok { log("pins and reminders could not be saved"); }
}
pub fn load(m: &mut Model) {
    let f = data_dir().join("kept.dat"); let Ok(b) = std::fs::read(&f) else { return };
    let Some(j) = guard(&b, false).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { log("pins and reminders could not be read; the file is now kept.bad"); let _ = std::fs::rename(&f, data_dir().join("kept.bad")); return };
    for p in j["pins"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).take(crate::clip::PINS) { m.clips.push(crate::clip::Clip { pin: true, ..What::Text(p.into()).into() }); }
    m.reminders = j["reminders"].as_array().into_iter().flatten().filter_map(|r| Some(Reminder { at: r["at"].as_i64()?, text: r["text"].as_str()?.into() })).collect(); m.reminders.sort_by_key(|r| r.at);
}

// ---- programs that hang ----
/// the name a program gives itself, else its file name
pub(crate) fn program(path: &str) -> String { unsafe {
    use windows::Win32::Storage::FileSystem::*; let p = HSTRING::from(path); let stem = path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string(); let n = GetFileVersionInfoSizeW(&p, None); if n == 0 { return stem; } let mut b = vec![0u8; n as usize]; if GetFileVersionInfoW(&p, 0, n, b.as_mut_ptr() as _).is_err() { return stem; }
    let (mut o, mut len) = (std::ptr::null_mut(), 0u32); if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut o, &mut len).as_bool() || len < 4 { return stem; } let t = *(o as *const [u16; 2]);
    if !VerQueryValueW(b.as_ptr() as _, &HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1])), &mut o, &mut len).as_bool() || len == 0 { return stem; }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(o as *const u16, len as usize)); let s = s.trim_matches(['\0', ' ']); if s.is_empty() { stem } else { s.to_string() }
} }
pub fn pid(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p }
/// a window you can see that does not answer. Windows puts a pale copy ("Ghost") over it, which belongs to Windows itself; the shell and
/// the frame of Store apps hold much more than one window, so they are left alone
fn hangs() -> Option<HWND> { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { if IsHungAppWindow(h).as_bool() { (*(l.0 as *mut Vec<HWND>)).push(h); } TRUE } let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    v.into_iter().find(|h| {
        let mut c = [0u16; 64]; let n = GetClassNameW(*h, &mut c); let c = String::from_utf16_lossy(&c[..n as usize]); let exe = crate::sys::exe_of(*h).to_lowercase();
        IsWindowVisible(*h).as_bool() && GetWindowTextLengthW(*h) > 0 && !matches!(c.as_str(), "Ghost" | "Windows.UI.Core.CoreWindow") && pid(*h) != std::process::id() && !exe.is_empty() && !matches!(exe.as_str(), "explorer.exe" | "applicationframehost.exe" | "dwm.exe" | "shellexperiencehost.exe" | "searchhost.exe" | "startmenuexperiencehost.exe") && !crate::sys::is_desktop(&exe)
    })
} }
/// looks every 3 s; twice in a row counts, a short hiccup does not
pub fn watch() {
    small_thread("hung", || { let mut told: Option<isize> = None; let mut last: Option<isize> = None; loop {
        std::thread::sleep(Duration::from_secs(3)); if crate::sys::LOCKED.load(std::sync::atomic::Ordering::Relaxed) { continue; }
        let h = hangs(); let now = h.map(|h| h.0 as isize); if now == last && now != told { told = now; send(Ev::Hung(h.map(|h| Hung { hwnd: h.0 as isize, pid: pid(h), name: program(&crate::sys::path_of(h)) }))); } last = now;
    } });
}
/// closes it, if it is still the same program and still hangs
pub fn end(x: &Hung) -> bool { unsafe {
    use windows::Win32::System::Threading::*; let h = HWND(x.hwnd as _); if !IsHungAppWindow(h).as_bool() || pid(h) != x.pid { return false; }
    let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, x.pid) else { return false }; let ok = TerminateProcess(p, 1).is_ok(); let _ = CloseHandle(p); ok
} }
/// seconds since the last key or mouse move
pub fn idle() -> f64 { unsafe { use windows::Win32::UI::Input::KeyboardAndMouse::*; let mut i = LASTINPUTINFO { cbSize: 8, dwTime: 0 }; if !GetLastInputInfo(&mut i).as_bool() { return 0.0; } windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) as f64 / 1000.0 } }

// ---- what the island shows ----
/// a code for the camera of a phone: how many squares wide, and which are black
pub fn qr(s: &str) -> Option<(usize, Vec<bool>)> { use qrcodegen::*; let q = QrCode::encode_text(s, QrCodeEcc::Low).ok()?; let n = q.size(); (n <= 57).then(|| (n as usize, (0..n * n).map(|i| q.get_module(i % n, i / n)).collect())) }
pub(crate) fn short(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end()) } }
impl Model {
    pub fn local(&self) -> i64 { let c = self.clock; self.today() * 86400 + (c.h * 3600 + c.mi * 60 + c.s) as i64 }
    /// local time minus UTC in seconds; the two clocks are read a moment apart, so it is rounded
    pub fn off(&self) -> i64 { (self.local() - self.unix + 450).div_euclid(900) * 900 }
    pub fn due(&self) -> Option<&Reminder> { self.reminders.first().filter(|r| self.rem_on && r.at <= self.unix) }
    pub fn need(&self) -> Option<Need> { if self.code.is_some() { Some(Need::Code) } else if self.meet.is_some() { Some(Need::Meet) } else if self.due().is_some() { Some(Need::Remind) } else { self.hung.as_ref().map(|_| Need::Hung) } }
    /// icon, words, colour
    fn need_row(&self) -> (u32, String, C) { match self.need() {
        Some(Need::Code) => (0xE8D7, tr("Copy code").into(), BLUE), Some(Need::Remind) => (0xEA8F, tr("Reminder").into(), AMBER), Some(Need::Hung) => (0xE7BA, self.hung.as_ref().map_or(String::new(), |h| short(&h.name, 14)), AMBER),
        _ => { let left = self.meet.as_ref().map_or(0, |e| e.0 - self.local()); (0xE714, if left > 0 { format!("{}{}", (left + 59) / 60, if lang::zh() { "分钟" } else { " min" }) } else { tr("Join").into() }, GREEN) }
    } }
    pub fn need_size(&self) -> (f32, f32, f32) { let s = self.need_row().1; (trail(&s, 0.42, 1.0, 0.0).max(4.4), 1.0, 0.5) }
    /// a long reminder takes a second line
    pub fn due_size(&self) -> (f32, f32, f32) { (9.45, if self.due().map_or(false, |d| long(&d.text)) { 3.95 } else { 3.4 }, 1.05) }
    /// the page to write a reminder: a line, what it means, and what already waits
    pub fn remind_size(&self) -> (f32, f32, f32) { (10.6, if self.reminders.is_empty() { 4.0 } else { 2.7 + REM } + 0.86 * self.reminders.len().min(ROWS) as f32, 1.2) }
}
const ROWS: usize = 4;
/// the three signs of the timer page stand above the line where you write
const REM: f32 = 1.35;
/// "20:00" in seconds of the day; without a choice, or with nonsense, eight in the evening
pub fn duo_time(s: Option<&str>) -> i64 { s.and_then(|s| { let (h, m) = s.split_once(':')?; let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?); ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 3600 + m * 60) }).unwrap_or(20 * 3600) }
fn hms(s: i64) -> String { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
/// the same without seconds, for the lock screen: it only draws again once a minute
pub fn hm(s: i64) -> String { let (h, m) = (s / 3600, s / 60 % 60); if lang::zh() { if h > 0 { format!("{h}时{m}分") } else { format!("{m} 分钟") } } else if h > 0 { format!("{h}h {m}m") } else { format!("{m} min") } }
fn long(s: &str) -> bool { s.chars().map(|c| if c as u32 > 0x2E80 { 0.42 } else { 0.22 }).sum::<f32>() > 7.0 }
impl Ui<'_, '_> {
    pub(crate) fn need(&self, q: R) { if self.m.need().is_none() { return; } let (ic, s, c) = self.m.need_row(); self.p.icon(ic, q.x + q.h / 2.0, q.cy(), 0.46 * self.u, c); self.label(&s, q.x + q.w - self.end(q), q.cy(), 0.42, WHITE); }
    /// Pip looks over the lower edge at the left end, on the right how long the day still is
    pub(crate) fn duo(&self, q: R) { let (u, p) = (self.u, self.p); let Some(s) = self.m.duo() else { return }; p.layer(q, q.h / 2.0, 1.0, || crate::pip::show(p, self.m, q.x + 0.95 * u, q.y + q.h - 0.36 * u, 1.02 * u, crate::pip::Mood::of(self.m), 0.0)); self.label(&hms(s), q.x + q.w - self.end(q), q.cy(), 0.42, crate::pip::INK); }
    pub(crate) fn duo_page(&mut self, q: R) { let Some(s) = self.m.duo() else { return }; let t = hms(s); self.heading(q, crate::pip::PIP, crate::pip::BODY, "Duolingo", &if lang::zh() { format!("今天还剩 {t}") } else { format!("{t} left today") }); self.choices(q, &[(Act::DuoOpen, tr("Open"), crate::pip::INK), (Act::DuoDone, tr("Done today"), WHITE)]); }
    /// the choices as buttons of one size, the usual one at the right end and in colour
    pub(crate) fn choices(&mut self, q: R, v: &[(Act, &str, C)]) {
        let u = self.u; let (e, g, h) = (EDGE * u, 0.24 * u, u); let n = v.len() as f32; let w = (q.w - 2.0 * e - g * (n - 1.0)) / n;
        for (i, (a, s, c)) in v.iter().rev().enumerate() { self.cap(r(q.x + e + i as f32 * (w + g), q.y + q.h - e - h, w, h), *a, 0, s, if *c == WHITE { (WHITE.a(0.18), GREYS.1) } else { tinted(*c) }); }
    }
    pub(crate) fn heading(&self, q: R, ic: u32, c: C, a: &str, b: &str) { let u = self.u; let x = q.x + (EDGE + 1.26) * u; let w = q.x + q.w - (EDGE + 0.1) * u - x; let (cx, cy) = (q.x + (EDGE + 0.47) * u, q.y + (EDGE + 0.47) * u); if ic == crate::pip::PIP { crate::pip::show(self.p, self.m, cx, cy + 0.05 * u, 1.12 * u, crate::pip::Mood::of(self.m), self.m.now); } else { self.p.dot(cx, cy, 0.47 * u, c); self.p.icon(ic, cx, cy, if ic == crate::signs::EYE { 0.6 } else { 0.52 } * u, C(0.05, 0.05, 0.07, 1.0)); } self.t(a, x, cy - 0.25 * u, w, 0.42, 600, Al::L, WHITE); self.t(b, x, cy + 0.27 * u, w, 0.42, 500, Al::L, C(0.72, 0.72, 0.74, 1.0)); }
    pub(crate) fn due_page(&mut self, q: R) { let m = self.m; let Some(d) = m.due() else { return }; let off = m.off(); let s = when(d.at + off, m.local());
        if long(&d.text) { let u = self.u; let x = q.x + (EDGE + 1.26) * u; let w = q.x + q.w - (EDGE + 0.1) * u - x; self.heading(q, 0xEA8F, AMBER, "", ""); self.p.para(&d.text, r(x, q.y + (EDGE - 0.06) * u, w, 1.1 * u), Fam::Text, 0.42 * u, 600, Al::L, WHITE); self.t(&s, x, q.y + (EDGE + 1.3) * u, w, 0.42, 500, Al::L, C(0.72, 0.72, 0.74, 1.0)); } else { self.heading(q, 0xEA8F, AMBER, &d.text, &s); }
        self.choices(q, &[(Act::Done, tr("Done"), BLUE), (Act::Later, tr("Snooze"), WHITE)]); }
    pub(crate) fn hung_page(&mut self, q: R) {
        let m = self.m; let Some(h) = &m.hung else { return }; let n = short(&h.name, 20);
        if m.hung_sure { self.heading(q, 0xE7BA, RED, &if lang::zh() { format!("关闭“{n}”？") } else { format!("Close {n}?") }, tr("Unsaved work will be lost")); self.choices(q, &[(Act::Wait, tr("Cancel"), WHITE), (Act::End, tr("Close App"), RED)]); }
        else { self.heading(q, 0xE7BA, AMBER, &n, tr("Not responding")); self.choices(q, &[(Act::Wait, tr("Wait"), WHITE), (Act::End, tr("Close…"), RED)]); }
    }
    pub(crate) fn remind_page(&mut self, q: R) {
        let u = self.u; let e = EDGE * u; let cy = q.y + e + 0.5 * TALL * u; self.focus_set(q.x + e, cy, q.w - 2.0 * e); self.comes(q, |ui| ui.remind_below(q, cy)); }
    fn remind_below(&mut self, q: R, cy: f32) {
        let (u, m, p) = (self.u, self.m, self.p); let e = EDGE * u; self.t(tr("Reminder"), q.x + e, cy, q.w - 2.0 * e, TEXT, 600, Al::R, AMBER); let q = r(q.x, q.y + REM * u, q.w, q.h - REM * u); let k = r(q.x + e, q.y + e, q.w - 2.0 * e, 0.86 * u); let off = m.off(); p.rr(k, k.h / 2.0, WHITE.a(0.12)); p.icon(0xEA8F, k.x + 0.45 * u, k.cy(), 0.42 * u, AMBER);
        let f = r(k.x + 0.9 * u, k.y, k.w - 1.3 * u, k.h); if m.typed.is_empty() { self.t(tr("Call mom 6pm"), f.x + 0.08 * u, k.cy(), f.w, 0.42, 500, Al::L, GREY); }
        // a long line shows its end, where you write
        let w = p.g.text_w(&m.typed, Fam::Text, 0.42 * u, 500); let x = f.x - (w + 0.1 * u - f.w).max(0.0); p.clip(f, || { self.t(&m.typed, x, k.cy(), w + 4.0, 0.42, 500, Al::L, WHITE); p.rr(r(x + w + 0.03 * u, k.cy() - 0.25 * u, 0.05 * u, 0.5 * u), 0.02 * u, AMBER); });
        let got = remind(&m.typed, m.local()); let (s, c) = match &got { Some(g) => (format!("{}  ·  {}", when(g.1, m.local()), tr("Enter to save")), AMBER), None if m.typed.trim().is_empty() => (tr("6pm, in 20 min, tomorrow 9am").into(), WHITE.a(0.8)), None => (tr("Add a time: 6pm, in 20 min").into(), WHITE.a(0.8)) }; let y = k.y + k.h + 0.36 * u; self.t(&s, k.x + 0.3 * u, y, k.w - 0.6 * u, 0.42, 500, Al::L, c);
        for (i, d) in m.reminders.iter().take(ROWS).enumerate() {
            let y = q.y + (2.52 + 0.86 * i as f32) * u; let s = when(d.at + off, m.local()); let x1 = k.x + k.w - 0.98 * u; let ws = self.w(&s, 0.42); self.t(&d.text, k.x + 0.3 * u, y, x1 - ws - 0.3 * u - k.x - 0.3 * u, 0.42, 500, Al::L, WHITE); self.t(&s, x1 - ws - 2.0, y, ws + 4.0, 0.42, 600, Al::L, GREY); self.button(k.x + k.w - 0.4 * u, y, 0.38 * u, Act::Forget(i), 0xE711, WHITE.a(0.14), WHITE);
        }
    }
    /// black on white with a wide edge and whole pixels: what a camera reads best
    pub(crate) fn qr_page(&mut self, q: R) {
        let (u, p) = (self.u, self.p); let k = q.inset(EDGE * u); p.rr(k, 0.6 * u, WHITE); let Some((n, v)) = &self.m.qr else { return }; let s = (k.w / (*n as f32 + 8.0)).floor().max(1.0); let (x, y) = ((k.cx() - s * *n as f32 / 2.0).round(), (k.cy() - s * *n as f32 / 2.0).round());
        for (i, _) in v.iter().enumerate().filter(|b| *b.1) { p.rr(r(x + (i % n) as f32 * s, y + (i / n) as f32 * s, s, s), 0.0, C(0.0, 0.0, 0.0, 1.0)); } self.hit(q, Act::Close);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_real_meetings() {
        let m = |s: &str| meeting(s); assert_eq!(m("DESCRIPTION:Join\\nhttps://us02web.zoom.us/j/123?pwd=a&amp;b=c\\nbye").as_deref(), Some("https://us02web.zoom.us/j/123?pwd=a&b=c")); assert_eq!(m("X-GOOGLE-CONFERENCE:https://meet.google.com/abc-defg-hij").as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(m("see https://example.com then <https://teams.microsoft.com/l/meetup-join/19%3a/0?context=%7b%7d>").as_deref(), Some("https://teams.microsoft.com/l/meetup-join/19%3a/0?context=%7b%7d"));
        for s in ["https://evilzoom.us/j/1", "https://meet.google.com@evil.com/x", "https://meet.google.com.evil.com/x", "http://zoom.us/j/1", "https://zoom.us/download", "https://meet.google.com/", "https://zoom.us:80@evil.com/j/1", "https://", ""] { assert_eq!(m(s), None, "{s}"); }
    }
    #[test] fn plain_links() { assert_eq!(link(" https://a.com/x \n"), Some("https://a.com/x")); for s in ["see https://a.com", "file:///c:/x", "https://a.com b", "拼音拼音拼音", "x", ""] { assert_eq!(link(s), None); } }
    #[test] fn times_and_dates_are_no_codes() { for s in ["Meeting code review at 1430", "PIN changed on 24122026"] { assert_eq!(code(s), None, "{s}"); } }
    #[test] fn finds_codes() {
        for (s, c) in [("Your code is 123456", "123456"), ("G-654321 is your Google verification code.", "654321"), ("Bank\nOTP: 9876. Do not share it.", "9876"), ("Login code 123 456", "123456"), ("【微信】验证码 445566，5分钟内有效", "445566"), ("RM0.00 Your TAC is 112233 for RM 1200", "112233"), ("Code 482913 is valid until 2026", "482913"), ("Use 12345678 as your one-time password", "12345678")] { assert_eq!(code(s).as_deref(), Some(c), "{s}"); }
        for s in ["Meet at 1830", "Your order 123456 has shipped", "Promo code: save $1000", "Zip code 90210", "Verification call: +60 12-345 6789", "code review at 10:30", "Your code is on its way", "PIN changed on 24/12/2026", ""] { assert_eq!(code(s), None, "{s}"); }
    }
    #[test] fn reads_reminders() {
        // Thursday 24 December 2026, 15:00
        let d = days(2026, 12, 24); let now = d * 86400 + 15 * 3600; let t = |day: i64, h: i64, m: i64| (d + day) * 86400 + h * 3600 + m * 60;
        for (s, text, at) in [("call mom 6pm", "call mom", t(0, 18, 0)), ("Call mom at 6", "Call mom", t(0, 18, 0)), ("in 20 min tea", "tea", t(0, 15, 20)), ("tea in 2h", "tea", t(0, 17, 0)), ("stretch in an hour", "stretch", t(0, 16, 0)), ("gym 9am", "gym", t(1, 9, 0)), ("gym tomorrow 6:30 pm", "gym", t(1, 18, 30)), ("exam on fri at 14:15", "exam", t(1, 14, 15)), ("lab monday", "lab", t(4, 9, 0)), ("buy 2 eggs 18:00", "buy 2 eggs", t(0, 18, 0)), ("run tomorrow at 5", "run", t(1, 17, 0)), ("7pm", "Reminder", t(0, 19, 0)), ("eat in canteen at noon", "eat in canteen", t(1, 12, 0)), ("提醒 8pm", "提醒", t(0, 20, 0)), ("bus 08:05", "bus", t(1, 8, 5)), ("tea 20 min", "tea", t(0, 15, 20)), ("tea 20m", "tea", t(0, 15, 20)), ("in half an hour tea", "tea", t(0, 15, 30)), ("run 20 min at 6pm", "run 20 min", t(0, 18, 0)), ("call mom tonight", "call mom", t(0, 20, 0)), ("film tonight at 9", "film", t(0, 21, 0))] { assert_eq!(remind(s, now), Some((text.into(), at)), "{s}"); }
        for s in ["call mom", "buy 2 eggs", "", "today 9am", "in", "at", "in 99999999999999999999 min", "at 25", "room 12:7", "13pm"] { assert_eq!(remind(s, now), None, "{s}"); }
        assert_eq!([when(t(0, 18, 0), now), when(t(1, 9, 5), now), when(t(2, 9, 0), now), when(t(20, 9, 0), now)], ["18:00", "Tomorrow 09:05", "Sat 26, 09:00", "13 Jan, 09:00"]);
    }
    #[test] fn private_texts_are_never_lost() {
        use std::os::windows::fs::OpenOptionsExt; let d = std::env::temp_dir().join(format!("playisland-private-test-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("notes.dat"); let old = d.join("notes.dat.old"); let s = |t: &str| t.to_string();
        assert_eq!(unpack(&f, None), (s(""), false, false)); assert_eq!(unpack(&f, Some("old")), (s("old"), true, false)); assert!(seal(&f, b"mine"));
        // an empty readable file does not win, one with words does, and the encrypted text stays beside it
        for p in ["", " \r\n"] { assert_eq!(unpack(&f, Some(p)), (s("mine"), true, false)); } assert!(!old.exists()); assert_eq!(unpack(&f, Some("newer")), (s("newer"), true, false)); assert_eq!(private(&old, 1), Ok(Some(s("mine")))); assert!(seal(&f, b"second")); unpack(&f, Some("newer")); assert_eq!((private(&old, 1), private(&d.join("notes.dat.old2"), 1)), (Ok(Some(s("mine"))), Ok(Some(s("second")))), "no kept text is written over"); assert!(seal(&f, b"mine"));
        // held by another program: nothing is renamed, and it can be read later
        let hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap(); assert_eq!(private(&f, 1), Err(false)); assert_eq!(unpack(&f, None), (s(""), false, true)); assert!(f.exists() && !d.join("notes.dat.bad").exists()); drop(hold); assert_eq!(unpack(&f, None).0, "mine");
        // cannot be opened: put aside, twice without loss, and back once it can be opened again and nothing newer is there
        let good = std::fs::read(&f).unwrap(); for (t, n) in [("one", "notes.dat.bad"), ("two", "notes.dat.bad2")] { std::fs::write(&f, t).unwrap(); assert_eq!(unpack(&f, None), (s(""), false, false)); assert_eq!(std::fs::read(d.join(n)).unwrap(), t.as_bytes()); }
        std::fs::write(d.join("notes.dat.bad"), &good).unwrap(); assert!(seal(&f, b"new")); assert_eq!(unpack(&f, None).0, "new"); assert!(d.join("notes.dat.bad").exists()); assert!(seal(&f, b"")); assert_eq!(unpack(&f, None).0, "", "you emptied it"); assert_eq!(unpack(&f, Some("")).0, ""); std::fs::remove_file(&f).unwrap(); assert_eq!(unpack(&f, None).0, "mine"); assert!(f.exists() && !d.join("notes.dat.bad").exists()); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn kept_file_is_locked() { let s = b"call mom"; let g = guard(s, true).unwrap(); assert!(!g.windows(8).any(|w| w == s)); assert_eq!(guard(&g, false).unwrap(), s); assert!(guard(b"broken", false).is_none()); }
    #[test] fn the_most_urgent_first() {
        let mut m = Model { unix: 100, ..Default::default() }; assert_eq!(m.need(), None); m.hung = Some(Hung { hwnd: 0, pid: 0, name: "Word".into() }); assert_eq!(m.need(), Some(Need::Hung)); m.reminders = vec![Reminder { at: 101, text: "x".into() }]; assert_eq!(m.need(), Some(Need::Hung)); m.unix = 101; assert_eq!(m.need(), Some(Need::Remind));
        m.meet = Some((0, String::new())); assert_eq!(m.need(), Some(Need::Meet)); m.code = Some(("1".into(), 0.0)); assert_eq!(m.need(), Some(Need::Code));
    }
    /// a real window that hangs, outside the screen, in a second copy of this test program: cargo test finds_a_hung_window -- --ignored
    #[test] #[ignore] fn finds_a_hung_window() {
        if let Some(k) = std::env::var_os("FAKELOCK_HANG_TEST") { unsafe { if k == "show" { CreateWindowExW(WS_EX_TOPMOST, w!("STATIC"), w!("Hang test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 600, 600, 300, 150, None, None, None, None).unwrap(); } else { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!("Hang test"), WS_POPUP | WS_VISIBLE, -4000, 0, 50, 50, None, None, None, None).unwrap(); } } std::thread::sleep(Duration::from_secs(30)); return; }
        let mut c = std::process::Command::new(std::env::current_exe().unwrap()); let mut p = c.args(["finds_a_hung_window", "--ignored"]).env("FAKELOCK_HANG_TEST", "1").stdout(std::process::Stdio::null()).spawn().unwrap(); let mut got = None; for _ in 0..40 { std::thread::sleep(Duration::from_millis(500)); got = hangs().filter(|h| pid(*h) == p.id()); if got.is_some() { break; } }
        let Some(h) = got else { let _ = p.kill(); panic!("not found") }; let x = Hung { hwnd: h.0 as isize, pid: p.id(), name: program(&crate::sys::path_of(h)) }; assert!(x.name.starts_with("fakelock"), "{}", x.name); assert_eq!(program("C:\\Windows\\System32\\notepad.exe"), "Notepad");
        assert!(!end(&Hung { pid: x.pid + 1, ..x.clone() }), "another program"); assert!(end(&x)); assert_eq!(p.wait().unwrap().code(), Some(1));
    }
    #[test] fn qr_has_its_corners() { let (n, v) = qr("https://example.com").unwrap(); assert_eq!(v.len(), n * n); assert!(v[0] && v[6] && !v[7] && v[n - 1]); assert!(qr(&"x".repeat(1000)).is_none()); }
}
