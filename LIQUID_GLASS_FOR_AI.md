# Liquid glass: everything an AI needs

Give this whole file to an AI. It holds the prompt, the links, the recipe with real numbers, and the source code.

## 1. The prompt

There was never one single prompt: the glass was built over many messages. This prompt sums up the result.
Fill in the two `<...>` parts.

```text
Build Apple-style Liquid Glass for my app: <what the app is, and its language or framework>.
Put it on: <for example cards, sliders, switches, the tab bar>.

Read the attached guide first. Use its recipe and numbers. Adapt its code instead of inventing a new effect.

The look
- Real glass bends the picture behind it. Never fake it with a white gradient and a border.
- The middle is clear and almost straight. The edge bends strongly, inwards.
- Little blur, a slight colour split at the edge, a thin light rim that is brightest at the top.
- Put enough dark tint under white text to keep it readable on a bright picture.

The motion
- Use springs, never fixed-time easing. A new target keeps the current position and speed.
- A knob is a plain pill at rest. Touched, it swells into a clear drop bigger than its track, stretches along its
  movement, gets a little flatter, then settles back into the plain pill.
- Cards that come close melt together like water, then pull apart. Cards at rest do not touch.
- Animation never delays a click.

The rules
- Glass goes on controls and floating panels, not on ordinary content. No glass on top of glass.
- Follow Apple's guidelines on materials. Respect the system's reduced motion and transparency settings.
- Redraw only when something changed. At rest, use almost no CPU or GPU.
- If the glass fails, show a plain dark or blurred panel. The app must keep working.

How to work
1. Make a small test first: one glass panel over a busy photo. Show me a picture before you go on.
2. Then add the moving drop, then melting cards, then the real screens.
3. Test over white, black and busy pictures, and check that text stays readable.
4. If you use liquid-rust, keep its licence notice in the app.
```

## 2. Links

| What | Link |
|---|---|
| Library that draws the lock screen glass (MIT or Apache-2.0) | https://github.com/al1h3n/liquid-rust |
| Its documentation | https://docs.rs/liquid-rust |
| Its showcase | https://al1h3n.github.io/liquid-rust-showcase/ |
| This app's code | https://github.com/lamjs06/PlayIsland |
| Apple: materials and Liquid Glass | https://developer.apple.com/design/human-interface-guidelines/materials |
| The same Apple page as plain data, readable without JavaScript | https://developer.apple.com/tutorials/data/design/human-interface-guidelines/materials.json |
| For React websites instead of Windows apps: Glisse (not used in this app) | https://glisse.kelvinzhang.ca |

The code online can be older than the code in this file.

## 3. Files

The project folder is `C:\Users\sonjl\FakeLock`.

| File | What it does | Origin |
|---|---|---|
| `rust/src/glass.rs` | Lock screen glass: cards, menu, round buttons, password box | Own code around liquid-rust |
| `rust/src/drop.rs` | The moving drop in sliders and the tab bar; also the liquid neck (`goo`) | Own code |
| `rust/src/blur.rs` | Live blur behind the open island | Own code around the Windows compositor |
| `rust/src/material.rs` | Chooses the background: glass, blur or black | Own code |
| `rust/src/spring.rs` | The springs | Own code |
| `rust/src/gfx.rs` | Direct2D helpers the files above need (not copied here, it is long) | Own code |
| `installer/lens.hlsl` | The lens shader of the Settings window | Own code |
| `installer/Liquid.cs` | Drop, switches, sliders and buttons in WPF | Own code |
| `installer/build.ps1` | Compiles the shader as `ps_2_0` to `lens.ps` | Own code |
| `rust/glasstest/` | Small test: D3D12 glass shared with D3D11 | Own code |
| `LIQUID_GLASS_PLAN.md` | Decisions, measurements and what failed | Notes |

## 4. Which method to use

| Situation | Method |
|---|---|
| You own the picture behind the glass (Rust) | liquid-rust, see `glass.rs` |
| One small moving knob (Direct2D) | Displacement map, see `drop.rs` |
| WPF or any app with pixel shaders | `lens.hlsl`; the easiest one to move to another language |
| The desktop or other windows are behind the glass | Windows host backdrop, see `blur.rs`. It blurs but cannot bend |

## 5. The recipe

**Card glass (liquid-rust, starting from `Material::clear()`)**

- refraction 0.9, dispersion 0.25, frost 3.0, specular 0.7, rim 0.16, hairline 0.16, edge 0.1, shadow 0
- Darkening under text: 0.5 for cards taller than 80 points, 0.38 for smaller ones, plus 0.6 x `veil`
- `veil = clamp((brightness - 0.3) * 0.9, 0, 0.5)`, where brightness (0 to 1) is that of the wallpaper
- Cards melt with `MELT = 20` points; resting cards are 13.8 points apart, so they let go
- Set `adapt_to_content = false` when the text is always white

**Bending of the drop (`drop.rs`)**

- `depth = 0.3 * min(width, height)`, `d` = signed distance to the edge (negative inside)
- `t = clamp(1 + d / depth, 0, 1)`, `k = t^3`
- `offset = 0.9 * k * normal + 0.1 * (p / half size) * (1 - k)`
- Store it as an image: red = x, green = y, value = `128 - 127 * offset`, so every point looks inwards. Draw with a displacement effect, scale `2 * depth * lift`
- On top: white tint 0.07, and a 1.2 wide rim with alpha 0.75, 0.16, 0.14, 0.5 from top to bottom

**Shape while moving** (`l` = lift 0 to 1, `v` = speed 0 to 1)

- width x `(1 + 0.42 l + 0.34 v)`, height x `(1 + 0.30 l - 0.20 v)`

**Springs** (`response` in seconds, `damping` 1 = no overshoot)

| Moment | Response | Damping |
|---|---|---|
| Follows the finger | 0.16 | 0.86 |
| Moves after a click | 0.36 | 0.68 |
| Swells when pressed | 0.24 | 0.62 |
| Settles back | 0.34 | 0.80 |

The drop stays glass for at least 0.26 s after a click.

**Two shapes flowing together (`goo`)**: draw both, blur them, multiply alpha by 16 and subtract 7.5, clamp, and use the
result as a mask for the fill.

## 6. Traps

- liquid-rust draws with D3D12 through wgpu. To use it in a D3D11 app, share the texture and use fences both ways.
  In the test, 0 of 200 frames were wrong with fences and 9 without.
- Versions are pinned: `liquid-rust = "=0.2.6"`, `wgpu = "30.0.1"`. Check the notes in `rust/Cargo.toml`.
- Start the engine on its own thread; it takes 2 to 4 s. Show the plain look until it is ready.
- If the graphics engine is lost, never wait for its fence: the app would freeze.
- Do not use masks at rest. A knob that is not moving is a plain rounded rectangle.
- Windows draws no backdrop blur when "Transparency effects" is off or in battery saver.

## 7. Source code

These files need the rest of the project to compile. Treat them as the reference, not as a finished package.

### `installer/lens.hlsl`

```hlsl
// A drop of clear glass: the middle is a little larger, the edge bends what lies under it. Compiled by build.ps1.
sampler2D src : register(s0);
float4 k : register(c0);   // width, height, corner radius, strength
float4 main(float2 uv : TEXCOORD) : COLOR
{
    float2 p = (uv - 0.5) * k.xy, c = max(abs(p) - k.xy * 0.5 + k.z, 0);
    float l = length(c) + 0.001, t = saturate(1 + (l - k.z) / (k.z * 0.6));
    t = t * t * t * k.w;
    return tex2D(src, 0.5 + (p * (1 - 0.1 * k.w * (1 - t)) - sign(p) * c / l * t * k.z * 0.6) / k.xy);
}

```

### `rust/src/drop.rs`

