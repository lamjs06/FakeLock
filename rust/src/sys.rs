//! Windows events: keys, volume, toasts, camera/microphone use, Bluetooth, downloads, Quick Share, network.
use crate::{events::*, gfx::*, model::*, util::*};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows::{core::*, Foundation::TypedEventHandler, Win32::Foundation::*, Win32::Media::Audio::Endpoints::*, Win32::Media::Audio::*, Win32::System::Com::*, Win32::System::Registry::*, Win32::System::Threading::*, Win32::UI::Accessibility::*, Win32::UI::Input::KeyboardAndMouse::*, Win32::UI::WindowsAndMessaging::*};
pub static LOCKED: AtomicBool = AtomicBool::new(false);
pub static REAL_LOCK: AtomicBool = AtomicBool::new(false);
/// Ctrl + Alt + M belongs to the reminders, unless they are off in Settings
pub static REMIND: AtomicBool = AtomicBool::new(true);
static HOOK: AtomicIsize = AtomicIsize::new(0);
fn note(n: Note) { let h = n.hold(); send(Ev::Note(n, h)); }
fn text(ic: u32, c: C, a: &str, b: &str, s: f64) { send(Ev::Note(Note::Text(ic, c, a.into(), b.into()), s)); }

// ---- keys ----
pub fn keys() {
    small_thread("keys", || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default(), 0) { Ok(h) => HOOK.store(h.0 as isize, Relaxed), Err(e) => log(&format!("key hook: {e}")) }
        // another program (WacOS) can put its own hook in front and eat the Win key, and Windows drops a hook without a word: go back to the front now and then
        SetTimer(None, 0, 15_000, None);
        let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER { let old = HOOK.load(Relaxed); if let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default(), 0) { HOOK.store(h.0 as isize, Relaxed); if old != 0 { let _ = UnhookWindowsHookEx(HHOOK(old as _)); } } }
            DispatchMessageW(&m);
        }
    });
}
/// Win as this hook saw it: when it last went down, 0 = up. Windows' own answer is wrong when another hook ate the key
static WIN: AtomicU32 = AtomicU32::new(0);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Pass, Eat, Lock, Record, Usage, Remind }
/// what happens to a key. A release always goes through: a swallowed one leaves the key held down for Windows, and then every letter is a Win shortcut
fn verdict(vk: VIRTUAL_KEY, down: bool, (win, ctrl, alt): (bool, bool, bool), locked: bool, real: bool) -> Do {
    if !down { return Do::Pass; }
    if locked {
        // keys that would open something behind the lock. Ctrl+Alt+Del always stays with Windows
        return if matches!(vk, VK_LWIN | VK_RWIN | VK_APPS) || (alt && matches!(vk, VK_TAB | VK_ESCAPE | VK_F4 | VK_SPACE)) || (ctrl && vk == VK_ESCAPE) || (win && !matches!(vk, VK_VOLUME_DOWN | VK_VOLUME_UP | VK_VOLUME_MUTE)) { Do::Eat } else { Do::Pass };
    }
    match vk { VK_L if win && !real => Do::Lock, VK_R if ctrl && alt => Do::Record, VK_U if ctrl && alt => Do::Usage, VK_M if ctrl && alt && REMIND.load(Relaxed) => Do::Remind, _ => Do::Pass }
}
/// Win goes up for Windows too, also when the finger is still on it: the first letter of the password must be a letter
pub fn release_win() { unsafe { WIN.store(0, Relaxed); for k in [VK_LWIN, VK_RWIN] { if GetAsyncKeyState(k.0 as i32) < 0 { keybd_event(0xE8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0); keybd_event(k.0 as u8, 0, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY, 0); } } } }
unsafe extern "system" fn key(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT); let vk = VIRTUAL_KEY(k.vkCode as u16); let down = w.0 as u32 == WM_KEYDOWN || w.0 as u32 == WM_SYSKEYDOWN; let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0; let locked = LOCKED.load(Relaxed);
        if matches!(vk, VK_LWIN | VK_RWIN) { WIN.store(if down && !locked { k.time.max(1) } else { 0 }, Relaxed); }
        let at = WIN.load(Relaxed); let win = held(VK_LWIN) || held(VK_RWIN) || (at != 0 && k.time.wrapping_sub(at) < 5000);
        let (ctrl, alt) = (held(VK_CONTROL), held(VK_MENU) || k.flags.0 & LLKHF_ALTDOWN.0 != 0);
        match verdict(vk, down, (win, ctrl, alt), locked, REAL_LOCK.load(Relaxed)) {
            Do::Pass => {} Do::Eat => return LRESULT(1),
            // a dummy key, so letting go of Win does not open the Start menu
            Do::Lock => { keybd_event(0xE8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0); send(Ev::Key(Key::Lock)); return LRESULT(1); }
            Do::Record => { send(Ev::Key(Key::Record)); return LRESULT(1); } Do::Usage => { send(Ev::Key(Key::Usage)); return LRESULT(1); } Do::Remind => { send(Ev::Key(Key::Remind)); return LRESULT(1); }
        }
        if down { match vk {
            VK_CAPITAL => note(Note::Caps(GetKeyState(VK_CAPITAL.0 as i32) & 1 == 0)), VK_NUMLOCK => note(Note::Num(GetKeyState(VK_NUMLOCK.0 as i32) & 1 == 0)),
            _ => {} } }
        else if (vk == VK_SPACE && (win || ctrl)) || matches!(vk, VK_LSHIFT | VK_RSHIFT | VK_SHIFT) { if let Some(t) = LANG.get() { let _ = t.send(()); } }
    }
    CallNextHookEx(HHOOK(HOOK.load(Relaxed) as _), n, w, l)
}
static LANG: std::sync::OnceLock<std::sync::mpsc::Sender<()>> = std::sync::OnceLock::new();
/// tile and name of an input language; `native` is false while a Chinese keyboard types English
fn input(id: u32, native: bool) -> Note {
    let n = |a: &str, b: &str| Note::Input(a.into(), b.into());
    match (id, id & 0x3ff) { (0x0404 | 0x0C04 | 0x1404, _) => n("注", "繁體中文 – 注音"), (_, 4) => if native { n("拼", "简体中文 – 拼音") } else { n("英", "拼音 – 英文") }, (_, 9) => n("A", "English – ABC"), (_, 0x11) => n("あ", "日本語"), (_, 0x12) => n("한", "한국어"),
        _ => { use windows::Win32::Globalization::*; let get = |k| { let mut b = [0u16; 128]; let l = unsafe { GetLocaleInfoW(id, k, Some(&mut b)) }; String::from_utf16_lossy(&b[..(l as usize).saturating_sub(1)]) };
            let (g, l) = (get(LOCALE_SISO639LANGNAME).to_uppercase(), get(LOCALE_SNATIVELANGUAGENAME)); let mut c = l.chars(); let l = c.next().map_or(format!("Input {id:04X}"), |f| f.to_uppercase().chain(c).collect()); n(if g.is_empty() { "?" } else { &g }, &l) } }
}
/// a switch inside one window; another window with another language is not a switch
pub fn language() {
    let (t, r) = std::sync::mpsc::channel(); let _ = LANG.set(t);
    small_thread("lang", move || unsafe {
        use windows::Win32::UI::Input::Ime::*; let mut last: Option<(isize, u32, bool)> = None;
        loop {
            // the keys give the quick answer; once a second finds a switch made with the mouse
            if r.recv_timeout(Duration::from_secs(1)).is_ok() { std::thread::sleep(Duration::from_millis(120)); while r.try_recv().is_ok() {} } if LOCKED.load(Relaxed) { last = None; continue; }
            let h = GetForegroundWindow(); if h.0.is_null() { continue; } let id = GetKeyboardLayout(GetWindowThreadProcessId(h, None)).0 as usize as u32 & 0xffff; if id == 0 { continue; } let mut native = true;
            if id & 0x3ff == 4 { let ime = ImmGetDefaultIMEWnd(h); let ask = |k: usize| { let mut o = 0usize; (SendMessageTimeoutW(ime, 0x283, WPARAM(k), LPARAM(0), SMTO_ABORTIFHUNG, 40, Some(&mut o)).0 != 0).then_some(o) }; match ask(5) { None => continue, Some(0) => native = false, _ => match ask(1) { None => continue, Some(m) => native = m & 1 != 0 } } }
            let now = (h.0 as isize, id, native); if let Some(l) = last { if l.0 == now.0 && l != now { note(input(id, native)); } } last = Some(now);
        }
    });
}

