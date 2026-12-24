//! The clock of the lock screen as liquid glass. The glass engine only knows round boxes, so the digits are worked out here
//! once a minute: the wallpaper seen through them, frosted like the clock of macOS: blurred until only its colour is left, milky, with one thin bright edge.
use crate::gfx::*;
use windows::core::Result;
/// `s` centred in `q`, over the wallpaper `wall` that fills `screen`. The picture is as large as `q`
pub fn make(g: &Gfx, wall: &Bmp, screen: R, s: &str, q: R, fam: Fam, px: f32, weight: i32) -> Result<Bmp> {
    let (w, h) = (q.w.ceil() as u32, q.h.ceil() as u32); let c = g.ctx()?;
    let shot = |draw: &dyn Fn(&Pen)| -> Result<Vec<u8>> { let t = g.target(&c, w, h)?; unsafe { c.SetTarget(&t); c.BeginDraw(); c.Clear(None); draw(&Pen::new(g, &c)); let e = c.EndDraw(None, None); c.SetTarget(None); e?; } Ok(g.pixels(&c, &t)?.2) };
    let ink = shot(&|p| p.text(s, r(0.0, 0.0, q.w, q.h), fam, px, weight, Al::M, WHITE))?; let back = shot(&|p| p.image(wall, r(screen.x - q.x, screen.y - q.y, screen.w, screen.h), 0.0, 1.0))?;
    let ink: Vec<f32> = ink.chunks_exact(4).map(|c| c[3] as f32 / 255.0).collect(); g.pixels_bmp(&c, w, h, &glass(&ink, &back, w as usize, h as usize, px))
}
/// three box blurs, close to a real one
fn soften(v: &mut Vec<f32>, w: usize, h: usize, n: usize) {
    if n == 0 { return; } let k = 1.0 / (2 * n + 1) as f32; let mut o = vec![0.0; v.len()];
    for _ in 0..2 { for (len, step, lines, next) in [(w, 1, h, w), (h, w, w, 1)] {
        for l in 0..lines { let at = |i: isize| l * next + i.clamp(0, len as isize - 1) as usize * step; let mut sum: f32 = (-(n as isize)..=n as isize).map(|i| v[at(i)]).sum(); for i in 0..len as isize { o[at(i)] = sum * k; sum += v[at(i + n as isize + 1)] - v[at(i - n as isize)]; } } std::mem::swap(v, &mut o); } }
}
/// how far every point is from the outside, in pixels (chamfer distance, a few percent off)
fn depth(ink: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = ink.iter().map(|a| if *a >= 0.99 { 1e6 } else { *a }).collect(); let (a, b) = (1.0, 1.414);
    for y in 1..h - 1 { for x in 1..w - 1 { let i = y * w + x; if d[i] > 0.0 { d[i] = d[i].min(d[i - 1] + a).min(d[i - w] + a).min(d[i - w - 1] + b).min(d[i - w + 1] + b); } } }
    for y in (1..h - 1).rev() { for x in (1..w - 1).rev() { let i = y * w + x; if d[i] > 0.0 { d[i] = d[i].min(d[i + 1] + a).min(d[i + w] + a).min(d[i + w + 1] + b).min(d[i + w - 1] + b); } } } d
}
fn glass(ink: &[f32], back: &[u8], w: usize, h: usize, px: f32) -> Vec<u8> {
    let edge = px * 0.05; let d = depth(ink, w, h); let line_w = (px * 0.011).max(1.0);
    let mut wall: Vec<Vec<f32>> = (0..3).map(|k| back.chunks_exact(4).map(|c| c[k] as f32 / 255.0).collect()).collect(); for v in &mut wall { soften(v, w, h, (px * 0.085) as usize); }
    let mut shade = ink.to_vec(); soften(&mut shade, w, h, (px * 0.045) as usize); let drop = (px * 0.02) as usize;
    let mut o = vec![0u8; w * h * 4];
    for y in drop..h { for x in 0..w { let i = y * w + x; let a = ink[i]; let under = 0.2 * shade[i - drop * w] * (1.0 - a); if a <= 0.0 && under < 0.004 { continue; }
        // stronger colours first, then milk over them: the wallpaper gives a tint, never a picture
        let c = [wall[0][i], wall[1][i], wall[2][i]]; let grey = 0.114 * c[0] + 0.587 * c[1] + 0.299 * c[2];
        let line = (1.0 - (d[i] - line_w).max(0.0) / line_w).clamp(0.0, 1.0); let inner = (1.0 - d[i] / edge).clamp(0.0, 1.0); let milk = (0.7 + 0.05 * inner + 0.15 * line).min(1.0);
        for k in 0..3 { let v = (grey + (c[k] - grey) * 1.5).clamp(0.0, 1.0); o[i * 4 + k] = ((v + (1.0 - v) * milk) * a * 255.0).round() as u8; }
        o[i * 4 + 3] = ((a + under) * 255.0).round().min(255.0) as u8;
    } } o
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn a_bar_is_milky_with_a_brighter_edge() { let (w, h) = (120, 90); let ink: Vec<f32> = (0..w * h).map(|i| if (20..100).contains(&(i % w)) && (20..70).contains(&(i / w)) { 1.0 } else { 0.0 }).collect(); let back = vec![100u8; w * h * 4];
        let o = glass(&ink, &back, w, h, 148.0); let at = |x: usize, y: usize| (o[(y * w + x) * 4], o[(y * w + x) * 4 + 3]); assert_eq!(at(60, 45), (209, 255)); assert!(at(60, 20).0 > 220, "{:?}", at(60, 20)); assert_eq!(at(2, 2), (0, 0)); }
}
