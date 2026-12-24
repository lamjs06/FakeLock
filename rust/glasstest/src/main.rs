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