```rust
//! The knob of every slider, as on iOS 26: at rest a plain pill, touched it swells into a drop of clear glass that is larger
//! than its track, bends what lies under it and stretches while it moves.
use crate::{gfx::*, spring::*};
use windows::Win32::Graphics::Direct2D::{*, Common::*};
/// the drop follows the finger, and swells out faster than it settles
const FOLLOW: Kind = Kind { response: 0.16, damping: 0.86 }; const LAND: Kind = Kind { response: 0.36, damping: 0.68 }; const SWELL: Kind = Kind { response: 0.24, damping: 0.62 }; const SETTLE: Kind = Kind { response: 0.34, damping: 0.8 };
/// a click is short: the glass still shows this long
const SHOW: f64 = 0.26;
pub struct Knob { pub pos: Spring, pub lift: Spring, held: bool, age: f64 }
impl Default for Knob { fn default() -> Self { Knob::at(0.0) } }
impl Knob {
    pub fn at(x: f64) -> Self { Knob { pos: Spring::at(x), lift: Spring::at(0.0), held: false, age: 9.0 } }
    pub fn press(&mut self) { self.held = true; self.age = 0.0; self.lift.go(1.0, SWELL); }
    pub fn drag(&mut self, x: f64) { self.pos.go(x, FOLLOW); }
    /// moves by itself, as after a click
    pub fn go(&mut self, x: f64) { if x != self.pos.to { if !self.held { self.age = 0.0; self.lift.go(1.0, SWELL); } self.pos.go(x, LAND); } }
    /// only swells and settles, where it stands
    pub fn tap(&mut self) { self.age = 0.0; self.lift.go(1.0, SWELL); }
    pub fn let_go(&mut self, x: f64) { self.held = false; self.pos.go(x, LAND); }
    pub fn step(&mut self, dt: f64) -> bool {
        self.age += dt; if !self.held && self.lift.to > 0.0 && self.age > SHOW && (self.pos.x - self.pos.to).abs() < 0.04 { self.lift.go(0.0, SETTLE); }
        let on = self.pos.step(dt) | self.lift.step(dt); on || self.held || self.lift.to > 0.0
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
/// draws the drop `q` in the colour `rest`, or as glass where `lift` is 1. `under` draws what lies there
pub fn draw(p: &Pen, q: R, lift: f32, rest: C, a: f32, under: impl Fn(&Pen, Part)) {
    if a <= 0.003 { return under(p, Part::Out); } let l = lift.clamp(0.0, 1.0); let rad = q.h / 2.0;
    // at rest nothing bends: no masks, they cost a lot on every frame
    if l <= 0.02 { under(p, Part::Out); p.rr(q, rad, rest.a(a)); return p.clip(q, || if a >= 1.0 { under(p, Part::In) } else { p.layer(q, rad, a, || under(p, Part::In)) }); }
    p.outside(q, rad, a, || under(p, Part::Out));
    p.layer(q, rad, a, || { let all = |p: &Pen| { if l > 0.02 { under(p, Part::Back); } p.rr(q.inset(-q.h), 0.0, rest.a(1.0 - l)); under(p, Part::In) }; if l > 0.02 { p.bent(q, rad, l, all); p.rr(q, rad, WHITE.a(0.07 * l)); } else { all(p) } });
    if l > 0.02 { p.rim(q, rad, l * a); }
}
impl Pen<'_> {
    /// everything but the rounded rectangle `q`; with `a` below 1 a part of it shows inside too
    pub fn outside(&self, q: R, rad: f32, a: f32, draw: impl Fn()) { unsafe {
        let all = r(-9e3, -9e3, 2e4, 2e4); let hole = || -> windows::core::Result<ID2D1Geometry> { let o: ID2D1Geometry = windows::core::Interface::cast(&self.g.f.CreateRectangleGeometry(&all.f())?)?; let i: ID2D1Geometry = windows::core::Interface::cast(&self.g.f.CreateRoundedRectangleGeometry(&rrect(q, rad))?)?; windows::core::Interface::cast(&self.g.f.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(o), Some(i)])?) };
        if a < 1.0 { self.layer(q, rad, 1.0 - a, || draw()); } match hole() { Ok(m) => self.masked(&m, all, draw), Err(_) => draw() }
    } }
    /// what `draw` draws, seen through a drop of glass: the edge bends it, the middle makes it a little larger. `k`: how strong
    pub fn bent(&self, q: R, rad: f32, k: f32, draw: impl FnOnce(&Pen)) { unsafe {
        let Ok(list) = self.recorded(draw) else { return }; let (reach, n) = (q.h.min(q.w) * 0.3 * k, 2.0f32); let (mw, mh) = (((q.w / n).ceil() as u32 + 4).min(900), ((q.h / n).ceil() as u32 + 4).min(500));
        let px = bend(mw, mh, n, q.w, q.h, rad); let show = || -> windows::core::Result<()> {
            let map = self.g.pixels_bmp(self.c, mw, mh, &px)?; let t = self.c.CreateEffect(&CLSID_D2D12DAffineTransform)?; t.SetInput(0, &map, true);
            let m = [n, 0.0, 0.0, n, q.x - 2.0 * n, q.y - 2.0 * n]; t.SetValue(D2D1_2DAFFINETRANSFORM_PROP_TRANSFORM_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_3X2, &m.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
            t.SetValue(D2D1_2DAFFINETRANSFORM_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?;
            let e = self.c.CreateEffect(&CLSID_D2D1DisplacementMap)?; e.SetInput(0, &list, true); e.SetInput(1, &t.GetOutput()?, true); e.SetValue(D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &(2.0 * reach).to_le_bytes())?;
            e.SetValue(D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_CHANNEL_SELECTOR_R.0 as u32).to_le_bytes())?; e.SetValue(D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_CHANNEL_SELECTOR_G.0 as u32).to_le_bytes())?;
            self.c.DrawImage(&e.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(()) };
        if show().is_err() { self.c.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); }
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
/// how far every point of a drop looks aside, as a picture: red is x, green is y, 128 is straight on. One pixel is `n` wide, with 2 pixels around it
fn bend(mw: u32, mh: u32, n: f32, w: f32, h: f32, rad: f32) -> Vec<u8> {
    let depth = (w.min(h) * 0.3).max(1.0); let rad = rad.min(w / 2.0).min(h / 2.0); let mut o = Vec::with_capacity((mw * mh * 4) as usize);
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
    #[test] fn a_click_swells_moves_and_settles() { let mut d = Knob::at(1.0); d.go(2.0); let mut top = 0.0f64; let mut n = 0; while d.step(1.0 / 144.0) { top = top.max(d.lift.x); n += 1; assert!(n < 400, "never rests"); } assert!(top > 0.8 && d.lift.x == 0.0 && d.pos.x == 2.0, "{top}"); }
    #[test] fn the_middle_of_a_drop_looks_straight_and_its_edge_inwards() { let b = bend(54, 34, 2.0, 100.0, 60.0, 30.0); let at = |x: usize, y: usize| (b[(y * 54 + x) * 4 + 2] as i32 - 128, b[(y * 54 + x) * 4 + 1] as i32 - 128); let m = at(27, 17); assert!(m.0.abs() < 4 && m.1.abs() < 4, "{m:?}"); assert!(at(2, 17).0 > 60 && at(51, 17).0 < -60 && at(27, 2).1 > 60, "{:?}", (at(2, 17), at(51, 17), at(27, 2))); }
}

```

### `rust/src/spring.rs`

```rust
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

```

### `rust/src/glass.rs`

