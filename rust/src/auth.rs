//! Checks the password typed on the lock against password.txt (same file and formats as before; never written, never logged),
//! and runs the Face ID helper.
use crate::{events::*, util::*};
use windows::{core::*, Win32::Security::Cryptography::*};
fn b64(s: &str) -> Option<Vec<u8>> { let w = HSTRING::from(s); let mut n = 0; unsafe { CryptStringToBinaryW(w.as_wide(), CRYPT_STRING_BASE64, None, &mut n, None, None).ok()?; let mut v = vec![0; n as usize]; CryptStringToBinaryW(w.as_wide(), CRYPT_STRING_BASE64, Some(v.as_mut_ptr()), &mut n, None, None).ok()?; v.truncate(n as usize); Some(v) } }
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0 }
pub fn verify(pw: &str, stored: &str) -> bool {
    let s = stored.trim().trim_start_matches('\u{feff}');
    if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) { let mut h = [0u8; 32]; return unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, pw.as_bytes(), &mut h) }.is_ok() && same(h.iter().map(|b| format!("{b:02X}")).collect::<String>().as_bytes(), s.to_ascii_uppercase().as_bytes()); }
    let p: Vec<_> = s.split('$').collect(); if p.len() != 4 || p[0] != "pbkdf2-sha1" { return false; }
    let Some(n) = p[1].parse::<u64>().ok().filter(|n| (100_000..=1_000_000).contains(n)) else { return false }; let (Some(salt), Some(want)) = (b64(p[2]), b64(p[3])) else { return false }; if salt.len() != 16 || want.len() != 32 { return false; }
    let mut out = [0u8; 32]; unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA1_ALG_HANDLE, Some(pw.as_bytes()), Some(&salt), n, &mut out, 0) }.is_ok() && same(&out, &want)
}
pub fn has_password() -> bool { std::fs::read_to_string(data_dir().join("password.txt")).map_or(false, |s| !s.trim().is_empty()) }
pub fn check(pw: String) { small_thread("password", move || { let ok = std::fs::read_to_string(data_dir().join("password.txt")).map_or(false, |s| verify(&pw, &s)); send(Ev::Password(ok)); }); }
/// The camera from Settings. Without a choice (or with the old default) the first one this PC has. Listed in the background, because that takes a moment
pub fn camera(style: &serde_json::Value) -> String {
    static FIRST: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]); const OLD: &str = "Integrated Camera";
    small_thread("cameras", || { use windows::Devices::Enumeration::*; if let Ok(v) = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture).and_then(|a| a.get()) { *FIRST.lock().unwrap() = v.into_iter().filter_map(|d| d.Name().ok()).map(|n| n.to_string()).collect(); } });
    pick(style["camera"].as_str().unwrap_or(""), &FIRST.lock().unwrap(), OLD)
}
fn pick(want: &str, have: &[String], old: &str) -> String { if want.is_empty() || want == old && !have.iter().any(|h| h == old) { have.first().map_or(old, |h| h).to_string() } else { want.to_string() } }
#[cfg(test)]
#[test] fn the_first_camera_without_a_choice() { let h = ["USB Cam".to_string(), "Other".to_string()]; let o = "Integrated Camera"; assert_eq!(pick("", &h, o), "USB Cam"); assert_eq!(pick(o, &h, o), "USB Cam"); assert_eq!(pick("OBS", &h, o), "OBS"); assert_eq!(pick("", &[], o), o); assert_eq!(pick(o, &[o.into(), "B".into()], o), o); }
/// Face ID: the tested C# engine in its own small process, alive only while it looks
pub struct Face(std::process::Child);
impl Face {
    pub fn enrolled() -> bool { data_dir().join("face.dat").exists() && data_dir().join("FaceHelper.exe").exists() }
    pub fn start(camera: &str) -> Option<Face> {
        let mut c = hidden(std::process::Command::new(data_dir().join("FaceHelper.exe")).arg(data_dir()).arg(camera)).stdout(std::process::Stdio::piped()).stdin(std::process::Stdio::piped()).spawn().ok()?;
        let o = c.stdout.take()?; small_thread("face", move || { use std::io::BufRead; for l in std::io::BufReader::new(o).lines().map_while(|l| l.ok()) { if let Some(s) = l.strip_prefix("state ").and_then(|s| s.trim().parse().ok()) { send(Ev::Face(s)); } else { log(&format!("face: {l}")); } } }); Some(Face(c))
    }
    /// setup: the helper sends the camera picture and how far it is, as records of one size
    pub fn enroll(camera: &str) -> Option<Face> {
        let mut c = hidden(std::process::Command::new(data_dir().join("FaceHelper.exe")).arg(data_dir()).arg(camera).arg("enroll")).stdout(std::process::Stdio::piped()).stdin(std::process::Stdio::piped()).spawn().ok()?;
        let mut o = c.stdout.take()?; small_thread("enroll", move || { use std::io::Read; let mut b = vec![0u8; 4 + SIDE * SIDE * 4]; while o.read_exact(&mut b).is_ok() { send(Ev::Enroll(b[0], b[1], b[2] != 0, b[4..].to_vec())); if matches!(b[0], 5 | 9) { return; } } send(Ev::Enroll(9, 0, false, vec![])); }); Some(Face(c))
    }
}
/// width and height of the setup picture
pub const SIDE: usize = 270;
impl Face { /// the right password after a miss: the engine remembers this look
    pub fn learn(&mut self) { use std::io::Write; if let Some(i) = &mut self.0.stdin { let _ = i.write_all(b"l"); let _ = i.flush(); } } }