// ---- volume ----
#[implement(IAudioEndpointVolumeCallback)]
struct VolCb(bool);
impl IAudioEndpointVolumeCallback_Impl for VolCb_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let (m, v) = unsafe { ((*d).bMuted.as_bool(), (*d).fMasterVolume) };
        if self.0 { static LAST: AtomicU32 = AtomicU32::new(2); if LAST.swap(m as u32, Relaxed) != m as u32 { note(Note::Mic(m)); } } else { send(Ev::Mute(m, v)); }
        Ok(())
    }
}
#[implement(IMMNotificationClient)]
struct DevCb(std::sync::Mutex<std::sync::mpsc::Sender<()>>);
impl IMMNotificationClient_Impl for DevCb_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, r: ERole, _: &PCWSTR) -> Result<()> { if r == eConsole { let _ = self.0.lock().unwrap().send(()); } Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY) -> Result<()> { Ok(()) }
}
unsafe fn endpoint(e: &IMMDeviceEnumerator, f: EDataFlow) -> Result<IAudioEndpointVolume> { e.GetDefaultAudioEndpoint(f, eConsole)?.Activate(CLSCTX_ALL, None) }
pub fn volume() {
    small_thread("volume", || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let (t, r) = std::sync::mpsc::channel(); let dev: IMMNotificationClient = DevCb(std::sync::Mutex::new(t)).into(); let _ = e.RegisterEndpointNotificationCallback(&dev);
        loop {
            let mut keep = vec![]; for (f, mic) in [(eRender, false), (eCapture, true)] { if let Ok(v) = endpoint(&e, f) { let cb: IAudioEndpointVolumeCallback = VolCb(mic).into(); if v.RegisterControlChangeNotify(&cb).is_ok() { keep.push((v, cb)); } } }
            if r.recv().is_err() { return; } std::thread::sleep(Duration::from_millis(300)); while r.try_recv().is_ok() {}
            for (v, cb) in keep { let _ = v.UnregisterControlChangeNotify(&cb); }
        }
    });
}
pub fn get_volume() -> Option<(f32, bool)> { unsafe { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?; let v = endpoint(&e, eRender).ok()?; Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) } }
pub fn set_volume(x: f32) { unsafe { if let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) { if let Ok(v) = endpoint(&e, eRender) { let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null()); } } } }

// ---- camera and microphone in use (also tells when a call is active) ----
fn in_use(cap: &str) -> Vec<String> {
    let base = format!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{cap}"); let mut out = vec![];
    let boot = unsafe { let t = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime(); ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).saturating_sub(windows::Win32::System::SystemInformation::GetTickCount64() * 10_000) };
    for sub in [base.clone(), format!("{base}\\NonPackaged")] { unsafe {
        let mut k = HKEY::default(); if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(&sub), 0, KEY_READ, &mut k).is_err() { continue; }
        for i in 0.. {
            let mut n = [0u16; 512]; let mut l = 512; if RegEnumKeyExW(k, i, PWSTR(n.as_mut_ptr()), &mut l, None, PWSTR::null(), None, None).is_err() { break; }
            let name = String::from_utf16_lossy(&n[..l as usize]); let (mut v, mut z) = (1u64, 8u32);
            let on = RegGetValueW(k, &HSTRING::from(&name), w!("LastUsedTimeStop"), RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as _), Some(&mut z)).is_ok() && v == 0; if !on { continue; }
            // an app that crashed never gets an end; one that began before Windows started is over
            let (mut v, mut z) = (0u64, 8u32); let _ = RegGetValueW(k, &HSTRING::from(&name), w!("LastUsedTimeStart"), RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as _), Some(&mut z)); if v >= boot { out.push(name); }
        }
        let _ = RegCloseKey(k);
    } }
    out
}
pub fn call_app(users: &[String]) -> Option<String> { users.iter().find_map(|u| { let l = u.to_lowercase(); if l.contains("whatsapp") { Some("WhatsApp".into()) } else if l.contains("discord") { Some("Discord".into()) } else { None } }) }
pub fn privacy() {
    small_thread("privacy", || unsafe {
        let mut k = HKEY::default(); if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore"), 0, KEY_NOTIFY | KEY_READ, &mut k).is_err() { return; }
        let mut last = (false, false, false, false, None);
        loop {
            let (m, c) = (in_use("microphone"), in_use("webcam")); let films = || !in_use("graphicsCaptureProgrammatic").is_empty() || !in_use("graphicsCaptureWithoutBorder").is_empty();
            // a screenshot is over at once and gets no dot
            let screen = films() && (last.2 || { std::thread::sleep(Duration::from_millis(1200)); films() }); let now = (!c.is_empty(), !m.is_empty(), screen, !in_use("location").is_empty(), call_app(&m));
            if now != last { last = now.clone(); send(Ev::Privacy { cam: now.0, mic: now.1, screen: now.2, place: now.3, call: now.4 }); }
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, None, false).is_err() { return; } std::thread::sleep(Duration::from_millis(250));
        }
    });
}