```rust
//! Real glass for the lock screen: liquid-rust (wgpu, D3D12) draws it into a picture that our D3D11 device shares.
//! The page is recorded first and tells which panes it wants; then the glass is drawn, but only if a pane or the picture
//! behind it changed; then the recorded page goes on screen. If anything fails, the glass is dropped and the cards are black.
use crate::{events::*, gfx::*, util::log};
use liquid_rust::{Frame, Material, Rect, Renderer, Scene, Shape};
use std::{cell::RefCell, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Arc, Mutex}, time::Instant};
use w12::Win32::Graphics::Direct3D12::{ID3D12Fence, ID3D12Resource};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::*, Direct3D11::*, Dxgi::*, Dxgi::Common::*}}};
type Dx12 = wgpu::hal::api::Dx12;
const TF: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

/// a piece of glass in screen pixels. `a`: how much of it is there. `melt`: it flows together with the panes of the same group that are nearer than so many points
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pane { pub q: R, pub rad: f32, pub a: f32, pub melt: Option<(u8, f32)>, /// share of the usual darkening
    pub dim: f32 }
/// how near two cards must be to pull at each other, in points. The gap between resting cards is 13.8 points: more than half of this, so they let go
pub const MELT: f32 = 20.0;
/// clear glass with little blur and a bright edge; `dark` keeps white text readable on it
fn material(a: f32, dark: f32) -> Material {
    let m = Material::clear(); let t = liquid_rust::Tone { lift: 0.02 * a, luminance_mix: 0.0, ..m.dark_tone };
    Material { refraction: 0.9 * a, dispersion: 0.25 * a, frost: 3.0 * a, specular: 0.7 * a, rim: 0.16 * a, rim_shade: 0.0, hairline: 0.16 * a, edge: 0.1 * a, shadow: liquid_rust::Shadow { opacity: 0.0, ..m.shadow }, light_tone: t, dark_tone: t, dim: dark * a, ..m }
}
/// what the page fills its panes with, and the panes it asked for. `a`: how much the glass covers the plain look
pub struct Sheet { pub bmp: Bmp, pub a: f32, /// how much black goes over it, so text stays readable on a bright wallpaper
    pub veil: f32, pub panes: RefCell<Vec<Pane>> }
/// the picture behind the glass; the same `Back` twice looks the same
#[derive(Clone, PartialEq, Default)]
pub struct Back { pub wall: Option<Bmp>, pub old: Option<Bmp>, pub art: Option<Bmp>, pub swap: f32, pub full: f32, pub q: (i32, i32, i32, i32), pub frame: u64 }
impl Back {
    fn paint(&self, p: &Pen, s: R) {
        match &self.wall { Some(b) => p.image(b, s, 0.0, 1.0), None => p.rr(s, 0.0, BLACK) } if self.full <= 0.0 { return; }
        let q = r(self.q.0 as f32, self.q.1 as f32, self.q.2 as f32, self.q.3 as f32); if let Some(o) = &self.old { p.image(o, q, 0.0, self.full); } if let Some(a) = &self.art { p.image(a, q, 0.0, self.full * self.swap); }
    }
}

/// the D3D12 side. Made once, on its own thread, because it takes seconds
#[derive(Clone)]
pub struct Engine { dev: wgpu::Device, q: wgpu::Queue, dead: Arc<AtomicBool> }
static NEW: Mutex<Option<Engine>> = Mutex::new(None);
static TURN: AtomicU32 = AtomicU32::new(0);
/// set while wgpu runs on the main thread: a panic in there must cost the glass, not the app
pub static GUARD: AtomicBool = AtomicBool::new(false);
/// starts making the engine for this graphics card; `Ev::Glass` says it is ready
pub fn load(g: &Gfx) {
    let Some(luid) = card(g) else { return }; let me = TURN.fetch_add(1, Relaxed) + 1;
    let _ = std::thread::Builder::new().name("glass".into()).spawn(move || {
        unsafe { use windows::Win32::System::Threading::*; let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
        match engine(luid) { Ok(e) => if TURN.load(Relaxed) == me { *NEW.lock().unwrap() = Some(e); send(Ev::Glass); }, Err(e) => log(&format!("glass: {e}; the cards stay black")) }
    });
}
pub fn take() -> Option<Engine> { NEW.lock().unwrap().take() }
/// the card our own drawing uses, or None for software drawing
fn card(g: &Gfx) -> Option<i64> { unsafe { let d = g.d3d.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.GetDesc().ok()?; (d.VendorId != 0x1414).then_some(((d.AdapterLuid.HighPart as i64) << 32) | d.AdapterLuid.LowPart as i64) } }
pub fn engine(luid: i64) -> std::result::Result<Engine, String> { unsafe {
    let t = Instant::now(); let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = wgpu::Backends::DX12;
    // shortcut: wgpu opens every graphics card here, the RTX too; upgrade when it can open one by its id
    let a = pollster::block_on(wgpu::Instance::new(d).enumerate_adapters(wgpu::Backends::DX12)).into_iter().find(|a| a.as_hal::<Dx12>().and_then(|h| h.as_raw().GetDesc().ok()).map_or(false, |d| (((d.AdapterLuid.HighPart as i64) << 32) | d.AdapterLuid.LowPart as i64) == luid)).ok_or("our graphics card has no D3D12")?;
    let (dev, q) = pollster::block_on(a.request_device(&wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(|e| e.to_string())?;
    let dead = Arc::new(AtomicBool::new(false)); let (x, y) = (dead.clone(), dead.clone());
    dev.on_uncaptured_error(Arc::new(move |e: wgpu::Error| if !x.swap(true, Relaxed) { log(&format!("glass: {e}")) })); dev.set_device_lost_callback(move |_, s| if !y.swap(true, Relaxed) { log(&format!("glass: device lost {s}")) });
    drop(Renderer::new(&dev, TF)); // the slow part is making the shaders; the driver keeps them for the next one
    log(&format!("glass ready in {} ms", t.elapsed().as_millis())); Ok(Engine { dev, q, dead })
} }

/// everything one lock needs, dropped when it opens
pub struct Glass { e: Engine, r: Renderer, c: ID2D1DeviceContext, ic: ID3D11DeviceContext4, f11: ID3D11Fence, f12: ID3D12Fence, n: u64, back: Bmp, vb: wgpu::TextureView, vg: wgpu::TextureView, pub size: (u32, u32), last: Option<(Vec<Pane>, Back)>, pub sheet: Sheet, pub drawn: u32 }
impl Glass {
    pub fn new(g: &Gfx, e: &Engine, w: u32, h: u32) -> std::result::Result<Glass, String> { guard(|| unsafe { Self::make(g, e, w, h) }) }
    unsafe fn make(g: &Gfx, e: &Engine, w: u32, h: u32) -> std::result::Result<Glass, String> {
        let s = |e: Error| e.to_string(); let d: ID3D11Device5 = g.d3d.cast().map_err(s)?; let ic: ID3D11DeviceContext4 = d.GetImmediateContext().map_err(s)?.cast().map_err(s)?; let c = g.ctx().map_err(s)?;
        let mut f = None; d.CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut f).map_err(s)?; let f11: ID3D11Fence = f.ok_or("no fence")?; let k = f11.CreateSharedHandle(None, GENERIC_ALL.0, None).map_err(s)?;
        let mut f12: Option<ID3D12Fence> = None; let o = e.dev.as_hal::<Dx12>().ok_or("no D3D12")?.raw_device().OpenSharedHandle(w12::Win32::Foundation::HANDLE(k.0), &mut f12); let _ = CloseHandle(k); o.map_err(|e| e.to_string())?;
        let pic = || -> std::result::Result<(Bmp, wgpu::TextureView), String> {
            let td = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: (D3D11_RESOURCE_MISC_SHARED | D3D11_RESOURCE_MISC_SHARED_NTHANDLE).0 as u32 };
            let mut t = None; d.CreateTexture2D(&td, None, Some(&mut t)).map_err(s)?; let t = t.ok_or("no picture")?; let b = g.wrap(&c, &t.cast().map_err(s)?).map_err(s)?;
            let k = t.cast::<IDXGIResource1>().and_then(|t| t.CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0, None)).map_err(s)?; let mut x: Option<ID3D12Resource> = None;
            let o = e.dev.as_hal::<Dx12>().ok_or("no D3D12")?.raw_device().OpenSharedHandle(w12::Win32::Foundation::HANDLE(k.0), &mut x); let _ = CloseHandle(k); o.map_err(|e| e.to_string())?;
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }; let t = wgpu::hal::dx12::Device::texture_from_raw(x.ok_or("no shared picture")?, TF, wgpu::TextureDimension::D2, size, 1, 1);
            Ok((b, e.dev.create_texture_from_hal::<Dx12>(t, &wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: TF, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }, wgpu::TextureUses::PRESENT).create_view(&Default::default())))
        };
        let ((back, vb), (bmp, vg)) = (pic()?, pic()?); let r = Renderer::new(&e.dev, TF); if e.dead.load(Relaxed) { return Err("the engine stopped".into()); }
        Ok(Glass { e: e.clone(), r, c, ic, f11, f12: f12.ok_or("no shared fence")?, n: 0, back, vb, vg, size: (w, h), last: None, sheet: Sheet { bmp, a: 1.0, veil: 0.0, panes: Default::default() }, drawn: 0 })
    }
    /// `wall`: the wallpaper the cards will stand on
    pub fn on(mut self, g: &Gfx, wall: Option<&Bmp>) -> Glass { self.sheet.veil = wall.map_or(0.0, |b| veil(middle_brightness(g, b))); self }
    /// draws the panes the page asked for since the last call. After an error this object must go
    pub fn render(&mut self, g: &Gfx, b: Back) -> std::result::Result<(), String> {
        if self.e.dead.load(Relaxed) { return Err("the engine stopped".into()); } let panes = self.sheet.panes.take(); if panes.is_empty() { return Ok(()); }
        let (same, behind) = self.last.as_ref().map_or((false, false), |l| (l.0 == panes, l.1 == b)); if same && behind { return Ok(()); }
        let s = |e: Error| e.to_string(); let (w, h) = self.size;
        unsafe {
            if !behind { self.c.SetTarget(&self.back); self.c.BeginDraw(); b.paint(&Pen::new(g, &self.c), r(0.0, 0.0, w as f32, h as f32)); let e = self.c.EndDraw(None, None); self.c.SetTarget(None); e.map_err(s)?; }
            self.n += 2; let n = self.n; self.ic.Signal(&self.f11, n - 1).map_err(s)?; self.ic.Flush();
            let done = guard(|| self.submit(&panes, !behind, n)).and_then(|_| if self.e.dead.load(Relaxed) { Err("the engine stopped".to_string()) } else { Ok(()) });
            // our own drawing waits only for glass that was really handed in: waiting for a lost one would freeze the lock
            if let Err(e) = done { let _ = self.f12.Signal(n); return Err(e); } self.ic.Wait(&self.f11, n).map_err(s)?;
        }
        self.last = Some((panes, b)); self.drawn += 1; Ok(())
    }
    unsafe fn submit(&mut self, panes: &[Pane], changed: bool, n: u64) -> std::result::Result<(), String> {
        let k = self.size.1 as f32 / 864.0; // the library counts in points: 1080 px at 125 %
        let mut s = Scene::new(); s.physics = false; s.glass_on_glass = false; s.appearance.dark = true; s.appearance.adapt_to_content = false; // our text is white
        let mut groups = std::collections::HashMap::new();
        for (i, p) in panes.iter().enumerate() { let x = liquid_rust::Glass::new(Rect::new(p.q.x / k, p.q.y / k, p.q.w / k, p.q.h / k)).shape(Shape::Circular(p.rad / k)).material(material(p.a, if p.melt.is_some() { ((if p.q.h / k > 80.0 { 0.5 } else { 0.38 }) + self.sheet.veil * 0.6) * p.dim } else { 0.0 })); let x = match p.melt { Some((n, near)) => { let c = *groups.entry(n).or_insert_with(|| s.add_container(near, n as i32)); x.container(c) } None => x.z(i as i32 + 1) }; s.add(x); } s.update(0.0);
        { let q = self.e.q.as_hal::<Dx12>().ok_or("no queue")?; q.add_wait_fence(self.f12.clone(), n - 1); q.add_signal_fence(self.f12.clone(), n); }
        let mut e = self.e.dev.create_command_encoder(&Default::default()); self.r.render(&self.e.dev, &self.e.q, &mut e, &Frame { content: &self.vb, target: &self.vg, size: self.size, scale: k, content_changed: changed }, &s); self.e.q.submit([e.finish()]);
        // a lost engine drops the work without a word: then the signal is still waiting here, and nobody would ever send it
        if self.e.q.as_hal::<Dx12>().map_or(true, |q| q.remove_signal_fence(&self.f12)) { return Err("the engine did not take the work".into()); } Ok(())
    }
    /// for the test of a lost graphics engine
    pub fn break_it(&self) { self.e.dev.destroy(); }
}
fn veil(bright: f32) -> f32 { ((bright - 0.3) * 0.9).clamp(0.0, 0.5) }
#[cfg(test)]
mod tests { #[test] fn only_bright_wallpapers_are_darkened() { assert_eq!((super::veil(0.0), super::veil(0.3), super::veil(1.0)), (0.0, 0.0, 0.5)); assert!(super::veil(0.6) > 0.2); } }
fn guard<T>(f: impl FnOnce() -> std::result::Result<T, String>) -> std::result::Result<T, String> { GUARD.store(true, Relaxed); let x = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)); GUARD.store(false, Relaxed); x.unwrap_or_else(|_| Err("wgpu gave up".into())) }
/// the engine for the picture mode, made on the spot
pub fn now(g: &Gfx, w: u32, h: u32) -> Option<Glass> { let e = engine(card(g)?).map_err(|e| eprintln!("glass: {e}")).ok()?; Glass::new(g, &e, w, h).map_err(|e| eprintln!("glass: {e}")).ok() }

```

### `rust/src/material.rs`

