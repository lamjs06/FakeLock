//! Every progress bar in the app. Shapes and colours from references 084937, 084909, 084202, 084956 and 9161_wide.
use crate::gfx::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Segments, Thick, Thin, Ring, Wide }
/// `t` 0..1; None = running with no known amount. `now` only moves the unknown kind.
pub fn draw(p: &Pen, st: Style, q: R, t: Option<f32>, tint: C, now: f64) {
    let v = t.unwrap_or(0.0).clamp(0.0, 1.0); let rad = q.h / 2.0;
    match st {
        Style::Segments => {
            let n = 16; let gap = q.w * 0.0057; let w = (q.w - gap * (n - 1) as f32) / n as f32; let f = v * n as f32;
            p.layer(q, rad, 1.0, || for i in 0..n {
                let s = r(q.x + i as f32 * (w + gap), q.y, w, q.h); p.rr(s, 1.0, TRACK);
                let k = (f - i as f32).clamp(0.0, 1.0); if k > 0.0 { p.rr(r(s.x, s.y, s.w * k, s.h), 1.0, tint); }
            });
        }
        Style::Ring => {
            let w = q.w * 0.095; let rr = q.w / 2.0 - w / 2.0; p.arc(q.cx(), q.cy(), rr, 0.0, 1.0, w, tint.a(0.22));
            match t { Some(_) => p.arc(q.cx(), q.cy(), rr, 0.0, v, w, tint), None => p.arc(q.cx(), q.cy(), rr, (now / 0.9).fract() as f32, 0.28, w, tint) }
        }
        _ => {
            p.rr(q, rad, if st == Style::Thin { tint.a(0.28) } else { TRACK });
            match t {
                Some(_) => p.rr(r(q.x, q.y, q.h + (q.w - q.h) * v, q.h), rad, tint),   // at 0 the fill is a dot
                None => p.layer(q, rad, 1.0, || { let k = (now / 1.3).fract() as f32; let w = q.w * 0.35; p.rr(r(q.x - w + (q.w + w) * k, q.y, w, q.h), rad, tint) }),
            }
        }
    }
}
