//! Weather (Open-Meteo) and the read-only calendar.
use crate::{events::*, model::*, util::*};
use std::time::Duration;
pub fn weather_text(c: u32) -> &'static str { match c { 0 => "Clear", 1 => "Mostly clear", 2 => "Partly cloudy", 3 => "Cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 | 80..=82 => "Rain", 71..=77 | 85 | 86 => "Snow", 95.. => "Storm", _ => "" } }
pub fn weather() {
    small_thread("weather", || { let _ = WAKE.set(std::thread::current()); loop {
        // the city comes from Settings; without one nothing is asked
        let Some((lat, lon)) = place(&read_json(&data_dir().join("style.json")).unwrap_or_default()) else { std::thread::park(); continue };
        let w = http(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code&daily=sunset,precipitation_probability_max&timezone=auto&forecast_days=1")).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v| { let code = v["current"]["weather_code"].as_u64()? as u32; let day = |k: &str| v["daily"][k][0].as_f64().map(|x| x as f32); Some(Weather { temp: v["current"]["temperature_2m"].as_f64()? as f32, code, text: weather_text(code).into(), aqi: None, sunset: v["daily"]["sunset"][0].as_str()?.split('T').nth(1)?.into(), rain: day("precipitation_probability_max") }) });
        let ok = w.is_some(); if let Some(mut w) = w { w.aqi = http(&format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={lat}&longitude={lon}&current=us_aqi")).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v| v["current"]["us_aqi"].as_f64()).map(|x| x as u32); let _ = std::fs::create_dir_all(data_dir().join("cache")); let _ = std::fs::write(data_dir().join("cache").join("weather.json"), serde_json::json!({ "lat": lat, "lon": lon, "at": unix(), "temp": w.temp, "code": w.code, "aqi": w.aqi, "sunset": w.sunset, "rain": w.rain }).to_string()); send(Ev::Weather(w)); }
        std::thread::park_timeout(Duration::from_secs(if ok { 1800 } else { 120 }));
    } });
}
static WAKE: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
/// the city was changed
pub fn ask_again() { if let Some(t) = WAKE.get() { t.unpark(); } }
/// where the weather is asked for
pub fn place(style: &serde_json::Value) -> Option<(f64, f64)> { Some((style["lat"].as_f64()?, style["lon"].as_f64()?)).filter(|(a, b)| a.abs() <= 90.0 && b.abs() <= 180.0) }
/// the last answer, so the lock is complete before the network is up
pub fn saved_weather(at: Option<(f64, f64)>) -> Option<Weather> { let v = read_json(&data_dir().join("cache").join("weather.json"))?; if at.is_none() || place(&v) != at || unix() - v["at"].as_f64()? > 3.0 * 3600.0 { return None; } let code = v["code"].as_u64()? as u32; let n = |k: &str| v[k].as_f64().map(|x| x as f32); Some(Weather { temp: v["temp"].as_f64()? as f32, code, text: weather_text(code).into(), aqi: v["aqi"].as_u64().map(|x| x as u32), sunset: v["sunset"].as_str()?.into(), rain: n("rain") }) }
/// seconds since 1970 in local time, and whether it is a whole day
fn when(line: &str, off: i64) -> Option<(i64, bool)> {
    let (k, v) = line.split_once(':')?; let v = v.trim(); let n = |a: usize, b: usize| v.get(a..b)?.parse::<u32>().ok(); let d = days(n(0, 4)? as i32, n(4, 6)?, n(6, 8)?) * 86400;
    if v.len() < 15 { return Some((d, true)); } let t = d + (n(9, 11)? * 3600 + n(11, 13)? * 60 + n(13, 15)?) as i64;
    // shortcut: an event with another TZID is shown at its written time; add zone tables if you travel
    let _ = k; Some((if v.ends_with('Z') { t + off } else { t }, false))
}
/// events between two local times, with the common repeat rules
pub fn ics(text: &str, from: i64, to: i64, off: i64) -> Vec<Event> {
    let t = text.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", ""); let mut out = vec![];
    for b in t.split("BEGIN:VEVENT").skip(1) {
        let b = b.split("END:VEVENT").next().unwrap_or(""); let g = |k: &str| b.lines().find(|l| l.starts_with(k) && matches!(l.as_bytes().get(k.len()), Some(b':' | b';')));
        let Some((s, all)) = g("DTSTART").and_then(|l| when(l, off)) else { continue }; let len = g("DTEND").and_then(|l| when(l, off)).map_or(if all { 86400 } else { 3600 }, |e| (e.0 - s).max(0));
        if g("STATUS").map_or(false, |l| l.contains("CANCELLED")) { continue; }
        let title = g("SUMMARY").and_then(|l| l.split_once(':')).map_or("Event".into(), |x| x.1.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ").trim().to_string());
        let ex: Vec<i64> = b.lines().filter(|l| l.starts_with("EXDATE")).flat_map(|l| { let (k, v) = l.split_once(':').unwrap_or((l, "")); v.split(',').filter_map(|x| when(&format!("{k}:{x}"), off).map(|w| w.0)).collect::<Vec<_>>() }).collect();
        let link = crate::needs::meeting(b); let mut put = |s: i64| if s < to && s + len > from && !ex.contains(&s) { out.push(Event { start: s, end: s + len, title: title.clone(), all_day: all, link: link.clone() }) };
        let Some(rule) = g("RRULE").and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string()) else { put(s); continue };
        let f = |k: &str| rule.split(';').find_map(|p| p.strip_prefix(k).and_then(|v| v.strip_prefix('='))); let every = f("INTERVAL").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).max(1); let until = f("UNTIL").and_then(|v| when(&format!("U:{v}"), off)).map_or(i64::MAX, |u| u.0 + if u.1 { 86399 } else { 0 }); let count = f("COUNT").and_then(|v| v.parse::<u32>().ok()).unwrap_or(u32::MAX);
        let (d0, tod) = (s.div_euclid(86400), s.rem_euclid(86400)); let wd = |d: i64| (d + 3).rem_euclid(7); let by: Vec<i64> = f("BYDAY").map_or(vec![], |v| v.split(',').filter_map(|x| ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|k| x.ends_with(k)).map(|i| i as i64)).collect()); let (y0, m0, dd0) = civil(d0);
        let mut n = 0; for d in d0..=to.div_euclid(86400) {
            let (y, m, dd) = civil(d);
            let hit = match f("FREQ") { Some("DAILY") => (d - d0) % every == 0 && (by.is_empty() || by.contains(&wd(d))), Some("WEEKLY") => ((d - wd(d)) - (d0 - wd(d0))) / 7 % every == 0 && if by.is_empty() { wd(d) == wd(d0) } else { by.contains(&wd(d)) }, Some("MONTHLY") => ((y - y0) as i64 * 12 + m as i64 - m0 as i64) % every == 0 && if by.is_empty() { dd == dd0 } else { by.contains(&wd(d)) && (dd - 1) / 7 == (dd0 - 1) / 7 }, Some("YEARLY") => (y - y0) as i64 % every == 0 && (m, dd) == (m0, dd0), _ => d == d0 };
            if hit { let t = d * 86400 + tod; if t > until || n >= count { break; } n += 1; put(t); }
        }
    }
    out.sort_by_key(|e| (e.start, !e.all_day)); out
}
pub fn calendar_on() -> bool { data_dir().join("calendar.txt").exists() || data_dir().join("calendar.ics").exists() }
/// calendar.txt holds the private Google link; it stays in that file and is never logged
pub fn calendar() {
    small_thread("calendar", || { let _ = AGAIN.set(std::thread::current()); loop {
        if !calendar_on() { std::thread::park(); continue; }
        let t = std::fs::read_to_string(data_dir().join("calendar.txt")).ok().map(|s| s.trim_start_matches('\u{feff}').trim().to_string()).filter(|s| s.starts_with("https://")).and_then(|u| http(&u).ok()).or_else(|| std::fs::read_to_string(data_dir().join("calendar.ics")).ok());
        if let Some(t) = &t { let off = local_offset(); let now = unix() as i64 + off; let day = now - now.rem_euclid(86400); send(Ev::Events(ics(t, day - 62 * 86400, day + 366 * 86400, off))); }
        std::thread::park_timeout(Duration::from_secs(if t.is_some() { 900 } else { 120 }));
    } });
}
static AGAIN: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
/// Settings changed: the link may be new
pub fn calendar_again() { if let Some(t) = AGAIN.get() { t.unpark(); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_events() {
        let d = days(2026, 12, 22) * 86400; let c = "BEGIN:VEVENT\r\nDTSTART:20261222T020000Z\r\nDTEND:20261222T030000Z\r\nSUMMARY:Long na\r\n me\\, ok\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Asia/Kuala_Lumpur:20261201T090000\r\nDTEND;TZID=Asia/Kuala_Lumpur:20261201T093000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH\r\nDESCRIPTION:Join https://meet.goo\r\n gle.com/abc-defg-hij\\nBye\r\nSUMMARY:Class\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261222\r\nSUMMARY:Holiday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261201T010000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Over\r\nEND:VEVENT";
        let e = ics(c, d, d + 86400, 28800); assert_eq!(e.iter().map(|x| (x.start - d, x.title.as_str(), x.all_day)).collect::<Vec<_>>(), [(0, "Holiday", true), (32400, "Class", false), (36000, "Long name, ok", false)]); assert_eq!(e.iter().map(|x| x.link.as_deref()).collect::<Vec<_>>(), [None, Some("https://meet.google.com/abc-defg-hij"), None]);
    }
}