```rust
//! The backgrounds of the island and of cards, and nothing else. Views never paint their own: on the lock screen a card is
//! real glass (glass.rs) when the pen has some, and blurred wallpaper when it has none. The island is black;
//! an open page of it turns to clear glass towards the bottom: the window is see-through there, and Windows blurs what is behind it (blur.rs). Nothing is captured.
use crate::gfx::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Island, Card, Chip, /// the "…" menu, a round button on the artwork page, the password box
    Menu, Round, Field }
pub fn paint(p: &Pen, q: R, rad: f32, kind: Kind, a: f32) {
    let glass = if matches!(kind, Kind::Island | Kind::Chip) { None } else { p.glass };
    let thin = 1.0 - glass.map_or(0.0, |s| s.a);
    if thin > 0.0 { let a = a * thin; if let (Kind::Card, Some((b, s))) = (kind, &*p.frost.borrow()) { p.layer(q, rad, a, || { p.image(b, *s, 0.0, 1.0); p.rr(q, 0.0, BLACK.a(0.35)); }); } else { p.rr(q, rad, match kind { Kind::Island | Kind::Card => BLACK.a(a), Kind::Chip => C::rgb(0x1C1C1E).a(a), Kind::Menu => C(0.11, 0.11, 0.12, 0.94 * a), Kind::Round | Kind::Field => WHITE.a(0.18 * a) }); } }
    if let Some(s) = glass { p.pane(s, q, rad, a, (kind == Kind::Card).then_some((1, crate::glass::MELT))); if matches!(kind, Kind::Menu | Kind::Field) { p.rr(q, rad, BLACK.a((s.veil + if kind == Kind::Menu { 0.4 } else { 0.0 }) * s.a * a)); } }
}
/// the island: black on top, `low` of the black left at the bottom. `bar`: the tab bar below it, how far it has dripped out, and how soft the two still are
pub fn island(p: &Pen, q: R, rad: f32, a: f32, low: f32, bar: Option<(R, R, f32)>) {
    let stops = [(0.0, BLACK.a(a)), (0.5, BLACK.a(a)), (0.78, BLACK.a(a * (low + (1.0 - low) * 0.5))), (1.0, BLACK.a(a * low))];
    let body = |p: &Pen, c: &[(f32, C)]| if low >= 1.0 { p.rr(q, rad, c[0].1) } else { p.grad(q, rad, c, false) };
    match bar {
        None => body(p, &stops),
        Some((b, _, soft)) if soft <= 0.3 => { body(p, &stops); p.rr(b, b.h / 2.0, stops[3].1); }
        Some((b, neck, soft)) => { let all = r(q.x.min(b.x) - soft * 3.0, q.y, q.w.max(b.w) + soft * 6.0, (b.y + b.h).max(q.y + q.h) - q.y + soft * 3.0);
            // the top is cut straight, so the blur does not round the screen edge off
            p.clip(all, || p.goo(soft, |p| { p.rr(q, rad, BLACK); p.rr(b, b.h / 2.0, BLACK); if neck.w > 0.0 { p.rr(neck, 0.0, BLACK); } }, |p| p.grad_over(all, 0.0, q, &stops))); }
    }
    let rim = (1.0 - low) * a; if rim > 0.01 { p.stroke_grad(q.inset(0.5), (rad - 0.5).max(0.0), &[(0.0, WHITE.a(0.0)), (0.5, WHITE.a(0.0)), (1.0, WHITE.a(0.34 * rim))], 1.0); }
}
/// a part of the "…" menu while it pours out of its button; parts nearer than `near` points flow together. `dim` 0: as clear as the button
pub fn blob(p: &Pen, q: R, rad: f32, near: f32, dim: f32) {
    let a = 1.0;
    let thin = 1.0 - p.glass.map_or(0.0, |s| s.a); if thin > 0.0 { p.rr(q, rad, C(0.11, 0.11, 0.12, 0.94 * a * thin)); } if let Some(s) = p.glass { p.pane(s, q, rad, a, Some((2, near))); if let Some(k) = s.panes.borrow_mut().last_mut() { k.dim = dim; } }
}

```

### `rust/src/blur.rs`

```rust
//! The glass of the open island: Windows blurs what is behind the window, live. Nothing is captured, so there is no
//! yellow border, and the island stays visible in screenshots. The black tint over it is drawn by material.rs.
use crate::gfx::*;
use windows::core::*; use windows::Foundation::Numerics::*; use windows::Win32::Foundation::*; use windows::UI::Composition::{Desktop::DesktopWindowTarget, *};
use windows::Win32::System::WinRT::{Composition::ICompositorDesktopInterop, *}; use windows::Win32::Graphics::Dwm::*;
/// the island and the tab bar below it
pub struct Blur { v: [(SpriteVisual, RectangleClip); 2], now: [(R, f32, f32); 2], _t: DesktopWindowTarget, _c: Compositor }
impl Blur {
    pub fn new(hwnd: HWND) -> Result<Blur> { unsafe {
        // the compositor needs a queue on this thread; it lives as long as the thread
        thread_local!(static Q: std::cell::RefCell<Option<windows::System::DispatcherQueueController>> = Default::default());
        Q.with(|q| -> Result<()> { let mut q = q.borrow_mut(); if q.is_none() { *q = Some(CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: 12, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?); } Ok(()) })?;
        let on = TRUE; DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4)?;
        let c = Compositor::new()?; let t = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?; let root = c.CreateContainerVisual()?; t.SetRoot(&root)?; let brush = c.CreateHostBackdropBrush()?;
        let one = || -> Result<_> { let v = c.CreateSpriteVisual()?; v.SetBrush(&brush)?; v.SetOpacity(0.0)?; let k = c.CreateRectangleClip()?; v.SetClip(&k)?; root.Children()?.InsertAtTop(&v)?; Ok((v, k)) };
        Ok(Blur { v: [one()?, one()?], now: [(r(0.0, 0.0, 0.0, 0.0), 0.0, 0.0); 2], _t: t, _c: c })
    } }
    /// where the glass is, its corner and how much of it shows
    pub fn set(&mut self, i: usize, q: R, rad: f32, a: f32) { if self.now[i] == (q, rad, a) || a <= 0.0 && self.now[i].2 <= 0.0 { return; } self.now[i] = (q, rad, a); let (v, k) = &self.v[i];
        let _ = (|| { v.SetOffset(Vector3 { X: q.x, Y: q.y, Z: 0.0 })?; v.SetSize(Vector2 { X: q.w, Y: q.h })?; k.SetRight(q.w)?; k.SetBottom(q.h)?; let c = Vector2 { X: rad, Y: rad }; k.SetTopLeftRadius(c)?; k.SetTopRightRadius(c)?; k.SetBottomLeftRadius(c)?; k.SetBottomRightRadius(c)?; v.SetIsVisible(a > 0.0)?; v.SetOpacity(a.clamp(0.0, 1.0)) })(); }
}
/// Windows draws no blur with "Transparency effects" off or in battery saver
pub fn allowed() -> bool { unsafe {
    use windows::Win32::System::{Power::*, Registry::*}; let (mut v, mut z, mut p) = (1u32, 4u32, SYSTEM_POWER_STATUS::default());
    let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut z)); let _ = GetSystemPowerStatus(&mut p); v != 0 && p.SystemStatusFlag == 0
} }
#[cfg(test)] mod tests {
    use super::*; use windows::Win32::UI::WindowsAndMessaging::*; use windows::Win32::Graphics::Gdi::*;
    /// shows a test pattern and the real island glass over it for a moment, and keeps a picture of only that pattern
    #[test] #[ignore] fn blurs_what_is_behind() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let (w, h) = (900, 420); let dir = std::path::PathBuf::from(std::env::var_os("FAKELOCK_BLUR").expect("a folder")); let g = Gfx::new().unwrap();
        extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } } RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wp), lpszClassName: w!("BlurTest"), ..Default::default() });
        let mk = |ex: WINDOW_EX_STYLE| { let h = CreateWindowExW(ex | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlurTest"), None, WS_POPUP, 300, 300, w, h, None, None, None, None).unwrap(); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); h };
        let back = mk(WINDOW_EX_STYLE(0)); let sb = Surface::new(&g, back, w as u32, h as u32).unwrap();
        sb.frame(&g, |p| { p.rr(r(0.0, 0.0, 450.0, 420.0), 0.0, WHITE); p.rr(r(450.0, 0.0, 450.0, 420.0), 0.0, C::rgb(0xE00010)); for y in 0..14 { for x in 0..9 { p.text("Google", r(x as f32 * 100.0 + 8.0, y as f32 * 30.0, 100.0, 30.0), Fam::Text, 20.0, 600, Al::L, if x < 5 { BLACK } else { WHITE }); } } }).unwrap();
        let top = mk(WS_EX_TRANSPARENT | WS_EX_LAYERED); SetLayeredWindowAttributes(top, COLORREF(0), 255, LWA_ALPHA).unwrap(); let st = Surface::new(&g, top, w as u32, h as u32).unwrap(); let mut b = Blur::new(top).unwrap();
        let mut m = crate::shots::demo(&g, None); m.call = None; m.cal_on = true; m.agents.clear(); m.now = 100.0; let mut i = crate::island::Island::new(); let v = |n| if n < 30 { crate::views::View::Grid } else { crate::views::View::Player };
        for n in 0..60 { if n == 0 || n == 30 { m.clear = if n < 30 { 0.4 } else { 0.56 }; i.go(v(n), &m); for _ in 0..900 { i.step(1.0 / 180.0, &m); } }
            st.frame(&g, |p| i.draw(p, &m, 450.0, 0.0, 54.0)).unwrap(); for (k, (q, rad, a)) in i.glass.into_iter().enumerate() { b.set(k, q, rad, a); } let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(12));
            if n == 28 || n == 59 { let s = GetDC(None); let d = CreateCompatibleDC(s); let mut p = std::ptr::null_mut(); let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let o = CreateDIBSection(d, &i, DIB_RGB_COLORS, &mut p, None, 0).unwrap(); SelectObject(d, o); BitBlt(d, 0, 0, w, h, s, 300, 300, SRCCOPY).unwrap(); let _ = GdiFlush(); std::fs::write(dir.join(format!("b{n}.raw")), std::slice::from_raw_parts(p as *const u8, (w * h * 4) as usize)).unwrap(); let _ = DeleteDC(d); ReleaseDC(None, s); } }
        let _ = DestroyWindow(top); let _ = DestroyWindow(back);
    } }
}

```

