//! A large cover. Some players give Windows only a thumbnail; on the whole lock screen that is a blur. The song is looked up once, by title and artist.
use crate::{events::*, util::*};
use std::io::Read;
/// smaller than this it is worth to look
pub const SMALL: u32 = 700;
fn plain(s: &str) -> String { let s = s.to_lowercase(); let s = s.split(['(', '[']).next().unwrap_or(""); let s = s.split(" feat").next().unwrap_or(s).split(" - ").next().unwrap_or(s); s.chars().filter(|c| c.is_alphanumeric()).collect() }
/// the best of Apple's answers: the same title and an artist in common. Another length is no reason to refuse it (a player often has another cut),
/// it only decides between several: first the title word for word, then the nearest length
pub fn pick(j: &serde_json::Value, title: &str, artist: &str, end: f64) -> Option<String> {
    let t = plain(title); if t.is_empty() { return None; } let who: Vec<String> = artist.split([',', '&']).map(plain).filter(|a| !a.is_empty()).collect();
    j["results"].as_array()?.iter().filter(|r| { let n = plain(r["trackName"].as_str().unwrap_or("")); let a = r["artistName"].as_str().unwrap_or("").to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>(); n == t && who.iter().any(|w| a.contains(w.as_str())) })
        .map(|r| (r["trackName"].as_str().map_or(true, |n| !n.eq_ignore_ascii_case(title)), if end > 0.0 { (r["trackTimeMillis"].as_f64().unwrap_or(0.0) / 1000.0 - end).abs() } else { 0.0 }, r)).min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).and_then(|x| x.2["artworkUrl100"].as_str()).map(|u| u.replace("100x100bb", "1200x1200bb"))
}
/// Google's picture servers make any size
pub fn large(u: &str) -> Option<String> { let i = u.rfind('=')?; (u.contains("googleusercontent.com/") || u.contains("ggpht.com/")).then(|| format!("{}=w1200-h1200-l90-rj", &u[..i])) }
fn get(u: &str) -> Option<Vec<u8>> {
    let host = u.strip_prefix("https://")?.split('/').next()?; if !["googleusercontent.com", "ggpht.com", "mzstatic.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}"))) { return None; }
    let mut v = vec![]; ureq::get(u).timeout(std::time::Duration::from_secs(10)).call().ok()?.into_reader().take(6 << 20).read_to_end(&mut v).ok()?; (v.len() > 2000).then_some(v)
}
pub fn find(title: String, artist: String, end: f64) { small_thread("cover", move || {
    let key = format!("{title}|{artist}"); let b = crate::connect::cover_of(&title).and_then(|u| get(&large(&u)?)).or_else(|| { let q = url(&format!("{} {}", artist.split(',').next().unwrap_or(""), title.split(['(', '[']).next().unwrap_or(""))); let s = http(&format!("https://itunes.apple.com/search?media=music&entity=song&limit=12&term={q}")).ok()?; get(&pick(&serde_json::from_str(&s).ok()?, &title, &artist, end)?) });
    log(if b.is_some() { "cover: a large one was found" } else { "cover: no large one" }); if let Some(b) = b { send(Ev::Cover(key, b)); }
}); }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn takes_the_same_song_only() {
        let j = serde_json::json!({ "results": [{ "trackName": "All I Want", "artistName": "Other", "trackTimeMillis": 300000, "artworkUrl100": "o/100x100bb.jpg" }, { "trackName": "All I Want (Live)", "artistName": "Kodaline", "trackTimeMillis": 200000, "artworkUrl100": "l/100x100bb.jpg" }, { "trackName": "All I Want", "artistName": "Kodaline", "trackTimeMillis": 306000, "artworkUrl100": "k/100x100bb.jpg" }] });
        assert_eq!(pick(&j, "All I Want", "Kodaline", 305.0).as_deref(), Some("k/1200x1200bb.jpg")); assert_eq!(pick(&j, "All I Want", "Nobody", 305.0), None); assert_eq!(pick(&j, "Another", "Kodaline", 305.0), None); assert_eq!(pick(&j, "All I Want", "Kodaline", 200.0).as_deref(), Some("k/1200x1200bb.jpg")); assert_eq!(pick(&j, "All I Want (Live)", "Kodaline", 300.0).as_deref(), Some("l/1200x1200bb.jpg"));
        assert_eq!(large("https://lh3.googleusercontent.com/abc=w60-h60-l90-rj").unwrap(), "https://lh3.googleusercontent.com/abc=w1200-h1200-l90-rj"); assert!(large("https://i.ytimg.com/vi/x/hq.jpg").is_none());
    }
    #[test] #[ignore] fn real_cover() { let r = channel(); find("Seaside Eyes".into(), "Bertie Newman".into(), 135.0); if let Ok(Ev::Cover(_, b)) = r.recv_timeout(std::time::Duration::from_secs(20)) { println!("cover {} bytes", b.len()); } else { println!("cover none"); } }
}
