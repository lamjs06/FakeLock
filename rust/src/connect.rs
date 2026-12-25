//! "Playing Next" of BitChord. Its Connect feature tells a paired device what plays and what comes after; here the island is that device, on the same PC.
//! A connected device is also asked for lyrics, and BitChord waits 12 seconds for it. So the island is there only for a moment: once for each song, well after it began, and on the lock screen.
//! The way in is theirs (hello, a six-digit code both sides show, then AES-GCM); nobody but this PC gets an answer, and nothing is sent but the hello.
use crate::{events::*, queue::Row, util::*};
use ring::{aead, agreement, digest, hmac, rand::{SecureRandom, SystemRandom}};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::*, sync::{atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed}, Mutex}, time::*};
const SERVICE: &str = "_bitchord._tcp.local"; const PORT: u16 = 47232;
/// title, artist and address of the cover of every song, and which one plays
pub static LIST: Mutex<(Vec<Row>, usize)> = Mutex::new((vec![], 0));
/// 0: nobody answered yet, 1: yes, 2: no
static ANSWER: AtomicU8 = AtomicU8::new(0); static UP: AtomicBool = AtomicBool::new(false); static PAIRING: AtomicBool = AtomicBool::new(false);
/// when the song changed and when its list came, in ms
static SONG: AtomicU64 = AtomicU64::new(0); static HAVE: AtomicU64 = AtomicU64::new(0);
fn ms() -> u64 { (unix() * 1000.0) as u64 }
/// another song plays: its lyrics are looked up now, so the list has to wait a little
pub fn song() { SONG.store(ms(), Relaxed); start(false); }
fn wanted(locked: bool, now: u64, song: u64, have: u64) -> bool { locked || have <= song && now > song + 15_000 }
fn welcome() -> bool { wanted(crate::sys::LOCKED.load(Relaxed), ms(), SONG.load(Relaxed), HAVE.load(Relaxed)) }
#[cfg(test)] pub fn answered() -> bool { ANSWER.swap(0, Relaxed) == 1 }
pub fn answer(yes: bool) { ANSWER.store(if yes { 1 } else { 2 }, Relaxed); }