### `installer/Liquid.cs`

```csharp
// Liquid glass of the Settings window: springs, and a drop of glass that swells under the mouse, bends what lies under it
// (lens.hlsl), stretches while it moves and settles. Used by the switches, the sliders, the sidebar and the choice pills.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Media3D;

class Spring
{
    public double X, V, To, Response = 0.36, Damping = 0.68;
    public Spring(double x) { X = To = x; }
    public void Go(double to, double response, double damping) { To = to; Response = response; Damping = damping; }
    // true while it moves
    public bool Step(double dt)
    {
        double w = 2 * Math.PI / Response; dt /= 4;
        for (int i = 0; i < 4; i++) { V += (w * w * (To - X) - 2 * Damping * w * V) * dt; X += V * dt; }
        if (Math.Abs(X - To) < 0.002 && Math.Abs(V) < 0.02) { X = To; V = 0; return false; }
        return true;
    }
}
// calls every running animation once per frame, and nothing at all when all of them rest
static class Frames
{
    static readonly List<Func<double, bool>> run = new List<Func<double, bool>>();
    static readonly Stopwatch clock = new Stopwatch();
    public static void Add(Func<double, bool> f)
    {
        if (run.Contains(f)) return;
        run.Add(f); if (run.Count == 1) { clock.Restart(); CompositionTarget.Rendering += Tick; }
    }
    static void Tick(object o, EventArgs e)
    {
        double dt = Math.Min(clock.Elapsed.TotalSeconds, 0.05); clock.Restart(); if (dt <= 0) return;
        foreach (var f in run.ToArray()) if (!f(dt)) run.Remove(f);
        if (run.Count == 0) CompositionTarget.Rendering -= Tick;
    }
}
class Bend : ShaderEffect
{
    static readonly PixelShader shader = Load();
    static PixelShader Load() { var p = new PixelShader(); using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("lens.ps")) p.SetStreamSource(s); return p; }
    public static readonly DependencyProperty InputProperty = RegisterPixelShaderSamplerProperty("Input", typeof(Bend), 0);
    public static readonly DependencyProperty KProperty = DependencyProperty.Register("K", typeof(Point4D), typeof(Bend), new UIPropertyMetadata(new Point4D(1, 1, 1, 0), PixelShaderConstantCallback(0)));
    public Point4D K { set { SetValue(KProperty, value); } }
    public Bend() { PixelShader = shader; UpdateShaderValue(InputProperty); UpdateShaderValue(KProperty); }
}
class Drop
{
    readonly Border under, solid, rim; readonly Grid glass; readonly VisualBrush see; readonly Bend bend = new Bend(); readonly System.Windows.Shapes.Rectangle view;
    readonly Spring x = new Spring(0), y = new Spring(0), w = new Spring(0), h = new Spring(0), lift = new Spring(0);
    readonly double growX, growY, round; double age = 9; bool held, placed;
    public Action Moved;   // after every step, for what follows the drop
    // under: the picture the glass looks at (its child), front: where the glass is drawn, solid: the drop at rest,
    // grow: how much larger the glass is, round: corner radius at rest (0 = a capsule)
    public Drop(Border under, Canvas front, Border solid, double growX, double growY, double round)
    {
        this.under = under; this.solid = solid; this.growX = growX; this.growY = growY; this.round = round;
        see = new VisualBrush(under.Child) { ViewboxUnits = BrushMappingMode.Absolute, Stretch = Stretch.Fill };
        view = new System.Windows.Shapes.Rectangle { Fill = see, Effect = bend };
        rim = new Border { BorderThickness = new Thickness(1), Background = new SolidColorBrush(Color.FromArgb(24, 255, 255, 255)) };
        rim.BorderBrush = new LinearGradientBrush(new GradientStopCollection { new GradientStop(Color.FromArgb(230, 255, 255, 255), 0), new GradientStop(Color.FromArgb(70, 255, 255, 255), 0.4), new GradientStop(Color.FromArgb(60, 160, 160, 170), 0.7), new GradientStop(Color.FromArgb(170, 255, 255, 255), 1) }, 90);
        rim.Effect = new DropShadowEffect { BlurRadius = 8, ShadowDepth = 1, Opacity = 0.25 };
        glass = new Grid { IsHitTestVisible = false, Visibility = Visibility.Collapsed }; glass.Children.Add(view); front.Children.Add(glass); front.Children.Add(rim); rim.IsHitTestVisible = false; rim.Visibility = Visibility.Collapsed;
        solid.HorizontalAlignment = HorizontalAlignment.Left; solid.VerticalAlignment = VerticalAlignment.Top; solid.IsHitTestVisible = false;
    }
    public double X { get { return x.X; } }
    public void Press() { held = true; age = 0; lift.Go(1, 0.24, 0.62); Run(); }
    public void Release() { if (!held) return; held = false; Run(); }
    public void Go(Rect q, bool move)
    {
        if (!placed || !move || !SystemParameters.ClientAreaAnimation)
        { placed = true; Set(x, q.X); Set(y, q.Y); Set(w, q.Width); Set(h, q.Height); Set(lift, 0); held = false; Show(); return; }
        if (x.To == q.X && y.To == q.Y && w.To == q.Width && h.To == q.Height) return;
        double r = held ? 0.16 : 0.36, d = held ? 0.86 : 0.68;
        x.Go(q.X, r, d); y.Go(q.Y, r, d); w.Go(q.Width, r, d); h.Go(q.Height, r, d);
        if (!held) { age = 0; lift.Go(1, 0.24, 0.62); } Run();
    }
    static void Set(Spring s, double v) { s.X = s.To = v; s.V = 0; }
    void Run() { if (SystemParameters.ClientAreaAnimation) Frames.Add(Step); }
    bool Step(double dt)
    {
        age += dt; if (!held && lift.To > 0 && age > 0.26 && Math.Abs(x.X - x.To) + Math.Abs(y.X - y.To) < 2) lift.Go(0, 0.34, 0.8);
        bool on = x.Step(dt) | y.Step(dt) | w.Step(dt) | h.Step(dt) | lift.Step(dt); Show(); return on || held || lift.To > 0;
    }
    void Show()
    {
        double l = lift.X, c = Math.Max(0, Math.Min(1, l)), vx = Math.Min(Math.Abs(x.V) / 1400, 1), vy = Math.Min(Math.Abs(y.V) / 1400, 1);
        double ww = Math.Max(2, w.X * (1 + 0.3 * vx - 0.14 * vy) + growX * l), hh = Math.Max(2, h.X * (1 + 0.3 * vy - 0.14 * vx) + growY * l);
        var q = new Rect(x.X + (w.X - ww) / 2, y.X + (h.X - hh) / 2, ww, hh); double r = Math.Min(ww, hh) / 2; if (round > 0) r = Math.Min(r, round + (hh / 2 - round) * c);
        solid.Margin = new Thickness(q.X, q.Y, -999, -999); solid.Width = ww; solid.Height = hh; solid.CornerRadius = new CornerRadius(r); solid.Opacity = 1 - c;
        bool show = c > 0.02; glass.Visibility = rim.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        if (show)
        {
            see.Viewbox = q; view.Width = ww; view.Height = hh; bend.K = new Point4D(ww, hh, r, c);
            glass.Clip = new RectangleGeometry(new Rect(0, 0, ww, hh), r, r); Canvas.SetLeft(glass, q.X); Canvas.SetTop(glass, q.Y);
            rim.Width = ww; rim.Height = hh; rim.CornerRadius = new CornerRadius(r); rim.Opacity = c; Canvas.SetLeft(rim, q.X); Canvas.SetTop(rim, q.Y);
            // the original must not show through the bent picture of it
            under.Clip = new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(new Rect(-999, -999, 9999, 9999)), new RectangleGeometry(q, r, r));
        }
        else under.Clip = null;
        if (Moved != null) Moved();
    }
}
// drags the drop of a Choice along its buttons; the nearest one is chosen when the mouse lets go
class Hand
{
    readonly Panel panel; readonly Drop drop; readonly Action back; Point from; bool moved;
    public Hand(Panel panel, Drop drop, Action back) { this.panel = panel; this.drop = drop; this.back = back; }
    static Rect Box(RadioButton r, Panel p) { return new Rect(r.TranslatePoint(new Point(0, 0), p), new Size(r.ActualWidth, r.ActualHeight)); }
    public RadioButton Near(Point m)
    {
        RadioButton best = null; double at = 1e9;
        foreach (UIElement u in panel.Children)
        {
            var r = u as RadioButton; if (r == null || !r.IsEnabled || r.ActualWidth <= 0) continue; var q = Box(r, panel);
            // the distance to its edge; the row counts more than the place in it
            double dx = Math.Max(0, Math.Max(q.X - m.X, m.X - q.Right)), dy = Math.Max(0, Math.Max(q.Y - m.Y, m.Y - q.Bottom)), d = dx + 3 * dy; if (d < at) { at = d; best = r; }
        }
        return best;
    }
    public void Take(Point m)
    {
        from = m; moved = false; var r = Near(m); if (r.IsChecked == true) drop.Press();
        Frames.Add(dt => { bool down = Mouse.LeftButton == MouseButtonState.Pressed; if (down) Follow(Mouse.GetPosition(panel)); else End(Mouse.GetPosition(panel)); return down; });
    }
    public void Follow(Point m)
    {
        if (!moved && Math.Abs(m.X - from.X) + Math.Abs(m.Y - from.Y) < 5) return; var r = Near(m); if (r == null) return;
        if (!moved) { moved = true; drop.Press(); }
        // under the mouse, but never outside the buttons
        Rect all = Rect.Empty; foreach (UIElement u in panel.Children) { var b = u as RadioButton; if (b != null && b.ActualWidth > 0) all.Union(Box(b, panel)); }
        var q = Box(r, panel); q.X = Math.Max(all.X, Math.Min(all.Right - q.Width, m.X - q.Width / 2)); q.Y = Math.Max(all.Y, Math.Min(all.Bottom - q.Height, m.Y - q.Height / 2)); drop.Go(q, true);
    }
    public void End(Point m)
    {
        drop.Release(); if (!moved) return; moved = false; var r = Near(m); if (r != null && r.IsChecked != true) r.IsChecked = true; else back();
    }
}
static class Liquid
{
    // a button swells while it is held and wobbles when it is let go
    public static void Buttons()
    {
        EventManager.RegisterClassHandler(typeof(ButtonBase), UIElement.PreviewMouseLeftButtonDownEvent, new MouseButtonEventHandler((o, e) => { if (o is Button) Hold((ButtonBase)o); }), true);
    }
    static void Hold(ButtonBase b)
    {
        if (!SystemParameters.ClientAreaAnimation) return;
        var t = b.RenderTransform as ScaleTransform; if (t == null || t.IsFrozen) { t = new ScaleTransform(); b.RenderTransform = t; b.RenderTransformOrigin = new Point(0.5, 0.5); }
        // a wide button grows by as many pixels as a small one
        double grow = Math.Min(0.14, 6 / Math.Max(b.ActualWidth, 1)), tall = Math.Min(0.14, 4 / Math.Max(b.ActualHeight, 1)); var x = new Spring(t.ScaleX); var y = new Spring(t.ScaleY); x.Go(1 + grow, 0.22, 0.7); y.Go(1 + tall, 0.22, 0.7); double age = 0; bool up = false;
        Frames.Add(dt => {
            age += dt; if (!up && age > 0.09 && Mouse.LeftButton != MouseButtonState.Pressed) { up = true; x.Go(1, 0.32, 0.32); y.Go(1, 0.27, 0.32); }
            bool on = x.Step(dt) | y.Step(dt); t.ScaleX = x.X; t.ScaleY = y.X; return on || !up; });
    }
    // one drop behind the chosen button of a panel; it flows to the next one, and the mouse can drag it. fill null = a ring. `host` takes the place of the panel
    public static Grid Choice(Panel panel, string fill, double round)
    {
        var host = new Grid { Margin = panel.Margin }; panel.Margin = new Thickness(0); var solid = new Border(); if (fill != null) solid.SetResourceReference(Border.BackgroundProperty, fill); else { solid.BorderThickness = new Thickness(2); solid.SetResourceReference(Border.BorderBrushProperty, "Label"); }
        var under = new Border { Child = panel }; var front = new Canvas { IsHitTestVisible = false }; host.Children.Add(solid); host.Children.Add(under); host.Children.Add(front);
        var drop = new Drop(under, front, solid, 10, 8, round); solid.Visibility = Visibility.Collapsed;
        Action<bool> place = move => { bool any = false; foreach (UIElement u in panel.Children) { var r = u as RadioButton; if (r == null || r.IsChecked != true || r.ActualWidth <= 0) continue; any = true; solid.Visibility = Visibility.Visible; drop.Go(new Rect(r.TranslatePoint(new Point(0, 0), panel), new Size(r.ActualWidth, r.ActualHeight)), move); } if (!any) solid.Visibility = Visibility.Collapsed; };
        panel.AddHandler(ToggleButton.CheckedEvent, new RoutedEventHandler(delegate { place(host.IsVisible); }));
        panel.SizeChanged += delegate { place(false); }; host.Loaded += delegate { place(false); };
        // new buttons (cameras) are measured first
        panel.LayoutUpdated += delegate { if (solid.Visibility != Visibility.Visible && host.IsVisible) place(false); };
        var hand = new Hand(panel, drop, delegate { place(true); }); host.Tag = hand;
        panel.PreviewMouseLeftButtonDown += (o, e) => { if (hand.Near(e.GetPosition(panel)) != null) hand.Take(e.GetPosition(panel)); };
        return host;
    }
    // a plate of clear glass that stands still: it looks at `behind`, enlarges it a little and bends it at its edge. `deep`: how far the edge reaches in, `round`: its corner
    public static FrameworkElement Plate(FrameworkElement behind, double deep, double round)
    {
        var see = new VisualBrush(behind) { ViewboxUnits = BrushMappingMode.Absolute, Stretch = Stretch.Fill }; var bend = new Bend(); var v = new System.Windows.Shapes.Rectangle { Fill = see, Effect = bend, IsHitTestVisible = false }; var g = new Grid { IsHitTestVisible = false, Children = { v } }; Rect was = Rect.Empty;
        Action fit = () => {
            if (!g.IsLoaded || g.ActualWidth < 1 || PresentationSource.FromVisual(behind) == null) return; var q = new Rect(g.TranslatePoint(new Point(0, 0), behind), new Size(g.ActualWidth, g.ActualHeight)); if (q == was) return; was = q;
            see.Viewbox = q; double r = Math.Min(round, Math.Min(q.Width, q.Height) / 2); bend.K = new Point4D(q.Width, q.Height, Math.Min(deep, Math.Min(q.Width, q.Height) / 2), 1);
            // a mask, because a clip does not cut the corners off what an effect draws
            g.OpacityMask = new DrawingBrush(new GeometryDrawing(Brushes.Black, null, new RectangleGeometry(new Rect(0, 0, q.Width, q.Height), r, r))); };
        g.Loaded += delegate { fit(); }; g.LayoutUpdated += delegate { fit(); }; return g;
    }
    // lets go when the mouse does, wherever that is
    static void Let(Drop d) { Frames.Add(dt => { if (Mouse.LeftButton == MouseButtonState.Pressed) return true; d.Release(); return false; }); }
    static T Part<T>(Control c, string n) where T : class { return c.Template == null ? null : c.Template.FindName(n, c) as T; }
    static readonly DependencyProperty DropProperty = DependencyProperty.RegisterAttached("Drop", typeof(Drop), typeof(Liquid));
    static Drop Of(Control c, double growX, double growY, Border solid) { var d = (Drop)c.GetValue(DropProperty); if (d == null) { d = new Drop(Part<Border>(c, "W"), Part<Canvas>(c, "Front"), solid, growX, growY, 0); c.SetValue(DropProperty, d); } return d; }
    // the knob of a switch; the green comes with it
    public static void Switch(CheckBox c, bool move)
    {
        var k = Part<Border>(c, "K"); var on = Part<UIElement>(c, "On"); if (k == null || on == null) return; bool first = c.GetValue(DropProperty) == null; var d = Of(c, 13, 9, k);
        if (first) { d.Moved = delegate { on.Opacity = Math.Max(0, Math.Min(1, (d.X - 2) / 18)); }; c.PreviewMouseLeftButtonDown += delegate { d.Press(); Let(d); }; }
        d.Go(new Rect(c.IsChecked == true ? 20 : 2, 2, 22, 18), move);
    }
    public static void Slide(Slider s)
    {
        Action<bool> place = move => { var k = Part<Border>(s, "K"); if (k == null || s.ActualWidth <= 0) return; bool first = s.GetValue(DropProperty) == null; var d = Of(s, 12, 9, k); if (first) { var fill = Part<FrameworkElement>(s, "Fill"); d.Moved = delegate { fill.Width = Math.Max(0, d.X + 13); }; }
            d.Go(new Rect((s.Value - s.Minimum) / (s.Maximum - s.Minimum) * (s.ActualWidth - 26), 6, 26, 16), move); };
        s.Loaded += delegate { place(false); }; s.ValueChanged += delegate { place(s.IsLoaded); }; s.SizeChanged += delegate { place(false); };
        s.PreviewMouseLeftButtonDown += delegate { var d = (Drop)s.GetValue(DropProperty); if (d != null) { d.Press(); Let(d); } };
    }
}

```

