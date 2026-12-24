//! The timelines of the first FakeLock (lock.ps1), with its own curves (winl.cs), so every old animation moves exactly as before.
//! A timeline is a list of (milliseconds, value, curve into this value). It has no state: the same time gives the same picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum E { Lin, /// about 2 % overshoot
    Spring, /// about 5 % overshoot
    Pop, /// no overshoot, soft landing
    Out, Soft, InOut, In }
pub type K = (f64, f64, E);
fn osc(t: f64, z: f64) -> f64 { let w = 10.0; let d = w * (1.0f64 - z * z).sqrt(); 1.0 - (-z * w * t).exp() * ((d * t).cos() + z * w / d * (d * t).sin()) }
pub fn ease(e: E, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match e {
        E::Lin => t, E::Spring => osc(t, 0.82), E::Pop => osc(t, 0.7), E::Out => { let w = 8.0; (1.0 - (1.0 + w * t) * (-w * t).exp()) / (1.0 - 9.0 * (-8.0f64).exp()) }
        E::Soft => 0.5 - 0.5 * (std::f64::consts::PI * t).cos(), E::In => t * t * t, E::InOut => if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 },
    }
}
pub fn at(ms: f64, k: &[K]) -> f64 {
    let Some(i) = k.iter().position(|k| ms < k.0) else { return k.last().map_or(0.0, |k| k.1) }; if i == 0 { return k[0].1; }
    let (a, b) = (k[i - 1], k[i]); a.1 + (b.1 - a.1) * ease(b.2, (ms - a.0) / (b.0 - a.0))
}
pub fn atf(ms: f64, k: &[K]) -> f32 { at(ms, k) as f32 }
/// there and back for ever: a at 0, b at `ms`, a at 2 x `ms`
pub fn swing(ms: f64, a: f64, b: f64, half: f64) -> f64 { let t = (ms / half).rem_euclid(2.0); a + (b - a) * ease(E::Soft, if t > 1.0 { 2.0 - t } else { t }) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn keys_hold_then_move_then_stay() { let k = [(0.0, 0.4, E::Lin), (120.0, 0.4, E::Lin), (560.0, 1.0, E::Spring)]; assert_eq!(at(-5.0, &k), 0.4); assert_eq!(at(60.0, &k), 0.4); assert_eq!(at(560.0, &k), 1.0); assert_eq!(at(9999.0, &k), 1.0); assert!((at(340.0, &k) - 1.0).abs() < 0.03); }
    #[test] fn curves_match_the_old_app() { let peak = |e| (0..=1000).map(|i| ease(e, i as f64 / 1000.0)).fold(0.0, f64::max); let (s, p) = (peak(E::Spring), peak(E::Pop)); assert!((1.005..1.02).contains(&s), "{s}"); assert!((1.04..1.06).contains(&p), "{p}"); assert!(peak(E::Out) <= 1.000001); assert!((ease(E::Out, 1.0) - 1.0).abs() < 1e-9); }
}