// ---- their arithmetic ----
fn mac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] { let mut c = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key)); for p in parts { c.update(p); } c.sign().as_ref().try_into().unwrap() }
fn hkdf(ikm: &[u8], salt: &[u8], info: &str, len: usize) -> Vec<u8> { let k = mac(salt, &[ikm]); let (mut o, mut t, mut n) = (vec![], vec![], 1u8); while o.len() < len { t = mac(&k, &[&t, info.as_bytes(), &[n]]).to_vec(); o.extend(&t); n += 1; } o.truncate(len); o }
fn script(client: &str, server: &str, cn: &[u8], sn: &[u8], cp: &[u8], sp: &[u8]) -> Vec<u8> { let mut c = digest::Context::new(&digest::SHA256); for p in [b"bitchord-connect/v1 pair".as_slice(), &[0], client.as_bytes(), &[0], server.as_bytes(), &[0], cn, sn, cp, sp] { c.update(p); } c.finish().as_ref().to_vec() }
fn code(shared: &[u8], script: &[u8]) -> String { let m = mac(shared, &[script]); format!("{:06}", (u32::from_be_bytes(m[..4].try_into().unwrap()) & 0x7fff_ffff) % 1_000_000) }
/// one key and one rising counter for each direction
struct Channel { send: aead::LessSafeKey, get: aead::LessSafeKey, sent: u64, got: u64 }
impl Channel {
    fn new(key: &[u8], cn: &[u8], sn: &[u8]) -> Channel { let k = hkdf(key, &[cn, sn].concat(), "bitchord-connect/v1 session", 64); let f = |b: &[u8]| aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, b).unwrap()); Channel { send: f(&k[32..]), get: f(&k[..32]), sent: 0, got: 0 } }
    fn iv(n: u64) -> aead::Nonce { let mut b = [0; 12]; b[4..].copy_from_slice(&n.to_be_bytes()); aead::Nonce::assume_unique_for_key(b) }
    fn seal(&mut self, v: &Value) -> Vec<u8> { self.sent += 1; let mut b = v.to_string().into_bytes(); self.send.seal_in_place_append_tag(Self::iv(self.sent), aead::Aad::empty(), &mut b).unwrap(); [&self.sent.to_be_bytes()[..], &b].concat() }
    /// nothing for a frame that is damaged, forged or old
    fn open(&mut self, f: &[u8]) -> Option<Value> { let n = u64::from_be_bytes(f.get(..8)?.try_into().ok()?); if n <= self.got { return None; } let mut b = f[8..].to_vec(); let p = self.get.open_in_place(Self::iv(n), aead::Aad::empty(), &mut b).ok()?; let v = serde_json::from_slice(p).ok()?; self.got = n; Some(v) }
}
pub fn b64(b: &[u8]) -> String { const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; b.chunks(3).map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(|i| if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' }).collect::<String>() }).collect() }
fn unb64(s: &str) -> Option<Vec<u8>> { let (mut o, mut n, mut k) = (vec![], 0u32, 0); for c in s.bytes().filter(|c| *c != b'=') { let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None }; n = n << 6 | v as u32; k += 6; if k >= 8 { k -= 8; o.push((n >> k) as u8); n &= (1 << k) - 1; } } Some(o) }

// ---- a web socket, only what this needs ----
enum Msg { Text(String), Bytes(Vec<u8>) }
struct Ws(TcpStream);
impl Ws {
    fn accept(mut s: TcpStream) -> Option<Ws> {
        s.set_read_timeout(Some(Duration::from_secs(5))).ok()?; let mut b = vec![]; let mut c = [0; 1]; while !b.ends_with(b"\r\n\r\n") { if b.len() > 8192 || s.read(&mut c).ok()? == 0 { return None; } b.push(c[0]); }
        let h = String::from_utf8_lossy(&b).into_owned(); if !h.starts_with("GET /connect") { return None; } let key = h.lines().find_map(|l| l.split_once(':').filter(|k| k.0.eq_ignore_ascii_case("sec-websocket-key")).map(|k| k.1.trim().to_string()))?;
        let a = b64(digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()).as_ref()); write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {a}\r\n\r\n").ok()?; Some(Ws(s))
    }
    fn put(&mut self, op: u8, b: &[u8]) -> Option<()> { let mut f = vec![0x80 | op]; match b.len() { n @ 0..=125 => f.push(n as u8), n @ 126..=65535 => { f.push(126); f.extend((n as u16).to_be_bytes()) } n => { f.push(127); f.extend((n as u64).to_be_bytes()) } } f.extend(b); self.0.write_all(&f).ok() }
    fn text(&mut self, v: Value) -> Option<()> { self.put(1, v.to_string().as_bytes()) }
    /// the next whole message; none = closed, broken, or silent for too long
    fn next(&mut self, wait: Duration) -> Option<Msg> {
        self.0.set_read_timeout(Some(wait)).ok()?; let (mut all, mut kind) = (vec![], 0);
        loop {
            let mut h = [0; 2]; self.0.read_exact(&mut h).ok()?; let (fin, op) = (h[0] & 0x80 != 0, h[0] & 15); let n = match h[1] & 127 { 126 => { let mut b = [0; 2]; self.0.read_exact(&mut b).ok()?; u16::from_be_bytes(b) as usize } 127 => { let mut b = [0; 8]; self.0.read_exact(&mut b).ok()?; u64::from_be_bytes(b) as usize } n => n as usize };
            if h[1] & 128 == 0 || n + all.len() > 4 << 20 { return None; } let mut m = [0; 4]; self.0.read_exact(&mut m).ok()?; let mut b = vec![0; n]; self.0.read_exact(&mut b).ok()?; for (i, x) in b.iter_mut().enumerate() { *x ^= m[i & 3]; }
            match op { 8 => { self.put(8, &[]); return None; } 9 => { self.put(10, &b)?; continue; } 10 => continue, 0 => {} k => kind = k } all.extend(b); if fin { return Some(if kind == 1 { Msg::Text(String::from_utf8(all).ok()?) } else { Msg::Bytes(all) }); }
        }
    }
}