### `rust/glasstest/Cargo.toml`

```toml
[package]
name = "glasstest"
version = "0.1.0"
edition = "2021"
[workspace]
[dependencies]
liquid-rust = "=0.2.6"
wgpu = { version = "30.0.1", default-features = false, features = ["dx12", "wgsl", "std"] }
pollster = "0.4"
glam = "0.34"
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
# FakeLock's version for D3D11 and D2D, wgpu's version for D3D12: only handles go between them
w11 = { package = "windows", version = "0.58", features = ["Win32_Foundation", "Win32_Security", "Win32_Graphics_Direct2D", "Win32_Graphics_Direct2D_Common", "Win32_Graphics_Direct3D", "Win32_Graphics_Direct3D11", "Win32_Graphics_DirectWrite", "Win32_Graphics_Dxgi", "Win32_Graphics_Dxgi_Common", "Win32_System_ProcessStatus", "Win32_System_Threading", "Foundation_Numerics", "Win32_Media"] }
w12 = { package = "windows", version = "0.62", features = ["Win32_Foundation", "Win32_Graphics_Direct3D", "Win32_Graphics_Direct3D12", "Win32_Graphics_Dxgi", "Win32_Graphics_Dxgi_Common"] }
[profile.release]
opt-level = 3
strip = true

```

### `rust/glasstest/src/main.rs`

