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
