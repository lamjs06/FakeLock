//! What a button does under a finger, measured on iOS 26: it swells by the same amount on every side, follows the pull like rubber, melts into the button beside it, and springs back a little too far.
use crate::{gfx::*, model::Model, spring::{Kind, Spring}, views::Act};
use std::cell::{Cell, RefCell};
use windows::{core::*, Foundation::Numerics::Matrix3x2, Win32::Graphics::Direct2D::{Common::*, *}};

const SWELL: Kind = Kind { response: 0.22, damping: 0.62 }; const RECOIL: Kind = Kind { response: 0.30, damping: 0.40 }; const PULL: Kind = Kind { response: 0.12, damping: 0.85 };
/// how much taller a held button gets, as a part of its height. The iPhone has 0.36, but under a mouse, with small buttons close together, the owner found that too much
const GROW: f32 = 0.18;
/// two pieces of glass reach for each other when they are closer than this part of their height; at rest the buttons of a row stand farther apart
const REACH: f32 = 0.14;
/// how far a pull can go, as a part of the height, before the 0.4 of `pull`: the button moves by 0.08 of its height. The iPhone has 0.14, which was still too much here
const MOST: f32 = 0.2;
/// the mouse on a button: where it went down, since when, when it was let go, and where it is now
#[derive(Clone, Copy)]
pub struct Press { pub x: f32, pub y: f32, pub at: f64, pub up: Option<f64>, pub to: (f32, f32), /// the button under it, if it is one that can be pulled
    pub on: Option<(Act, R)>, /// 0 = at rest, 1 = held; how far it is pulled
    pub lift: Spring, pub dx: Spring, pub dy: Spring }
/// a pull gives less and less: never more than `most`
pub(crate) fn rubber(d: f32, most: f32) -> f32 { d.signum() * most * (1.0 - 1.0 / (d.abs() * 0.55 / most + 1.0)) }
impl Press {
    pub fn new(x: f32, y: f32, at: f64) -> Self { Press { x, y, at, up: None, to: (x, y), on: None, lift: Spring::at(0.0), dx: Spring::at(0.0), dy: Spring::at(0.0) } }
    /// true while something moves
    pub fn step(&mut self, dt: f64, now: f64) -> bool {
        let held = self.up.map_or(true, |u| now < u); let most = self.on.map_or(24.0, |o| o.1.h.min(o.1.w)) * MOST;
        if held { self.lift.go(1.0, SWELL); self.dx.go(rubber(self.to.0 - self.x, most) as f64, PULL); self.dy.go(rubber(self.to.1 - self.y, most) as f64, PULL); } else { self.lift.go(0.0, RECOIL); self.dx.go(0.0, RECOIL); self.dy.go(0.0, RECOIL); }
        self.lift.step(dt) | self.dx.step(dt) | self.dy.step(dt) | (held && self.up.is_some()) | (held && now - self.at < 0.4)
    }
}
/// a shape under a press: how large, and stretched by `l` along `angle` and `c` across it
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bend { pub sx: f32, pub sy: f32, pub angle: f32, pub l: f32, pub c: f32, pub dx: f32, pub dy: f32 }
impl Bend {
    pub const REST: Bend = Bend { sx: 1.0, sy: 1.0, angle: 0.0, l: 1.0, c: 1.0, dx: 0.0, dy: 0.0 };
    pub fn matrix(&self, x: f32, y: f32) -> Matrix3x2 {
        let (s, c) = self.angle.sin_cos(); let (a, b, d) = (self.l * c * c + self.c * s * s, (self.l - self.c) * s * c, self.l * s * s + self.c * c * c); let m = Matrix3x2 { M11: a * self.sx, M12: b * self.sx, M21: b * self.sy, M22: d * self.sy, M31: 0.0, M32: 0.0 };
        Matrix3x2 { M31: x + self.dx - x * m.M11 - y * m.M21, M32: y + self.dy - x * m.M12 - y * m.M22, ..m }
    }
}
impl Model {
    /// is `q` what the mouse pressed? The edge of a button counts too: it can be hit a little beside it
    fn pressed(&self, q: R) -> Option<&Press> { self.press.as_ref().filter(|p| p.on.map_or(q.has(p.x, p.y), |o| (o.1.cx() - q.cx()).abs() < 2.0 && (o.1.cy() - q.cy()).abs() < 2.0)) }
    pub fn push(&self, q: R) -> f32 { self.pressed(q).map_or(0.0, |p| p.lift.x as f32) }
    /// how a card or a picture gives way; a button grows by more (`swell`)
    pub fn jelly(&self, q: R) -> Bend { let Some(p) = self.pressed(q) else { return Bend::REST }; let g = 0.06 * q.h.min(q.w) * p.lift.x as f32; Bend { sx: 1.0 + g / q.w.max(1.0), sy: 1.0 + g / q.h.max(1.0), ..pull(p, q) } }
    fn swell(&self, q: R) -> Option<(R, Bend, f32)> { let p = self.pressed(q)?; let l = p.lift.x as f32; Some((q.inset(-0.5 * GROW * q.h.min(q.w) * l), pull(p, q), l)) }
}
/// wider and lower to the side, taller and narrower up and down, each side by the same few pixels. Never along a slant: that would tilt a wide button and its word
fn pull(p: &Press, q: R) -> Bend { let (x, y) = (p.dx.x as f32, p.dy.x as f32); if x.hypot(y) < 0.05 { return Bend::REST; } let far = MOST * q.h.min(q.w); let (x, y) = if x.hypot(y) > far { (x * far / x.hypot(y), y * far / x.hypot(y)) } else { (x, y) }; let (a, b) = (x.abs(), y.abs()); Bend { l: 1.0 + (0.15 * a - 0.13 * b) / q.w.max(1.0), c: 1.0 + (0.15 * b - 0.13 * a) / q.h.max(1.0), dx: 0.4 * x, dy: 0.4 * y, ..Bend::REST } }