```rust
//! Can liquid-rust (wgpu, D3D12) draw into a picture that FakeLock's D3D11 and Direct2D use? Offscreen only: no window.
//! glasstest <wallpaper> <out folder> [one|all: only open D3D12] ; env NOFENCE=1: no waiting between the two; env REST=<s>: idle time at the end
use glam::Vec2;
use liquid_rust::{Frame, Glass, GlassId, Material, Rect, Renderer, Scene, Shape};
use std::time::{Duration, Instant};
use w11::{core::*, Win32::Foundation::*, Win32::Graphics::{Direct2D::*, Direct2D::Common::*, Direct3D::*, Direct3D11::*, DirectWrite::*, Dxgi::*, Dxgi::Common::*}, Win32::System::{ProcessStatus::*, Threading::*}};
use w12::Win32::Graphics::Direct3D12::{ID3D12Fence, ID3D12Resource, D3D12_FEATURE_D3D12_OPTIONS3, D3D12_FEATURE_DATA_D3D12_OPTIONS3};
type Dx12 = wgpu::hal::api::Dx12;
const PF: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE };
const TF: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

struct G11 { d: ID3D11Device5, c: ID3D11DeviceContext4, d2: ID2D1DeviceContext, dw: IDWriteFactory, ad: IDXGIAdapter3, luid: i64 }
struct Pic { t: ID3D11Texture2D, b: ID2D1Bitmap1 }
impl G11 {
    unsafe fn new() -> Result<G11> {
        let (mut d, mut c) = (None, None); D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
        let d: ID3D11Device5 = d.unwrap().cast()?; let dx: IDXGIDevice = d.cast()?; let ad: IDXGIAdapter3 = dx.GetAdapter()?.cast()?; let l = ad.GetDesc()?.AdapterLuid;
        let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?; let d2 = f.CreateDevice(&dx)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?; d2.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        Ok(G11 { d, c: c.unwrap().cast()?, d2, dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, ad, luid: ((l.HighPart as i64) << 32) | l.LowPart as i64 })
    }
    unsafe fn pic(&self, w: u32, h: u32, shared: bool) -> Result<Pic> {
        let misc = if shared { (D3D11_RESOURCE_MISC_SHARED | D3D11_RESOURCE_MISC_SHARED_NTHANDLE).0 as u32 } else { 0 };
        let td = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: misc };
        let mut t = None; self.d.CreateTexture2D(&td, None, Some(&mut t))?; let t = t.unwrap();
        let b = self.d2.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, colorContext: Default::default() }))?; Ok(Pic { t, b })
    }
    unsafe fn read(&self, p: &Pic, x: u32, y: u32, w: u32, h: u32) -> Result<Vec<u8>> {
        let mut td = D3D11_TEXTURE2D_DESC::default(); p.t.GetDesc(&mut td); td = D3D11_TEXTURE2D_DESC { Width: w, Height: h, Usage: D3D11_USAGE_STAGING, BindFlags: 0, MiscFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..td };
        let mut s = None; self.d.CreateTexture2D(&td, None, Some(&mut s))?; let s = s.unwrap(); self.c.CopySubresourceRegion(&s, 0, 0, 0, 0, &p.t, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }));
        let mut m = Default::default(); self.c.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?; let mut o = vec![]; for y in 0..h { for q in std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), 4 * w as usize).chunks(4) { o.extend([q[2], q[1], q[0], 255]); } } self.c.Unmap(&s, 0); Ok(o)
    }
    unsafe fn col(&self, c: u32, a: f32) -> ID2D1SolidColorBrush { self.d2.CreateSolidColorBrush(&D2D1_COLOR_F { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a }, None).unwrap() }
    unsafe fn text(&self, s: &str, px: f32, x: f32, y: f32) { let f = self.dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT(600), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("")).unwrap(); let t: Vec<u16> = s.encode_utf16().collect(); self.d2.DrawText(&t, &f, &D2D_RECT_F { left: x, top: y, right: x + 900.0, bottom: y + 200.0 }, &self.col(0xFFFFFF, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL); }
    fn memory(&self, what: &str) { unsafe {
        let mut p = PROCESS_MEMORY_COUNTERS_EX::default(); let n = std::mem::size_of_val(&p) as u32; let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut p as *mut _ as *mut _, n); let mut v = Default::default(); let _ = self.ad.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut v); let mut nv = Default::default(); let _ = self.ad.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut nv);
        println!("memory {what}: private {} MB, working set {} MB, GPU {} + {} MB", p.PrivateUsage >> 20, p.WorkingSetSize >> 20, v.CurrentUsage >> 20, nv.CurrentUsage >> 20);
    } }
}
fn cpu() -> f64 { unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e4; f(k) + f(u) } }

struct G12 { dev: wgpu::Device, q: wgpu::Queue, f11: ID3D11Fence, f12: ID3D12Fence, n: u64, set: wgpu::QuerySet, period: f32 }
impl G12 {
    unsafe fn new(g: &G11) -> G12 {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = wgpu::Backends::DX12; let t = Instant::now(); let i = wgpu::Instance::new(d);
        let all = pollster::block_on(i.enumerate_adapters(wgpu::Backends::DX12)); println!("adapters: {:?} in {} ms", all.iter().map(|a| a.get_info().name).collect::<Vec<_>>(), t.elapsed().as_millis());
        // the same card as D3D11, or nothing can be shared
        let a = all.into_iter().find(|a| { let h = a.as_hal::<Dx12>().unwrap(); let l = h.as_raw().GetDesc().unwrap().AdapterLuid; (((l.HighPart as i64) << 32) | l.LowPart as i64) == g.luid }).expect("same adapter");
        let ts = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS; println!("using {}, timestamps {}", a.get_info().name, a.features().contains(ts));
        let (dev, q) = pollster::block_on(a.request_device(&wgpu::DeviceDescriptor { required_features: ts, memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).expect("device"); println!("wgpu ready in {} ms", t.elapsed().as_millis());
        let mut f = None; g.d.CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut f).unwrap(); let f11: ID3D11Fence = f.unwrap(); let h = f11.CreateSharedHandle(None, GENERIC_ALL.0, None).unwrap();
        let f12 = { let r = dev.as_hal::<Dx12>().unwrap(); let r = r.raw_device(); let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS3::default(); r.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3, &mut o as *mut _ as *mut _, std::mem::size_of_val(&o) as u32).unwrap(); println!("sRGB view of a plain picture allowed: {}", o.CastingFullyTypedFormatSupported.as_bool()); let mut f: Option<ID3D12Fence> = None; r.OpenSharedHandle(w12::Win32::Foundation::HANDLE(h.0), &mut f).unwrap(); f.unwrap() }; let _ = CloseHandle(h);
        let set = dev.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 1024 }); let period = q.get_timestamp_period(); G12 { dev, q, f11, f12, n: 0, set, period }
    }
    unsafe fn open(&self, p: &Pic, w: u32, h: u32) -> wgpu::TextureView {
        let nt = p.t.cast::<IDXGIResource1>().unwrap().CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0, None).unwrap(); let mut r: Option<ID3D12Resource> = None;
        self.dev.as_hal::<Dx12>().unwrap().raw_device().OpenSharedHandle(w12::Win32::Foundation::HANDLE(nt.0), &mut r).unwrap(); let _ = CloseHandle(nt); let r = r.unwrap(); println!("shared picture {w}x{h}, D3D12 flags {:?}", r.GetDesc().Flags);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }; let t = wgpu::hal::dx12::Device::texture_from_raw(r, TF, wgpu::TextureDimension::D2, size, 1, 1);
        self.dev.create_texture_from_hal::<Dx12>(t, &wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: TF, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }, wgpu::TextureUses::PRESENT).create_view(&Default::default())
    }
    fn times(&self, n: u32) -> Vec<f64> {
        let s = n as u64 * 16; let mk = |u| self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: s, usage: u, mapped_at_creation: false }); let a = mk(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC); let b = mk(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let mut e = self.dev.create_command_encoder(&Default::default()); e.resolve_query_set(&self.set, 0..n * 2, &a, 0); e.copy_buffer_to_buffer(&a, 0, &b, 0, s); self.q.submit([e.finish()]); b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); self.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let v: Vec<u64> = b.slice(..).get_mapped_range().unwrap().chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect(); v.chunks(2).map(|p| p[1].saturating_sub(p[0]) as f64 * self.period as f64 / 1e6).collect()
    }
}
/// one place where glass is drawn: content (D2D) -> glass (wgpu) -> labels (D2D)
struct Stage { w: u32, h: u32, back: Pic, glass: Pic, out: Pic, vb: wgpu::TextureView, vg: wgpu::TextureView, r: Renderer, s: Scene }
impl Stage {
    unsafe fn new(g: &G11, x: &G12, w: u32, h: u32) -> Stage { let (back, glass, out) = (g.pic(w, h, true).unwrap(), g.pic(w, h, true).unwrap(), g.pic(w, h, false).unwrap()); let (vb, vg) = (x.open(&back, w, h), x.open(&glass, w, h)); let t = Instant::now(); let r = Renderer::new(&x.dev, TF); println!("renderer ready in {} ms", t.elapsed().as_millis()); let mut s = Scene::new(); s.appearance.dark = true; s.appearance.adapt_to_content = false; Stage { w, h, back, glass, out, vb, vg, r, s } }
    unsafe fn frame(&mut self, g: &G11, x: &mut G12, changed: bool, stamp: Option<u32>, content: &dyn Fn(&G11), labels: &dyn Fn(&G11, &ID2D1Bitmap1)) {
        if changed { g.d2.SetTarget(&self.back.b); g.d2.BeginDraw(); content(g); g.d2.EndDraw(None, None).unwrap(); }
        x.n += 1; g.c.Signal(&x.f11, x.n).unwrap(); g.c.Flush();
        let fence = std::env::var_os("NOFENCE").is_none(); if fence { let q = x.q.as_hal::<Dx12>().unwrap(); q.add_wait_fence(x.f12.clone(), x.n); q.add_signal_fence(x.f12.clone(), x.n + 1); } x.n += 1;
        let mut e = x.dev.create_command_encoder(&Default::default()); if let Some(i) = stamp { e.write_timestamp(&x.set, i * 2); }
        self.r.render(&x.dev, &x.q, &mut e, &Frame { content: &self.vb, target: &self.vg, size: (self.w, self.h), scale: 1.25, content_changed: changed }, &self.s);
        if let Some(i) = stamp { e.write_timestamp(&x.set, i * 2 + 1); } x.q.submit([e.finish()]);
        if fence { g.c.Wait(&x.f11, x.n).unwrap(); } else { x.n -= 1; } g.d2.SetTarget(&self.out.b); g.d2.BeginDraw(); labels(g, &self.glass.b); g.d2.EndDraw(None, None).unwrap(); g.c.Flush();
    }
    unsafe fn save(&self, g: &G11, to: &str) { let p = g.read(&self.out, 0, 0, self.w, self.h).unwrap(); image::save_buffer(to, &p, self.w, self.h, image::ExtendedColorType::Rgba8).unwrap(); println!("saved {to}"); }
}
unsafe fn done(g: &G11, q: &ID3D11Query) { g.c.End(q); g.c.Flush(); while g.c.GetData(q, None, 0, 0) == Ok(()) && { let mut b = 0i32; let _ = g.c.GetData(q, Some(&mut b as *mut _ as *mut _), 4, 0); b == 0 } { std::thread::yield_now(); } }
fn stat(mut v: Vec<f64>) -> String { v.sort_by(f64::total_cmp); let p = |k: f64| v[((v.len() - 1) as f64 * k) as usize]; format!("{:.2} mid, {:.2} p99, {:.2} worst", p(0.5), p(0.99), p(1.0)) }

fn main() { unsafe {
    let a: Vec<String> = std::env::args().collect(); let g = G11::new().unwrap(); g.memory("D3D11 and D2D only"); if a.len() > 3 { // the least D3D12 costs: one device on our card (or on every card), nothing drawn
        let t = Instant::now(); let mut keep = vec![]; let f: w12::Win32::Graphics::Dxgi::IDXGIFactory4 = w12::Win32::Graphics::Dxgi::CreateDXGIFactory1().unwrap(); let mut i = 0; while let Ok(ad) = f.EnumAdapters1(i) { i += 1; let l = ad.GetDesc1().unwrap().AdapterLuid; if a[3] == "all" || (((l.HighPart as i64) << 32) | l.LowPart as i64) == g.luid { let mut d: Option<w12::Win32::Graphics::Direct3D12::ID3D12Device> = None; let _ = w12::Win32::Graphics::Direct3D12::D3D12CreateDevice(&ad, w12::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0, &mut d); keep.push(d); } }
        println!("{} devices in {} ms", keep.len(), t.elapsed().as_millis()); g.memory("with plain D3D12"); return; }
    let mut x = G12::new(&g); g.memory("with wgpu");
    let (w, h) = (1920u32, 1080u32); let im = image::open(&a[1]).unwrap().resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8(); let mut px = im.into_raw(); for q in px.chunks_mut(4) { q.swap(0, 2); }
    let wall = g.d2.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, ..Default::default() }).unwrap();
    let mut st = Stage::new(&g, &x, w, h);
    let card = |m: Material, l: f32, t: f32, w: f32, h: f32, r: f32| Glass::new(Rect::new(l, t, w, h)).material(m).shape(Shape::Rounded(r));
    let ids: Vec<GlassId> = vec![st.s.add(card(Material::regular(), 588.0, 560.0, 360.0, 130.0, 28.0)), st.s.add(card(Material::regular(), 588.0, 704.0, 360.0, 64.0, 24.0)), st.s.add(card(Material::clear(), 80.0, 770.0, 56.0, 56.0, 28.0)), st.s.add(card(Material::clear(), 1400.0, 770.0, 56.0, 56.0, 28.0)), st.s.add(card(Material::clear(), 588.0, 420.0, 360.0, 120.0, 28.0))];
    let bg = |dx: f32| { let wall = wall.clone(); move |g: &G11| { g.d2.DrawBitmap(&wall, Some(&D2D_RECT_F { left: dx, top: 0.0, right: dx + 1920.0, bottom: 1080.0 }), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None); } };
    let lab = |g: &G11, b: &ID2D1Bitmap1| { g.d2.DrawBitmap(b, None, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None); g.text("9:41", 150.0, 790.0, 130.0); g.text("Test song", 20.0, 860.0, 722.0); g.text("Test artist", 16.0, 860.0, 750.0); g.text("Notification", 18.0, 770.0, 905.0); g.text("Clear glass", 18.0, 770.0, 550.0); };
    while st.s.update(0.016) {} st.frame(&g, &mut x, true, None, &bg(0.0), &lab); st.save(&g, &format!("{}/glass-lock.png", a[2])); g.memory("first glass frame");

    // does each frame see the picture of this frame? a new colour every time, read back at the end of the chain
    let mut wrong = 0; for i in 0..200u32 { let c = i * 7919 * 211 & 0xFFFFFF; st.frame(&g, &mut x, true, None, &|g| { bg(0.0)(g); g.d2.FillRectangle(&D2D_RECT_F { left: 4.0, top: 4.0, right: 40.0, bottom: 40.0 }, &g.col(c, 1.0)); }, &lab); let p = g.read(&st.out, 20, 20, 1, 1).unwrap(); let e = [(c >> 16) as u8, (c >> 8) as u8, c as u8]; if (0..3).any(|k| p[k].abs_diff(e[k]) > 1) { wrong += 1; } } println!("frames in the wrong order or colour: {wrong} of 200");

    let mut q = None; g.d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut q)).unwrap(); let q = q.unwrap(); w11::Win32::Media::timeBeginPeriod(1);
    let mut run = |name: &str, st: &mut Stage, x: &mut G12, n: u32, f: &mut dyn FnMut(&mut Stage, &mut G12, u32)| { let (mut c, mut all) = (vec![], vec![]); let step = Duration::from_micros(6944); let t0 = Instant::now(); let p0 = cpu(); for i in 0..n { let due = t0 + step * i; let now = Instant::now(); if due > now { std::thread::sleep(due - now); } let t = Instant::now(); f(st, x, i); c.push(t.elapsed().as_secs_f64() * 1e3); done(&g, &q); all.push(t.elapsed().as_secs_f64() * 1e3); }
        let late = all.iter().filter(|t| **t > 6.94).count(); let used = (cpu() - p0) / t0.elapsed().as_secs_f64() / 10.0; println!("{name}\n  glass on the GPU ms: {}\n  our code ms: {}\n  whole frame ms: {}\n  over 6.94 ms: {late} of {n}; one core {used:.0}% (waiting loop included)", stat(x.times(n)), stat(c), stat(all)); };
    run("lock, still wallpaper, one card moving", &mut st, &mut x, 430, &mut |st, x, i| { st.s.place(ids[0], Rect::new(588.0, 560.0 + (i as f32 * 0.05).sin() * 60.0, 360.0, 130.0)); st.s.update(1.0 / 144.0); st.frame(&g, x, i == 0, Some(i), &bg(0.0), &lab); });
    run("lock, moving wallpaper", &mut st, &mut x, 430, &mut |st, x, i| { st.s.update(1.0 / 144.0); st.frame(&g, x, true, Some(i), &bg((i as f32 * 0.05).sin() * 40.0), &lab); });
    g.memory("after the lock"); drop(st);

    // island: only a small area. Black at the top, glass at the bottom, clear outside
    let (iw, ih) = (560u32, 260u32); let mut is = Stage::new(&g, &x, iw, ih); let fr = Rect::new(24.0, 8.0, 400.0, 168.0); is.s.add(card(Material::clear(), 24.0, 8.0, 400.0, 168.0, 34.0));
    let stops = g.d2.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 } }, D2D1_GRADIENT_STOP { position: 0.35, color: D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 } }, D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 } }], D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT).unwrap();
    let fade = g.d2.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: 0.0, y: 10.0 }, endPoint: D2D_POINT_2F { x: 0.0, y: 220.0 } }, None, &stops).unwrap();
    let ibg = |dx: f32| { let wall = wall.clone(); move |g: &G11| { g.d2.DrawBitmap(&wall, Some(&D2D_RECT_F { left: dx - 680.0, top: -300.0, right: dx + 1240.0, bottom: 780.0 }), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None); } };
    let sc = 1.25f32; let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: fr.x * sc, top: fr.y * sc, right: (fr.x + fr.width) * sc, bottom: (fr.y + fr.height) * sc }, radiusX: 34.0 * sc, radiusY: 34.0 * sc };
    let ilab = |g: &G11, b: &ID2D1Bitmap1| { g.d2.DrawBitmap(b, None, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None); g.d2.FillRoundedRectangle(&rr, &fade); g.text("Test song", 22.0, 60.0, 40.0); g.text("0:57", 16.0, 60.0, 170.0); };
    while is.s.update(0.016) {} is.frame(&g, &mut x, true, None, &ibg(0.0), &ilab); is.save(&g, &format!("{}/glass-island.png", a[2]));
    run("island, content behind it moving", &mut is, &mut x, 430, &mut |st, x, i| { st.s.update(1.0 / 144.0); st.frame(&g, x, true, Some(i), &ibg((i as f32 * 0.05).sin() * 40.0), &ilab); });
    x.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); g.memory("after the island"); let (c, t) = (cpu(), Instant::now()); std::thread::sleep(Duration::from_secs(std::env::var("REST").ok().and_then(|s| s.parse().ok()).unwrap_or(4))); println!("idle: {:.2}% of one core", (cpu() - c) / t.elapsed().as_secs_f64() / 10.0); let _ = Vec2::ZERO;
} }

```
