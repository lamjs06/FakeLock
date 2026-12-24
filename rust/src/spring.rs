//! Springs measured from the references (MOTION_SPEC.md). Exact solution per step, so any frame time is stable, and a
//! new target keeps the current position and velocity: an interrupted animation continues from where it is.

#[derive(Clone, Copy, Debug)]
pub struct Kind { pub response: f64, pub damping: f64 }
/// anything that gets bigger: about 3 % overshoot
pub const GROW: Kind = Kind { response: 0.39, damping: 0.75 };
/// anything that gets smaller: no overshoot
pub const COLLAPSE: Kind = Kind { response: 0.30, damping: 1.0 };
/// lyric lines and lock screen slides
pub const ROLL: Kind = Kind { response: 0.28, damping: 1.0 };
pub const SLIDE: Kind = Kind { response: 0.307, damping: 1.0 };

#[derive(Clone, Copy, Debug)]
pub struct Spring { pub x: f64, pub v: f64, pub to: f64, pub kind: Kind }

impl Spring {
    pub fn at(x: f64) -> Self { Spring { x, v: 0.0, to: x, kind: GROW } }
    pub fn go(&mut self, to: f64, kind: Kind) { self.to = to; self.kind = kind; }
    /// grows with GROW, shrinks with COLLAPSE
    pub fn go_auto(&mut self, to: f64) {
        if (to - self.to).abs() < 1e-6 { return; }
        let k = if to > self.x { GROW } else { COLLAPSE };
        self.go(to, k);
    }
    pub fn set(&mut self, x: f64) { self.x = x; self.to = x; self.v = 0.0; }
    /// true while still moving
    pub fn step(&mut self, dt: f64) -> bool {
        let d = self.x - self.to;
        if d.abs() < 0.0015 && self.v.abs() < 0.02 { self.x = self.to; self.v = 0.0; return false; }
        let w = std::f64::consts::TAU / self.kind.response;
        let z = self.kind.damping;
        if z < 0.999 {
            let wd = w * (1.0 - z * z).sqrt();
            let (e, (s, c)) = ((-z * w * dt).exp(), (wd * dt).sin_cos());
            let k = (self.v + z * w * d) / wd;
            self.x = self.to + e * (d * c + k * s);
            self.v = e * (self.v * c - (self.v * z * w + w * w * d) / wd * s);
        } else {
            let (e, b) = ((-w * dt).exp(), self.v + w * d);
            self.x = self.to + (d + b * dt) * e;
            self.v = (b - w * (d + b * dt)) * e;
        }
        true
    }
}

/// a plain 0..1 fade that also continues from its current value when reversed
#[derive(Clone, Copy, Debug)]
pub struct Fade { pub x: f64, pub to: f64, pub ms: f64, pub wait: f64 }
impl Fade {
    pub fn at(x: f64) -> Self { Fade { x, to: x, ms: 65.0, wait: 0.0 } }
    pub fn go(&mut self, to: f64, ms: f64, wait: f64) { self.to = to; self.ms = ms; self.wait = wait; }
    pub fn step(&mut self, dt: f64) -> bool {
        if self.x == self.to { return false; }
        let mut ms = dt * 1000.0;
        if self.wait > 0.0 { let u = self.wait.min(ms); self.wait -= u; ms -= u; }
        let d = ms / self.ms.max(1.0);
        self.x = if self.to > self.x { (self.x + d).min(self.to) } else { (self.x - d).max(self.to) };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &mut Spring, secs: f64, dt: f64) -> f64 { let mut m = s.x; let mut t = 0.0; while t < secs { s.step(dt); m = m.max(s.x); t += dt; } m }
    #[test] fn grow_overshoots_about_three_percent() {
        let mut s = Spring::at(0.0); s.go(100.0, GROW);
        let peak = run(&mut s, 2.0, 1.0 / 144.0);
        assert!((102.0..104.0).contains(&peak), "{peak}"); assert_eq!(s.x, 100.0);
    }
    #[test] fn collapse_never_passes_target() {
        let mut s = Spring::at(0.0); s.go(100.0, COLLAPSE);
        assert!(run(&mut s, 2.0, 1.0 / 144.0) <= 100.0001);
    }
    #[test] fn same_path_at_any_frame_rate() {
        let (mut a, mut b) = (Spring::at(0.0), Spring::at(0.0)); a.go(1000.0, GROW); b.go(1000.0, GROW);
        for _ in 0..30 { a.step(1.0 / 300.0); } for _ in 0..3 { b.step(1.0 / 30.0); }
        assert!((a.x - b.x).abs() < 0.01);
    }
    #[test] fn interruption_keeps_position_and_speed() {
        let mut s = Spring::at(0.0); s.go(100.0, GROW); for _ in 0..10 { s.step(1.0 / 144.0); }
        let (x, v) = (s.x, s.v); s.go(0.0, COLLAPSE); assert_eq!((s.x, s.v), (x, v));
        s.step(0.0001); assert!((s.x - x).abs() < 0.2);
    }
}