/// a button as it was drawn: the next frame needs to know its neighbours
#[derive(Clone, Copy)]
pub struct Body { pub q: R, pub rad: f32, pub bg: C }
thread_local! { static LAST: RefCell<(Vec<Body>, Vec<Body>)> = const { RefCell::new((vec![], vec![])) }; static MELTED: Cell<bool> = const { Cell::new(false) }; static FROST: Cell<bool> = const { Cell::new(false) }; }
/// the page is frosted glass: its buttons are lighter than it, not darker, and take their colour from it
pub fn frosted() -> bool { FROST.get() }
/// what is drawn next stands on black; a page says for itself what it is
pub fn on_black() { FROST.set(false); }
/// a new page is drawn: what was drawn before are the neighbours now
pub fn page(frost: bool) { FROST.set(frost); LAST.with(|b| { let b = &mut *b.borrow_mut(); b.0 = std::mem::take(&mut b.1); }); MELTED.set(false); }
/// the middle of the round end of `b` that is nearest to `to`
fn end(b: &Body, to: (f32, f32)) -> (f32, f32) { let k = b.q.inset(b.rad.min(b.q.h / 2.0).min(b.q.w / 2.0)); (to.0.clamp(k.x, k.x + k.w.max(0.0)), to.1.clamp(k.y, k.y + k.h.max(0.0))) }
/// the skin between two drops: where it leaves and meets their edges, and how its two sides curve. None: too far apart, or one lies inside the other
fn neck(a: (f32, f32), ra: f32, b: (f32, f32), rb: f32) -> Option<[(f32, f32); 8]> {
    let (x, y) = (b.0 - a.0, b.1 - a.1); let d = x.hypot(y); let gap = d - ra - rb; let reach = REACH * 2.0 * ra.min(rb); if gap > reach || d <= (ra - rb).abs() + 0.5 { return None; } let near = 1.0 - (gap / reach).max(0.0); let v = 0.06 + 0.4 * near;
    let (ua, ub) = if gap < 0.0 { (((ra * ra + d * d - rb * rb) / (2.0 * ra * d)).clamp(-1.0, 1.0).acos(), ((rb * rb + d * d - ra * ra) / (2.0 * rb * d)).clamp(-1.0, 1.0).acos()) } else { (0.0, 0.0) }; let t = y.atan2(x); let w = ((ra - rb) / d).clamp(-1.0, 1.0).acos(); use std::f32::consts::{FRAC_PI_2 as H, PI};
    let at = |c: (f32, f32), r: f32, a: f32| (c.0 + r * a.cos(), c.1 + r * a.sin()); let (a1, a2) = (t + ua + (w - ua) * v, t - ua - (w - ua) * v); let (b1, b2) = (t + PI - ub - (PI - ub - w) * v, t - PI + ub + (PI - ub - w) * v);
    let (p1, p2, p3, p4) = (at(a, ra, a1), at(b, rb, b1), at(b, rb, b2), at(a, ra, a2)); let k = (v * 2.4).min((p1.0 - p2.0).hypot(p1.1 - p2.1) / (ra + rb)) * (2.0 * d / (ra + rb)).min(1.0);
    Some([p1, at(p1, ra * k, a1 - H), at(p2, rb * k, b1 + H), p2, p3, at(p3, rb * k, b2 - H), at(p4, ra * k, a2 + H), p4])
}
/// the skin between the pressed button (`big`, bent by `bend`) and its neighbour `n`, if they touch
fn touch(b: &Body, (big, bend): (R, Bend), n: &Body) -> Option<[(f32, f32); 8]> {
    let m = bend.matrix(b.q.cx(), b.q.cy()); let map = |q: (f32, f32)| (q.0 * m.M11 + q.1 * m.M21 + m.M31, q.0 * m.M12 + q.1 * m.M22 + m.M32); let grown = Body { q: big, rad: b.rad * big.h / b.q.h.max(1.0), ..*b };
    let (mut from, mut to) = ((big.cx(), big.cy()), (0.0, 0.0)); for _ in 0..2 { to = end(n, map(from)); from = end(&grown, to); } neck(map(from), grown.rad.min(big.h / 2.0) * (bend.l * bend.c).sqrt(), to, n.rad.min(n.q.h / 2.0))
}
/// one skin round the pressed button and every button it touches
struct Melt { shape: ID2D1Geometry, all: R, parts: Vec<(ID2D1Geometry, C)>, hot: ID2D1Geometry }
fn melt(p: &Pen, b: &Body, (big, bend): (R, Bend), near: &[(Body, [(f32, f32); 8])]) -> Result<Melt> { unsafe {
    let f = &p.g.f; let m = bend.matrix(b.q.cx(), b.q.cy());
    let own: ID2D1Geometry = f.CreateRoundedRectangleGeometry(&rrect(big, b.rad * big.h / b.q.h.max(1.0)))?.cast()?; let hot: ID2D1Geometry = f.CreateTransformedGeometry(&own, &m)?.cast()?; let (mut shape, mut parts, mut all) = (hot.clone(), vec![], big.inset(-big.h));
    let join = |a: &ID2D1Geometry, b: &ID2D1Geometry| -> Result<ID2D1Geometry> { let g = f.CreatePathGeometry()?; let s = g.Open()?; a.CombineWithGeometry(b, D2D1_COMBINE_MODE_UNION, None, 0.1, &s)?; s.Close()?; g.cast() };
    for (n, k) in near {
        let v = |q: (f32, f32)| D2D_POINT_2F { x: q.0, y: q.1 }; let g = f.CreatePathGeometry()?; let s = g.Open()?; s.SetFillMode(D2D1_FILL_MODE_WINDING); s.BeginFigure(v(k[0]), D2D1_FIGURE_BEGIN_FILLED); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(k[1]), point2: v(k[2]), point3: v(k[3]) }); s.AddLine(v(k[4])); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(k[5]), point2: v(k[6]), point3: v(k[7]) }); s.EndFigure(D2D1_FIGURE_END_CLOSED); s.Close()?;
        let body: ID2D1Geometry = f.CreateRoundedRectangleGeometry(&rrect(n.q, n.rad))?.cast()?; let both = join(&body, &g.cast()?)?; shape = join(&shape, &both)?; parts.push((both, n.bg)); let (x, y) = (all.x.min(n.q.x), all.y.min(n.q.y)); all = r(x, y, (all.x + all.w).max(n.q.x + n.q.w) - x, (all.y + all.h).max(n.q.y + n.q.h) - y);
    }
    Ok(Melt { shape, all, parts, hot })
} }
/// draws the body of the button `b`. `lit`: the mouse is over it. `desk`: draws what lies behind the page, where it can be seen, for glass to bend
pub fn body(p: &Pen, m: &Model, b: Body, lit: f32, desk: Option<&dyn Fn(&Pen, R)>) {
    let (base, edge) = if frosted() { (0.0, 0.34) } else { (0.5, 0.17) };
    LAST.with(|l| l.borrow_mut().1.push(b)); let last = LAST.with(|l| l.borrow().0.clone()); let same = |x: &Body| (x.q.cx() - b.q.cx()).abs() < 1.0 && (x.q.cy() - b.q.cy()).abs() < 1.0;
    // the pressed one, and who is close enough to touch it
    let hot = if m.push(b.q).abs() > 0.004 { Some(b) } else { last.iter().copied().find(|x| m.push(x.q).abs() > 0.004) };
    if let Some((h, (big, bend, lift))) = hot.and_then(|h| Some((h, m.swell(h.q)?))) {
        let near: Vec<_> = last.iter().filter(|n| (n.q.cx() - h.q.cx()).abs() + (n.q.cy() - h.q.cy()).abs() > 1.0).filter_map(|n| Some((*n, touch(&h, (big, bend), n)?))).collect();
        if (same(&h) || near.iter().any(|n| same(&n.0))) && !crate::drop::flat() {
            // the first of them to be drawn draws the skin of all
            if MELTED.replace(true) { return; }
            if let Ok(k) = melt(p, &h, (big, bend), &near) {
                let to = m.press.map_or((0.0, 0.0), |p| p.to); let l = lift.clamp(0.0, 1.0);
                p.masked(&k.shape, k.all, || { match desk { Some(d) => d(p, k.all), None => p.rr(k.all, 0.0, BLACK.a(base)) } for (g, c) in &k.parts { p.fill_shape(g, *c); }
                    // held glass is lighter, and lightest under the finger
                    p.masked(&k.hot, k.all, || {
                        // what it lies over shines through and bends at its edge: the desktop and the buttons it touches
                        let mt = bend.matrix(h.q.cx(), h.q.cy()); let (w, t) = (big.w * mt.M11, big.h * mt.M22); let lens = r(h.q.cx() + bend.dx - w / 2.0, h.q.cy() + bend.dy - t / 2.0, w, t); let under = |p: &Pen| { match desk { Some(d) => d(p, k.all), None => p.rr(k.all, 0.0, BLACK.a(if base > 0.0 { 1.0 } else { 0.0 })) } for (n, _) in &near { p.rr(n.q, n.rad, BLACK.a(base)); p.rr(n.q, n.rad, n.bg); p.rim(n.q, n.rad, 0.3); } };
                        if near.is_empty() { under(p) } else { p.bent(lens, h.rad * t / h.q.h.max(1.0), 1.0, 0.16, under) } p.rr(k.all, 0.0, h.bg.a(h.bg.3 * if near.is_empty() { 1.0 } else { 0.86 })); p.rr(k.all, 0.0, WHITE.a(0.07 * lit.max(0.0) + 0.13 * l)); if l > 0.05 { let rad = 0.42 * h.q.h; let at = (to.0.clamp(big.x, big.x + big.w), to.1.clamp(big.y, big.y + big.h)); p.blurred(0.6 * rad, |p| p.dot(at.0, at.1, rad, WHITE.a(0.16 * l))); } });
                });
                p.edge_of(&k.shape, k.all.inset(0.5 * h.q.h), edge + 0.18 * l); return;
            }
        }
    }
    let Body { q, rad, bg } = b; match desk.filter(|_| base > 0.0) { Some(d) => p.layer(q, rad, 1.0, || { p.bent(q, rad, 1.0, 0.0, |p| d(p, q.inset(-q.h))); p.rr(q, 0.0, bg); }), None => { p.rr(q, rad, BLACK.a(base)); p.rr(q, rad, bg); } }
    if lit > 0.0 { p.rr(q, rad, WHITE.a(0.07 * lit)); } p.rim(q, rad, edge);
}
/// how the words on a button move with it: they grow as much as its shorter way allows, and dim for a moment when the finger comes down
pub fn face(m: &Model, q: R) -> (Bend, f32) {
    let Some((big, b, _)) = m.swell(q) else { return (Bend::REST, 1.0) }; let k = (big.w / q.w.max(1.0)).min(big.h / q.h.max(1.0)); let t = (m.now - m.press.map_or(0.0, |p| p.at)) as f32; (Bend { sx: k, sy: k, ..b }, 1.0 - 0.5 * (t / 0.04).clamp(0.0, 1.0) * (-9.0 * (t - 0.04).max(0.0)).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(p: &mut Press, from: f64, s: f64) -> (f64, f64) { let (mut lo, mut hi, mut t) = (9.0f64, -9.0f64, 0.0); while t < s { t += 1.0 / 144.0; p.step(1.0 / 144.0, from + t); lo = lo.min(p.lift.x); hi = hi.max(p.lift.x); } (lo, hi) }
    #[test] fn swells_and_springs_back() { let mut p = Press::new(5.0, 5.0, 0.0); let (_, hi) = run(&mut p, 0.0, 0.6); assert!((1.02..1.2).contains(&hi) && (p.lift.x - 1.0).abs() < 0.02, "{hi}"); p.up = Some(0.6); let (lo, _) = run(&mut p, 0.6, 1.4); assert!((-0.35..-0.15).contains(&lo), "a little smaller than at rest: {lo}"); assert!(!p.step(0.01, 3.0) && p.lift.x == 0.0); }
    #[test] fn a_pull_is_rubber() { assert!((rubber(10.0, 28.0) - 4.6).abs() < 0.1 && rubber(1e6, 28.0) < 28.0 && rubber(-10.0, 28.0) < 0.0); let q = r(0.0, 0.0, 56.0, 56.0); let mut p = Press::new(28.0, 28.0, 0.0); p.on = Some((Act::Close, q)); p.to = (28.0, 200.0); run(&mut p, 0.0, 1.0); let b = pull(&p, q); assert!((3.0..5.0).contains(&b.dy) && b.dx.abs() < 0.1); let k = b.c / b.l; assert!((1.03..1.07).contains(&k), "a little taller than wide: {k}"); let m = b.matrix(28.0, 28.0); assert!(m.M22 > 1.02 && m.M11 < 0.985); p.to = (28.0, 9000.0); run(&mut p, 1.0, 1.0); assert!(pull(&p, q).dy < 0.081 * 56.0, "never farther, also from the other end of the screen"); let wide = r(0.0, 0.0, 200.0, 56.0); p.to = (5000.0, 5000.0); run(&mut p, 2.0, 1.0); let (b, m) = (pull(&p, wide), pull(&p, wide).matrix(100.0, 28.0)); assert!(m.M12 == 0.0 && m.M21 == 0.0, "a wide button never tilts"); assert!(b.dx.hypot(b.dy) < 0.081 * 56.0); }
    #[test] fn necks() { assert!(neck((0.0, 0.0), 10.0, (25.0, 0.0), 10.0).is_none()); let k = neck((0.0, 0.0), 10.0, (22.0, 0.0), 10.0).unwrap(); assert!(k.iter().all(|q| q.0.is_finite() && q.1.is_finite()) && k[0].1 > 0.0 && k[7].1 < 0.0 && (k[0].0 - (22.0 - k[3].0)).abs() < 0.01); let b = |x: f32| Body { q: r(x, 0.0, 30.0, 10.0), rad: 5.0, bg: WHITE }; assert!(touch(&b(0.0), (b(0.0).q, Bend::REST), &b(32.0)).is_none() && touch(&b(0.0), (b(0.0).q.inset(-1.8), Bend::REST), &b(32.0)).is_some(), "at rest a row does not touch, pressed it does"); assert!(neck((0.0, 0.0), 10.0, (15.0, 0.0), 10.0).is_some() && neck((0.0, 0.0), 20.0, (3.0, 0.0), 5.0).is_none()); }
}
