//! The clock of the lock screen as liquid glass, measured on Apple's: light is *added*, the same to red, green and blue, so blue stays blue;
//! what lies behind stays visible, only a little out of focus; near the edge it bends like the rim of a lens; one hairline of light, hardly a shadow.
//! The shape of the digits becomes a few small pictures once a minute. The graphics card then lays them over the wallpaper, for every frame of a video too.
use crate::gfx::*;
use std::cell::RefCell;
use windows::{core::*, Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*}};
/// what the fonts do not have: Stencil is cut from the round digits, Rail is their outline alone. Pane is no digit: a capsule in the same glass, for the password, flat and without a rim
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Shape { #[default] Plain, Stencil, Rail, Pane }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub fam: Fam, pub weight: i32, pub shape: Shape, /// coloured glass
    pub tint: Option<C> }
/// `map`: how far each point looks aside, `soft` and `rim`: where the quiet middle and the bent edge are, `light`: what is added, `dark`: a breath of shadow outside,
/// `flat`: all of it in one picture, to lay over a video that the page cannot see
pub struct Digits { w: u32, h: u32, map: Bmp, soft: Bmp, rim: Bmp, light: Bmp, dark: Bmp, pub flat: Bmp, px: f32, tint: Option<C>, /// a light colour of this wallpaper, for the date
    pub date: C, /// how near the wallpaper is to white behind the date, 0 to 1: there only a shadow helps
    pub bright: f32, seen: RefCell<Option<((usize, u64, i32), Bmp)>> }
