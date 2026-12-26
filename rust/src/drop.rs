//! The knob of every slider, as on iOS 26: at rest a plain pill, touched it swells into a drop of clear glass that is larger
//! than its track, bends what lies under it and stretches while it moves.
use crate::{gfx::*, spring::*};
use windows::Win32::Graphics::Direct2D::{*, Common::*};
/// the drop follows the finger, and swells out faster than it settles
const FOLLOW: Kind = Kind { response: 0.16, damping: 0.86 }; const LAND: Kind = Kind { response: 0.36, damping: 0.68 }; const SWELL: Kind = Kind { response: 0.24, damping: 0.62 }; const SETTLE: Kind = Kind { response: 0.34, damping: 0.8 };
/// a click is short: the glass still shows this long
const SHOW: f64 = 0.26;
pub struct Knob { pub pos: Spring, pub lift: Spring, held: bool, age: f64, /// how far the whole bar is pulled, in its heights
    pub dx: Spring, pub dy: Spring }
impl Default for Knob { fn default() -> Self { Knob::at(0.0) } }
impl Knob {
    pub fn at(x: f64) -> Self { Knob { pos: Spring::at(x), lift: Spring::at(0.0), held: false, age: 9.0, dx: Spring::at(0.0), dy: Spring::at(0.0) } }
    pub fn press(&mut self) { self.held = true; self.age = 0.0; self.lift.go(1.0, SWELL); }
    pub fn drag(&mut self, x: f64) { self.pos.go(x, FOLLOW); }
    /// the whole bar goes a little way with the hand, like rubber. `x`, `y`: how far the hand is from where it came down, in heights of the bar
    pub fn tug(&mut self, x: f32, y: f32) { self.dx.go(crate::jelly::rubber(x, 0.13) as f64, FOLLOW); self.dy.go(crate::jelly::rubber(y, 0.13) as f64, FOLLOW); }
    /// moves by itself, as after a click
    pub fn go(&mut self, x: f64) { if x != self.pos.to { if !self.held { self.age = 0.0; self.lift.go(1.0, SWELL); } self.pos.go(x, LAND); } }
    /// only swells and settles, where it stands
    pub fn tap(&mut self) { self.age = 0.0; self.lift.go(1.0, SWELL); }
    pub fn let_go(&mut self, x: f64) { self.held = false; self.pos.go(x, LAND); }
    pub fn step(&mut self, dt: f64) -> bool {
        self.age += dt; if !self.held && self.lift.to > 0.0 && self.age > SHOW && (self.pos.x - self.pos.to).abs() < 0.04 { self.lift.go(0.0, SETTLE); }
        if !self.held { self.dx.go(0.0, LAND); self.dy.go(0.0, LAND); } let on = self.pos.step(dt) | self.lift.step(dt) | self.dx.step(dt) | self.dy.step(dt); on || self.held || self.lift.to > 0.0
    }
    /// the drop around (x, y); `w`, `h`: half its size at rest, `run`: how many of its widths one unit of `pos` is
    pub fn shape(&self, x: f32, y: f32, w: f32, h: f32, run: f32) -> R {
        let l = self.lift.x as f32; let v = (self.pos.v as f32 * run).abs().min(14.0) / 14.0; let (w, h) = (w * (1.0 + 0.42 * l + 0.34 * v), h * (1.0 + 0.3 * l - 0.2 * v)); r(x - w, y - h, 2.0 * w, 2.0 * h)
    }
}
/// what `draw` asks for: the page outside the drop, the picture behind everything, the page as it looks inside the drop
#[derive(Clone, Copy, PartialEq)]
pub enum Part { Out, Back, In }
/// 0 to 1 between `a` and `b`, soft at both ends
pub fn smooth(a: f32, b: f32, t: f32) -> f32 { let t = ((t - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
static FLAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// all glass off in Settings: a drop then blurs softly and bends nothing
pub fn flat() -> bool { FLAT.load(std::sync::atomic::Ordering::Relaxed) }
pub fn glass_off(off: bool) { FLAT.store(off, std::sync::atomic::Ordering::Relaxed); }
/// a dark `rest` makes dark glass, as on the iPhone: no white on it, hardly an edge, and a little colour split where it bends.
/// draws the drop `q` in the colour `rest`, or as glass where `lift` is 1. `under` draws what lies there
pub fn draw(p: &Pen, q: R, lift: f32, rest: C, a: f32, under: impl Fn(&Pen, Part)) {
    if a <= 0.003 { return under(p, Part::Out); } let l = lift.clamp(0.0, 1.0); let rad = q.h / 2.0; let dark = rest.0 < 0.5;
    // at rest nothing bends: no masks, they cost a lot on every frame
    if l <= 0.02 { under(p, Part::Out); p.rr(q, rad, rest.a(a)); return p.clip(q, || if a >= 1.0 { under(p, Part::In) } else { p.layer(q, rad, a, || under(p, Part::In)) }); }
    p.outside(q, rad, a, || under(p, Part::Out));
    p.layer(q, rad, a, || { let all = |p: &Pen| { if l > 0.02 { under(p, Part::Back); } p.rr(q.inset(-q.h), 0.0, rest.a(1.0 - l)); under(p, Part::In) }; if FLAT.load(std::sync::atomic::Ordering::Relaxed) { p.blurred(0.09 * q.h * l, all); } else if l > 0.02 { p.bent(q, rad, l, if dark { 0.16 } else { 0.0 }, all); if !dark { p.rr(q, rad, WHITE.a(0.07 * l)); } } else { all(p) } });
    if l > 0.02 { if dark { p.stroke_rr(q, rad, BLACK.a(0.55 * l * a), 1.0); p.rim(q, rad, 0.26 * l * a); } else { p.rim(q, rad, l * a); } }
}
impl Pen<'_> {
    /// everything but the rounded rectangle `q`; with `a` below 1 a part of it shows inside too
    pub fn outside(&self, q: R, rad: f32, a: f32, draw: impl Fn()) { unsafe {
        let all = r(-9e3, -9e3, 2e4, 2e4); let hole = || -> windows::core::Result<ID2D1Geometry> { let o: ID2D1Geometry = windows::core::Interface::cast(&self.g.f.CreateRectangleGeometry(&all.f())?)?; let i: ID2D1Geometry = windows::core::Interface::cast(&self.g.f.CreateRoundedRectangleGeometry(&rrect(q, rad))?)?; windows::core::Interface::cast(&self.g.f.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(o), Some(i)])?) };
        if a < 1.0 { self.layer(q, rad, 1.0 - a, || draw()); } match hole() { Ok(m) => self.masked(&m, all, draw), Err(_) => draw() }
    } }
    /// what `draw` draws, seen through a drop of glass: the edge bends it, the middle makes it a little larger. `k`: how strong, `split`: how much further green and blue are bent than red
    pub fn bent(&self, q: R, rad: f32, k: f32, split: f32, draw: impl FnOnce(&Pen)) { unsafe {
        let Ok(list) = self.recorded(draw) else { return }; let (reach, n) = (depth(q.w, q.h, rad) * k, 2.0f32); let (mw, mh) = (((q.w / n).ceil() as u32 + 4).min(900), ((q.h / n).ceil() as u32 + 4).min(500));
        let px = bend(mw, mh, n, q.w, q.h, rad); let show = || -> windows::core::Result<()> {
            let map = self.g.pixels_bmp(self.c, mw, mh, &px)?; let t = self.c.CreateEffect(&CLSID_D2D12DAffineTransform)?; t.SetInput(0, &map, true);
            let m = [n, 0.0, 0.0, n, q.x - 2.0 * n, q.y - 2.0 * n]; t.SetValue(D2D1_2DAFFINETRANSFORM_PROP_TRANSFORM_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_3X2, &m.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
            t.SetValue(D2D1_2DAFFINETRANSFORM_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?;
            let one = |scale: f32| -> windows::core::Result<ID2D1Effect> { let e = self.c.CreateEffect(&CLSID_D2D1DisplacementMap)?; e.SetInput(0, &list, true); e.SetInput(1, &t.GetOutput()?, true); e.SetValue(D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &scale.to_le_bytes())?;
                e.SetValue(D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_CHANNEL_SELECTOR_R.0 as u32).to_le_bytes())?; e.SetValue(D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_CHANNEL_SELECTOR_G.0 as u32).to_le_bytes())?; Ok(e) };
            if split <= 0.0 { self.c.DrawImage(&one(2.0 * reach)?.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); return Ok(()); }
            // red, green and blue one after the other, each bent a little more, then added up; green also carries how solid it is
            let sum = self.c.CreateEffect(&CLSID_D2D1Composite)?; sum.SetInputCount(3)?; sum.SetValue(D2D1_COMPOSITE_PROP_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_COMPOSITE_MODE_PLUS.0 as u32).to_le_bytes())?;
            for i in 0..3usize { let m = self.c.CreateEffect(&CLSID_D2D1ColorMatrix)?; m.SetInput(0, &one(2.0 * reach * (1.0 + split * (i as f32 - 1.0)))?.GetOutput()?, true); let mut k = [0f32; 20]; k[i * 5] = 1.0; if i == 1 { k[15] = 1.0; }
                m.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_5X4, &k.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?; m.SetValue(D2D1_COLORMATRIX_PROP_ALPHA_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_COLORMATRIX_ALPHA_MODE_STRAIGHT.0 as u32).to_le_bytes())?; sum.SetInput(i as u32, &m.GetOutput()?, true); }
            self.c.DrawImage(&sum.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(()) };
        if show().is_err() { self.c.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); }
    } }
    /// a strong soft blur with fuller colours, as behind the controls of an iPhone
    pub fn frosted_glass(&self, radius: f32, full: f32, draw: impl FnOnce(&Pen)) { unsafe {
        let Ok(list) = self.recorded(draw) else { return };
        let show = || -> windows::core::Result<()> { let b = self.blur_fx(radius, true)?; b.SetInput(0, &list, true); let m = self.c.CreateEffect(&CLSID_D2D1ColorMatrix)?; m.SetInput(0, &b.GetOutput()?, true); let mut k = [0f32; 20]; for (i, l) in [0.299, 0.587, 0.114].into_iter().enumerate() { for j in 0..3 { k[i * 4 + j] = l * (1.0 - full) + if i == j { full } else { 0.0 }; } } k[15] = 1.0;
            m.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_5X4, &k.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?; m.SetValue(D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0 as u32, D2D1_PROPERTY_TYPE_BOOL, &1u32.to_le_bytes())?;
            self.c.DrawImage(&m.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(()) };
        if show().is_err() { self.replay(&list); }
    } }
    /// shapes that flow together like drops of water: `shapes` are drawn black and blurred, what stays dense is filled with `fill`
    pub fn goo(&self, soft: f32, shapes: impl FnOnce(&Pen), fill: impl Fn(&Pen)) { unsafe {
        let show = || -> windows::core::Result<()> {
            let (s, f) = (self.recorded(shapes)?, self.recorded(&fill)?); let b = self.blur_fx(2.0 * soft, false)?; b.SetInput(0, &s, true);
            let m = self.c.CreateEffect(&CLSID_D2D1ColorMatrix)?; m.SetInput(0, &b.GetOutput()?, true); let mut k = [0f32; 20]; k[15] = 16.0; k[19] = -7.5;
            m.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_5X4, &k.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?; m.SetValue(D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0 as u32, D2D1_PROPERTY_TYPE_BOOL, &1u32.to_le_bytes())?;
            let e = self.c.CreateEffect(&CLSID_D2D1AlphaMask)?; e.SetInput(0, &f, true); e.SetInput(1, &m.GetOutput()?, true); self.c.DrawImage(&e.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(()) };
        if let Err(e) = show() { crate::util::log(&format!("goo: {e}")); fill(self); }
    } }
    /// the light on the edge of a drop: bright above, a thin line below
    pub fn rim(&self, q: R, rad: f32, a: f32) { let i = q.inset(0.6); self.stroke_grad(i, (rad - 0.6).max(0.0), &[(0.0, WHITE.a(0.75 * a)), (0.35, WHITE.a(0.16 * a)), (0.7, WHITE.a(0.14 * a)), (1.0, WHITE.a(0.5 * a))], 1.2); }
}
/// how wide the round edge of a piece of glass is: on a page it goes with the corner, not with the whole page
fn depth(w: f32, h: f32, rad: f32) -> f32 { w.min(h) * 0.3f32.min(0.9 * rad / w.min(h).max(1.0)) }
/// how far every point of a drop looks aside, as a picture: red is x, green is y, 128 is straight on. One pixel is `n` wide, with 2 pixels around it
fn bend(mw: u32, mh: u32, n: f32, w: f32, h: f32, rad: f32) -> Vec<u8> {
    let depth = depth(w, h, rad).max(1.0); let rad = rad.min(w / 2.0).min(h / 2.0); let mut o = Vec::with_capacity((mw * mh * 4) as usize);
    for y in 0..mh { for x in 0..mw {
        let (px, py) = ((x as f32 - 1.5) * n - w / 2.0, (y as f32 - 1.5) * n - h / 2.0); let (ax, ay) = (px.abs() - (w / 2.0 - rad), py.abs() - (h / 2.0 - rad)); let (cx, cy) = (ax.max(0.0), ay.max(0.0)); let l = (cx * cx + cy * cy).sqrt();
        let (nx, ny, d) = if l > 0.0 { (cx / l, cy / l, l - rad) } else if ax > ay { (1.0, 0.0, ax - rad) } else { (0.0, 1.0, ay - rad) };
        // a round edge: flat until `depth`, then steeper and steeper; the middle enlarges by looking a little inwards
        let t = (1.0 + d / depth).clamp(0.0, 1.0); let k = t * t * t; let (sx, sy) = (px.signum(), py.signum()); let one = |n: f32, s: f32, p: f32, half: f32| (128.0 - 127.0 * (0.9 * k * n * s + 0.1 * p / half * (1.0 - k)).clamp(-1.0, 1.0)).round() as u8;
        o.extend([0, one(ny, sy, py, h / 2.0), one(nx, sx, px, w / 2.0), 255]);
    } } o
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn the_bar_follows_the_hand_a_little_and_comes_back() { let mut k = Knob::at(1.0); k.press(); k.tug(9.0, -50.0); for _ in 0..200 { k.step(1.0 / 144.0); } assert!((0.08..0.13).contains(&k.dx.x) && (-0.13..-0.08).contains(&k.dy.x)); k.let_go(1.0); let mut n = 0; while k.step(1.0 / 144.0) && n < 400 { n += 1; } assert!(n < 400 && k.dx.x.abs() < 0.001 && k.dy.x.abs() < 0.001); }
    #[test] fn a_click_swells_moves_and_settles() { let mut d = Knob::at(1.0); d.go(2.0); let mut top = 0.0f64; let mut n = 0; while d.step(1.0 / 144.0) { top = top.max(d.lift.x); n += 1; assert!(n < 400, "never rests"); } assert!(top > 0.8 && d.lift.x == 0.0 && d.pos.x == 2.0, "{top}"); }
    #[test] fn the_middle_of_a_drop_looks_straight_and_its_edge_inwards() { let b = bend(54, 34, 2.0, 100.0, 60.0, 30.0); let at = |x: usize, y: usize| (b[(y * 54 + x) * 4 + 2] as i32 - 128, b[(y * 54 + x) * 4 + 1] as i32 - 128); let m = at(27, 17); assert!(m.0.abs() < 4 && m.1.abs() < 4, "{m:?}"); assert!(at(2, 17).0 > 60 && at(51, 17).0 < -60 && at(27, 2).1 > 60, "{:?}", (at(2, 17), at(51, 17), at(27, 2))); }
}
