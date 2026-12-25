//! Discord mute and leave through Discord's local RPC pipe. Needs the user's own Discord app: `discord.json` in the data folder with
//! {"client_id": "...", "client_secret": "..."}. It becomes `discord.dat`, which only this Windows user can open, and `discord.json` is deleted.
//! To change it, write a new `discord.json`. Without either file nothing here runs and the buttons stay hidden.
use crate::{events::*, util::*};
use serde_json::{json, Value};
use std::{io::*, sync::{mpsc::*, Mutex}};
enum Do { Mute(bool), Leave }
static TX: Mutex<Option<Sender<Do>>> = Mutex::new(None);
pub fn mute(on: bool) { if let Some(t) = &*TX.lock().unwrap() { let _ = t.send(Do::Mute(on)); } }
pub fn leave() { if let Some(t) = &*TX.lock().unwrap() { let _ = t.send(Do::Leave); } }
pub fn frame(op: u32, v: &Value) -> Vec<u8> { let b = v.to_string(); let mut o = op.to_le_bytes().to_vec(); o.extend((b.len() as u32).to_le_bytes()); o.extend(b.bytes()); o }
fn read(f: &mut std::fs::File) -> Option<Value> { let mut h = [0u8; 8]; f.read_exact(&mut h).ok()?; let n = u32::from_le_bytes(h[4..].try_into().ok()?) as usize; if n > 1 << 20 { return None; } let mut b = vec![0; n]; f.read_exact(&mut b).ok()?; serde_json::from_slice(&b).ok() }
fn ask(f: &mut std::fs::File, cmd: &str, args: Value) -> Option<Value> { let n = unix().to_string(); f.write_all(&frame(1, &json!({ "cmd": cmd, "args": args, "nonce": n }))).ok()?; loop { let v = read(f)?; if v["nonce"] == json!(n) { return (v["evt"] != "ERROR").then(|| v["data"].clone()); } } }
/// a private file of Discord. A readable one beside it (made by you, or by an older version) comes first: it is sealed, and deleted once the sealed one can be read
fn private(dir: &std::path::Path, name: &str, has: &[&str]) -> Option<Value> {
    let (old, f) = (dir.join(format!("{name}.json")), dir.join(format!("{name}.dat"))); let ok = |v: &Value| has.iter().all(|k| v[*k].is_string()); let sealed = || crate::needs::unseal(&f).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(&ok);
    let Some(v) = read_json(&old).filter(&ok) else { if old.exists() { log(&format!("discord: {name}.json is not complete, so it is not used and stays readable. It needs {}", has.join(" and "))); } return sealed() }; if !(crate::needs::seal(&f, v.to_string().as_bytes()) && sealed().as_ref() == Some(&v) && std::fs::remove_file(&old).is_ok()) { log(&format!("discord: {name}.json could not be encrypted, it stays as it is")); } Some(v)
}
const APP: (&str, &[&str]) = ("discord", &["client_id", "client_secret"]); const TOKEN: (&str, &[&str]) = ("discord-token", &["access_token"]);
/// at the start of the app, so nothing stays readable until the first call. Nothing is connected
pub fn tidy(dir: &std::path::Path) { for (n, has) in [APP, TOKEN] { if dir.join(format!("{n}.json")).exists() { private(dir, n, has); } } }
pub fn start() {
    let Some(cfg) = private(&data_dir(), APP.0, APP.1) else { return }; let (Some(id), Some(secret)) = (cfg["client_id"].as_str().map(String::from), cfg["client_secret"].as_str().map(String::from)) else { return };
    small_thread("discord", move || {
        let r = (|| -> Option<()> {
            let mut f = std::fs::OpenOptions::new().read(true).write(true).open(r"\\.\pipe\discord-ipc-0").ok()?; f.write_all(&frame(0, &json!({ "v": 1, "client_id": id }))).ok()?; read(&mut f)?;
            let mut tok = private(&data_dir(), TOKEN.0, TOKEN.1).and_then(|t| t["access_token"].as_str().map(String::from)); if let Some(t) = &tok { if ask(&mut f, "AUTHENTICATE", json!({ "access_token": t })).is_none() { tok = None; } }
            if tok.is_none() {
                let code = ask(&mut f, "AUTHORIZE", json!({ "client_id": id, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"] }))?["code"].as_str()?.to_string();
                let t: Value = serde_json::from_str(&ureq::post("https://discord.com/api/oauth2/token").send_form(&[("client_id", &id), ("client_secret", &secret), ("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", "http://localhost")]).ok()?.into_string().ok()?).ok()?;
                ask(&mut f, "AUTHENTICATE", json!({ "access_token": t["access_token"] }))?; if !crate::needs::seal(&data_dir().join("discord-token.dat"), t.to_string().as_bytes()) { log("discord: the token could not be saved"); }
            }
            let ch = ask(&mut f, "GET_SELECTED_VOICE_CHANNEL", json!({}))?; let who = ch["name"].as_str().filter(|s| !s.is_empty()).map(String::from); let muted = ask(&mut f, "GET_VOICE_SETTINGS", json!({}))?["mute"] == true; send(Ev::Call(CallInfo { who: who.clone(), muted }));
            let (t, r) = channel_(); *TX.lock().unwrap() = Some(t);
            while let Ok(d) = r.recv() { match d { Do::Mute(m) => { ask(&mut f, "SET_VOICE_SETTINGS", json!({ "mute": m }))?; send(Ev::Call(CallInfo { who: who.clone(), muted: m })); } Do::Leave => { ask(&mut f, "SELECT_VOICE_CHANNEL", json!({ "channel_id": null }))?; } } } Some(())
        })(); *TX.lock().unwrap() = None; if r.is_none() { log("discord: controls not available"); }
    });
}
fn channel_() -> (Sender<Do>, Receiver<Do>) { std::sync::mpsc::channel() }
/// an old readable file is encrypted and goes away, a new one wins over the encrypted one, and one that says nothing is left alone
#[cfg(test)]
#[test] fn secrets_are_not_kept_readable() {
    let d = std::env::temp_dir().join(format!("playisland-discord-test-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let (j, f) = (d.join("discord-token.json"), d.join("discord-token.dat")); let get = || private(&d, "discord-token", &["access_token"]).map(|v| v["access_token"].as_str().unwrap().to_string());
    assert_eq!(get(), None); for t in ["first-secret", "second-secret"] { std::fs::write(&j, json!({ "access_token": t, "expires_in": 5 }).to_string()).unwrap(); assert_eq!(get().as_deref(), Some(t)); assert!(!j.exists()); assert!(!std::fs::read(&f).unwrap().windows(t.len()).any(|w| w == t.as_bytes())); assert_eq!(get().as_deref(), Some(t)); }
    std::fs::write(&j, "{}").unwrap(); assert_eq!(get().as_deref(), Some("second-secret")); assert!(j.exists()); std::fs::remove_file(&j).unwrap();
    // without any call: both files go, one that is not complete stays
    let a = d.join("discord.json"); std::fs::write(&a, r#"{"client_id":"1","client_secret":"hush"}"#).unwrap(); std::fs::write(&j, r#"{"access_token":"third"}"#).unwrap(); tidy(&d); assert!(!a.exists() && !j.exists()); assert_eq!(get().as_deref(), Some("third")); assert_eq!(private(&d, APP.0, APP.1).unwrap()["client_secret"], "hush");
    std::fs::write(&a, r#"{"client_id":"1"}"#).unwrap(); tidy(&d); assert!(a.exists()); std::fs::remove_dir_all(&d).unwrap();
}
#[cfg(test)]
#[test] fn frames() { assert_eq!(frame(1, &json!({})), [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']); }
