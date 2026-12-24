//! What the island shows while nothing runs: one small fact at a time, slowly changing. Only what is true and useful now, never the title of an event.
use crate::{anim::*, gfx::*, model::*, views::*};
use E::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glance { Date, Weather, Umbrella, Sunset, Next, Laptop, Mouse }
/// how long one stays, in seconds
pub const STAY: f64 = 60.0;
const ROLL: f64 = 420.0;
const LOW: u8 = 30;
fn minutes(m: &Model) -> i64 { m.clock.h as i64 * 60 + m.clock.mi as i64 }
fn sunset(m: &Model) -> Option<i64> { let (h, mi) = m.weather.as_ref()?.sunset.split_once(':')?; Some(h.parse::<i64>().ok()? * 60 + mi.parse::<i64>().ok()? - minutes(m)) }
/// minutes until the next event of today
fn next(m: &Model) -> Option<i64> { let c = m.clock; let now = days(c.y, c.mo, c.d) * 1440 + minutes(m); let end = days(c.y, c.mo, c.d) * 1440 + 1440; m.events.iter().filter(|e| !e.all_day).map(|e| e.start / 60).filter(|s| *s > now && *s < end).min().map(|s| s - now) }
/// what there is to show now: rain takes the place of the weather, a battery shows only when it runs low
pub fn cards(m: &Model) -> Vec<Glance> {
    let w = m.weather.as_ref(); let rain = w.and_then(|w| w.rain).map_or(false, |r| r >= 50.0); let mut v = vec![Glance::Date]; let mut add = |on: bool, g| if on { v.push(g) };
    add(w.is_some() && !rain, Glance::Weather); add(rain, Glance::Umbrella); add(sunset(m).map_or(false, |s| (1..=180).contains(&s)), Glance::Sunset);
    add(next(m).is_some(), Glance::Next); add(m.battery.map_or(false, |b| !b.1 && b.0 <= LOW), Glance::Laptop); add(m.mouse.map_or(false, |b| b <= LOW), Glance::Mouse); v
}
impl Model {
    /// takes another card when it is time or when this one is no longer true. `seed`: any number
    pub fn next_glance(&mut self, due: bool, seed: usize) -> bool {
        let old = self.glance.map(|g| g.0); let all = cards(self); if !due && old.map_or(false, |o| all.contains(&o)) { return false; }
        let other: Vec<_> = all.into_iter().filter(|g| Some(*g) != old).collect(); let Some(g) = other.get(seed % other.len().max(1)) else { if let Some(g) = &mut self.glance { g.2 = self.now; } return false }; self.glance = Some((*g, old, self.now)); true
    }
}
fn span(min: i64) -> String { if min < 60 { format!("{min}m") } else { format!("{}h", (min + 30) / 60) } }
impl Ui<'_, '_> {
    pub(crate) fn glance(&self, q: R) {
        let Some((g, old, at)) = self.m.glance else { return }; let e = (self.m.now - at) * 1000.0; let h = q.h;
        // the old one leaves upwards while the new one comes from below
        if let (Some(o), true) = (old, e < 200.0) { let k = atf(e, &[(0.0, 0.0, Lin), (200.0, 1.0, Out)]); self.p.layer(q, h / 2.0, 1.0 - k, || self.p.moved(0.0, -0.3 * h * k, || self.fact(o, q))); }
        if e >= ROLL || old.is_none() { return self.fact(g, q); }
        let k = atf(e, &[(0.0, 0.0, Lin), (120.0, 0.0, Lin), (ROLL, 1.0, Out)]); if k > 0.0 { self.p.layer(q, h / 2.0, k, || self.p.moved(0.0, 0.3 * h * (1.0 - k), || self.fact(g, q))); }
    }
    pub(crate) fn rolls(m: &Model) -> bool { m.glance.map_or(false, |g| m.now - g.2 < ROLL / 1000.0 + 0.05) }
    /// one icon and one short value, both white: nothing to read twice
    fn fact(&self, g: Glance, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let (ix, cy, x1) = (q.x + q.h / 2.0, q.cy(), q.x + q.w - self.end(q)); let c = WHITE; let say = |ic: u32, s: &str, c: C| { if ic > 0 { p.icon(ic, ix, cy, 0.46 * u, c); } self.label(s, x1, cy, 0.42, c); };
        let low = |b: u8| if b <= 20 { RED } else { WHITE };
        match g {
            Glance::Date => say(0xE787, &format!("{} {}", MONTHS[m.clock.mo as usize - 1], m.clock.d), c),
            Glance::Weather => if let Some(w) = &m.weather { say(match w.code { 0 | 1 => 0xE706, 51.. => 0xEB42, _ => 0xE753 }, &format!("{:.0}°", w.temp), c) },
            Glance::Umbrella => { let s = 0.27 * u; let top = cy - 0.02 * u; let mut v: Vec<(f32, f32)> = (0..=24).map(|i| { let t = std::f32::consts::PI * (1.0 + i as f32 / 24.0); (ix + s * t.cos(), top + s * t.sin()) }).collect();
                // three scallops back along the lower edge, then the stick with its hook
                for n in 0..3 { let x = ix + s - s / 3.0 - 2.0 * s / 3.0 * n as f32; v.extend((0..=8).map(|i| { let t = std::f32::consts::PI * i as f32 / 8.0; (x + s / 3.0 * t.cos(), top - s * 0.2 * t.sin()) })); } p.path(&v, true, None, c);
                let mut k = vec![(ix, top - s), (ix, cy + 0.2 * u)]; k.extend((0..=8).map(|i| { let t = std::f32::consts::PI * i as f32 / 8.0; (ix - 0.07 * u + 0.07 * u * t.cos(), cy + 0.2 * u + 0.07 * u * t.sin()) })); p.path(&k, false, Some(0.05 * u), c);
                say(0, &format!("{:.0}%", m.weather.as_ref().and_then(|w| w.rain).unwrap_or(0.0)), c); }
            Glance::Sunset => say(0xED39, m.weather.as_ref().map_or("", |w| &w.sunset), c),
            Glance::Next => say(0xE823, &span(next(m).unwrap_or(0)), c),
            Glance::Laptop => if let Some((b, _)) = m.battery { say(0xE7F8, &format!("{b}%"), low(b)) },
            Glance::Mouse => if let Some(b) = m.mouse { say(0xE962, &format!("{b}%"), low(b)) },
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_what_is_true() {
        let mut m = Model { clock: Clock { y: 2026, mo: 12, d: 23, h: 18, mi: 0, s: 0, wd: 2 }, ..Default::default() }; assert_eq!(cards(&m), [Glance::Date]);
        assert!(m.next_glance(false, 7)); assert!(!m.next_glance(true, 7), "alone it stays"); m.battery = Some((80, true)); assert_eq!(cards(&m).len(), 1);
        let t = days(2026, 12, 23) * 86400; let ev = |s: i64, all_day| Event { start: t + s, end: t + s + 60, title: String::new(), all_day, link: None }; m.events = vec![ev(17 * 3600, false), ev(0, true), ev(26 * 3600, false)]; assert_eq!(next(&m), None); m.events.push(ev(19 * 3600 + 300, false)); assert_eq!(next(&m), Some(65));
        m.battery = Some((80, false)); assert!(!cards(&m).contains(&Glance::Laptop)); m.battery = Some((25, false)); m.weather = Some(Weather { rain: Some(60.0), sunset: "19:12".into(), ..Default::default() }); assert_eq!(cards(&m), [Glance::Date, Glance::Umbrella, Glance::Sunset, Glance::Next, Glance::Laptop]);
        for i in 0..50 { let was = m.glance.unwrap().0; assert!(m.next_glance(true, i * 31)); assert_ne!(m.glance.unwrap().0, was); }
        m.glance = Some((Glance::Mouse, None, 0.0)); assert!(m.next_glance(false, 3), "the mouse is gone"); assert_eq!((span(5), span(60), span(100)), ("5m".into(), "1h".into(), "2h".into()));
    }
}