// ---- toasts ----
/// is this toast a ringing call? returns the caller
pub fn ringing(app: &str, t: &[String]) -> Option<String> {
    let all = t.join(" ").to_lowercase(); let is = app.contains("WhatsApp") || app.contains("Discord");
    if !is || all.contains("missed") || !["incoming", "is calling", "voice call", "video call", "started a call"].iter().any(|k| all.contains(k)) { return None; }
    t.iter().find(|s| !s.to_lowercase().contains("call")).or(t.first()).cloned()
}
fn read_stream(l: &windows::Storage::Streams::RandomAccessStreamReference) -> Result<Vec<u8>> { let s = l.OpenReadAsync()?.get()?; let n = s.Size()? as u32; let r = windows::Storage::Streams::DataReader::CreateDataReader(&s)?; r.LoadAsync(n)?.get()?; let mut v = vec![0u8; n as usize]; r.ReadBytes(&mut v)?; Ok(v) }
/// the tick of the timer ruler. Six players, so fast ticks overlap instead of cutting each other off
pub fn tick() {
    use windows::Win32::Media::Audio::*; static T: std::sync::OnceLock<Option<std::sync::mpsc::SyncSender<()>>> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| { let b = std::fs::read(crate::util::data_dir().join("tick.wav")).ok().filter(|b| b.len() > 44)?; let (s, r) = std::sync::mpsc::sync_channel::<()>(1); small_thread("tick", move || unsafe {
        let mut pcm = b[44..].to_vec(); let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 44100, nAvgBytesPerSec: 88200, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        // shortcut: the format of our own tick.wav is fixed here, read the header if the file ever changes
        const Z: u32 = std::mem::size_of::<WAVEHDR>() as u32;
        while r.recv().is_ok() {
            let mut v: Vec<(HWAVEOUT, Box<WAVEHDR>)> = vec![]; for _ in 0..6 { let mut h = HWAVEOUT::default(); if waveOutOpen(Some(&mut h), WAVE_MAPPER, &f, 0, 0, MIDI_WAVE_OPEN_TYPE(0)) != 0 { continue; } let mut d = Box::new(WAVEHDR { lpData: PSTR(pcm.as_mut_ptr()), dwBufferLength: pcm.len() as u32, ..Default::default() }); waveOutPrepareHeader(h, &mut *d, Z); v.push((h, d)); }
            for i in 0.. { if v.is_empty() { break; } let n = v.len(); let (h, d) = &mut v[i % n]; waveOutWrite(*h, &mut **d, Z); std::thread::sleep(Duration::from_millis(28)); if r.recv_timeout(Duration::from_secs(5)).is_err() { break; } }
            for (h, d) in &mut v { waveOutReset(*h); waveOutUnprepareHeader(*h, &mut **d, Z); waveOutClose(*h); }
        }
    }); Some(s) }); if let Some(t) = t { let _ = t.try_send(()); }
}
/// the private interface behind the speaker list of Windows; only SetDefaultEndpoint is used, the ten before it hold its place
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown { fn a(&self) -> HRESULT; fn b(&self) -> HRESULT; fn c(&self) -> HRESULT; fn d(&self) -> HRESULT; fn e(&self) -> HRESULT; fn f(&self) -> HRESULT; fn g(&self) -> HRESULT; fn h(&self) -> HRESULT; fn i(&self) -> HRESULT; fn j(&self) -> HRESULT; fn set_default(&self, id: PCWSTR, role: i32) -> HRESULT; }
/// (name, id, in use) of every speaker that is connected
pub fn speakers() -> Vec<(String, String, bool)> { (|| -> Result<Vec<(String, String, bool)>> { unsafe {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let id = |d: &IMMDevice| -> Result<String> { let p = d.GetId()?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); Ok(s) };
    let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default(); let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?; let mut v = vec![];
    for i in 0..all.GetCount()? { let d = all.Item(i)?; let k = id(&d)?; let n = d.OpenPropertyStore(STGM_READ)?.GetValue(&windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName as *const _ as *const _)?.to_string(); let on = k == now; v.push((n, k, on)); } Ok(v)
} })().unwrap_or_default() }
pub fn use_speaker(id: &str) -> bool { unsafe { let r = CoCreateInstance::<_, IPolicyConfig>(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL).and_then(|p| { let id = HSTRING::from(id); for role in 0..3 { p.set_default(PCWSTR(id.as_ptr()), role).ok()?; } Ok(()) }); log(&format!("speaker changed: {}", r.is_ok())); r.is_ok() } }
/// the coloured icon from the Start menu, as an HBITMAP the receiver must delete; 0 = none
pub fn app_icon(id: &HSTRING) -> isize { unsafe {
    use windows::Win32::UI::Shell::*; SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None).and_then(|f| f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY)).map_or(0, |b| b.0 as isize)
} }
pub fn toasts() {
    small_thread("toasts", || {
        use windows::UI::Notifications::{Management::*, *}; unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let Ok(l) = UserNotificationListener::Current() else { return }; if l.GetAccessStatus().map_or(true, |s| s != UserNotificationListenerAccessStatus::Allowed) { log("notifications: Windows has not allowed access"); }
        let mut seen: Option<Vec<u32>> = None;
        let mut look = move || -> Result<()> {
            let v: Vec<UserNotification> = l.GetNotificationsAsync(NotificationKinds::Toast)?.get()?.into_iter().collect(); let ids: Vec<u32> = v.iter().filter_map(|n| n.Id().ok()).collect();
            if let Some(old) = &seen { for n in v.iter().filter(|n| n.Id().map_or(false, |i| !old.contains(&i))) {
                let Ok(app) = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()) else { continue }; let app = app.to_string();
                let t: Vec<String> = n.Notification().and_then(|n| n.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements()).map(|e| e.into_iter().filter_map(|x| x.Text().ok()).map(|s| s.to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
                if let Some(who) = ringing(&app, &t) { send(Ev::Ring(app, who)); continue; }
                let icon = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.GetLogo(windows::Foundation::Size { Width: 96.0, Height: 96.0 })).and_then(|l| read_stream(&l)).ok(); let pic = n.AppInfo().and_then(|a| a.AppUserModelId()).map_or(0, |id| app_icon(&id)); send(Ev::Toast(app, t.first().cloned().unwrap_or_default(), t.get(1..).unwrap_or_default().join("\n"), icon, pic));
            } }
            seen = Some(ids); Ok(())
        };
        let _ = look(); let wal = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Notifications\\wpndatabase.db-wal");
        on_write(&wal, || if let Err(e) = look() { log(&format!("notifications: {e}")); });
    });
}