// ---- found on the network ----
fn name(s: &str) -> Vec<u8> { let mut o = vec![]; for p in s.split('.') { o.push(p.len() as u8); o.extend(p.as_bytes()); } o.push(0); o }
/// the answer to "who is a BitChord device?"
fn here(id: &str, ip: Ipv4Addr, port: u16) -> Vec<u8> {
    let me = format!("PlayIsland.{SERVICE}"); let host = "playisland-island.local"; let mut o = vec![0, 0, 0x84, 0, 0, 0, 0, 4, 0, 0, 0, 0]; let mut add = |n: &str, t: u16, d: Vec<u8>| { o.extend(name(n)); o.extend(t.to_be_bytes()); o.extend([0, 1, 0, 0, 0, 60]); o.extend((d.len() as u16).to_be_bytes()); o.extend(d); };
    add(SERVICE, 12, name(&me)); let mut srv = vec![0, 0, 0, 0]; srv.extend(port.to_be_bytes()); srv.extend(name(host)); add(&me, 33, srv); let t = format!("id={id}"); let mut txt = vec![t.len() as u8]; txt.extend(t.as_bytes()); add(&me, 16, txt); add(host, 1, ip.octets().to_vec()); o
}
fn asked(b: &[u8]) -> bool { b.len() > 12 && b[2] & 0x80 == 0 && b.windows(9).any(|w| w == b"_bitchord") }
/// port 5353 is shared with Windows' own finder
fn shared_port() -> Option<UdpSocket> { unsafe {
    use std::os::windows::io::FromRawSocket; use windows::Win32::Networking::WinSock::*; let _ = UdpSocket::bind("127.0.0.1:0"); // starts Winsock
    let s = socket(AF_INET.0 as i32, SOCK_DGRAM, IPPROTO_UDP.0).ok()?; let on = 1i32.to_ne_bytes(); setsockopt(s, SOL_SOCKET, SO_REUSEADDR, Some(&on)); let a = SOCKADDR_IN { sin_family: AF_INET, sin_port: 5353u16.to_be(), ..Default::default() };
    if bind(s, &a as *const _ as *const SOCKADDR, std::mem::size_of::<SOCKADDR_IN>() as i32) != 0 { closesocket(s); return None; } Some(UdpSocket::from_raw_socket(s.0 as _))
} }
fn own_ips() -> Vec<Ipv4Addr> { ("", 0).to_socket_addrs().into_iter().flatten().chain((std::env::var("COMPUTERNAME").unwrap_or_default().as_str(), 0).to_socket_addrs().into_iter().flatten()).filter_map(|a| match a.ip() { IpAddr::V4(v) if !v.is_loopback() && !v.is_unspecified() => Some(v), _ => None }).collect() }
fn finder(id: String, port: u16) {
    let Some(s) = shared_port() else { return log("BitChord: the finder port is taken") }; let _ = s.set_read_timeout(Some(Duration::from_secs(10))); let mut joined: Vec<Ipv4Addr> = vec![]; let mut b = [0; 2048];
    loop {
        for ip in own_ips() { if !joined.contains(&ip) && s.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &ip).is_ok() { joined.push(ip); } }
        // only programs on this PC are answered: their question comes from one of its own addresses
        if let Ok((n, from)) = s.recv_from(&mut b) { if let IpAddr::V4(ip) = from.ip() { if own_ips().contains(&ip) && asked(&b[..n]) { let _ = s.send_to(&here(&id, ip, port), from); } } }
    }
}

