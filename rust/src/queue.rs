//! "Playing Next". ytm-rs saves its song list in data/app.ron about every 30 s while it plays; this reads it and never writes. BitChord tells it over its Connect feature (connect.rs). Other music apps have no list to read.
use crate::{events::*, util::*};
use std::{hash::*, io::Read, path::Path};
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub title: String, pub artist: String, pub cover: String }
pub const ROWS: usize = 8;

/// the text of "session" in the RON map, without its escapes
fn session(ron: &str) -> Option<String> {
    let s = &ron[ron.find("\"session\"")? + 9..]; let mut c = s[s.find('"')? + 1..].chars(); let mut o = String::new();
    loop { match c.next()? { '"' => return Some(o), '\\' => match c.next()? {
        'n' => o.push('\n'), 't' => o.push('\t'), 'r' => o.push('\r'), '0' => o.push('\0'), 'x' => { let h: String = c.by_ref().take(2).collect(); o.push(u8::from_str_radix(&h, 16).ok()? as char) }
        'u' => { let h: String = c.by_ref().skip(1).take_while(|c| *c != '}').collect(); o.push(char::from_u32(u32::from_str_radix(&h, 16).ok()?)?) } k => o.push(k) }, k => o.push(k) } }
}
/// the songs after the one that plays. The saved place can be up to 30 s old, so the title decides; a title that is not in the list means the list is not the one that plays
pub fn after(ron: &str, title: &str) -> Option<Vec<Row>> {
    let j: serde_json::Value = serde_json::from_str(&session(ron)?).ok()?; let q = j["queue"].as_array()?; let at = j["index"].as_u64()? as i64;
    let i = (0..q.len()).filter(|i| q[*i]["title"] == title).min_by_key(|i| (*i as i64 - at).abs() * 2 - (*i as i64 > at) as i64)?;
    Some(q[i + 1..].iter().take(ROWS).map(|x| {
        let who: Vec<&str> = x["artists"].as_array().map_or(vec![], |a| a.iter().filter_map(|a| a["name"].as_str()).collect()); let t = x["thumbs"].as_array(); let t = t.and_then(|t| t.iter().find(|t| t["width"].as_u64() >= Some(100)).or(t.last()));
        Row { title: x["title"].as_str().unwrap_or("").into(), artist: who.join(", "), cover: t.and_then(|t| t["url"].as_str()).unwrap_or("").into() }
    }).collect())
}
/// a cover: what ytm-rs has saved (its file name is a hash of the address), else from Google's picture servers
fn cover(dir: &Path, url: &str) -> Option<Vec<u8>> {
    let mut h = std::collections::hash_map::DefaultHasher::new(); url.hash(&mut h); if let Ok(b) = std::fs::read(dir.join("thumbs").join(format!("{:016x}", h.finish()))) { return Some(b); }
    let host = url.strip_prefix("https://")?.split('/').next()?; if !["googleusercontent.com", "ytimg.com", "ggpht.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}"))) { return None; }
    let mut v = vec![]; ureq::get(url).timeout(std::time::Duration::from_secs(8)).call().ok()?.into_reader().take(400_000).read_to_end(&mut v).ok()?; Some(v)
}
/// reads the list on its own thread: first the names, then once more with the covers
pub fn look(app: &str, title: &str) {
    if app.to_lowercase().contains("bitchord") {
        let v = crate::connect::after(title).unwrap_or_default(); let title = title.to_string();
        return small_thread("queue", move || { send(Ev::Queue(title.clone(), v.iter().map(|r| (r.clone(), None)).collect())); if v.is_empty() { return; } let v = v.into_iter().map(|r| { let c = cover(Path::new(""), &r.cover); (r, c) }).collect(); send(Ev::Queue(title, v)); });
    }
    let Some((_, exe)) = crate::sys::window_of(app).filter(|_| app.eq_ignore_ascii_case("ytm-rs.exe")) else { return send(Ev::Queue(title.into(), vec![])) }; let title = title.to_string();
    small_thread("queue", move || {
        let dir = Path::new(&exe).with_file_name("data"); let v = std::fs::read_to_string(dir.join("app.ron")).ok().and_then(|s| after(&s, &title)).unwrap_or_default();
        send(Ev::Queue(title.clone(), v.iter().map(|r| (r.clone(), None)).collect())); if v.is_empty() { return; }
        let v = v.into_iter().map(|r| { let c = cover(&dir, &r.cover); (r, c) }).collect(); send(Ev::Queue(title, v));
    });
}
#[cfg(test)]
#[test] fn the_list_after_the_song() {
    let ron = r#"{ "a": "1", "session": "{\"queue\":[{\"title\":\"One\"},{\"title\":\"Two \\\"x\\\"\",\"artists\":[{\"name\":\"A\"},{\"name\":\"B\"}],\"thumbs\":[{\"url\":\"s\",\"width\":60},{\"url\":\"m\",\"width\":120}]},{\"title\":\"It\'s\"},{\"title\":\"One\"},{\"title\":\"End\"}],\"index\":0}", "b": "2" }"#;
    let t = |s: &str| after(ron, s).map(|v| v.into_iter().map(|r| r.title).collect::<Vec<_>>()); assert_eq!(t("One").unwrap(), ["Two \"x\"", "It's", "One", "End"]); assert_eq!(t("End").unwrap().len(), 0); assert!(t("Other").is_none()); assert!(after("{}", "One").is_none());
    let r = &after(ron, "One").unwrap()[0]; assert_eq!((r.artist.as_str(), r.cover.as_str()), ("A, B", "m"));
}