// ---- Bluetooth ----
fn is_buds(n: &str) -> bool { ["Bud", "Pod", "Head", "Ear", "WH-", "WF-"].iter().any(|k| n.contains(k)) || crate::buds::kind(n).is_some() }
/// phones come and go all day, and Quick Share connects them too: no message for them
fn is_phone(id: &str) -> bool { use windows::Devices::Bluetooth::*; BluetoothDevice::FromIdAsync(&HSTRING::from(id)).and_then(|d| d.get()).and_then(|d| d.ClassOfDevice()).and_then(|c| c.MajorClass()).map_or(false, |c| c == BluetoothMajorClass::Phone) }
fn bt_battery(name: &str) -> Option<u8> {
    let s = "(Get-PnpDevice -FriendlyName $env:FL_BT -EA 0 | % { (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2' -EA 0).Data } | ? { $_ -gt 0 } | measure -Minimum).Minimum";
    let o = hidden(std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", s]).env("FL_BT", name)).output().ok()?; String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}
pub fn bluetooth() {
    use windows::Devices::{Bluetooth::*, Enumeration::*};
    small_thread("bluetooth", || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = (|| -> Result<()> {
            let w = DeviceInformation::CreateWatcherAqsFilter(&BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?)?;
            static READY: AtomicBool = AtomicBool::new(false); static NAMES: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(vec![]);
            w.Added(&TypedEventHandler::new(|_, d: &Option<DeviceInformation>| { if let Some(d) = d { let (id, n) = (d.Id()?.to_string(), d.Name()?.to_string()); if !is_buds(&n) && is_phone(&id) { return Ok(()); } NAMES.lock().unwrap().push((id.clone(), n.clone()));
                let short = n.rsplit("'s ").next().unwrap_or(&n).to_string(); if crate::buds::kind(&n).is_some() { let s = short.clone(); small_thread("buds mode", move || crate::buds::follow(&id, &s)); }
                if READY.load(Relaxed) { if is_buds(&n) { small_thread("buds", move || { note(Note::Buds(short.clone(), None, true)); if let Some(b) = bt_battery(&n) { note(Note::Buds(short, Some(b), true)); } }) } else { text(0xE702, BLUE, &short, "Connected", 2.5) } } } Ok(()) }))?;
            w.Removed(&TypedEventHandler::new(|_, d: &Option<DeviceInformationUpdate>| { if let Some(d) = d { let id = d.Id()?.to_string(); let mut n = NAMES.lock().unwrap(); if let Some(i) = n.iter().position(|x| x.0 == id) { let x = n.remove(i).1; let short = x.rsplit("'s ").next().unwrap_or(&x); if is_buds(&x) { note(Note::Buds(short.into(), None, false)) } else { text(0xE702, GREY, short, "Disconnected", 2.5) } } } Ok(()) }))?;
            w.Updated(&TypedEventHandler::new(|_, _| Ok(())))?;   // without this handler Removed is never raised
            w.EnumerationCompleted(&TypedEventHandler::new(|_, _| { READY.store(true, Relaxed); Ok(()) }))?; w.Start()?; loop { std::thread::park(); }
        })(); if let Err(e) = r { log(&format!("bluetooth: {e}")); }
    });
}

// ---- downloads, copies, Quick Share ----
#[link(name = "winsqlite3", kind = "raw-dylib")]
extern "system" { fn sqlite3_open_v2(f: *const u8, db: *mut isize, flags: i32, vfs: *const u8) -> i32; fn sqlite3_prepare_v2(db: isize, q: *const u8, n: i32, st: *mut isize, t: *mut isize) -> i32; fn sqlite3_bind_text16(st: isize, i: i32, t: *const u16, n: i32, d: isize) -> i32; fn sqlite3_step(st: isize) -> i32; fn sqlite3_column_int64(st: isize, i: i32) -> i64; fn sqlite3_finalize(st: isize) -> i32; fn sqlite3_close(db: isize) -> i32; }
/// full size of a running download, from a copy of the browser's history
fn dl_total(part: &std::path::Path) -> Option<u64> {
    let la = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?); let p = wide(&part.to_string_lossy()); let tmp = std::env::temp_dir().join("fakelock-hist.db");
    for h in ["Google\\Chrome\\User Data\\Default\\History", "Microsoft\\Edge\\User Data\\Default\\History"] { unsafe {
        if std::fs::copy(la.join(h), &tmp).is_err() { continue; } let f = format!("{}\0", tmp.display()); let (mut db, mut st, mut r) = (0, 0, 0);
        if sqlite3_open_v2(f.as_ptr(), &mut db, 1, std::ptr::null()) == 0 && sqlite3_prepare_v2(db, c"select total_bytes from downloads where state = 0 and current_path = ?1 collate nocase order by id desc limit 1".as_ptr() as _, -1, &mut st, std::ptr::null_mut()) == 0 { sqlite3_bind_text16(st, 1, p.as_ptr(), -1, -1); if sqlite3_step(st) == 100 { r = sqlite3_column_int64(st, 0); } sqlite3_finalize(st); }
        sqlite3_close(db); let _ = std::fs::remove_file(&tmp); if r > 0 { return Some(r as u64); }
    } }
    None
}
pub fn downloads() {
    let dir = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Downloads"); let d2 = dir.clone(); let mut live: std::collections::HashMap<std::path::PathBuf, (Option<u64>, u64)> = Default::default();
    // a growing file gives no folder event, so look twice a second while something downloads
    watch_dir(dir, false, 400, move || loop {
        let fresh = |m: &std::fs::Metadata| m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(true, |d| d.as_secs() < 60);   // not an old, given up download
        let parts: Vec<_> = std::fs::read_dir(&d2).into_iter().flatten().flatten().filter(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); [".crdownload", ".part", ".partial", ".opdownload"].iter().any(|x| n.ends_with(x)) }).filter_map(|e| { let m = std::fs::metadata(e.path()).ok().filter(&fresh)?; Some((e.path(), m.len())) }).collect();
        for (p, n) in &parts { let e = live.entry(p.clone()).or_insert((None, 0)); if e.0.is_none() { e.0 = dl_total(p); } e.1 = *n; send(Ev::Prog(Prog { id: p.to_string_lossy().into(), title: "Downloading".into(), sub: String::new(), t: e.0.map(|t| (*n as f32 / t as f32).min(1.0)), done: false, at: 0.0, from: 0.0 })); }
        live.retain(|p, (t, n)| { let on = parts.iter().any(|x| x.0 == *p); if !on { let id = p.to_string_lossy().to_string(); if !p.exists() && t.map_or(*n > 0, |t| *n + (4 << 20) >= t || *n * 10 > t * 9) { send(Ev::Prog(Prog { id, title: "Downloaded".into(), sub: String::new(), t: Some(1.0), done: true, at: 0.0, from: 0.0 })); } else { send(Ev::ProgGone(id)); } } on });
        if live.is_empty() { break; } std::thread::sleep(std::time::Duration::from_millis(500));
    });
}
/// last status in new Quick Share log text: (running, percent)
pub fn quick_share_status(s: &str) -> Option<(bool, bool, f32)> {
    let i = s.rfind("status: k")?; let r = &s[i + 8..]; let st = r.split(',').next()?; let pct = r.split("progress: ").nth(1).and_then(|x| x.split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?.trim_end_matches('.').parse().ok()).unwrap_or(0.0);
    Some((matches!(st, "kInProgress" | "kConnecting" | "kAwaitingRemoteAcceptance" | "kAwaitingLocalConfirmation"), st == "kComplete", pct))
}
pub fn quick_share() {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Google\\Nearby\\Sharing\\Logs"); if !dir.exists() { return; } let f = dir.join("nearby_share.log"); let mut pos = std::fs::metadata(&f).map_or(0, |m| m.len());
    small_thread("quickshare", move || on_write(&f, || {
        use std::io::*; let Ok(mut h) = std::fs::File::open(&f) else { return }; let len = h.metadata().map_or(0, |m| m.len()); if len < pos { pos = 0; } if len == pos || h.seek(SeekFrom::Start(pos)).is_err() { return; }
        let mut b = vec![]; let _ = h.take(4 << 20).read_to_end(&mut b); pos += b.len() as u64;
        if let Some((run, ok, p)) = quick_share_status(&String::from_utf8_lossy(&b)) { let g = |t: Option<f32>, d| Prog { id: "qs".into(), title: "Quick Share".into(), sub: String::new(), t, done: d, at: 0.0, from: 0.0 }; send(if run { Ev::Prog(g(Some(p / 100.0), false)) } else if ok { Ev::Prog(g(Some(1.0), true)) } else { Ev::ProgGone("qs".into()) }); }
    }));
}
fn percent(t: &str) -> Option<f32> { let i = t.find('%')?; let d: String = t[..i].trim_end().chars().rev().take_while(|c| c.is_ascii_digit()).collect(); let v: f32 = d.chars().rev().collect::<String>().parse().ok()?; (v <= 100.0).then_some(v / 100.0) }
fn title(h: HWND) -> (String, String) { let (mut a, mut b) = ([0u16; 256], [0u16; 128]); unsafe { let n = GetWindowTextW(h, &mut a); let m = GetClassNameW(h, &mut b); (String::from_utf16_lossy(&a[..n as usize]), String::from_utf16_lossy(&b[..m as usize])) } }
/// the caller in the texts of WhatsApp's own call window: the line above "Voice call"
pub fn caller(t: &[String]) -> Option<String> {
    let is = |s: &String, k: &[&str]| k.contains(&s.trim().to_lowercase().as_str()); if !t.iter().any(|s| is(s, &["accept", "answer"])) { return None; }
    let i = t.iter().position(|s| is(s, &["voice call", "video call", "incoming voice call", "incoming video call", "group voice call", "group video call"]))?;
    Some(t[..i].iter().rev().find(|s| !s.trim().is_empty() && !is(s, &["whatsapp", "close", "minimize", "maximize"])).map_or("WhatsApp call".into(), |s| s.trim().to_string()))
}
/// every text a window tells a screen reader
unsafe fn texts(h: HWND) -> Vec<String> {
    let f = || -> Result<Vec<String>> { let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)?; let v = a.ElementFromHandle(h)?.FindAll(TreeScope_Descendants, &a.CreateTrueCondition()?)?; Ok((0..v.Length()?.min(300)).filter_map(|i| v.GetElement(i).ok()?.CurrentName().ok()).map(|s| s.to_string()).filter(|s| !s.is_empty()).collect()) }; f().unwrap_or_default()
}
unsafe fn area(h: HWND) -> (i32, i32) { let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r); (r.right - r.left, r.bottom - r.top) }
/// WhatsApp rings in a small window of its own and sends no notification: is `h` such a window, beside its bigger main window?
unsafe fn small_whatsapp(h: HWND) -> bool {
    if !exe_of(h).to_lowercase().starts_with("whatsapp") || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 { return false; } let (w, t) = area(h); if w < 200 || t < 200 { return false; }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); TRUE } let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)); let of = |h: HWND| { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); p }; let me = of(h);
    v.into_iter().any(|o| { let (a, b) = area(o); o != h && of(o) == me && GetWindowTextLengthW(o) > 0 && a as i64 * b as i64 > w as i64 * t as i64 })
}
fn call_window(id: isize) { small_thread("call window", move || unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let h = HWND(id as _); std::thread::sleep(Duration::from_millis(150)); if !small_whatsapp(h) { return; } let (w, t) = area(h); let mut rung = false;
    // shortcut: "Accept" is read in English only; after 2 s an almost square window without the microphone in use counts as a call, without a name
    for i in 0..150 {
        if !IsWindowVisible(h).as_bool() { break; }
        if !rung { let v = texts(h); let who = caller(&v); let guess = i == 6 && w < t * 13 / 10 && t < w * 13 / 10 && call_app(&in_use("microphone")).is_none(); if i == 6 || who.is_some() { log(&format!("whatsapp window: {} {w}x{t}, {} texts, call: {}", title(h).1, v.len(), who.is_some())); }
            if let Some(who) = who.or(guess.then(|| "WhatsApp call".into())) { rung = true; send(Ev::Ring("WhatsApp".into(), who)); } else if i >= 6 { return; } }
        std::thread::sleep(Duration::from_millis(300));
    }
    if rung { send(Ev::RingEnd); }
}); }
/// Explorer copies, 7-Zip and WinRAR show "45% ..." in the title of their own window
unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if obj != 0 || h.0.is_null() || GetAncestor(h, GA_ROOT) != h { return; } let (_, c) = title(h); if exe_of(h).to_lowercase().starts_with("whatsapp") { return call_window(h.0 as isize); }
    if c == "OperationStatusWindow" || c == "#32770" || c.starts_with("7-Zip") { let id = h.0 as isize; small_thread("copy", move || { let h = HWND(id as _); let mut seen = false; for i in 0.. {
        std::thread::sleep(Duration::from_millis(400)); if !IsWindow(h).as_bool() || !IsWindowVisible(h).as_bool() { break; }
        match percent(&title(h).0) { Some(p) => { seen = true; send(Ev::Prog(Prog { id: format!("w{id}"), title: "Copying".into(), sub: String::new(), t: Some(p), done: false, at: 0.0, from: 0.0 })) } None if !seen && i > 10 => return, _ => {} }
    } if seen { send(Ev::Prog(Prog { id: format!("w{id}"), title: "Done".into(), sub: String::new(), t: Some(1.0), done: true, at: 0.0, from: 0.0 })); } }); return; }
    // Lenovo's own key pop-ups would sit on top of the island
    let st = GetWindowLongW(h, GWL_STYLE) as u32; if st & WS_POPUP.0 != 0 && st & WS_CAPTION.0 != WS_CAPTION.0 && exe_of(h).eq_ignore_ascii_case("utility.exe") { let _ = ShowWindow(h, SW_HIDE); }
}
/// The desktop and its parts cover the whole screen too, but they are not a fullscreen app. The WacOS desktop is a window of WacOSShell
pub fn is_desktop(exe: &str) -> bool { let e = exe.to_ascii_lowercase(); let e = e.trim_end_matches(".exe"); e.starts_with("wacos") || matches!(e, "explorer" | "shellexperiencehost" | "searchhost" | "startmenuexperiencehost" | "powershell") }
/// The first real window at this point is an app: not the desktop, not a bar, not something the mouse goes through
pub fn covered(x: i32, y: i32) -> bool { unsafe {
    let mut h = GetTopWindow(None).unwrap_or_default();
    while !h.0.is_null() {
        let mut r = RECT::default(); let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32; let mut cloak = 0u32;
        if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && ex & WS_EX_TRANSPARENT.0 == 0 && GetWindowRect(h, &mut r).is_ok() && x >= r.left && x < r.right && y >= r.top && y < r.bottom {
            let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloak as *mut _ as _, 4);
            // a bar at the top (the WacOS menu bar, a taskbar) is a low tool window; other tool windows do not count
            if ex & WS_EX_TOOLWINDOW.0 != 0 { if cloak == 0 && r.bottom - r.top < 200 && is_desktop(&exe_of(h)) { return false; } h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default(); continue; }
            // a window of the desktop's program without a title bar is the desktop or a bar; a folder window has one
            if cloak == 0 { return GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 || !is_desktop(&exe_of(h)); }
        }
        h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
    }
    false
} }
pub fn exe_of(h: HWND) -> String { path_of(h).rsplit('\\').next().unwrap_or("").to_string() }
pub fn path_of(h: HWND) -> String { unsafe { let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() }; let (mut b, mut n) = ([0u16; 512], 512); let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok(); let _ = CloseHandle(p); if ok { String::from_utf16_lossy(&b[..n as usize])} else { String::new() } } }
/// The window of the player that Windows calls `app`: a file name (Spotify.exe), a path, a Store app (SpotifyAB...!Spotify), a browser (Chrome) or a web app of one. With several, the one that names the song
pub fn player_window(app: &str, song: &str) -> Option<isize> { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); TRUE } let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    let title = |h: HWND| { let mut b = [0u16; 512]; let n = GetWindowTextW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }; let file = stem(app);
    v.retain(|h| GetWindowTextLengthW(*h) > 0 && (stem(&exe_of(*h)) == file || app_ids(*h).iter().any(|i| i.eq_ignore_ascii_case(app))));
    v.sort_by_key(|h| (!title(*h).contains(song), !IsWindowVisible(*h).as_bool())); v.first().map(|h| h.0 as isize)
} }
/// "C:\\x\\Spotify.exe" is "spotify"
fn stem(p: &str) -> String { let f = p.rsplit('\\').next().unwrap_or(p).to_ascii_lowercase(); f.strip_suffix(".exe").map(str::to_string).unwrap_or(f) }
/// the names Windows has for a window and for its program
fn app_ids(h: HWND) -> Vec<String> { unsafe {
    use windows::Win32::{Storage::Packaging::Appx::GetApplicationUserModelId, UI::Shell::PropertiesSystem::*}; let mut o = vec![];
    let key = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    if let Ok(v) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(h).and_then(|s| s.GetValue(&key)) { o.push(v.to_string()); }
    let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) { let (mut b, mut n) = ([0u16; 512], 512); if GetApplicationUserModelId(p, &mut n, PWSTR(b.as_mut_ptr())).is_ok() { o.push(String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)])); } let _ = CloseHandle(p); }
    o
} }
/// what the start menu calls a player, else its file name
pub fn player_name(app: &str) -> String { unsafe {
    use windows::Win32::UI::Shell::*; let n = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("shell:AppsFolder\\{app}")), None).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY));
    match n { Ok(n) => { let s = n.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(n.0 as _)); s } Err(_) => app.rsplit('\\').next().and_then(|f| f.strip_suffix(".exe")).unwrap_or("").to_string() }
} }
/// the main window of a program and the path of its file. A window you can see comes first
pub fn window_of(exe: &str) -> Option<(isize, String)> { unsafe {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); TRUE } let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    v.retain(|h| GetWindowTextLengthW(*h) > 0 && exe_of(*h).eq_ignore_ascii_case(exe)); v.sort_by_key(|h| !IsWindowVisible(*h).as_bool()); v.first().map(|h| (h.0 as isize, path_of(*h)))
} }
pub fn windows_shown() { small_thread("windows", || unsafe { SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(shown), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); } }); }