/// where a digit is cut, from its left to its right edge
fn slit(c: char) -> Option<f32> { match c { '0' | '5' | '6' | '8' | '9' => Some(0.5), '2' => Some(0.52), '3' => Some(0.55), '4' => Some(0.56), _ => None } }
/// the ink of one letter in a cell that begins at 0: left, right, and how far its middle is below the middle of the line
fn ink_box(g: &Gfx, c: char, k: Look, px: f32) -> (f32, f32, f32) {
    let Some(l) = g.layout(&c.to_string(), k.fam, px, k.weight, 1000.0, false) else { return (0.0, px * 0.5, 0.0) }; let o = unsafe { l.GetOverhangMetrics() }.unwrap_or_default(); let _: &DWRITE_OVERHANG_METRICS = &o;
    (-o.left, 1000.0 + o.right, (o.bottom - o.top) / 2.0)
}
/// `s` in the middle of `q`, over the wallpaper `wall` that fills `screen`
pub fn make(g: &Gfx, wall: Option<&Bmp>, screen: R, s: &str, q: R, px: f32, k: Look) -> Result<Digits> {
    let (w, h) = (q.w.ceil() as u32, q.h.ceil() as u32); let c = g.ctx()?;
    let shot = |draw: &dyn Fn(&Pen)| -> Result<Vec<u8>> { let t = g.target(&c, w, h)?; unsafe { c.SetTarget(&t); c.BeginDraw(); c.Clear(None); draw(&Pen::new(g, &c)); let e = c.EndDraw(None, None); c.SetTarget(None); e?; } Ok(g.pixels(&c, &t)?.2) };
    // every letter on its own, a little closer than the font has them, and the colon in the middle of the digits
    let mid = ink_box(g, '0', k, px).2; let gap = -0.01 * px; let cells: Vec<(char, f32, (f32, f32, f32))> = s.chars().map(|c| (c, g.text_w(&c.to_string(), k.fam, px, k.weight), ink_box(g, c, k, px))).collect();
    let mut x = (q.w - cells.iter().map(|c| c.1).sum::<f32>() - gap * (cells.len().max(1) - 1) as f32) / 2.0; let mut cuts = vec![]; let mut at = vec![];
    for (c, a, b) in &cells { at.push((c.to_string(), r(x - px, if *c == ':' { mid - b.2 } else { 0.0 }, a + 2.0 * px, q.h))); if let (Shape::Stencil, Some(f)) = (k.shape, slit(*c)) { cuts.push(x + b.0 + (b.1 - b.0) * f); } x += a + gap; }
    let ink = shot(&|p| if k.shape == Shape::Pane { p.rr(r(PAD, PAD, q.w - 2.0 * PAD, q.h - 2.0 * PAD), q.h, WHITE) } else { for (c, q) in &at { p.text(c, *q, k.fam, px, k.weight, Al::M, WHITE); } })?; let mut ink: Vec<f32> = ink.chunks_exact(4).map(|c| c[3] as f32 / 255.0).collect(); let (w, h) = (w as usize, h as usize);
    if !cuts.is_empty() {
        let half = 0.018 * px; for y in 0..h { for x in &cuts { for i in (x - half - 1.0).max(0.0) as usize..((x + half + 2.0) as usize).min(w) { ink[y * w + i] *= ((i as f32 + 0.5 - x).abs() - half + 0.5).clamp(0.0, 1.0); } } }
        file(&mut ink, w, h, px * 0.012);   // the corners of the cuts are round, like the ends of the digits
    }
    // the Mac's Classic digits have a small fillet on every corner, which SF Pro has not. The inner corners stay sharp
    if k.fam == Fam::Display { let sharp = ink.clone(); file(&mut ink, w, h, px * FILLET); for (a, s) in ink.iter_mut().zip(sharp) { *a = a.min(s); } }
    if k.shape == Shape::Rail { let d = depth(&ink, w, h); let t = (0.03 * px).max(1.5); for (a, d) in ink.iter_mut().zip(d) { *a *= (t - d + 0.5).clamp(0.0, 1.0); } }
    let back = match wall { Some(b) => shot(&|p| p.image(b, r(screen.x - q.x, screen.y - q.y, screen.w, screen.h), 0.0, 1.0))?, None => vec![90; w * h * 4] };
    let o = work_out(&ink, &back, w, h, px, k.tint, k.shape == Shape::Pane); let b = |v: &[u8]| g.pixels_bmp(&c, w as u32, h as u32, v);
    Ok(Digits { w: w as u32, h: h as u32, map: b(&o.map)?, soft: b(&o.soft)?, rim: b(&o.rim)?, light: b(&o.light)?, dark: b(&o.dark)?, flat: b(&o.flat)?, px, tint: k.tint, date: o.date, bright: o.bright, seen: Default::default() })
}
impl Digits {
    /// the digits over `back`, a picture that fills `screen`; `q`: where they stand. `frame`: which picture of a video it is
    pub fn over(&self, g: &Gfx, back: &Bmp, frame: u64, screen: R, q: R) -> Result<Bmp> {
        let key = (back.as_raw() as usize, frame, q.y.round() as i32 * 65536 + q.x.round() as i32); if let Some(b) = self.seen.borrow().as_ref().filter(|b| b.0 == key) { return Ok(b.1.clone()); }
        let c = g.ctx()?; let (w, h) = (self.w, self.h); let near = g.target(&c, w, h)?; let out = g.target(&c, w, h)?; let p = Pen::new(g, &c); let set = |e: &ID2D1Effect, i: i32, t: D2D1_PROPERTY_TYPE, v: &[u8]| unsafe { e.SetValue(i as u32, t, v) };
        unsafe {
            c.SetTarget(&near); c.BeginDraw(); p.image(back, r(screen.x - q.x, screen.y - q.y, screen.w, screen.h), 0.0, 1.0); c.EndDraw(None, None)?;
            let blur = |k: f32| -> Result<ID2D1Effect> { let e = p.blur_fx(self.px * k * 2.0, true)?; e.SetInput(0, &near, true); Ok(e) };
            let bent = c.CreateEffect(&CLSID_D2D1DisplacementMap)?; bent.SetInput(0, &blur(0.008)?.GetOutput()?, true); bent.SetInput(1, &self.map, true);
            set(&bent, D2D1_DISPLACEMENTMAP_PROP_SCALE.0, D2D1_PROPERTY_TYPE_FLOAT, &(2.0 * PUSH * self.px).to_le_bytes())?; set(&bent, D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT.0, D2D1_PROPERTY_TYPE_ENUM, &0u32.to_le_bytes())?; set(&bent, D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT.0, D2D1_PROPERTY_TYPE_ENUM, &1u32.to_le_bytes())?;
            c.SetTarget(&out); c.BeginDraw(); c.Clear(None); let add = |i: &ID2D1Image| c.DrawImage(i, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_PLUS);
            for (e, mask) in [(blur(0.035)?, &self.soft), (bent, &self.rim)] {
                let mut i = e.GetOutput()?;
                if let Some(t) = self.tint { let e = c.CreateEffect(&CLSID_D2D1ColorMatrix)?; e.SetInput(0, &i, true); set(&e, D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0, D2D1_PROPERTY_TYPE_MATRIX_5X4, &stain(t).iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?; i = e.GetOutput()?; }
                let m = c.CreateEffect(&CLSID_D2D1AlphaMask)?; m.SetInput(0, &i, true); m.SetInput(1, mask, true); add(&m.GetOutput()?);
            }
            add(&self.dark.cast()?); add(&self.light.cast()?); let e = c.EndDraw(None, None); c.SetTarget(None); e?;
        }
        *self.seen.borrow_mut() = Some((key, out.clone())); Ok(out)
    }
}
/// how far the edge looks inward at most, and how much of the tint and of its own brightness coloured glass has, in shares
const PUSH: f32 = 0.16; /// what a pane sees of the wallpaper around it, so its blur has no hard end
pub const PAD: f32 = 32.0; const STAIN: (f32, f32, f32) = (0.41, 0.34, 0.25);
/// colours in rows, what they become in columns: the tint, lighter where the wallpaper is light, and a little of the wallpaper itself
fn stain(t: C) -> [f32; 20] { let t = [t.0, t.1, t.2]; let mut m = [0.0; 20]; for (i, y) in [0.3, 0.59, 0.11].into_iter().enumerate() { for k in 0..3 { m[i * 4 + k] = STAIN.1 * t[k] * y + if i == k { STAIN.2 } else { 0.0 }; } } for k in 0..3 { m[16 + k] = STAIN.0 * t[k]; } m[15] = 1.0; m }
const FILLET: f32 = 0.018;
/// takes the sharp corners off: out of focus, then a clean edge again. Straight edges stay where they are
fn file(ink: &mut Vec<f32>, w: usize, h: usize, by: f32) { let n = by.round().max(1.0) as usize; soften(ink, w, h, n); for a in ink { *a = ((*a - 0.5) * 2.0 * n as f32 + 0.5).clamp(0.0, 1.0); } }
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
struct Work { map: Vec<u8>, soft: Vec<u8>, rim: Vec<u8>, light: Vec<u8>, dark: Vec<u8>, flat: Vec<u8>, date: C, bright: f32 }
/// 0 up to a light grey, 1 at white
fn near_white(lum: f32) -> f32 { ((lum - 0.68) / 0.24).clamp(0.0, 1.0) }
/// a dark wallpaper gets more light than a bright one, or the digits would drown in it
fn lift(lum: f32) -> f32 { 0.23 + 0.24 * (1.0 - lum).clamp(0.0, 1.0).powf(2.2) }
fn work_out(ink: &[f32], back: &[u8], w: usize, h: usize, px: f32, tint: Option<C>, pane: bool) -> Work {
    let d = depth(ink, w, h); let edge = px * 0.055; let line_w = (px * 0.0085).max(1.0); let mut hill = d.clone(); soften(&mut hill, w, h, 1);
    let mut lum: Vec<f32> = back.chunks_exact(4).map(|c| (c[0] as f32 * 0.11 + c[1] as f32 * 0.59 + c[2] as f32 * 0.3) / 255.0).collect(); soften(&mut lum, w, h, (px * 0.147) as usize);
    let (mut close, mut wide) = (ink.to_vec(), ink.to_vec()); soften(&mut close, w, h, (px * 0.015).ceil() as usize); soften(&mut wide, w, h, (px * 0.06) as usize); let fall = (px * 0.02) as usize;
    let n = w * h * 4; let mut o = Work { map: vec![128; n], soft: vec![0; n], rim: vec![0; n], light: vec![0; n], dark: vec![0; n], flat: vec![0; n], date: WHITE, bright: 0.0 }; let u = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    for i in 0..w * h {
        let j = i * 4; o.map[j + 3] = 255; let (x, y) = (i % w, i / w); let a = ink[i];
        let shade = if pane { 0.0 } else { 1.0 } * (0.10 * close[i] + 0.06 * if y >= fall { wide[i - fall * w] } else { 0.0 }) * (1.0 - a) * (1.0 + 2.6 * near_white(lum[i])); o.dark[j + 3] = u(shade); if a <= 0.0 { o.flat[j + 3] = u(shade); continue; }
        // the way to the middle of the stroke; at the rim the glass shows what lies further in
        let (gx, gy) = if x > 0 && x < w - 1 && y > 0 && y < h - 1 { (hill[i + 1] - hill[i - 1], hill[i + w] - hill[i - w]) } else { (0.0, 0.0) }; let len = (gx * gx + gy * gy).sqrt().max(1e-3); let (nx, ny) = (gx / len, gy / len);
        let k = if pane { 0.0 } else { (1.0 - d[i] / edge).clamp(0.0, 1.0) }; o.map[j + 2] = u(0.5 + nx * k * k * 0.5); o.map[j + 1] = u(0.5 + ny * k * k * 0.5); let m = k.powf(1.5) * 0.85; o.rim[j + 3] = u(a * m); o.soft[j + 3] = u(a).saturating_sub(o.rim[j + 3]);
        // the light comes from the upper left, and the glass answers it at the lower right
        let to = nx * 0.55 + ny * 0.83; let line = if pane { 0.0 } else { 1.0 } * (1.0 - (d[i] - 0.4).max(0.0) / line_w).clamp(0.0, 1.0) * (0.07 + 0.3 * (-to).max(0.0).powf(1.5) + 0.24 * to.max(0.0).powi(2));
        let more = (if pane { (lift(lum[i]) - 0.07) * (1.0 - near_white(lum[i])) } else { lift(lum[i]) } * if tint.is_some() { 0.35 } else { 1.0 } + line) * a; let t = tint.map_or([0.0; 3], |t| [t.2, t.1, t.0].map(|c| c * (STAIN.0 + STAIN.1 * lum[i]) * a));
        for c in 0..3 { o.light[j + c] = u(more); o.flat[j + c] = u(more + t[c]); } o.flat[j + 3] = u(shade + if tint.is_some() { (STAIN.0 + STAIN.1) * a } else { 0.0 });
    }
    let around = lum.iter().sum::<f32>() / lum.len().max(1) as f32;
    // the date stands over the upper part of this picture
    let mut s = [0.0f32; 3]; let mut count = 0.0; for y in 0..h / 6 { for x in w / 8..w * 7 / 8 { let j = (y * w + x) * 4; for c in 0..3 { s[c] += back[j + c] as f32 / 255.0; } count += 1.0; } } let s = s.map(|v| if count > 0.0 { v / count } else { 0.5 }); o.bright = near_white(0.11 * s[0] + 0.59 * s[1] + 0.3 * s[2]); if pane { o.bright = ((around - 0.45) / 0.35).clamp(0.0, 1.0); } let cool = 1.0 - s[0].min(s[1]).min(s[2]);
    let f = |v: f32, more: f32| (v + (1.0 - v) * 0.72 + more * cool).clamp(0.0, 1.0); o.date = C(f(s[2], -0.05), f(s[1], 0.03), f(s[0], 0.03), 1.0); o
}
#[cfg(test)]
mod tests { use super::*;
    fn bar(tint: Option<C>) -> (Work, usize) { let (w, h) = (160, 90); let ink: Vec<f32> = (0..w * h).map(|i| if (20..140).contains(&(i % w)) && (20..70).contains(&(i / w)) { 1.0 } else { 0.0 }).collect(); (work_out(&ink, &vec![100u8; w * h * 4], w, h, 148.0, tint, false), w) }
    #[test] fn light_is_added_and_the_edge_bends() { let (o, w) = bar(None); let at = |v: &[u8], x: usize, y: usize| { let j = (y * w + x) * 4; [v[j], v[j + 1], v[j + 2], v[j + 3]] };
        // the middle: the same light for each colour, nothing covered, nothing bent
        let m = at(&o.light, 80, 45); assert!(m[0] == m[1] && m[1] == m[2] && (60..110).contains(&m[0]) && m[3] == 0, "{m:?}"); assert_eq!(at(&o.map, 80, 45), [128, 128, 128, 255]); assert_eq!(at(&o.soft, 80, 45)[3], 255);
        // the left edge looks to the right, the lower one up, and both are brighter
        assert!(at(&o.map, 20, 45)[2] > 200 && at(&o.map, 80, 69)[1] < 60); assert!(at(&o.light, 20, 45)[0] > m[0] + 15 && at(&o.light, 80, 69)[0] > m[0] + 30); assert_eq!(at(&o.flat, 2, 2), [0, 0, 0, 0]); }
    #[test] fn a_tint_covers_more() { let (o, w) = bar(Some(C(1.0, 0.5, 0.5, 1.0))); let j = (45 * w + 80) * 4; assert!(o.flat[j + 2] > o.flat[j] + 40 && o.flat[j + 3] > 150); }
    #[test] fn dark_wallpapers_get_more_light() { assert!(lift(0.1) > 0.4 && (lift(1.0) - 0.23).abs() < 1e-6); }
}
/// on battery the video lies below the page: the light must be added to it by Windows itself. Shows a small window for a moment, and tells how long a new minute takes:
/// `cargo test --release light_reaches_what_lies_below -- --ignored --nocapture`
#[cfg(test)]
#[test] #[ignore] fn light_reaches_what_lies_below() { unsafe {
    use windows::Win32::{Graphics::Gdi::*, System::Com::*, UI::{HiDpi::*, WindowsAndMessaging::*}};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let g = Gfx::new().unwrap(); let (w, h) = (400.0, 200.0);
    let win = || { let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP, w!("Static"), None, WS_POPUP, 40, 400, 400, 200, None, None, None, None).unwrap(); SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW).unwrap(); h };
    let under = win(); let low = Surface::new(&g, under, 400, 200).unwrap(); let top = win(); let page = Surface::new(&g, top, 400, 200).unwrap(); let sea = C(0.1, 0.3, 0.5, 1.0);
    let k = Look { fam: Fam::Round, weight: 700, shape: Shape::Plain, tint: None }; let d = make(&g, None, r(0.0, 0.0, w, h), "11", r(0.0, 0.0, w, h), 160.0, k).unwrap();
    for _ in 0..4 { low.frame(&g, |p| p.rr(r(0.0, 0.0, w, h), 0.0, sea)).unwrap(); page.frame(&g, |p| p.image(&d.flat, r(0.0, 0.0, w, h), 0.0, 1.0)).unwrap(); } std::thread::sleep(std::time::Duration::from_millis(300));
    let dc = GetDC(None); let row: Vec<[i32; 3]> = (0..400).map(|x| { let c = GetPixel(dc, 40 + x, 500).0 as i32; [c & 255, c >> 8 & 255, c >> 16 & 255] }).collect(); ReleaseDC(None, dc); let _ = (DestroyWindow(top), DestroyWindow(under));
    let (out, inn) = (row[3], *row.iter().max_by_key(|c| c[0]).unwrap()); println!("outside {out:?}, brightest inside {inn:?}"); let mut mid: Vec<_> = row.iter().filter(|c| c[0] > out[0] + 40).copied().collect(); mid.sort(); let m = mid[mid.len() / 2]; println!("inside {m:?}");
    let more = [m[0] - out[0], m[1] - out[1], m[2] - out[2]]; assert!(more.iter().all(|v| *v > 60) && more.iter().max().unwrap() - more.iter().min().unwrap() < 12, "not the same light for each colour: {more:?}");
    let q = r(600.0, 120.0, 690.0, 210.0); let t = std::time::Instant::now(); for _ in 0..5 { make(&g, None, q, "09:41", q, 164.0, k).unwrap(); } println!("a new minute takes {} ms", t.elapsed().as_millis() / 5);
    let c = g.ctx().unwrap(); let b = g.target(&c, 1920, 1200).unwrap(); let d = make(&g, None, q, "09:41", q, 164.0, k).unwrap(); let t = std::time::Instant::now(); for n in 0..60 { d.over(&g, &b, n, r(0.0, 0.0, 1920.0, 1200.0), q).unwrap(); } println!("a picture of a video takes {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 60.0);
} }
