//! The sound mode and the batteries of earbuds. Each make has a Bluetooth channel and a language of its own: Galaxy Buds,
//! Redmi and Xiaomi buds, Soundcore. Sent are only the greeting the buds want, questions about their state, and the mode you
//! pick on the island. The thread sleeps in `recv` until the buds say something.
use crate::{events::{send, Ev}, util::*};
use std::sync::Mutex;
use windows::{core::*, Devices::Bluetooth::*, Win32::Devices::Bluetooth::SOCKADDR_BTH, Win32::Networking::WinSock::{self, *}};
const BTH: u16 = 32;   // the Bluetooth address family
/// modes as the island numbers them (the numbers of Galaxy Buds)
pub const MODES: [&str; 4] = ["ANC off", "ANC", "Ambient", "Adaptive"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Samsung, Redmi, Soundcore }
/// whose language these buds speak, by their name
pub fn kind(name: &str) -> Option<Kind> {
    let n = name.to_lowercase(); let has = |l: &[&str]| l.iter().any(|k| n.contains(k));
    if n.contains("buds") && has(&["redmi", "xiaomi"]) { Some(Kind::Redmi) } else if n.contains("soundcore") && !has(&["motion", "flare", "boom", "select", "rave", "speaker"]) { Some(Kind::Soundcore) } else if n.contains("buds") && !has(&["pixel", "oneplus", "oppo", "realme", "nothing", "cmf", "jbl", "jlab", "huawei", "honor", "vivo", "sony", "linkbuds", "beats", "bose", "jabra", "edifier", "earfun", "tozo", "qcy", "skullcandy", "echo", "moto"]) { Some(Kind::Samsung) } else { None }
}
/// battery left, right and case in %, None when the buds do not know it
pub type Power = [Option<u8>; 3];
/// what the island hears about buds: their mode (true: it was so before, no news), batteries, a mode they did not take, the channel closed
pub enum Heard { Mode(u8, bool), Power(Power), No, Gone }
#[derive(PartialEq, Debug)]
enum Said { Mode(u8), Power(Power), Step(&'static str) }

/// one open channel: what has to be remembered to talk on it
struct Link { kind: Kind, seq: u8, /// Soundcore: the model number, the last sound settings, the mode asked for
    model: u16, body: Vec<u8>, want: u8 }
struct Open { name: String, sock: usize, link: Link, now: Option<u8>, want: Option<u8> }
static OPEN: Mutex<Vec<Open>> = Mutex::new(vec![]);
fn put(sock: usize, m: &[u8]) -> bool { m.is_empty() || unsafe { WinSock::send(SOCKET(sock), m, SEND_RECV_FLAGS(0)) > 0 } }

fn crc(d: &[u8]) -> u16 { d.iter().fold(0, |c, b| (0..8).fold(c ^ (*b as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 })) }
/// Galaxy Buds: FD, size and flags (2 bytes), id, payload, checksum (2 bytes), DD
fn msg(id: u8, p: &[u8]) -> Vec<u8> { let mut d = vec![id]; d.extend(p); let c = crc(&d); let mut m = vec![0xFD]; m.extend(((d.len() + 2) as u16).to_le_bytes()); m.extend(d); m.extend(c.to_le_bytes()); m.push(0xDD); m }
/// Redmi: FE DC BA, type (0x40: a question), what, size (2 bytes), [0 in an answer], number, payload, EF
fn redmi(kind: u8, op: u8, seq: u8, p: &[u8]) -> Vec<u8> { let answer = kind & 0x40 == 0; let mut m = vec![0xFE, 0xDC, 0xBA, kind, op]; m.extend((p.len() as u16 + 1 + answer as u16).to_be_bytes()); if answer { m.push(0); } m.push(seq); m.extend(p); m.push(0xEF); m }
/// Soundcore: 08 EE 00 00 00 (09 FF 00 00 01 from the buds), command (2 bytes), size of it all (2 bytes), payload, sum
fn core(head: [u8; 5], cmd: [u8; 2], p: &[u8]) -> Vec<u8> { let mut m = head.to_vec(); m.extend(cmd); m.extend((p.len() as u16 + 10).to_le_bytes()); m.extend(p); m.push(m.iter().fold(0u8, |a, b| a.wrapping_add(*b))); m }
const TO: [u8; 5] = [8, 0xEE, 0, 0, 0]; const FROM: [u8; 5] = [9, 0xFF, 0, 0, 1];

/// The answer Redmi buds want to their greeting: a fixed block under the cipher of Bluetooth pairing (SAFER+ with the extra
/// addition in round 3, "A'r" in the Bluetooth core specification), their 16 bytes being the key
fn answer(key: [u8; 16]) -> [u8; 16] {
    let pow = |e: u32| (0..e).fold(1u32, |a, _| a * 45 % 257); let exp: Vec<u8> = (0..256).map(|i| pow(i) as u8).collect(); let mut log = [0u8; 256]; for (i, e) in exp.iter().enumerate() { log[*e as usize] = i as u8; }
    let text: [u8; 16] = *b"\x11\x22\x33\x33\x22\x11\x11\x22\x33\x33\x22\x11\x11\x22\x33\x33"; let xor = |i: usize| i % 4 == 0 || i % 4 == 3;
    // `flip`: the places that add and the places that xor change roles
    let mix = |a: &mut [u8; 16], b: &[u8; 16], flip: bool| for i in 0..16 { a[i] = if xor(i) != flip { a[i] ^ b[i] } else { a[i].wrapping_add(b[i]) }; };
    let mut key = key; key[15] ^= 6; let mut reg = [0u8; 17]; reg[..16].copy_from_slice(&key); reg[16] = key.iter().fold(0, |a, b| a ^ b); let mut keys = vec![key];
    for n in 1..17usize { for r in &mut reg { *r = r.rotate_left(3); } keys.push(std::array::from_fn(|i| reg[(n + i) % 17].wrapping_add(pow(pow((17 * (n + 1) + i + 1) as u32)) as u8))); }
    let mut c = text;
    for r in 0..8 {
        if r == 2 { mix(&mut c, &text, false); } mix(&mut c, &keys[2 * r], false); for i in 0..16 { c[i] = if xor(i) { exp[c[i] as usize] } else { log[c[i] as usize] }; } mix(&mut c, &keys[2 * r + 1], true);
        for n in 0..4 { for p in c.chunks_mut(2) { let s = p[0].wrapping_add(p[1]); p[0] = p[0].wrapping_add(s); p[1] = s; } if n < 3 { let d = c; for (i, k) in [8, 11, 12, 15, 2, 1, 6, 5, 10, 9, 14, 13, 0, 7, 4, 3].into_iter().enumerate() { c[i] = d[k]; } } }
    }
    mix(&mut c, &keys[16], false); c
}

/// where a Soundcore model keeps things in its state: the sound settings (place, size), the case battery (place, full), full of a bud, what is added to a level
struct Place { mode: Option<(usize, usize)>, case: Option<(usize, u32)>, full: u32, more: u32 }
fn place(model: u16) -> Option<Place> {
    let p = |mode, case, full, more| Some(Place { mode, case, full, more });
    match model {
        3933 | 3939 => p(Some((114, 4)), None, 5, 0), 3936 => p(Some((117, 6)), Some((124, 10)), 5, 0), 3947 => p(Some((126, 7)), Some((139, 5)), 5, 0), 3952 => p(Some((121, 6)), Some((130, 5)), 5, 0), 3953 => p(Some((121, 6)), None, 5, 0),
        3955 => p(Some((119, 7)), Some((37, 5)), 5, 0), 3957 => p(Some((119, 7)), Some((37, 10)), 10, 1), 3959 => p(Some((64, 7)), None, 10, 0), 3909 | 3926 | 3930 | 3931 | 3944 | 3945 | 3948 | 3949 | 3951 | 3968 => p(None, None, 5, 0), 3954 => p(None, None, 100, 0), _ => None,
    }
}
fn percent(b: Option<&u8>) -> Option<u8> { b.copied().filter(|b| (1..=100).contains(b)) }
impl Link {
    fn new(kind: Kind) -> Self { Link { kind, seq: 0, model: 0, body: vec![], want: 0 } }
    fn redmi(&mut self, op: u8, p: &[u8]) -> Vec<u8> { self.seq = self.seq.wrapping_add(1); redmi(0xC4, op, self.seq, p) }
    /// what opens the talk
    fn hello(&mut self) -> Vec<u8> { match self.kind { Kind::Samsung => vec![], Kind::Redmi => { let mut p = [0x5A; 17]; p[0] = 1; self.redmi(0x50, &p) } Kind::Soundcore => [core(TO, [1, 5], &[]), core(TO, [1, 1], &[])].concat() } }
    /// asks for the batteries. Galaxy Buds tell them by themselves
    fn poll(&mut self) -> Vec<u8> { match self.kind { Kind::Samsung => vec![], Kind::Redmi => self.redmi(2, &[0xFF; 4]), Kind::Soundcore => core(TO, [1, 1], &[]) } }
    /// asks for a mode; None while that is not possible
    fn ask(&mut self, mode: u8) -> Option<Vec<u8>> {
        match self.kind {
            Kind::Samsung => Some(msg(120, &[mode])), Kind::Redmi => Some(self.redmi(8, &[2, 4, mode])),
            // the mode travels with your other sound settings: those go back as they came
            Kind::Soundcore => { let b = [2, 0, 1].get(mode as usize)?; if self.body.is_empty() { return None; } let mut p = self.body.clone(); p[0] = *b; if self.model == 3959 { p[2] = *b; } self.want = mode; Some(core(TO, [6, 0x81], &p)) }
        }
    }
    /// takes the whole messages out of `b` and leaves an unfinished one; what they say, and what to send back
    fn feed(&mut self, b: &mut Vec<u8>) -> (Vec<Said>, Vec<u8>) {
        let (mut out, mut back) = (vec![], vec![]); let head: &[u8] = match self.kind { Kind::Samsung => &[0xFD], Kind::Redmi => &[0xFE, 0xDC, 0xBA], Kind::Soundcore => &FROM };
        loop {
            let i = (0..b.len()).find(|i| head.iter().zip(&b[*i..]).all(|(a, b)| a == b)).unwrap_or(b.len()); b.drain(..i); if b.len() < 9.min(head.len() + 4) { return (out, back); }
            // size of the whole message
            let (n, good) = match self.kind { Kind::Samsung => ((u16::from_le_bytes([b[1], b[2]]) & 0x3FF) as usize + 4, 7), Kind::Redmi => (u16::from_be_bytes([b[5], b[6]]) as usize + 8, 9), Kind::Soundcore => (u16::from_le_bytes([b[7], b[8]]) as usize, 10) };
            if n < good || n > 2048 { b.remove(0); continue; } if b.len() < n { return (out, back); } let m = b[..n].to_vec();
            let whole = match self.kind { Kind::Samsung => m[n - 1] == 0xDD && crc(&m[3..n - 3]) == u16::from_le_bytes([m[n - 3], m[n - 2]]), Kind::Redmi => m[n - 1] == 0xEF, Kind::Soundcore => m[..n - 1].iter().fold(0u8, |a, b| a.wrapping_add(*b)) == m[n - 1] };
            if !whole { b.remove(0); continue; } b.drain(..n);
            match self.kind { Kind::Samsung => if m[2] & 0x20 == 0 { Self::samsung(m[3], &m[4..n - 3], &mut out) }, Kind::Redmi => self.xiaomi(&m, &mut out, &mut back), Kind::Soundcore => self.soundcore([m[5], m[6]], &m[9..n - 1], &mut out, &mut back) }
        }
    }
    fn samsung(id: u8, p: &[u8], out: &mut Vec<Said>) {
        let mut power = |i: usize, case: usize| if p.len() > case { out.push(Said::Power([percent(p.get(i)), percent(p.get(i + 1)), percent(p.get(case))])) };
        match id { 97 => { power(2, 7); if let Some(m) = p.get(12).filter(|m| **m < 4) { out.push(Said::Mode(*m)) } } 96 => power(1, 6), 119 => if let Some(m) = p.first().filter(|m| **m < 4) { out.push(Said::Mode(*m)) }, _ => {} }
    }
    fn xiaomi(&mut self, m: &[u8], out: &mut Vec<Said>, back: &mut Vec<u8>) {
        let asks = m[3] & 0x40 != 0; let at = if asks { 7 } else { 8 }; if m.len() < at + 2 { return; } let (op, seq, p) = (m[4], m[at], &m[at + 1..m.len() - 1]);
        let ok = |p: &[u8]| redmi(4, op, seq, p); let mode = |m: Option<&u8>, out: &mut Vec<Said>| if let Some(m) = m.filter(|m| **m < 3) { out.push(Said::Mode(*m)) };
        // the high bit of a battery: it is charging; 255: not there
        let power = |v: &[u8], out: &mut Vec<Said>| if v.len() >= 3 { out.push(Said::Power(std::array::from_fn(|i| if v[i] == 255 { None } else { percent(Some(&(v[i] & 127))) }))) };
        match (op, asks) {
            (0x50, false) => { out.push(Said::Step("greeting answered")); back.extend(self.redmi(0x51, &[1, 0])) }
            (0x50, true) => if let Some(k) = p.get(1..17) { let mut a = vec![1]; a.extend(answer(k.try_into().unwrap())); back.extend(ok(&a)); },
            (0x51, true) => { out.push(Said::Step("greeting done")); back.extend(ok(&[1])); back.extend(self.redmi(2, &[0xFF; 4])); back.extend(self.redmi(9, &[0xFF; 4])); }
            // a mode was asked for: look which one it is now
            (8, false) => back.extend(self.redmi(9, &[0xFF; 4])),
            (2 | 9 | 0x0E | 0xF4, _) => {
                // a row of: size, what, value
                let mut i = 0; while let Some(v) = p.get(i).and_then(|n| p.get(i + 1..i + 1 + *n as usize)) { match (op, v) { (2, [7, v @ ..]) | (0x0E, [0, v @ ..]) => power(v, out), (9, [9, v @ ..]) | (0x0E, [4, v @ ..]) | (0xF4, [_, 0x0B, v @ ..]) => mode(v.first(), out), _ => {} } i += v.len() + 1; }
                if asks { back.extend(ok(&[])); }
            }
            _ => {}
        }
    }
    fn soundcore(&mut self, cmd: [u8; 2], p: &[u8], out: &mut Vec<Said>, back: &mut Vec<u8>) {
        let model = |s: Option<&[u8]>| s.and_then(|s| std::str::from_utf8(s).ok()).and_then(|s| s.parse().ok()).filter(|m| place(*m).is_some()); let had = self.model;
        let mode = |b: u8| match b { 0 => Some(1), 1 => Some(2), 2 => Some(0), _ => None };
        match cmd {
            [1, 5] => { if let Some(m) = model(p.get(10..14)) { self.model = m; } if self.model != had { out.push(Said::Step("model known")); back.extend(core(TO, [1, 1], &[])); } }
            [1, 1] => {
                if let Some(m) = model(p.get(16..20)) { self.model = m; } let Some(w) = place(self.model) else { return };
                let level = |b: Option<&u8>, full: u32| b.and_then(|b| percent(Some(&((*b as u32 + w.more) * 100 / full).min(255).try_into().unwrap_or(0)))); out.push(Said::Power([level(p.get(2), w.full), level(p.get(3), w.full), w.case.and_then(|(i, f)| level(p.get(i), f))]));
                if let Some(b) = w.mode.and_then(|(i, n)| p.get(i..i + n)) { if let Some(m) = mode(b[0]) { self.body = b.to_vec(); out.push(Said::Mode(m)); } }
            }
            [6, 1] if place(self.model).is_some() && (4..=7).contains(&p.len()) => if let Some(m) = mode(p[0]) { self.body = p.to_vec(); out.push(Said::Mode(m)); },
            // they took it. Ask for the whole state too: it corrects the island if they did not
            [6, 0x81] if !self.body.is_empty() => { self.body[0] = [2, 0, 1, 0][self.want as usize & 3]; out.push(Said::Mode(self.want)); back.extend(core(TO, [1, 1], &[])); }
            // a level changed
            [1, 3] | [1, 4] => back.extend(core(TO, [1, 1], &[])), _ => {}
        }
    }
}
/// asks the buds for a mode. They answer with the mode they are in; without that answer the slider goes back
pub fn set(name: &str, mode: u8) {
    let name = name.to_string();
    small_thread("buds set", move || {
        if let Some(o) = OPEN.lock().unwrap().iter_mut().find(|o| o.name == name) { o.want = Some(mode); if let Some(m) = o.link.ask(mode) { put(o.sock, &m); } }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let no = OPEN.lock().unwrap().iter().any(|o| o.name == name && o.want == Some(mode) && o.now != Some(mode)); if no { log(&format!("buds: mode {mode} was not taken")); send(Ev::Hear(name, Heard::No)); }
    });
}
/// looks the batteries up again
pub fn battery(name: &str) { let name = name.to_string(); small_thread("buds battery", move || if let Some(o) = OPEN.lock().unwrap().iter_mut().find(|o| o.name == name) { let m = o.link.poll(); put(o.sock, &m); }); }
/// opens the channel and calls `f` for each message until it closes; Err when it does not open
fn listen(addr: u64, name: &str, kind: Kind, service: GUID, mut f: impl FnMut(Said)) -> std::result::Result<(), WSA_ERROR> {
    unsafe {
        let mut w = WSADATA::default(); WSAStartup(0x202, &mut w); let s = socket(BTH as i32, SOCK_STREAM, 3).map_err(|_| WSAGetLastError())?;
        let a = SOCKADDR_BTH { addressFamily: BTH, btAddr: addr, serviceClassId: service, port: 0 };
        if connect(s, &a as *const _ as *const SOCKADDR, std::mem::size_of_val(&a) as i32) != 0 { let e = WSAGetLastError(); closesocket(s); return Err(e); }
        let mut link = Link::new(kind); put(s.0, &link.hello()); OPEN.lock().unwrap().push(Open { name: name.into(), sock: s.0, link, now: None, want: None }); log(&format!("buds: {kind:?} channel open"));
        let (mut b, mut t) = (vec![], [0u8; 1024]);
        loop {
            let n = recv(s, &mut t, SEND_RECV_FLAGS(0)); if n <= 0 { break; } b.extend_from_slice(&t[..n as usize]);
            let said = { let mut o = OPEN.lock().unwrap(); let Some(o) = o.iter_mut().find(|o| o.sock == s.0) else { break }; let (said, back) = o.link.feed(&mut b); put(s.0, &back); for x in &said { if let Said::Mode(m) = x { o.now = Some(*m); } } said }; said.into_iter().for_each(&mut f);
        }
        OPEN.lock().unwrap().retain(|o| o.sock != s.0); closesocket(s); Ok(())
    }
}
/// the channel to open. Soundcore: each model has its own, all with the same beginning; older ones use the serial port
fn service(d: &BluetoothDevice, kind: Kind) -> GUID {
    let own = 0x0cf12d31_fac3_4553_bd80_d6832e700000u128;
    match kind {
        Kind::Samsung => GUID::from_u128(0x2e73a4ad_332d_41fc_90e2_16bef06523f2), Kind::Redmi => GUID::from_u128(0x0000fd2d_0000_1000_8000_00805f9b34fb),
        Kind::Soundcore => d.GetRfcommServicesAsync().and_then(|s| s.get()).and_then(|s| s.Services()).ok().and_then(|l| l.into_iter().filter_map(|s| s.ServiceId().and_then(|i| i.Uuid()).ok()).find(|g| g.to_u128() >> 20 == own >> 20)).unwrap_or(GUID::from_u128(0x00001101_0000_1000_8000_00805f9b34fb)),
    }
}
/// follows these buds until they disconnect; blocks its thread. `name` is what the island calls them
pub fn follow(id: &str, name: &str) {
    static BUSY: Mutex<Vec<u64>> = Mutex::new(vec![]); let Some(kind) = kind(name) else { return };
    let Ok(d) = BluetoothDevice::FromIdAsync(&HSTRING::from(id)).and_then(|d| d.get()) else { return }; let Ok(addr) = d.BluetoothAddress() else { return };
    { let mut b = BUSY.lock().unwrap(); if b.contains(&addr) { return; } b.push(addr); }
    let mut tries = 0;
    // only while they are connected: opening the channel of absent buds would pull them off the phone
    while tries < 10 && d.ConnectionStatus().map_or(false, |s| s == BluetoothConnectionStatus::Connected) {
        let mut first = true;
        match listen(addr, name, kind, service(&d, kind), |s| match s { Said::Mode(m) => { tries = 0; if first { log(&format!("buds: mode {m}")); } send(Ev::Hear(name.into(), Heard::Mode(m, std::mem::take(&mut first)))); } Said::Power(p) => send(Ev::Hear(name.into(), Heard::Power(p))), Said::Step(s) => log(&format!("buds: {s}")) }) {
            // the island may have shown these in place of others that are still here
            Ok(()) => { send(Ev::Hear(name.into(), Heard::Gone)); for o in OPEN.lock().unwrap().iter() { if let Some(m) = o.now { send(Ev::Hear(o.name.clone(), Heard::Mode(m, true))); } } }
            // 10048: the app of the maker has the channel. Anything else, again and again: they do not have this channel
            Err(e) => { if tries == 0 { log(&format!("buds: no sound mode, error {}", e.0)); } if e != WSAEADDRINUSE && tries >= 2 { break; } }
        }
        tries += 1; std::thread::sleep(std::time::Duration::from_secs(3));
    }
    BUSY.lock().unwrap().retain(|a| *a != addr);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn all(l: &mut Link, m: &[u8]) -> (Vec<Said>, Vec<u8>) { let (mut b, mut said, mut back) = (vec![], vec![], vec![]); for c in m.chunks(7) { b.extend_from_slice(c); let (s, r) = l.feed(&mut b); said.extend(s); back.extend(r); } assert!(b.is_empty()); (said, back) }
    #[test] fn names_tell_the_make() {
        for (n, k) in [("Redmi Buds 5 Pro", Some(Kind::Redmi)), ("Buds4 Pro", Some(Kind::Samsung)), ("soundcore Liberty 4 NC", Some(Kind::Soundcore)), ("Soundcore Motion+", None), ("AirPods Pro", None), ("Pixel Buds Pro", None), ("Lam's Buds4 Pro", Some(Kind::Samsung)), ("Redmi Note 13", None)] { assert_eq!(kind(n), k, "{n}"); }
    }
    #[test] fn galaxy_buds_from_a_broken_up_stream() {
        assert_eq!(crc(b"123456789"), 0x31C3); assert_eq!(msg(120, &[1]), [0xFD, 4, 0, 120, 1, 0xD1, 0x91, 0xDD]);
        let mut start = [0u8; 40]; (start[2], start[3], start[7], start[12]) = (90, 0, 55, 1); let mut m = vec![0, 0x11]; m.extend(msg(97, &start)); m.extend(msg(242, &[0xFD; 30]));
        let mut bad = msg(119, &[2]); bad[4] = 1; m.extend(bad); m.extend(msg(119, &[9])); m.extend(msg(119, &[3, 0x11, 1, 0, 3, 0x0c, 1, 0, 3, 0, 2]));   // the last one as Buds4 Pro sent it
        assert_eq!(all(&mut Link::new(Kind::Samsung), &m).0, [Said::Power([Some(90), None, Some(55)]), Said::Mode(1), Said::Mode(3)]);
    }
    #[test] fn redmi_buds_get_their_greeting() {
        // both answers were worked out apart from this code
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>(); assert_eq!(hex(&answer(std::array::from_fn(|i| i as u8))), "8713913c41434e091cad794a1b5d95c4"); assert_eq!(hex(&answer(std::array::from_fn(|i| 255 - i as u8 * 13))), "8fa318aa29e3f591d8d2e03973567837");
        let mut l = Link::new(Kind::Redmi); assert_eq!(l.hello()[..9], [0xFE, 0xDC, 0xBA, 0xC4, 0x50, 0, 18, 1, 1]);
        assert_eq!(all(&mut l, &redmi(4, 0x50, 1, &[1; 17])).1, redmi(0xC4, 0x51, 2, &[1, 0]));
        let mut k = vec![1]; k.extend(0..16); let r = all(&mut l, &redmi(0xC0, 0x50, 9, &k)).1; assert_eq!((r[3], r[4], r[7], r[8], r[9], r[10], r.len()), (4, 0x50, 0, 9, 1, 0x87, 27));
        assert_eq!(all(&mut l, &redmi(0xC0, 0x51, 10, &[1])).1, [redmi(4, 0x51, 10, &[1]), redmi(0xC4, 2, 3, &[0xFF; 4]), redmi(0xC4, 9, 4, &[0xFF; 4])].concat());
        assert_eq!(all(&mut l, &redmi(4, 2, 3, &[5, 1, 1, 2, 3, 4, 4, 7, 80, 0x80 | 75, 255])).0, [Said::Power([Some(80), Some(75), None])]);
        assert_eq!(all(&mut l, &redmi(4, 9, 4, &[2, 9, 2])).0, [Said::Mode(2)]); assert_eq!(l.ask(1).unwrap(), redmi(0xC4, 8, 5, &[2, 4, 1]));
        let (s, r) = all(&mut l, &redmi(0xC7, 0x0E, 7, &[4, 0, 80, 74, 60, 2, 4, 1])); assert_eq!(s, [Said::Power([Some(80), Some(74), Some(60)]), Said::Mode(1)]); assert_eq!(r, redmi(4, 0x0E, 7, &[]));
        assert_eq!(all(&mut l, &redmi(0xC7, 0xF4, 8, &[4, 0, 0x0B, 0, 1])).0, [Said::Mode(0)]); all(&mut l, &redmi(0xC7, 0xF4, 8, &[200, 0])); all(&mut l, &redmi(0xC7, 0x0E, 8, &[0, 0, 0]));
    }
    #[test] fn soundcore_keeps_your_other_settings() {
        // the state of a Liberty 4 NC with invented values at the places that are read
        let mut l = Link::new(Kind::Soundcore); assert!(l.ask(1).is_none()); let mut p = vec![0u8; 159]; (p[2], p[3], p[139]) = (4, 5, 2); p[16..32].copy_from_slice(b"3947000000000000"); p[126..133].copy_from_slice(&[2, 0x50, 1, 0, 1, 1, 3]);
        assert_eq!(all(&mut l, &core(FROM, [1, 1], &p)).0, [Said::Power([Some(80), Some(100), Some(40)]), Said::Mode(0)]);
        assert_eq!(l.ask(2).unwrap(), core(TO, [6, 0x81], &[1, 0x50, 1, 0, 1, 1, 3])); assert!(l.ask(3).is_none()); assert_eq!(all(&mut l, &core(FROM, [6, 0x81], &[])).0, [Said::Mode(2)]);
        assert_eq!(all(&mut l, &core(FROM, [6, 1], &[0, 0x20, 1, 0, 1, 1, 3])).0, [Said::Mode(1)]); assert_eq!(l.ask(0).unwrap()[9..11], [2, 0x20]);
        let mut l = Link::new(Kind::Soundcore); assert!(all(&mut l, &core(FROM, [1, 1], &[1; 20])).0.is_empty()); assert!(all(&mut l, &core(FROM, [6, 1], &[0; 6])).0.is_empty());
    }
}