// ---- network ----
/// Wi-Fi name, VPN, internet. Windows gives no internet profile when only the internet is gone, so the Wi-Fi comes from the list of all
fn net_state() -> (Option<String>, bool, bool) {
    use windows::Networking::Connectivity::*; let level = |p: &ConnectionProfile| p.GetNetworkConnectivityLevel().unwrap_or(NetworkConnectivityLevel::None); let all: Vec<ConnectionProfile> = NetworkInformation::GetConnectionProfiles().map(|v| v.into_iter().filter(|p| level(p) != NetworkConnectivityLevel::None).collect()).unwrap_or_default();
    let web = all.iter().any(|p| matches!(level(p), NetworkConnectivityLevel::InternetAccess | NetworkConnectivityLevel::ConstrainedInternetAccess)); let wifi = all.iter().find(|p| p.IsWlanConnectionProfile().unwrap_or(false)).and_then(|p| p.ProfileName().ok()).map(|s| s.to_string());
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::*}; let mut n = 32 << 10; let mut b = vec![0u64; n as usize / 8]; let mut vpn = false;
    unsafe { if GetAdaptersAddresses(0, GET_ADAPTERS_ADDRESSES_FLAGS(0xf), None, Some(b.as_mut_ptr() as _), &mut n) == 0 { let mut a = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH; while !a.is_null() { let d = (*a).Description.to_string().unwrap_or_default().to_lowercase(); if (*a).OperStatus == IfOperStatusUp && !d.contains("hyper-v") && ((*a).IfType == 23 || ["vpn", "wireguard", "tap-", "tailscale", "zerotier", "fortinet", "anyconnect", "nordlynx", "cloudflare", "warp"].iter().any(|k| d.contains(k))) { vpn = true; } a = (*a).Next; } } }
    (wifi, vpn, web)
}
/// what the island said last about the internet
#[derive(Clone, Copy, PartialEq, Debug)]
enum Told { Fine, /// "Wi-Fi off" says it already
    Off, Lost }
