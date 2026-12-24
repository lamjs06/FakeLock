//! The Lenovo keys: Fn+Q, Fn+R, Fn+Space, Fn+Esc, camera and touchpad. The BIOS raises WMI events, readable without admin.
//! Each query sleeps inside Windows until an event comes, so idle costs nothing. On another make the queries fail once and end.
use crate::{events::*, model::*, util::*};
use std::time::Duration;
use windows::{core::*, Win32::Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*}, Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::Storage::FileSystem::*, Win32::System::{Com::*, Variant::*, Wmi::*}};
fn note(n: Note) { let h = n.hold(); send(Ev::Note(n, h)); }
/// the number each event carries, for as long as the app runs
fn listen(class: &'static str, prop: PCWSTR, f: fn(u32)) {
    let prop = prop.0 as usize;
    small_thread("lenovo", move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| -> Result<()> {
            let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?; let s = l.ConnectServer(&BSTR::from("root\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
            CoSetProxyBlanket(&s, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            let q = s.ExecNotificationQuery(&BSTR::from("WQL"), &BSTR::from(format!("SELECT * FROM {class}")), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?; let mut ok = false;
            loop {
                let mut o = [None]; let mut n = 0; let e = q.Next(if ok { WBEM_INFINITE } else { 1500 }, &mut o, &mut n); e.ok()?; if !ok { ok = true; log(&format!("listening: {class}")); }
                if let Some(o) = o[0].take() { let mut v = VARIANT::default(); if o.Get(PCWSTR(prop as *const u16), 0, &mut v, None, None).is_ok() { if let Ok(k) = VariantToInt32(&v) { log(&format!("{class}: {k}")); f(k as u32) } } }
            }
        })(); if let Err(e) = r { log(&format!("{class}: {e}")); }
    });
}
pub fn start() {
    listen("LENOVO_GAMEZONE_SMART_FAN_MODE_EVENT", w!("mode"), |m| note(Note::Mode(m)));
    listen("LENOVO_UTILITY_EVENT", w!("PressTypeDataVal"), utility);
    listen("LENOVO_GAMEZONE_KEYLOCK_STATUS_EVENT", w!("KeyLockState"), |k| note(Note::Touchpad(k == 0)));
}
fn utility(k: u32) {
    match k {
        16 => { let (from, to) = next_rate(); std::thread::sleep(Duration::from_millis(400)); note(Note::Refresh(from, to)) }   // the switch blacks the screen for a moment
        12 | 13 => note(Note::Cam(k == 12)), 2 | 3 => note(Note::FnLock(k == 3)), 32..=37 => { let n = light().map_or(k as u8 - 31, |l| l.0); note(Note::Light(n)) } _ => {}
    }
}
// ---- refresh rate of the main screen ----
fn mode(n: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> { let mut d = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() }; unsafe { EnumDisplaySettingsW(None, n, &mut d).as_bool().then_some(d) } }
/// one step up, or back to the lowest; rates under 60 are of no use
fn step(cur: u32, rates: &[u32]) -> u32 { let mut r: Vec<u32> = rates.iter().copied().filter(|r| *r >= 60).collect(); r.sort(); r.iter().copied().find(|r| *r > cur).or(r.first().copied()).unwrap_or(cur) }
fn next_rate() -> (u32, u32) {
    let Some(mut c) = mode(ENUM_CURRENT_SETTINGS) else { return (60, 60) }; let cur = c.dmDisplayFrequency;
    let rates: Vec<u32> = (0..).map_while(|i| mode(ENUM_DISPLAY_SETTINGS_MODE(i))).filter(|d| (d.dmPelsWidth, d.dmPelsHeight, d.dmBitsPerPel) == (c.dmPelsWidth, c.dmPelsHeight, c.dmBitsPerPel)).map(|d| d.dmDisplayFrequency).collect();
    let to = step(cur, &rates); if to == cur { return (cur, cur); } c.dmDisplayFrequency = to; c.dmFields = DM_DISPLAYFREQUENCY;
    let r = unsafe { ChangeDisplaySettingsExW(None, Some(&c), None, CDS_UPDATEREGISTRY, None) }; log(&format!("refresh rate: {cur} to {to} Hz, result {}", r.0)); (cur, if r == DISP_CHANGE_SUCCESSFUL { to } else { cur })
}
// ---- keyboard light (ITE 048D, feature report 7) ----
/// every HID device that is there now
pub fn hid_paths() -> Vec<Vec<u16>> { unsafe {
    let g = HidD_GetHidGuid(); let mut n = 0; if CM_Get_Device_Interface_List_SizeW(&mut n, &g, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return vec![]; } let mut b = vec![0u16; n as usize]; if CM_Get_Device_Interface_ListW(&g, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return vec![]; }
    b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(|s| s.to_vec()).collect()
} }
fn path() -> Option<Vec<u16>> {
    static P: std::sync::OnceLock<Option<Vec<u16>>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let p = hid_paths().into_iter().find(|s| { let s = String::from_utf16_lossy(s).to_lowercase(); s.contains("vid_048d&pid_c") && s.contains("mi_00&col02") }).map(|s| s.into_iter().chain([0]).collect()); log(if p.is_some() { "keyboard light found" } else { "no keyboard light" }); p
    }).clone()
}
fn ask(op: u8, v: u8) -> Option<u8> {
    let p = path()?; unsafe {
        let h = CreateFileW(PCWSTR(p.as_ptr()), 0xC0000000, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?; let mut b = [0u8; 960]; b[..5].copy_from_slice(&[7, op, 0xC0, 3, v]);
        let mut ok = HidD_SetFeature(h, b.as_ptr() as _, 960).as_bool(); let mut a = [0u8; 960]; a[0] = 7; ok = ok && HidD_GetFeature(h, a.as_mut_ptr() as _, 960).as_bool(); let _ = CloseHandle(h); ok.then_some(a[4])
    }
}
/// profile 1-6 and brightness 0-9
pub fn light() -> Option<(u8, u8)> { let n = ask(0xCA, 0)?; (1..=6).contains(&n).then_some(())?; Some((n, ask(0xCD, 0)?.min(9))) }
pub fn set_light(v: u8) { small_thread("light", move || { ask(0xCE, v.min(9)); }); }
/// `--keys`: what this PC answers, changes nothing
pub fn probe() { let r: std::collections::BTreeSet<u32> = (0..).map_while(|i| mode(ENUM_DISPLAY_SETTINGS_MODE(i))).map(|d| d.dmDisplayFrequency).collect(); log(&format!("now {:?} Hz, rates {r:?}, light {:?}", mode(ENUM_CURRENT_SETTINGS).map(|d| d.dmDisplayFrequency), light())); start(); std::thread::sleep(Duration::from_secs(3)); }
#[cfg(test)]
mod tests { #[test] fn rates_step_up_and_wrap() { let r = [48, 60, 60, 144, 120]; assert_eq!(super::step(60, &r), 120); assert_eq!(super::step(144, &r), 60); assert_eq!(super::step(60, &[60]), 60); assert_eq!(super::step(60, &[]), 60); } }
