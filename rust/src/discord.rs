//! Discord mute and leave through Discord's local RPC pipe. Needs the user's own Discord app: `discord.json` in the data folder with
//! {"client_id": "...", "client_secret": "..."}. Without that file nothing here runs and the buttons stay hidden.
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
pub fn start() {
    let Some(cfg) = read_json(&data_dir().join("discord.json")) else { return }; let (Some(id), Some(secret)) = (cfg["client_id"].as_str().map(String::from), cfg["client_secret"].as_str().map(String::from)) else { return };
    small_thread("discord", move || {
        let r = (|| -> Option<()> {
            let mut f = std::fs::OpenOptions::new().read(true).write(true).open(r"\\.\pipe\discord-ipc-0").ok()?; f.write_all(&frame(0, &json!({ "v": 1, "client_id": id }))).ok()?; read(&mut f)?;
            let tf = data_dir().join("discord-token.json"); let mut tok = read_json(&tf).and_then(|t| t["access_token"].as_str().map(String::from)); if let Some(t) = &tok { if ask(&mut f, "AUTHENTICATE", json!({ "access_token": t })).is_none() { tok = None; } }
            if tok.is_none() {
                let code = ask(&mut f, "AUTHORIZE", json!({ "client_id": id, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"] }))?["code"].as_str()?.to_string();
                let t: Value = serde_json::from_str(&ureq::post("https://discord.com/api/oauth2/token").send_form(&[("client_id", &id), ("client_secret", &secret), ("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", "http://localhost")]).ok()?.into_string().ok()?).ok()?;
                ask(&mut f, "AUTHENTICATE", json!({ "access_token": t["access_token"] }))?; let _ = std::fs::write(&tf, t.to_string());
            }
            let ch = ask(&mut f, "GET_SELECTED_VOICE_CHANNEL", json!({}))?; let who = ch["name"].as_str().filter(|s| !s.is_empty()).map(String::from); let muted = ask(&mut f, "GET_VOICE_SETTINGS", json!({}))?["mute"] == true; send(Ev::Call(CallInfo { who: who.clone(), muted }));
            let (t, r) = channel_(); *TX.lock().unwrap() = Some(t);
            while let Ok(d) = r.recv() { match d { Do::Mute(m) => { ask(&mut f, "SET_VOICE_SETTINGS", json!({ "mute": m }))?; send(Ev::Call(CallInfo { who: who.clone(), muted: m })); } Do::Leave => { ask(&mut f, "SELECT_VOICE_CHANNEL", json!({ "channel_id": null }))?; } } } Some(())
        })(); *TX.lock().unwrap() = None; if r.is_none() { log("discord: controls not available"); }
    });
}
fn channel_() -> (Sender<Do>, Receiver<Do>) { std::sync::mpsc::channel() }
#[cfg(test)]
#[test] fn frames() { assert_eq!(frame(1, &json!({})), [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']); }