/// whether to say something about the internet now, and what was said then. `left`: the Wi-Fi went off just now
fn internet(told: Told, web: bool, wifi: bool, left: bool) -> (Told, Option<bool>) { match (told, web) {
    (Told::Lost, true) => (Told::Fine, Some(true)), (_, true) => (Told::Fine, None), (_, false) if left => (Told::Off, None), (Told::Off, false) if !wifi => (Told::Off, None), (Told::Lost, false) => (Told::Lost, None), _ => (Told::Lost, Some(false)),
} }
pub fn network() {
    small_thread("network", || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let (t, r) = std::sync::mpsc::channel::<()>(); let t = std::sync::Mutex::new(t); let mut last = net_state(); let mut told = if last.2 { Told::Fine } else { Told::Off };
        let _ = windows::Networking::Connectivity::NetworkInformation::NetworkStatusChanged(&windows::Networking::Connectivity::NetworkStatusChangedEventHandler::new(move |_| { let _ = t.lock().unwrap().send(()); Ok(()) }));
        while r.recv().is_ok() {
            std::thread::sleep(Duration::from_millis(1500)); while r.try_recv().is_ok() {} let mut now = net_state(); let left = last.0.is_some() && now.0.is_none();
            if now.1 != last.1 { note(Note::Net(true, now.1, String::new())) } else if now.0 != last.0 { note(Note::Net(false, now.0.is_some(), now.0.clone().unwrap_or_default())) }
            // a network that just came up needs a moment until Windows has tried the internet
            if internet(told, now.2, now.0.is_some(), left).1 == Some(false) { std::thread::sleep(Duration::from_secs(5)); let n = net_state(); now.2 = n.2; }
            let (t, say) = internet(told, now.2, now.0.is_some(), left); told = t; if let Some(on) = say { note(Note::Online(on)); } last = now;
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    /// prints what this PC says: cargo test --release players -- --ignored --nocapture
    #[test] #[ignore] fn players() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } for a in ["Chrome", "MSEdge", "Spotify.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "ytm-rs.exe", "nothing.at.all"] { println!("{a}: name {:?}, window {}", player_name(a), player_window(a, "").is_some()); } }
    #[test] fn the_desktop_is_no_fullscreen_app() { for e in ["WacOSShell.exe", "explorer.exe", "SearchHost.exe"] { assert!(is_desktop(e), "{e}"); } for e in ["vlc.exe", "chrome.exe", "", "game.exe"] { assert!(!is_desktop(e), "{e}"); } }
    #[test] fn input_names() { let n = |a: &str, b: &str| Note::Input(a.into(), b.into()); assert_eq!(input(0x4409, true), n("A", "English – ABC")); assert_eq!(input(0x804, false), n("英", "拼音 – 英文")); assert_eq!(input(0x404, true), n("注", "繁體中文 – 注音")); assert_eq!(input(0x43E, true), n("MS", "Melayu")); }
    #[test] fn call_window_texts() { let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>(); assert_eq!(caller(&t(&["WhatsApp", "Close", "Ana", "Voice call", "Accept"])), Some("Ana".into())); assert_eq!(caller(&t(&["WhatsApp", "Voice call", "Accept"])), Some("WhatsApp call".into())); assert_eq!(caller(&t(&["Ana", "Voice call", "End call"])), None); assert_eq!(caller(&t(&["Ana", "Accept"])), None); }
    /// reads a window made for the test, titled "island-call-test"
    #[test] #[ignore] fn reads_a_window() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let h = FindWindowW(None, &HSTRING::from("island-call-test")).unwrap(); let v = texts(h); println!("{v:?}"); assert_eq!(caller(&v), Some("Ana".into())); } }
    #[test] fn finds_the_caller() { let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>(); assert_eq!(ringing("WhatsApp", &t(&["Ana", "Incoming voice call"])), Some("Ana".into())); assert_eq!(ringing("WhatsApp", &t(&["Ana", "Missed voice call"])), None); assert_eq!(ringing("WhatsApp", &t(&["Ana", "hello"])), None); assert_eq!(ringing("Mail", &t(&["Ana", "Incoming call"])), None); }
    #[test] fn quick_share_log() { assert_eq!(quick_share_status("x status: kInProgress, is_final_status: 0, is_self_share: 0, progress: 42.5\n"), Some((true, false, 42.5))); assert_eq!(quick_share_status("status: kComplete, is_final_status: 1, is_self_share: 0, progress: 100").unwrap().1, true); assert_eq!(quick_share_status("nothing"), None); }
    #[test] fn title_percent() { assert_eq!(percent("45% complete"), Some(0.45)); assert_eq!(percent("7 % Extracting"), Some(0.07)); assert_eq!(percent("100%"), Some(1.0)); assert_eq!(percent("abc"), None); }
}
/// the Windows sign-in screen shows the same wallpaper, so sign-in runs into the fake lock without a change of picture
pub fn sign_in_picture(p: std::path::PathBuf) {
    small_thread("signin", move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = (|| -> Result<()> { let f = windows::Storage::StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_path()))?.get()?; windows::System::UserProfile::LockScreen::SetImageFileAsync(&f)?.get() })();
        log(&match r { Ok(()) => "sign-in picture set".to_string(), Err(e) => format!("sign-in picture: {e}") }); });
}

