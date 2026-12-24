//! Synced lyrics. Same order as the old app: Better Lyrics, NetEase, LRCLIB. Word times are kept when the source has them.
use crate::{model::Line, util::*};
use serde_json::{json, Value};
fn secs(s: &str) -> Option<f64> { let mut t = 0.0; for p in s.trim_end_matches('s').split(':') { t = t * 60.0 + p.parse::<f64>().ok()?; } Some(t) }
fn attr<'a>(tag: &'a str, k: &str) -> Option<&'a str> { let p = format!(" {k}=\""); let i = tag.find(&p)? + p.len(); tag[i..].split('"').next() }
fn unesc(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&") }
pub fn ttml(x: &str) -> Vec<Line> {
    let mut out = vec![];
    for p in x.split("<p ").skip(1) {
        let Some((tag, rest)) = p.split_once('>') else { continue }; let tag = format!(" {tag}"); let body = rest.split("</p>").next().unwrap_or("");
        let (Some(t), end) = (attr(&tag, "begin").and_then(secs), attr(&tag, "end").and_then(secs)) else { continue };
        let (mut text, mut words, mut bg, mut depth, mut cur) = (String::new(), vec![], None, 0, None);
        for (i, part) in body.split('<').enumerate() {
            let (tg, tx) = if i == 0 { ("", part) } else { part.split_once('>').unwrap_or((part, "")) };
            if tg.starts_with("span") { depth += 1; let a = format!(" {}", &tg[4..]); if a.contains("role=\"x-bg\"") && bg.is_none() { bg = Some(depth); } cur = attr(&a, "begin").and_then(secs).zip(attr(&a, "end").and_then(secs)); }
            else if tg.starts_with("/span") { if bg == Some(depth) { bg = None; } depth -= 1; cur = None; }
            if bg.is_some() || tx.is_empty() { continue; }
            let tx = unesc(tx).replace(['\n', '\r'], " "); let at = text.encode_utf16().count() as u32; text += &tx;
            if let Some((a, b)) = cur { let n = tx.encode_utf16().count() as u32; if n > 0 { words.push((a, b, at, n)); } }
        }
        let cut = text.trim_end().len(); text.truncate(cut); let n = text.encode_utf16().count() as u32; words.retain(|w: &(f64, f64, u32, u32)| w.2 < n);
        for w in &mut words { w.3 = w.3.min(n - w.2); }
        out.push(Line { t, end: end.unwrap_or(t + 4.0), text, words });
    }
    out
}
pub fn lrc(x: &str) -> Vec<Line> {
    let mut o: Vec<Line> = vec![];
    for l in x.lines() {
        let (mut rest, mut ts) = (l.trim(), vec![]);
        while let Some(r) = rest.strip_prefix('[') { let Some((a, b)) = r.split_once(']') else { break }; if let Some(t) = a.contains(':').then(|| secs(a)).flatten() { ts.push(t); } rest = b.trim_start(); }
        for t in ts { o.push(Line { t, text: rest.trim().into(), ..Default::default() }); }
    }
    o.sort_by(|a, b| a.t.total_cmp(&b.t)); for i in 0..o.len() { o[i].end = o.get(i + 1).map_or(o[i].t + 5.0, |n| n.t); } o
}
/// NetEase puts credits ("name : person") on top
fn drop_credits(x: &str) -> String { x.lines().filter(|l| { let t = l.rsplit(']').next().unwrap_or("").trim(); !t.split_once([':', '：']).map_or(false, |(a, _)| (2..=17).contains(&a.chars().count()) && a.ends_with(' ')) }).collect::<Vec<_>>().join("\n") }
fn cjk(s: &str) -> bool { s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')) }
fn lang_ok(song: &str, l: &[Line]) -> bool { if !cjk(song) { return true; } let t: Vec<_> = l.iter().filter(|x| !x.text.is_empty()).collect(); !t.is_empty() && t.iter().filter(|x| cjk(&x.text)).count() * 2 >= t.len() }
fn simp(s: &str) -> String {
    use windows::Win32::Globalization::*; let w: Vec<u16> = s.encode_utf16().collect(); if w.is_empty() { return String::new(); } let mut o = vec![0u16; w.len() * 2];
    let n = unsafe { LCMapStringEx(windows::core::w!("zh-CN"), LCMAP_SIMPLIFIED_CHINESE | LCMAP_LOWERCASE, &w, Some(&mut o), None, None, windows::Win32::Foundation::LPARAM(0)) }; String::from_utf16_lossy(&o[..n.max(0) as usize])
}
pub fn bare(t: &str) -> &str { let i = t.char_indices().find(|&(i, c)| i > 0 && ("〈《「【(（[|".contains(c) || ("-–—".contains(c) && (t[..i].ends_with(' ') || !t.is_ascii())))).map_or(t.len(), |x| x.0); let b = t[..i].trim(); if b.is_empty() { t } else { b } }
fn key_file(k: &str) -> std::path::PathBuf { let mut h = 0xcbf29ce484222325u64; for b in k.bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } data_dir().join("lyrics").join(format!("w1-{h:016x}.json")) }
fn to_json(l: &[Line]) -> Value { json!(l.iter().map(|l| json!([l.t, l.end, l.text, l.words.iter().map(|w| json!([w.0, w.1, w.2, w.3])).collect::<Vec<_>>()])).collect::<Vec<_>>()) }
fn from_json(v: &Value) -> Vec<Line> { v.as_array().map_or(vec![], |a| a.iter().map(|l| Line { t: l[0].as_f64().unwrap_or(0.0), end: l[1].as_f64().unwrap_or(0.0), text: l[2].as_str().unwrap_or("").into(), words: l[3].as_array().map_or(vec![], |w| w.iter().map(|w| (w[0].as_f64().unwrap_or(0.0), w[1].as_f64().unwrap_or(0.0), w[2].as_u64().unwrap_or(0) as u32, w[3].as_u64().unwrap_or(0) as u32)).collect()) }).collect()) }
/// blocking; runs on the media thread's helper
pub fn find(title: &str, artist: &str, album: &str, len: f64) -> Vec<Line> {
    let f = key_file(&format!("{title}|{artist}")); if let Some(v) = read_json(&f) { return from_json(&v); }
    let (mut net_ok, song) = (true, format!("{title}{artist}")); let good = |l: Vec<Line>| (!l.is_empty() && lang_ok(&song, &l)).then_some(l);
    let r = lookup(bare(title), artist, album, len, &good, &mut net_ok);
    if r.is_some() || net_ok { let _ = std::fs::create_dir_all(data_dir().join("lyrics")); let _ = std::fs::write(&f, to_json(r.as_deref().unwrap_or(&[])).to_string()); }   // a miss is kept too, a network error is not
    log(&format!("lyrics: {}", r.as_ref().map_or("none".into(), |l| format!("{} lines, {} timed words", l.len(), l.iter().map(|x| x.words.len()).sum::<usize>())))); r.unwrap_or_default()
}
fn lookup(t: &str, a: &str, b: &str, len: f64, good: &dyn Fn(Vec<Line>) -> Option<Vec<Line>>, net_ok: &mut bool) -> Option<Vec<Line>> {
    let get = |u: String| http(&u).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()); let d = if len > 0.0 { format!("&d={len:.0}") } else { String::new() };
    if let Some(v) = get(format!("https://lyrics-api.boidu.dev/getLyrics?s={}&a={}{d}", url(t), url(a))) { if let Some(l) = v["ttml"].as_str().and_then(|x| good(ttml(x))) { return Some(l); } }
    let want = simp(t);
    if let Some(v) = get(format!("https://music.163.com/api/search/get?s={}&type=1&limit=10", url(&simp(&format!("{t} {a}"))))) {
        let hit = v["result"]["songs"].as_array().and_then(|s| s.iter().find(|s| simp(s["name"].as_str().unwrap_or("")).starts_with(&want) && (len <= 0.0 || (s["duration"].as_f64().unwrap_or(0.0) / 1000.0 - len).abs() < 4.0)).cloned());
        if let Some(id) = hit.and_then(|h| h["id"].as_i64()) { if let Some(l) = get(format!("https://music.163.com/api/song/lyric?id={id}&lv=1")).and_then(|v| v["lrc"]["lyric"].as_str().and_then(|x| good(lrc(&drop_credits(x))))) { return Some(l); } }
    }
    let base = "https://lrclib.net/api"; let mut q = vec![format!("{base}/search?track_name={}&artist_name={}", url(t), url(a)), format!("{base}/search?track_name={}", url(t))];
    if !b.is_empty() && len > 0.0 { q.insert(0, format!("{base}/get?track_name={}&artist_name={}&album_name={}&duration={len:.0}", url(t), url(a), url(b))); }
    let last = q.len() - 1;
    for (i, u) in q.into_iter().enumerate() { match http(&u) {
        Ok(s) => { let v: Value = serde_json::from_str(&s).unwrap_or_default(); let one = [v.clone()]; let c = v.as_array().map_or(&one[..], |a| a); for s in c { if i == last && len > 0.0 && (s["duration"].as_f64().unwrap_or(0.0) - len).abs() >= 4.0 { continue; } if let Some(l) = s["syncedLyrics"].as_str().and_then(|x| good(lrc(x))) { return Some(l); } } }
        Err(Some(404)) => {} Err(_) => *net_ok = false,
    } }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ttml_keeps_word_times_and_drops_background() {
        let l = ttml(r#"<tt><body><p begin="1:02.5" end="1:05"><span begin="1:02.5" end="1:03">Don&apos;t </span><span begin="1:03" end="1:04">stop</span><span ttm:role="x-bg"><span begin="1:04" end="1:05">(oh)</span></span></p></body></tt>"#);
        assert_eq!(l.len(), 1); assert_eq!((l[0].t, l[0].text.as_str()), (62.5, "Don't stop")); assert_eq!(l[0].words, vec![(62.5, 63.0, 0, 6), (63.0, 64.0, 6, 4)]);
    }
    #[test] fn lrc_sorts_and_repeats() { let l = lrc("[ar:x]\n[00:10.00][00:02.00]Hi\n[00:05.5]You"); assert_eq!(l.iter().map(|x| (x.t, x.text.as_str())).collect::<Vec<_>>(), [(2.0, "Hi"), (5.5, "You"), (10.0, "Hi")]); assert_eq!(l[0].end, 5.5); }
    #[test] fn bare_titles() { assert_eq!(bare("Song (Official Video)"), "Song"); assert_eq!(bare("Anti-Hero"), "Anti-Hero"); assert_eq!(bare("Song - Remastered"), "Song"); }
    #[test] fn cache_round_trip() { let l = vec![Line { t: 1.0, end: 2.0, text: "a b".into(), words: vec![(1.0, 1.5, 0, 2)] }]; assert_eq!(from_json(&to_json(&l)), l); }
}
