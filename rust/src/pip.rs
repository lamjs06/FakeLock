//! Pip, our own little figure for the reminder of the language lesson: a speech bubble with a wave for hair. How it feels depends on how much of the day is left.
use crate::{gfx::*, model::Model};
/// stands for Pip where a message or a heading takes the code of a sign
pub const PIP: u32 = 0xF0001;
pub const BODY: C = C::rgb(0x8E5CF7);
/// words beside it: light enough to read on black
pub const INK: C = C::rgb(0xB79BFF);
const DARK: C = C::rgb(0x6A3BD1); const LIGHT: C = C::rgb(0xB08CFF); const NIGHT: C = C::rgb(0x251640); const CORAL: C = C::rgb(0xFF7A6B); const TEAR: C = C::rgb(0x6FD3FF);
/// seconds the preview shows each mood
pub const TRY: f64 = 1.6;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { /// the lesson is done
    Party, /// there is time
    Happy, /// under three hours, two, one, and the last half hour
    Waits, Bored, Sad, Angry }
impl Mood {
    pub const ALL: [Mood; 6] = [Mood::Party, Mood::Happy, Mood::Waits, Mood::Bored, Mood::Sad, Mood::Angry];
    /// the name of a picture of your own for it, in the folder "figure"
    pub fn name(self) -> &'static str { match self { Mood::Party => "party", Mood::Happy => "happy", Mood::Waits => "waits", Mood::Bored => "bored", Mood::Sad => "sad", Mood::Angry => "angry" } }
    pub fn of(m: &Model) -> Mood { if let Some(t) = m.duo_try { return Mood::tried(m.now - t); } m.duo().map_or(Mood::Party, Mood::left) }
    /// the preview: from happy to angry, then the party
    fn tried(t: f64) -> Mood { [Mood::Happy, Mood::Waits, Mood::Bored, Mood::Sad, Mood::Angry, Mood::Party][(t / TRY).max(0.0) as usize % 6] }
    fn left(s: i64) -> Mood { match s { ..=1800 => Mood::Angry, ..=3600 => Mood::Sad, ..=7200 => Mood::Bored, ..=10800 => Mood::Waits, _ => Mood::Happy } }
}
/// your own picture for this mood if there is one, a happy one for all the others; without any it is Pip
pub fn show(p: &Pen, m: &Model, x: f32, y: f32, s: f32, mood: Mood, t: f64) {
    let Some((_, b)) = m.figure.iter().find(|f| f.0 == mood).or_else(|| m.figure.iter().find(|f| f.0 == Mood::Happy)) else { return draw(p, x, y, s, mood, t) };
    let z = unsafe { b.GetSize() }; let k = s / z.width.max(z.height).max(1.0); let (w, h) = (z.width * k, z.height * k); let up = 0.02 * s * (t * std::f64::consts::TAU / 2.6).sin() as f32; p.image(b, r(x - w / 2.0, y - h / 2.0 + up, w, h), 0.0, 1.0);
}
/// the pictures of your own, PNG with a clear background
pub fn load(g: &Gfx, dir: &std::path::Path) -> Vec<(Mood, Bmp)> { let Ok(c) = g.ctx() else { return vec![] }; Mood::ALL.into_iter().filter_map(|d| { let f = dir.join(format!("{}.png", d.name())); if !f.is_file() { return None; } g.load(&c, &f, Some((512, 512))).map_err(|e| crate::util::log(&format!("figure {}: {e}", d.name()))).ok().map(|b| (d, b)) }).collect() }
/// `s` wide, its middle at (x, y). `t`: seconds; 0 stands still
pub fn draw(p: &Pen, x: f32, y: f32, s: f32, mood: Mood, t: f64) {
    use Mood::*; let w = |per: f64| (t * std::f64::consts::TAU / per).sin() as f32; let blink = t > 0.0 && mood != Party && (t % 3.7) < 0.13;
    // it hops, breathes, trembles with anger, or sinks a little
    let (dx, dy) = match mood { Party => (0.0, -0.07 * w(0.9).abs()), Angry => (0.012 * w(0.11), 0.0), Sad => (0.0, 0.02 + 0.006 * w(3.0)), _ => (0.0, 0.012 * w(2.6)) };
    let tilt = match mood { Party => 7.0 * w(1.8), Waits => 4.0 * w(3.2), Happy => 2.5 * w(2.6), _ => 0.0 };
    p.turned(tilt, 1.0, 1.0, x, y + 0.4 * s, || p.moved(x + dx * s, y + dy * s, || {
        let l = |v: &[(f32, f32)], wide: f32, c: C| p.path(&v.iter().map(|q| (q.0 * s, q.1 * s)).collect::<Vec<_>>(), false, Some(wide * s), c); let e = |cx: f32, cy: f32, rx: f32, ry: f32, c: C| p.rr(r((cx - rx) * s, (cy - ry) * s, 2.0 * rx * s, 2.0 * ry * s), rx.min(ry) * s, c);
        let curve = |a: (f32, f32), b: (f32, f32), bow: f32| (0..=8).map(|i| { let k = i as f32 / 8.0; (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k + bow * 4.0 * k * (1.0 - k)) }).collect::<Vec<_>>();
        // arms behind the body: up for a party, folded away when it is cross
        match mood { Party => { l(&[(-0.38, 0.02), (-0.51, -0.2)], 0.1, DARK); l(&[(0.38, 0.02), (0.51, -0.2)], 0.1, DARK); } Happy => { l(&[(0.38, 0.05), (0.5, -0.1 + 0.03 * w(0.8))], 0.1, DARK); l(&[(-0.38, 0.1), (-0.48, 0.2)], 0.1, DARK); } _ => { l(&[(-0.4, 0.08), (-0.48, 0.2)], 0.1, DARK); l(&[(0.4, 0.08), (0.48, 0.2)], 0.1, DARK); } }
        // the hair is a wave, the body a speech bubble with its tail at the lower left
        let droop = if matches!(mood, Sad | Bored) { 0.05 } else { 0.0 }; let hair: Vec<_> = (0..=12).map(|i| { let k = i as f32 / 12.0; (-0.16 + 0.32 * k, -0.42 + droop * k - 0.05 * (k * std::f32::consts::TAU).sin()) }).collect(); l(&[(0.0, -0.44), (0.0, -0.3)], 0.055, DARK); l(&hair, 0.075, LIGHT);
        p.path(&[(-0.3 * s, 0.22 * s), (-0.36 * s, 0.47 * s), (-0.02 * s, 0.32 * s)], true, None, BODY);
        let body = r(-0.43 * s, -0.33 * s, 0.86 * s, 0.68 * s); p.rr(body, 0.3 * s, BODY); p.layer(body, 0.3 * s, 1.0, || { e(0.0, -0.36, 0.5, 0.14, LIGHT.a(0.35)); e(0.0, 0.44, 0.52, 0.16, DARK.a(0.55)); });
        // eyes
        let look = match mood { Waits => (0.03 * w(3.2), 0.0), Bored => (0.03, 0.015), Sad => (0.0, 0.01), _ => (0.0, 0.0) };
        for d in [-1.0f32, 1.0] {
            let c = 0.17 * d;
            if mood == Party { l(&curve((c - 0.08, -0.03), (c + 0.08, -0.03), -0.075), 0.05, NIGHT); continue; } if blink { l(&[(c - 0.08, -0.02), (c + 0.08, -0.02)], 0.045, NIGHT); continue; }
            let eye = r((c - 0.105) * s, -0.165 * s, 0.21 * s, 0.25 * s);
            p.layer(eye, 0.105 * s, 1.0, || {
                p.rr(eye, 0.0, WHITE); let big = if mood == Sad { 0.088 } else { 0.066 }; e(c + look.0 - 0.012 * d, -0.03 + look.1, big, big * 1.1, NIGHT); e(c + look.0 - 0.012 * d + 0.024, -0.062 + look.1, 0.025, 0.025, WHITE); if mood == Sad { e(c + look.0 - 0.045, 0.01, 0.016, 0.016, WHITE); e(c, 0.09, 0.12, 0.035, TEAR); }
                // lids: half closed when bored, slanted when angry
                match mood { Bored => p.rr(r((c - 0.12) * s, -0.18 * s, 0.24 * s, 0.13 * s), 0.0, DARK), Angry => p.path(&[((c - 0.12) * s, (-0.12 + 0.035 * d * -1.0) * s - 0.06 * s * (1.0 - d) * -0.5), ((c + 0.12) * s, (-0.12 + 0.035 * d * -1.0) * s - 0.06 * s * (1.0 + d) * 0.5), ((c + 0.12) * s, -0.2 * s), ((c - 0.12) * s, -0.2 * s)], true, None, DARK), _ => {} }
            });
            match mood { Angry => l(&[(c - 0.1 * d, -0.1), (c + 0.1 * d, -0.19)], 0.05, NIGHT), Sad => l(&[(c - 0.09 * d, -0.23), (c + 0.09 * d, -0.19)], 0.035, NIGHT), Bored => l(&[(c - 0.105, -0.05), (c + 0.105, -0.05)], 0.03, NIGHT), _ => {} }
        }
        // cheeks and mouth
        if matches!(mood, Party | Happy) { for d in [-1.0f32, 1.0] { e(0.31 * d, 0.09, 0.055, 0.035, CORAL.a(0.6)); } }
        match mood {
            Party | Happy => { let m = r(-0.085 * s, 0.09 * s, 0.17 * s, if mood == Party { 0.17 } else { 0.13 } * s); p.clip(m, || p.rr(r(m.x, m.y - m.h, m.w, 2.0 * m.h), 0.085 * s, NIGHT)); p.clip(r(m.x, m.y + 0.55 * m.h, m.w, 0.45 * m.h), || p.rr(r(m.x + 0.02 * s, m.y - m.h, m.w - 0.04 * s, 1.96 * m.h), 0.07 * s, CORAL)); }
            Waits => e(0.0, 0.15, 0.038, 0.045, NIGHT), Bored => l(&[(-0.07, 0.17), (0.07, 0.15)], 0.045, NIGHT), Sad => l(&curve((-0.075, 0.2), (0.075, 0.2), -0.05), 0.045, NIGHT), Angry => l(&curve((-0.09, 0.2), (0.09, 0.2), -0.045), 0.05, NIGHT),
        }
        // what flies around it
        match mood {
            Sad => { let k = if t > 0.0 { (t % 1.6 / 1.6) as f32 } else { 0.35 }; e(-0.21, 0.12 + 0.2 * k, 0.026, 0.036, TEAR.a(1.0 - k * k)); }
            Angry => for (i, d) in [-1.0f32, 1.0].into_iter().enumerate() { let k = if t > 0.0 { ((t + i as f64 * 0.4) % 0.9 / 0.9) as f32 } else { 0.4 }; e((0.42 + 0.1 * k) * d, -0.34 - 0.1 * k, 0.03 + 0.03 * k, 0.03 + 0.03 * k, C(0.85, 0.85, 0.9, 0.7 * (1.0 - k))); },
            Party => for (i, (a, b, c)) in [(-0.44, -0.4, C::rgb(0xFFD60A)), (0.45, -0.42, C::rgb(0x64D2FF)), (0.3, -0.52, CORAL), (-0.28, -0.52, WHITE)].into_iter().enumerate() { let k = 0.75 + 0.25 * w(0.7 + 0.15 * i as f64); p.turned(45.0, k, k, a * s, b * s, || e(a, b, 0.03, 0.03, c)); },
            _ => {}
        }
    }));
}
#[cfg(test)]
mod tests { #[test] fn it_gets_worse_with_the_day() { use super::Mood::{self, *}; assert_eq!([0.0, 1.7, 9.0, 9.7].map(Mood::tried), [Happy, Waits, Party, Happy]); assert_eq!([14_000, 9000, 5000, 3000, 60].map(Mood::left), [Happy, Waits, Bored, Sad, Angry]); } }