#[cfg(test)]
mod key_tests {
    use super::*;
    /// on the real PC only: chooses the speaker that is already in use
    #[test] #[ignore] fn speaker_can_be_chosen() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let v = speakers(); assert!(!v.is_empty()); let i = v.iter().position(|k| k.2).unwrap(); assert!(use_speaker(&v[i].1)); assert_eq!(speakers().iter().position(|k| k.2), Some(i)); println!("{} speakers", v.len()); }
    const NONE: (bool, bool, bool) = (false, false, false); const WIN_: (bool, bool, bool) = (true, false, false);
    #[test] fn reminder_keys() { let k = |alt| verdict(VK_M, true, (false, true, alt), false, false); assert_eq!((k(true), k(false)), (Do::Remind, Do::Pass)); assert_eq!(verdict(VK_M, true, (false, true, true), true, false), Do::Pass, "locked"); REMIND.store(false, Relaxed); assert_eq!(k(true), Do::Pass); REMIND.store(true, Relaxed); }
    #[test] fn internet_is_said_once() {
        use Told::*; assert_eq!(internet(Fine, false, true, false), (Lost, Some(false))); assert_eq!(internet(Lost, false, true, false), (Lost, None)); assert_eq!(internet(Lost, true, true, false), (Fine, Some(true)));
        assert_eq!(internet(Fine, false, false, true), (Off, None)); assert_eq!(internet(Off, false, false, false), (Off, None)); assert_eq!(internet(Off, true, true, false), (Fine, None)); assert_eq!(internet(Off, false, true, false), (Lost, Some(false)), "Wi-Fi came back without internet"); assert_eq!(internet(Fine, false, false, false), (Lost, Some(false)), "the cable went out");
    }
    #[test] fn no_release_is_ever_swallowed() { for vk in 1..255u16 { for locked in [false, true] { for m in 0..8 { assert_eq!(verdict(VIRTUAL_KEY(vk), false, (m & 1 > 0, m & 2 > 0, m & 4 > 0), locked, false), Do::Pass, "{vk}"); } } } }
    #[test] fn letters_reach_the_password_and_win_does_not() { for vk in 0x30..=0x5Au16 { assert_eq!(verdict(VIRTUAL_KEY(vk), true, NONE, true, false), Do::Pass); } assert_eq!(verdict(VK_LWIN, true, NONE, true, false), Do::Eat); assert_eq!(verdict(VK_L, true, WIN_, false, false), Do::Lock); assert_eq!(verdict(VK_L, true, NONE, false, false), Do::Pass); }
}
/// how bright a small piece of the screen is, 0 to 1. shortcut: it looks beside the island, not behind it; exact if the desktop is ever captured
pub fn bright(x: i32, y: i32, w: i32, h: i32) -> f32 { unsafe {
    use windows::Win32::Graphics::Gdi::*; let s = GetDC(None); let d = CreateCompatibleDC(s); let mut p = std::ptr::null_mut();
    let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let mut o = 0.0;
    if let Ok(b) = CreateDIBSection(d, &i, DIB_RGB_COLORS, &mut p, None, 0) { let old = SelectObject(d, b); if BitBlt(d, 0, 0, w, h, s, x, y, SRCCOPY).is_ok() { let _ = GdiFlush(); let px = std::slice::from_raw_parts(p as *const [u8; 4], (w * h) as usize); o = px.iter().map(|c| 0.114 * c[0] as f32 + 0.587 * c[1] as f32 + 0.299 * c[2] as f32).sum::<f32>() / px.len() as f32 / 255.0; } SelectObject(d, old); let _ = DeleteObject(b); }
    let _ = DeleteDC(d); ReleaseDC(None, s); o
} }