impl Drop for Face { fn drop(&mut self) { drop(self.0.stdin.take()); let mut c = std::mem::replace(&mut self.0, match hidden(&mut std::process::Command::new("cmd.exe").args(["/c", "exit"])).spawn() { Ok(c) => c, Err(_) => return }); small_thread("face-end", move || { for _ in 0..20 { if matches!(c.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(std::time::Duration::from_millis(100)); } let _ = c.kill(); }); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn passwords() {
        // made with .NET Rfc2898DeriveBytes("test-pass", bytes 0..15, 100000) and SHA-256("abc")
        let good = "pbkdf2-sha1$100000$AAECAwQFBgcICQoLDA0ODw==$q6mPLAkJqksUOq5CJQ3EzoQlEr+lc6X+tDcfDTo+K9g="; assert!(verify("test-pass", good)); assert!(!verify("test-pasS", good)); assert!(!verify("", good)); assert!(!verify("test-pass", &good.replace("100000", "10")));
        let old = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"; assert!(verify("abc", old)); assert!(!verify("abd", old)); assert!(!verify("abc", "")); assert!(!verify("", ""));
    }
}
/// a request signed by the Settings app: (action, nonce)
pub fn signed(t: &str) -> Option<(String, String)> { signed_with(t, std::fs::read_to_string(data_dir().join("password.txt")).ok()?.trim().trim_start_matches('\u{feff}'), unix()) }
fn signed_with(t: &str, key: &str, now: f64) -> Option<(String, String)> {
    let p: Vec<_> = t.split('|').collect(); if p.len() != 5 || p[0] != "v1" || key.is_empty() { return None; } let age = now - (p[2].parse::<i64>().ok()? - 621355968000000000) as f64 / 1e7; if !(-1.0..=300.0).contains(&age) { return None; }
    let mut h = [0u8; 32]; unsafe { BCryptHash(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(key.as_bytes()), format!("v1\n{}\n{}\n{}", p[1], p[2], p[3]).as_bytes(), &mut h) }.ok().ok()?;
    same(h.iter().map(|b| format!("{b:02X}")).collect::<String>().as_bytes(), p[4].as_bytes()).then(|| (p[1].to_string(), p[3].to_string()))
}
#[cfg(test)]
#[test] fn signed_requests() { let ticks = 621355968000000000i64 + 1_000_000 * 10_000_000; let t = format!("v1|lock|{ticks}|00|73DA200D2C42BF537AB7A9FE45A91F00343DEC5F92CD39682B0B9492DDCB0A1C"); assert_eq!(signed_with(&t, "key", 1_000_010.0), Some(("lock".into(), "00".into()))); assert!(signed_with(&t, "other", 1_000_010.0).is_none()); assert!(signed_with(&t, "key", 1_000_400.0).is_none()); assert!(signed_with(&t.replace("lock", "faceReset"), "key", 1_000_010.0).is_none()); }