// ---- who we are and whom we know ----
fn file() -> std::path::PathBuf { data_dir().join("bitchord.dat") }
fn known() -> Value { std::fs::read(file()).ok().and_then(|b| crate::needs::guard(&b, false)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
fn keep(v: &Value) { if !crate::needs::guard(v.to_string().as_bytes(), true).map_or(false, |b| std::fs::write(file(), b).is_ok()) { log("BitChord: the pairing could not be saved"); } }
pub fn paired() -> bool { let p = known()["key"].is_string(); KNOWN.store(p, Relaxed); p }
/// the last answer of `paired`, for a page that is drawn often
pub static KNOWN: AtomicBool = AtomicBool::new(false);
/// runs once BitChord plays, if it is paired, or when you ask to pair it
pub fn start(pair: bool) {
    if pair { PAIRING.store(true, Relaxed); small_thread("pairing ends", || { std::thread::sleep(Duration::from_secs(300)); PAIRING.store(false, Relaxed); }); } else if !paired() { return; } if UP.swap(true, Relaxed) { return; }
    small_thread("BitChord", || {
        let mut me = known(); if !me["id"].is_string() { let mut r = [0; 12]; let _ = SystemRandom::new().fill(&mut r); me = json!({ "id": r.iter().map(|b| format!("{b:02x}")).collect::<String>() }); keep(&me); } let id = me["id"].as_str().unwrap_or("").to_string();
        let Ok(l) = TcpListener::bind(("0.0.0.0", PORT)).or_else(|_| TcpListener::bind(("0.0.0.0", 0))) else { UP.store(false, Relaxed); return log("BitChord: no port to listen on") }; let port = l.local_addr().map_or(PORT, |a| a.port()); let i2 = id.clone(); small_thread("BitChord finder", move || finder(i2, port));
        for s in l.incoming().flatten() { // a connection from this PC to itself has the same address on both ends
            if s.peer_addr().ok().map(|a| a.ip()) != s.local_addr().ok().map(|a| a.ip()) { continue; } let id = id.clone(); small_thread("BitChord link", move || { let _ = serve(s, &id); }); }
    });
}
fn serve(s: TcpStream, id: &str) -> Option<()> {
    let mut w = Ws::accept(s)?; let Msg::Text(h) = w.next(Duration::from_secs(5))? else { return None }; let h: Value = serde_json::from_str(&h).ok()?; if h["t"] != "hello" { return None; } let peer = h["id"].as_str()?.to_string(); let cn = unb64(h["nonce"].as_str()?)?;
    let k = known(); let old = (k["peer"] == peer.as_str()).then(|| k["key"].as_str().and_then(unb64)).flatten(); let mut sn = [0; 16]; SystemRandom::new().fill(&mut sn).ok()?;
    w.text(json!({ "t": "hello", "v": 1, "id": id, "name": "PlayIsland", "platform": "windows", "form": "desktop", "app": env!("CARGO_PKG_VERSION"), "nonce": b64(&sn), "known": old.is_some() }))?;
    let mut ch = match w.next(Duration::from_secs(8))? {
        // not now: it asks again in 12 seconds
        Msg::Bytes(_) if !welcome() => { w.put(8, &[]); return None; }
        Msg::Bytes(b) => { let mut c = Channel::new(&old?, &cn, &sn); if c.open(&b).map_or(true, |v| v["t"] != "ready") { w.text(json!({ "t": "error", "code": "unpaired" })); return None; } w.put(2, &c.seal(&json!({ "t": "ready", "name": "PlayIsland" })))?; c }
        Msg::Text(t) => {
            let t: Value = serde_json::from_str(&t).ok()?; if t["t"] != "pair" { return None; } if !PAIRING.load(Relaxed) { w.text(json!({ "t": "error", "code": "declined", "message": "Press Connect in the PlayIsland settings first" })); return None; }
            let cp = unb64(t["pub"].as_str()?)?; let r = SystemRandom::new(); let mine = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &r).ok()?; let sp = mine.compute_public_key().ok()?; w.text(json!({ "t": "pair", "pub": b64(sp.as_ref()) }))?;
            let shared = agreement::agree_ephemeral(mine, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &cp), |s| s.to_vec()).ok()?; let scr = script(&peer, id, &cn, &sn, &cp, sp.as_ref()); ANSWER.store(0, Relaxed); send(Ev::Pair(Some(code(&shared, &scr))));
            let t0 = Instant::now(); while ANSWER.load(Relaxed) == 0 && t0.elapsed().as_secs() < 85 { std::thread::sleep(Duration::from_millis(100)); } let yes = ANSWER.swap(0, Relaxed) == 1; if !yes { send(Ev::Pair(None)); w.text(json!({ "t": "error", "code": "declined" })); return None; }
            let key = hkdf(&shared, &scr, "bitchord-connect/v1 key", 32); let mut c = Channel::new(&key, &cn, &sn); w.put(2, &c.seal(&json!({ "t": "ready", "name": "PlayIsland" })))?; let Msg::Bytes(b) = w.next(Duration::from_secs(8))? else { return None }; if c.open(&b)?["t"] != "ready" { return None; }
            keep(&json!({ "id": id, "peer": peer, "key": b64(&key) })); PAIRING.store(false, Relaxed); KNOWN.store(true, Relaxed); log("BitChord: paired"); send(Ev::Pair(None)); c
        }
    };
    // it sends its list only after a change; a volume message without a volume changes nothing, and it answers with all it knows
    let all = ch.seal(&json!({ "t": "control", "action": "volume" })); w.put(2, &all)?;
    let mut came = None; let t0 = Instant::now();
    loop {
        // a look without taking anything, so a message is never cut in two
        w.0.set_read_timeout(Some(Duration::from_millis(500))).ok()?; match w.0.peek(&mut [0; 1]) { Ok(0) => break, Ok(_) => {} Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => { if !crate::sys::LOCKED.load(Relaxed) && (came.is_some() || t0.elapsed().as_secs() > 8) { w.put(8, &[]); break; } continue; } Err(_) => break }
        let Some(Msg::Bytes(b)) = w.next(Duration::from_secs(10)) else { break }; let Some(v) = ch.open(&b) else { continue };
        match v["t"].as_str() { Some("ping") => { let p = ch.seal(&json!({ "t": "pong", "at": v["at"] })); w.put(2, &p)?; } Some("queue") => { if let Ok(mut l) = LIST.lock() { *l = rows(&v); } HAVE.store(ms(), Relaxed); if came.is_none() { log("BitChord: list received"); } came = Some(()); send(Ev::Upcoming); } _ => {} }
    }
    None
}
fn rows(v: &Value) -> (Vec<Row>, usize) { let s = |x: &Value| x.as_str().unwrap_or("").chars().take(300).collect::<String>(); (v["tracks"].as_array().into_iter().flatten().map(|t| Row { title: s(&t["title"]), artist: s(&t["artist"]), cover: s(&t["thumbnail"]) }).collect(), v["index"].as_u64().unwrap_or(0) as usize) }
/// where `title` is in the list, near the place BitChord named; the list may be some songs old
fn place(l: &(Vec<Row>, usize), title: &str) -> Option<usize> { let like = |r: &Row| !title.is_empty() && !r.title.is_empty() && (r.title.contains(title) || title.contains(&r.title)); (0..l.0.len()).filter(|i| like(&l.0[*i])).min_by_key(|i| (*i as i64 - l.1 as i64).abs() * 2 - (*i > l.1) as i64) }
/// what comes after this song; none = it is not in the list
pub fn after(title: &str) -> Option<Vec<Row>> { let l = LIST.lock().ok()?; let i = place(&l, title)?; Some(l.0.iter().skip(i + 1).take(crate::queue::ROWS).cloned().collect()) }
/// the address of the cover of the song that plays, if this is it
pub fn cover_of(title: &str) -> Option<String> { let l = LIST.lock().ok()?; let i = place(&l, title)?; Some(l.0[i].cover.clone()).filter(|c| !c.is_empty()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn letters_for_bytes_and_back() { for b in [&b""[..], b"a", b"ab", b"abc", &[0, 255, 127, 3]] { assert_eq!(unb64(&b64(b)).unwrap(), b); } assert_eq!(b64(b"Man!"), "TWFuIQ=="); assert!(unb64("*").is_none()); }
    #[test] fn a_frame_opens_once_and_only_whole() { let (k, c, s) = ([7; 32], [1; 16], [2; 16]); let mut a = Channel::new(&k, &c, &s); let mut b = Channel::new(&k, &c, &s); std::mem::swap(&mut b.send, &mut b.get); let f = a.seal(&json!({ "t": "ready" })); let mut bad = f.clone(); bad[12] ^= 1; assert!(b.open(&bad).is_none()); assert_eq!(b.open(&f).unwrap()["t"], "ready"); assert!(b.open(&f).is_none() && b.open(&[1; 5]).is_none()); }
    #[test] fn the_list_after_the_song_that_plays() { let v = json!({ "t": "queue", "index": 1, "tracks": [{ "title": "One" }, { "title": "Two", "artist": "A", "thumbnail": "u" }, { "title": "Three" }] }); *LIST.lock().unwrap() = rows(&v); assert_eq!(after("Two").unwrap().iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Three"]); assert_eq!(after("One").unwrap().len(), 2); assert_eq!(cover_of("Two").as_deref(), Some("u")); assert_eq!(cover_of("Three"), None); assert!(after("Four").is_none() && after("").is_none()); LIST.lock().unwrap().0.clear(); assert!(after("Two").is_none()); }
    #[test] fn it_is_there_only_when_nobody_waits_for_lyrics() { assert!(!wanted(false, 10_000, 0, 0)); assert!(wanted(false, 15_001, 0, 0)); assert!(!wanted(false, 99_000, 0, 15_500)); assert!(!wanted(false, 101_000, 100_000, 15_500)); assert!(wanted(false, 115_001, 100_000, 15_500)); assert!(wanted(true, 0, 0, 9)); }
    #[test] fn only_their_question_is_answered() { let q = [&[0u8; 12][..], &name(SERVICE), &[0, 12, 0, 1]].concat(); assert!(asked(&q)); assert!(!asked(&here("x", Ipv4Addr::LOCALHOST, 1))); assert!(!asked(&[0; 40])); }
    /// waits for BitChord's own code, run by node (see the notes in DECISIONS.md)
    #[test] #[ignore] fn real_link() { assert!(std::env::var_os("FAKELOCK_DATA").is_some()); let r = channel(); start(true); let t = Instant::now(); let mut n = 0; while t.elapsed().as_secs() < 32 { match r.recv_timeout(Duration::from_secs(1)) { Ok(Ev::Pair(Some(c))) => { println!("code {c}"); answer(true); } Ok(Ev::Upcoming) => { n += 1; println!("next {:?}", after("One").map(|v| v.into_iter().map(|r| r.title).collect::<Vec<_>>())); if n == 1 { SONG.store(ms() - 11_000, Relaxed); HAVE.store(0, Relaxed); } } _ => {} } } }
}
