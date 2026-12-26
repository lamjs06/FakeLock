//! Direct2D drawing. One device for everything; each window owns a Surface (flip swap chain on DirectComposition) that is
//! dropped when the window hides, so nothing stays in video memory while unused.
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use std::cell::RefCell;
use std::collections::HashMap;

pub type Bmp = ID2D1Bitmap1;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn f(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn inset(&self, d: f32) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C(pub f32, pub f32, pub f32, pub f32);
impl C {
    pub const fn rgb(h: u32) -> C { C((h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 1.0) }
    pub const fn a(self, a: f32) -> C { C(self.0, self.1, self.2, self.3 * a) }
    pub fn mix(self, o: C, t: f32) -> C { let f = |a: f32, b: f32| a + (b - a) * t; C(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2), f(self.3, o.3)) }
    fn d(self) -> D2D1_COLOR_F { D2D1_COLOR_F { r: self.0, g: self.1, b: self.2, a: self.3 } }
}
pub const WHITE: C = C(1.0, 1.0, 1.0, 1.0);
pub const BLACK: C = C(0.0, 0.0, 0.0, 1.0);
pub const GREY: C = C::rgb(0x8E8E93);
pub const TRACK: C = C(1.0, 1.0, 1.0, 0.18);
pub const GREEN: C = C::rgb(0x34C759);
pub const RED: C = C::rgb(0xFF453A);
pub const ORANGE: C = C::rgb(0xFF9F0A);
pub const BLUE: C = C::rgb(0x0A84FF);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Al { L, M, R }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fam { Text, Display, Round, Icon, Sign, Serif, Mono, Slab }
/// our own signs (rust/icons/signs.py), and the digits and letters of two free fonts for the clock (rust/fonts/make.py): nobody has to install them
const FONTS: [&[u8]; 13] = [include_bytes!("../fonts/signs.ttf"), include_bytes!("../fonts/serif-300.ttf"), include_bytes!("../fonts/serif-400.ttf"), include_bytes!("../fonts/serif-500.ttf"), include_bytes!("../fonts/serif-600.ttf"), include_bytes!("../fonts/serif-700.ttf"), include_bytes!("../fonts/serif-800.ttf"),
    include_bytes!("../fonts/slab-300.ttf"), include_bytes!("../fonts/slab-400.ttf"), include_bytes!("../fonts/slab-500.ttf"), include_bytes!("../fonts/slab-600.ttf"), include_bytes!("../fonts/slab-700.ttf"), include_bytes!("../fonts/slab-800.ttf")];

pub struct Gfx {
    pub d3d: ID3D11Device, pub f: ID2D1Factory1, pub dev: ID2D1Device, pub dw: IDWriteFactory, pub wic: IWICImagingFactory,
    fonts: RefCell<HashMap<(Fam, u32, i32, Al, bool), IDWriteTextFormat>>, have_sf: bool, own: Option<IDWriteFontCollection>, han: Option<IDWriteFontFallback>, /// colour runs already made: glass buttons ask for the same few in every frame, and each one is a small texture
    runs: RefCell<HashMap<Vec<u32>, ID2D1GradientStopCollection1>>,
}
fn own_fonts(dw: &IDWriteFactory) -> Result<IDWriteFontCollection> { unsafe {
    let f = dw.cast::<IDWriteFactory5>()?; let mem = f.CreateInMemoryFontFileLoader()?; f.RegisterFontFileLoader(&mem)?; let set = f.CreateFontSetBuilder()?;
    for d in FONTS { let file = mem.CreateInMemoryFontFileReference(&f, d.as_ptr() as _, d.len() as u32, None)?; set.AddFontFile(&file)?; }
    f.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
} }
impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let mut d3d = None;
            // adapter 0 is the one that drives the screen; the RTX stays asleep
            let hw = D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None);
            if hw.is_err() { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?; }
            let d3d: ID3D11Device = d3d.unwrap();
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = f.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let mut col = None; dw.GetSystemFontCollection(&mut col, false)?;
            let (mut i, mut ok) = (0, BOOL(0)); col.unwrap().FindFamilyName(w!("SF Pro Text"), &mut i, &mut ok)?;
            // Chinese is PingFang where it is installed, else the font of Windows; Latin letters keep their own font
            let han = (|| -> Result<IDWriteFontFallback> { let f = dw.cast::<IDWriteFactory2>()?; let b = f.CreateFontFallbackBuilder()?; let r = |a, b| DWRITE_UNICODE_RANGE { first: a, last: b };
                b.AddMapping(&[r(0x3000, 0x30FF), r(0x3400, 0x4DBF), r(0x4E00, 0x9FFF), r(0xFF00, 0xFFEF)], &[w!("PingFang UI SC").0, w!("PingFang SC").0, w!("Microsoft YaHei UI").0], None, None, None, 1.0)?; b.AddMappings(&f.GetSystemFontFallback()?)?; b.CreateFontFallback() })().ok();
            Ok(Gfx { d3d, f, dev, wic, fonts: Default::default(), have_sf: ok.as_bool(), own: own_fonts(&dw).map_err(|e| crate::util::log(&format!("our own fonts: {e}"))).ok(), dw, han, runs: Default::default() })
        }
    }
    pub fn ctx(&self) -> Result<ID2D1DeviceContext> {
        unsafe { let c = self.dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?; c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); Ok(c) }
    }
    /// a rectangle with the continuous corners of Apple: they begin to bend earlier than a circle and cut off as much. `k` 0 is the plain circle
    pub fn skin(&self, q: R, rad: f32, k: f32) -> Result<ID2D1Geometry> { unsafe {
        let most = (q.w.min(q.h) / 2.0).max(0.5); let rad = rad.clamp(0.5, most); let e = (rad * (1.0 + 0.28 * k)).min(most); let n = -std::f32::consts::LN_2 / (1.0 - 0.29289 * rad / e).ln();
        let g = self.f.CreatePathGeometry()?; let s = g.Open()?; let mut v = vec![];
        for (cx, cy, sx, sy, back) in [(q.x + q.w - e, q.y + e, 1.0, -1.0, true), (q.x + q.w - e, q.y + q.h - e, 1.0, 1.0, false), (q.x + e, q.y + q.h - e, -1.0, 1.0, true), (q.x + e, q.y + e, -1.0, -1.0, false)] {
            for i in 0..=20 { let i = if back { 20 - i } else { i }; let (y, x) = (i as f32 / 20.0 * std::f32::consts::FRAC_PI_2).sin_cos(); let (y, x) = (y.max(0.0).powf(2.0 / n), x.max(0.0).powf(2.0 / n)); v.push(D2D_POINT_2F { x: cx + sx * e * x, y: cy + sy * e * y }); }
        }
        s.BeginFigure(v[0], D2D1_FIGURE_BEGIN_FILLED); s.AddLines(&v[1..]); s.EndFigure(D2D1_FIGURE_END_CLOSED); s.Close()?; g.cast()
    } }
    pub fn font(&self, fam: Fam, px: f32, weight: i32, al: Al, wrap: bool) -> IDWriteTextFormat {
        self.fonts.borrow_mut().entry((fam, (px * 4.0) as u32, weight, al, wrap)).or_insert_with(|| unsafe {
            let n = match (fam, self.have_sf) {
                (Fam::Icon, _) => w!("Segoe Fluent Icons"), (Fam::Sign, _) => w!("PlayIsland Signs"), (Fam::Serif, _) => w!("PlayIsland Serif"), (Fam::Slab, _) => w!("PlayIsland Slab"), (Fam::Mono, true) => w!("SF Mono"), (Fam::Mono, _) => w!("Cascadia Mono"),
                (Fam::Text, true) => w!("SF Pro Text"), (Fam::Display, true) => w!("SF Pro Display"), (Fam::Round, true) => w!("SF Pro Rounded"),
                (Fam::Text, _) => w!("Segoe UI Variable Text"), _ => w!("Segoe UI Variable Display"),
            };
            let t = self.dw.CreateTextFormat(n, self.own.as_ref().filter(|_| matches!(fam, Fam::Serif | Fam::Slab | Fam::Sign)), DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px.max(1.0), w!("en-us")).unwrap();
            if let (Some(h), Ok(t)) = (&self.han, t.cast::<IDWriteTextFormat1>()) { let _ = t.SetFontFallback(h); }
            let _ = t.SetTextAlignment(match al { Al::L => DWRITE_TEXT_ALIGNMENT_LEADING, Al::M => DWRITE_TEXT_ALIGNMENT_CENTER, Al::R => DWRITE_TEXT_ALIGNMENT_TRAILING });
            if wrap { let _ = t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR); }
            else {
                let _ = t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER); let _ = t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if !matches!(fam, Fam::Icon | Fam::Sign) { if let Ok(s) = self.dw.CreateEllipsisTrimmingSign(&t) { let _ = t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &s); } }
            }
            t
        }).clone()
    }
    pub fn layout(&self, s: &str, fam: Fam, px: f32, weight: i32, w: f32, wrap: bool) -> Option<IDWriteTextLayout> {
        let t: Vec<u16> = s.encode_utf16().collect();
        unsafe { self.dw.CreateTextLayout(&t, &self.font(fam, px, weight, Al::L, wrap), w, 4000.0).ok() }
    }
    pub fn text_w(&self, s: &str, fam: Fam, px: f32, weight: i32) -> f32 {
        let Some(l) = self.layout(s, fam, px, weight, 4000.0, false) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default(); unsafe { let _ = l.GetMetrics(&mut m); } m.widthIncludingTrailingWhitespace
    }
    fn wic_bmp(&self, c: &ID2D1DeviceContext, src: &IWICBitmapSource, max: Option<(u32, u32)>) -> Result<Bmp> {
        unsafe {
            let conv = self.wic.CreateFormatConverter()?;
            let mut s: IWICBitmapSource = src.clone();
            if let Some((mw, mh)) = max {   // cover: never decode more pixels than the screen shows
                let (mut w, mut h) = (0, 0); s.GetSize(&mut w, &mut h)?;
                let k = (mw as f64 / w as f64).max(mh as f64 / h as f64);
                if k < 1.0 { let sc = self.wic.CreateBitmapScaler()?; sc.Initialize(&s, (w as f64 * k).round() as u32, (h as f64 * k).round() as u32, WICBitmapInterpolationModeFant)?; s = sc.cast()?; }
            }
            conv.Initialize(&s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            c.CreateBitmapFromWicBitmap(&conv, None)
        }
    }
    pub fn load(&self, c: &ID2D1DeviceContext, path: &std::path::Path, max: Option<(u32, u32)>) -> Result<Bmp> {
        self.decode(c, &std::fs::read(path).map_err(|e| Error::new(E_FAIL, e.to_string()))?, max)   // read first: never keeps the file open
    }
    pub fn decode(&self, c: &ID2D1DeviceContext, data: &[u8], max: Option<(u32, u32)>) -> Result<Bmp> {
        unsafe {
            let st = self.wic.CreateStream()?; st.InitializeFromMemory(data)?;
            let d = self.wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            self.wic_bmp(c, &d.GetFrame(0)?.cast()?, max)
        }
    }
    /// a cover without the frame some players put around it
    pub fn cover(&self, c: &ID2D1DeviceContext, data: &[u8], max: (u32, u32)) -> Result<Bmp> {
        let b = self.decode(c, data, Some(max))?; let (w, h, px) = self.pixels(c, &b)?; let Some((x, y, cw, ch)) = inside(w as usize, h as usize, &px) else { return Ok(b) };
        let cut: Vec<u8> = (y..y + ch).flat_map(|r| px[(r * w as usize + x) * 4..(r * w as usize + x + cw) * 4].iter().copied()).collect(); self.pixels_bmp(c, cw as u32, ch as u32, &cut)
    }
    /// takes the HBITMAP over and deletes it
    pub fn from_hbitmap(&self, c: &ID2D1DeviceContext, h: isize) -> Result<Bmp> { unsafe { let h = windows::Win32::Graphics::Gdi::HBITMAP(h as _); let b = self.wic.CreateBitmapFromHBITMAP(h, None, WICBitmapUsePremultipliedAlpha); let _ = windows::Win32::Graphics::Gdi::DeleteObject(h); self.wic_bmp(c, &b?.cast()?, None) } }
    /// does the wrapped text go into this box, with nothing cut off?
    pub fn fits(&self, s: &str, fam: Fam, px: f32, weight: i32, w: f32, h: f32) -> bool { let Some(l) = self.layout(s, fam, px, weight, w, true) else { return false }; let mut t = Default::default(); unsafe { l.GetMetrics(&mut t).is_ok() && t.height <= h && t.width <= w + 0.5 } }
    /// a picture that another graphics engine shares, to draw on and to draw with
    pub fn wrap(&self, c: &ID2D1DeviceContext, s: &IDXGISurface) -> Result<Bmp> { unsafe { c.CreateBitmapFromDxgiSurface(s, Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, colorContext: Default::default() })) } }
    /// a picture from raw BGRA bytes
    pub fn raw(&self, c: &ID2D1DeviceContext, b: &[u8], w: u32, h: u32) -> Result<Bmp> {
        assert_eq!(b.len(), (w * h * 4) as usize); let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, colorContext: Default::default() };
        unsafe { c.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(b.as_ptr() as _), w * 4, &p) }
    }
    /// a picture from BGRA bytes
    pub fn pixels_bmp(&self, c: &ID2D1DeviceContext, w: u32, h: u32, px: &[u8]) -> Result<Bmp> { let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, colorContext: Default::default() }; unsafe { c.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &p) } }
    pub fn target(&self, c: &ID2D1DeviceContext, w: u32, h: u32) -> Result<Bmp> { self.bitmap(c, w, h, D2D1_BITMAP_OPTIONS_TARGET) }
    fn bitmap(&self, c: &ID2D1DeviceContext, w: u32, h: u32, o: D2D1_BITMAP_OPTIONS) -> Result<Bmp> {
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, colorContext: Default::default() };
        unsafe { c.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &p) }
    }
    /// pixels of a target, as BGRA (for the PNG capture mode and accent colours)
    pub fn pixels(&self, c: &ID2D1DeviceContext, b: &Bmp) -> Result<(u32, u32, Vec<u8>)> {
        unsafe {
            let s = b.GetPixelSize(); let cpu = self.bitmap(c, s.width, s.height, D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?;
            cpu.CopyFromBitmap(None, b, None)?;
            let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?; let mut v = Vec::with_capacity((s.width * s.height * 4) as usize);
            for y in 0..s.height { v.extend_from_slice(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), s.width as usize * 4)); }
            cpu.Unmap()?; Ok((s.width, s.height, v))
        }
    }
    pub fn save(&self, c: &ID2D1DeviceContext, b: &Bmp, path: &std::path::Path, bmp: bool) -> Result<()> {
        unsafe {
            let (w, h, px) = self.pixels(c, b)?;
            let st = self.wic.CreateStream()?; st.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
            let e = self.wic.CreateEncoder(if bmp { &GUID_ContainerFormatBmp } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
            e.Initialize(&st, WICBitmapEncoderNoCache)?;
            let mut fr = None; e.CreateNewFrame(&mut fr, std::ptr::null_mut())?; let fr = fr.unwrap();
            fr.Initialize(None)?; fr.SetSize(w, h)?; let mut pf = GUID_WICPixelFormat24bppBGR; fr.SetPixelFormat(&mut pf)?;
            let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            fr.WritePixels(h, w * 3, &rgb)?; fr.Commit()?; e.Commit()
        }
    }
}
const PF: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

pub struct Surface { pub ctx: ID2D1DeviceContext, swap: IDXGISwapChain1, _bb: Bmp, dc: IDCompositionDevice, _t: IDCompositionTarget, root: IDCompositionVisual, v: IDCompositionVisual, under: Option<Under>, video: Option<crate::video::Video>, /// the video that takes over as soon as it has a picture, and whether the page should draw the frames
    next: Option<crate::video::Video>, pub film: Option<bool>, /// the video before it, and for how many more frames it stays
    old: Option<crate::video::Video>, settle: u8 }
/// a picture below the window's own drawing: moving it costs one call and no drawing
struct Under { v: IDCompositionVisual, key: usize, warm: u8, cold: u8 }
impl Surface {
    pub fn new(g: &Gfx, hwnd: HWND, w: u32, h: u32) -> Result<Surface> {
        unsafe {
            let dx: IDXGIDevice1 = g.d3d.cast()?; let _ = dx.SetMaximumFrameLatency(1);
            let fac: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() };
            let swap = fac.CreateSwapChainForComposition(&g.d3d, &d, None)?;
            let ctx = g.ctx()?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: Default::default() };
            let bb = ctx.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&p))?; ctx.SetTarget(&bb);
            let dc: IDCompositionDevice = DCompositionCreateDevice(&g.d3d.cast::<IDXGIDevice>()?)?;
            let t = dc.CreateTargetForHwnd(hwnd, true)?; let root = dc.CreateVisual()?; let v = dc.CreateVisual()?; v.SetContent(&swap)?; root.AddVisual(&v, true, None)?; t.SetRoot(&root)?; dc.Commit()?;
            Ok(Surface { ctx, swap, _bb: bb, dc, _t: t, root, v, under: None, video: None, next: None, film: None, old: None, settle: 0 })
        }
    }
    /// plays a video at the very bottom of the window, or for the page to draw (`film`). One that plays already goes on until the new one has a picture
    pub fn play(&mut self, g: &Gfx, file: &std::path::Path, size: (u32, u32), film: bool) { unsafe {
        if let Some(v) = self.next.take() { let _ = self.root.RemoveVisual(&v.layer); } if self.video.as_ref().map_or(false, |v| v.is_film() == film) { return; }
        let v = match self.dc.CreateVisual() { Ok(v) => v, Err(e) => return crate::util::log(&format!("video wallpaper: {e}")) }; let top = self.under.as_ref().map_or(&self.v, |u| &u.v); let at = self.video.as_ref().map_or(0.0, |v| v.time());
        match self.root.AddVisual(&v, false, top).and_then(|_| crate::video::Video::new(g, file, &self.dc, v.clone(), size, film, at)) { Ok(p) => self.next = Some(p), Err(e) => { let _ = self.root.RemoveVisual(&v); crate::util::log(&format!("video wallpaper: {e}")) } } let _ = self.dc.Commit();
    } }
    /// true while the video covers the screen from below the page
    pub fn video(&mut self, alpha: f32, pause: bool) -> bool {
        self.take_over(); let dc = &self.dc; let live = self.video.as_mut().map_or(false, |v| v.step(dc, alpha, pause));
        // both stay on screen for a few frames, so what is behind the window never shows
        if self.settle > 0 { self.settle -= 1; if self.settle == 0 { self.drop_old(); } } live && self.settle == 0
    }
    fn drop_old(&mut self) { if let Some(v) = self.old.take() { unsafe { let _ = self.root.RemoveVisual(&v.layer); let _ = self.dc.Commit(); } } }
    fn take_over(&mut self) -> bool { if !self.next.as_mut().map_or(false, |v| v.can_show()) { return false; } self.drop_old(); self.old = std::mem::replace(&mut self.video, self.next.take()); self.settle = 6; true }
    /// looks for a new frame for the page: is there one, and will there be more
    pub fn roll(&mut self) -> (bool, bool) { let new = self.take_over() | (self.settle > 0) | self.video.as_mut().map_or(false, |v| v.grab()); (new, self.settle > 0 || self.video.as_ref().map_or(false, |v| v.rolls()) || self.next.as_ref().map_or(false, |v| v.rolls())) }
    pub fn film_frame(&self) -> Option<(Bmp, u64)> { self.video.as_ref().and_then(|v| v.frame()).or_else(|| self.old.as_ref()?.frame()) }
    /// puts `art`, `w` x `h` px and `y` px down, below the drawing. True once it is surely on screen, so the drawing above may leave it out
    pub fn put_under(&mut self, g: &Gfx, art: &Bmp, (w, h, y): (u32, u32, f32), x: f32) -> Result<bool> { unsafe {
        let key = art.as_raw() as usize; if self.under.as_ref().map_or(true, |u| u.key != key) {
            self.drop_under(); let s = self.dc.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?; let mut o = POINT::default(); let t: IDXGISurface = s.BeginDraw(None, &mut o)?; let c = g.ctx()?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: Default::default() }; let b = c.CreateBitmapFromDxgiSurface(&t, Some(&p))?;
            c.SetTarget(&b); c.BeginDraw(); let q = r(o.x as f32, o.y as f32, w as f32, h as f32); let p = Pen::new(g, &c); p.clip(q, || p.image(art, q, 0.0, 1.0)); c.EndDraw(None, None)?; c.SetTarget(None); s.EndDraw()?;
            let v = self.dc.CreateVisual()?; v.SetContent(&s)?; v.SetOffsetY2(y)?; v.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?; // steps of a fifth of a pixel
            self.root.AddVisual(&v, false, &self.v)?; self.under = Some(Under { v, key, warm: 0, cold: 0 });
        }
        self.slide_under(x); let u = self.under.as_mut().unwrap();
        u.cold = 0; u.warm = (u.warm + 1).min(3); Ok(u.warm > 2)
    } }
    pub fn slide_under(&self, x: f32) { if let Some(u) = &self.under { unsafe { let _ = u.v.SetOffsetX2(x); let _ = self.dc.Commit(); } } }
    /// the drawing covers it again: it goes a few frames later, so what is behind the window never shows
    pub fn cover_under(&mut self) { if let Some(u) = &mut self.under { u.warm = 0; u.cold += 1; if u.cold > 3 { self.drop_under(); } } }
    fn drop_under(&mut self) { if let Some(u) = self.under.take() { unsafe { let _ = self.root.RemoveVisual(&u.v); let _ = self.dc.Commit(); } } }
    /// draws one frame and waits for the screen (that wait is the 144 Hz clock while something moves)
    pub fn frame(&self, g: &Gfx, draw: impl FnOnce(&Pen)) -> Result<()> { unsafe { self.paint(g, draw)?; self.swap.Present(1, DXGI_PRESENT(0)).ok() } }
    /// the same with glass. `draw` tells what is behind the panes. False: the glass broke, and this frame must be drawn again without it
    pub fn frame_glass(&self, g: &Gfx, gl: &mut crate::glass::Glass, draw: impl FnOnce(&Pen) -> crate::glass::Back) -> Result<bool> { unsafe {
        let Some(list) = record(g, &self.ctx, &self._bb, gl, draw)? else { return Ok(false) }; self.paint(g, |p| p.replay(&list))?; self.swap.Present(1, DXGI_PRESENT(0)).ok()?; Ok(true)
    } }
    fn paint(&self, g: &Gfx, draw: impl FnOnce(&Pen)) -> Result<()> {
        unsafe {
            self.ctx.BeginDraw(); self.ctx.Clear(None); self.ctx.SetTransform(&Matrix3x2::identity());
            draw(&Pen::new(g, &self.ctx)); self.ctx.EndDraw(None, None)
        }
    }
}

/// records a page and draws the glass it asks for. None: the glass broke
pub fn record(g: &Gfx, c: &ID2D1DeviceContext, target: &Bmp, gl: &mut crate::glass::Glass, draw: impl FnOnce(&Pen) -> crate::glass::Back) -> Result<Option<ID2D1CommandList>> { unsafe {
    let list = c.CreateCommandList()?; c.SetTarget(&list); c.BeginDraw(); c.SetTransform(&Matrix3x2::identity()); let mut p = Pen::new(g, c); p.glass = Some(&gl.sheet); let back = draw(&p); drop(p);
    let e = c.EndDraw(None, None); c.SetTarget(target); e?; list.Close()?; Ok(match gl.render(g, back) { Ok(()) => Some(list), Err(e) => { crate::util::log(&format!("glass off: {e}")); None } })
} }
/// what every view draws with
pub struct Pen<'a> { pub g: &'a Gfx, pub c: &'a ID2D1DeviceContext, br: ID2D1SolidColorBrush, /// real glass for the cards, on the lock screen only
    pub glass: Option<&'a crate::glass::Sheet>, /// the blurred wallpaper and where it lies: what a card is made of without real glass
    pub frost: std::cell::RefCell<Option<(Bmp, R)>> }
impl<'a> Pen<'a> {
    pub fn new(g: &'a Gfx, c: &'a ID2D1DeviceContext) -> Pen<'a> { let br = unsafe { c.CreateSolidColorBrush(&WHITE.d(), None).unwrap() }; Pen { g, c, br, glass: None, frost: Default::default() } }
    fn b(&self, c: C) -> &ID2D1SolidColorBrush { unsafe { self.br.SetColor(&c.d()) }; &self.br }
    pub fn rr(&self, q: R, rad: f32, c: C) { if q.w > 0.0 && q.h > 0.0 { unsafe { self.c.FillRoundedRectangle(&rrect(q, rad), self.b(c)) } } }
    pub fn replay(&self, l: &ID2D1CommandList) { unsafe { self.c.DrawImage(l, None, None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER) } }
    /// asks for a pane of glass where `q` lands on the screen, and fills `q` with it. What flows between cards comes from `melted`
    pub fn pane(&self, s: &crate::glass::Sheet, q: R, rad: f32, a: f32, melt: Option<(u8, f32)>) { unsafe {
        let mut t = Matrix3x2::default(); self.c.GetTransform(&mut t); if t.M11 <= 0.0 || t.M22 <= 0.0 || q.w <= 0.0 || q.h <= 0.0 { return; }
        s.panes.borrow_mut().push(crate::glass::Pane { q: r(q.x * t.M11 + t.M31, q.y * t.M22 + t.M32, q.w * t.M11, q.h * t.M22), rad: rad * t.M11, a: if melt.is_some() { a } else { 1.0 }, melt, dim: 1.0 });
        // the glass picture is as large as the screen, so its brush undoes our transform
        let u = Matrix3x2 { M11: 1.0 / t.M11, M12: 0.0, M21: 0.0, M22: 1.0 / t.M22, M31: -t.M31 / t.M11, M32: -t.M32 / t.M22 };
        if let Ok(b) = self.c.CreateBitmapBrush(&s.bmp, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: a * s.a, transform: u })) { self.c.FillRoundedRectangle(&rrect(q, rad), &b); }
    } }
    /// all of the glass picture: what a drop of glass on the page looks at
    pub fn picture(&self) { if let Some(s) = self.glass { unsafe { self.c.DrawBitmap(&s.bmp, None, s.a, D2D1_INTERPOLATION_MODE_LINEAR, None, None); } } }
    /// the glass picture inside `q`: cards, the necks between them, and the wallpaper where there is no glass
    pub fn melted(&self, s: &crate::glass::Sheet, q: R) { unsafe { if let Ok(b) = self.c.CreateBitmapBrush(&s.bmp, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: s.a, transform: Matrix3x2::identity() })) { self.c.FillRectangle(&q.f(), &b); } } }
    pub fn stroke_rr(&self, q: R, rad: f32, c: C, w: f32) { unsafe { self.c.DrawRoundedRectangle(&rrect(q, rad), self.b(c), w, None) } }
    pub fn dot(&self, x: f32, y: f32, rad: f32, c: C) { self.rr(r(x - rad, y - rad, rad * 2.0, rad * 2.0), rad, c) }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: C) { self.path(&[a, b], false, Some(w), c) }
    pub fn path(&self, p: &[(f32, f32)], close: bool, stroke: Option<f32>, c: C) {
        unsafe {
            let Ok(g) = self.g.f.CreatePathGeometry() else { return }; let Ok(s) = g.Open() else { return };
            let v = |a: (f32, f32)| D2D_POINT_2F { x: a.0, y: a.1 };
            s.BeginFigure(v(p[0]), if stroke.is_some() { D2D1_FIGURE_BEGIN_HOLLOW } else { D2D1_FIGURE_BEGIN_FILLED });
            for q in &p[1..] { s.AddLine(v(*q)); }
            s.EndFigure(if close { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }); let _ = s.Close();
            match stroke { Some(w) => self.c.DrawGeometry(&g, self.b(c), w, self.round_stroke().as_ref()), None => self.c.FillGeometry(&g, self.b(c), None) }
        }
    }
    fn round_stroke(&self) -> Option<ID2D1StrokeStyle> {
        let p = D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() };
        unsafe { self.g.f.CreateStrokeStyle(&p, None).ok().and_then(|s| s.cast().ok()) }
    }
    /// a dashed outline; `off` moves the dashes along it
    pub fn dashes(&self, q: R, rad: f32, c: C, w: f32, off: f32) {
        let p = D2D1_STROKE_STYLE_PROPERTIES1 { dashStyle: D2D1_DASH_STYLE_CUSTOM, dashOffset: off, miterLimit: 1.0, ..Default::default() };
        unsafe { if let Some(s) = self.g.f.CreateStrokeStyle(&p, Some(&[4.0, 3.0])).ok().and_then(|s| s.cast::<ID2D1StrokeStyle>().ok()) { self.c.DrawRoundedRectangle(&rrect(q, rad), self.b(c), w, &s) } }
    }
    /// arc from 12 o'clock, clockwise, t in 0..1
    pub fn arc(&self, x: f32, y: f32, rad: f32, t0: f32, t: f32, w: f32, c: C) {
        if t <= 0.0 { return; }
        let n = (64.0 * t).ceil().max(2.0) as i32;
        let pts: Vec<_> = (0..=n).map(|i| { let a = std::f32::consts::TAU * (t0 + t * i as f32 / n as f32); (x + rad * a.sin(), y - rad * a.cos()) }).collect();
        self.path(&pts, t >= 0.9999, Some(w), c);
    }
    pub fn text(&self, s: &str, q: R, fam: Fam, px: f32, weight: i32, al: Al, c: C) { self.text_in(s, q, &self.g.font(fam, px, weight, al, false), c) }
    pub fn para(&self, s: &str, q: R, fam: Fam, px: f32, weight: i32, al: Al, c: C) { self.text_in(s, q, &self.g.font(fam, px, weight, al, true), c) }
    fn text_in(&self, s: &str, q: R, f: &IDWriteTextFormat, c: C) {
        if s.is_empty() || c.3 <= 0.0 { return; }
        let t: Vec<u16> = s.encode_utf16().collect();
        unsafe { self.c.DrawText(&t, f, &q.f(), self.b(c), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL) }
    }
    pub fn lay(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: C) { unsafe { self.c.DrawTextLayout(D2D_POINT_2F { x, y }, l, self.b(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } }
    /// a program text with its colours, at most `q.w` wide: a longer line ends with "…"
    pub fn code(&self, s: &str, q: R, px: f32, c: C, cs: [C; 4]) { unsafe {
        let Some(l) = self.g.layout(s, Fam::Mono, px, 500, q.w, false) else { return }; let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR); let b: Vec<_> = cs.iter().map(|c| self.c.CreateSolidColorBrush(&c.d(), None).ok()).collect();
        for (at, n, k) in crate::clip::paint(s) { if let Some(b) = &b[k] { let _ = l.SetDrawingEffect(b, DWRITE_TEXT_RANGE { startPosition: at, length: n }); } } self.clip(q, || self.lay(&l, q.x, q.y, c));
    } }
    /// a sign by its code in the symbol font of Windows; where we have drawn that sign ourselves, it is ours
    pub fn icon(&self, code: u32, x: f32, y: f32, px: f32, c: C) {
        if self.g.own.is_some() && crate::signs::CODES.binary_search(&code).is_ok() { return self.sign(code, x, y, px * 1.2, c); }
        self.text(&char::from_u32(code).unwrap_or(' ').to_string(), r(x - px, y - px, px * 2.0, px * 2.0), Fam::Icon, px, 400, Al::M, c)
    }
    /// one of our signs in a square `d` wide
    pub fn sign(&self, code: u32, x: f32, y: f32, d: f32, c: C) { self.text(&char::from_u32(code).unwrap_or(' ').to_string(), r(x - d, y - d, d * 2.0, d * 2.0), Fam::Sign, d / 1.2, 400, Al::M, c) }
    /// the same, also for a sign we have not drawn
    pub fn sign_or_icon(&self, code: u32, x: f32, y: f32, d: f32, c: C) { self.icon(code, x, y, d / 1.2, c) }
    pub fn fill_grad(&self, g: &ID2D1Geometry, q: R, stops: &[(f32, C)]) { if let Some(b) = self.grad_brush(q, stops, false) { unsafe { self.c.FillGeometry(g, &b, None) } } }
    /// the light on the glass edge of a page: a bright line round its lower corners and along its bottom, with a soft glow inside it; the upper edge has hardly any
    pub fn gleam(&self, q: R, rad: f32, k: f32, a: f32) {
        let h = q.h.max(1.0); let at = |d: f32| (1.0 - d * rad / h).clamp(0.02, 0.98);
        for (w, s) in [(7.0, 0.05), (3.6, 0.13), (1.3, 0.78)] { let i = q.inset(w / 2.0); let Ok(g) = self.g.skin(i, rad - w / 2.0, k) else { return };
            if let Some(b) = self.grad_brush(i, &[(0.0, WHITE.a(0.07 * s * a)), (at(1.7), WHITE.a(0.1 * s * a)), (at(0.75), WHITE.a(0.42 * s * a)), (at(0.12), WHITE.a(s * a)), (1.0, WHITE.a(s * a))], false) { unsafe { self.c.DrawGeometry(&g, &b, w, None) } } }
    }
    pub fn fill_shape(&self, g: &ID2D1Geometry, c: C) { unsafe { self.c.FillGeometry(g, self.b(c), None) } }
    /// the light on the edge of any piece of glass, as `rim` has it on a drop. `q`: from its top to its bottom
    pub fn edge_of(&self, g: &ID2D1Geometry, q: R, a: f32) { if let Some(b) = self.grad_brush(q, &[(0.0, WHITE.a(0.75 * a)), (0.35, WHITE.a(0.16 * a)), (0.7, WHITE.a(0.14 * a)), (1.0, WHITE.a(0.5 * a))], false) { unsafe { self.c.DrawGeometry(g, &b, 1.2, None) } } }
    /// image filling q (cover), clipped to a rounded rectangle
    pub fn image(&self, b: &Bmp, q: R, rad: f32, a: f32) {
        if q.w < 0.5 || q.h < 0.5 { return; }
        unsafe {
            let s = b.GetSize(); let k = (q.w / s.width).max(q.h / s.height);
            let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: q.cx() - s.width * k / 2.0, M32: q.cy() - s.height * k / 2.0 };
            self.fill_bmp(b, m, q, rad, a);
        }
    }
    /// image stretched into q (the squeeze of the cover flip)
    pub fn image_fit(&self, b: &Bmp, q: R, rad: f32, a: f32) {
        let s = unsafe { b.GetSize() };
        self.fill_bmp(b, Matrix3x2 { M11: q.w / s.width, M12: 0.0, M21: 0.0, M22: q.h / s.height, M31: q.x, M32: q.y }, q, rad, a);
    }
    pub fn fill_bmp(&self, b: &Bmp, m: Matrix3x2, q: R, rad: f32, a: f32) {
        unsafe {
            let Ok(br) = self.c.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_MIRROR, extendModeY: D2D1_EXTEND_MODE_MIRROR, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC }),
                Some(&D2D1_BRUSH_PROPERTIES { opacity: a, transform: m })) else { return };
            if rad > 0.0 { self.c.FillRoundedRectangle(&rrect(q, rad), &br) } else { self.c.FillRectangle(&q.f(), &br) }
        }
    }
    pub fn stroke_grad(&self, q: R, rad: f32, stops: &[(f32, C)], w: f32) { if let Some(b) = self.grad_brush(q, stops, false) { unsafe { self.c.DrawRoundedRectangle(&rrect(q, rad), &b, w, None) } } }
    pub fn grad(&self, q: R, rad: f32, stops: &[(f32, C)], horizontal: bool) { if let Some(b) = self.grad_brush(q, stops, horizontal) { unsafe { self.c.FillRoundedRectangle(&rrect(q, rad), &b) } } }
    /// the gradient of `q`, top to bottom, filling `area`
    pub fn grad_over(&self, area: R, rad: f32, q: R, stops: &[(f32, C)]) { if let Some(b) = self.grad_brush(q, stops, false) { unsafe { self.c.FillRoundedRectangle(&rrect(area, rad), &b) } } }
    fn grad_brush(&self, q: R, stops: &[(f32, C)], horizontal: bool) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let key: Vec<u32> = stops.iter().flat_map(|s| [s.0, s.1.0, s.1.1, s.1.2, s.1.3].map(f32::to_bits)).collect(); let old = self.g.runs.borrow().get(&key).cloned();
            let col = match old { Some(c) => c, None => {
                let st: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: s.1.d() }).collect();
                let c = self.c.CreateGradientStopCollection(&st, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED).ok()?;
                // a fading page makes many that are used once
                let mut m = self.g.runs.borrow_mut(); if m.len() > 160 { m.clear(); } m.insert(key, c.clone()); c } };
            let e = if horizontal { (q.x + q.w, q.y) } else { (q.x, q.y + q.h) };
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: q.x, y: q.y }, endPoint: D2D_POINT_2F { x: e.0, y: e.1 } };
            self.c.CreateLinearGradientBrush(&p, None, &col).ok()
        }
    }
    /// what is drawn inside fades out over `h` at the top and the bottom
    pub fn faded(&self, q: R, h: f32, draw: impl FnOnce()) {
        unsafe {
            let k = h / q.h; let st: Vec<_> = [(0.0, 0.0), (k, 1.0), (1.0 - k, 1.0), (1.0, 0.0)].into_iter().map(|(t, a)| D2D1_GRADIENT_STOP { position: t, color: BLACK.a(a).d() }).collect();
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: q.x, y: q.y }, endPoint: D2D_POINT_2F { x: q.x, y: q.y + q.h } };
            let Ok(b) = self.c.CreateGradientStopCollection(&st, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED).and_then(|c| self.c.CreateLinearGradientBrush(&p, None, &c)) else { return draw() };
            let l = D2D1_LAYER_PARAMETERS1 { contentBounds: q.f(), geometricMask: std::mem::ManuallyDrop::new(None), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(b.cast().ok()), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
            self.c.PushLayer(&l, None); draw(); self.c.PopLayer(); drop(std::mem::ManuallyDrop::into_inner(l.opacityBrush));
        }
    }
    /// everything inside is clipped to the rounded rectangle and faded as one picture
    pub fn layer(&self, q: R, rad: f32, a: f32, draw: impl FnOnce()) {
        if a <= 0.003 { return; }
        unsafe {
            let Ok(g) = self.g.f.CreateRoundedRectangleGeometry(&rrect(q, rad)) else { return };
            let m: ID2D1Geometry = g.cast().unwrap();
            let p = D2D1_LAYER_PARAMETERS1 { contentBounds: q.f(), geometricMask: std::mem::ManuallyDrop::new(Some(m)), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(), opacity: a, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
            self.c.PushLayer(&p, None); draw(); self.c.PopLayer();
            drop(std::mem::ManuallyDrop::into_inner(p.geometricMask));
        }
    }
    /// what is drawn in `q` lands in `to`
    pub fn squeezed_to(&self, q: R, to: R, draw: impl FnOnce()) { let (sx, sy) = (to.w / q.w, to.h / q.h); self.with(Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: to.x - q.x * sx, M32: to.y - q.y * sy }, draw) }
    /// swollen, pulled and stretched as a press has it
    pub fn squeezed(&self, q: R, b: crate::jelly::Bend, draw: impl FnOnce()) { if b == crate::jelly::Bend::REST { return draw(); } self.with(b.matrix(q.cx(), q.cy()), draw) }
    pub fn scaled(&self, k: f32, x: f32, y: f32, draw: impl FnOnce()) { self.with(Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x - x * k, M32: y - y * k }, draw) }
    /// turned by `deg` and stretched around the point (x, y)
    pub fn turned(&self, deg: f32, sx: f32, sy: f32, x: f32, y: f32, draw: impl FnOnce()) { let (s, c) = deg.to_radians().sin_cos(); let m = Matrix3x2 { M11: sx * c, M12: sx * s, M21: -sy * s, M22: sy * c, M31: 0.0, M32: 0.0 }; self.with(Matrix3x2 { M31: x - x * m.M11 - y * m.M21, M32: y - x * m.M12 - y * m.M22, ..m }, draw) }
    pub fn ring(&self, x: f32, y: f32, rad: f32, w: f32, c: C) { self.stroke_rr(r(x - rad, y - rad, rad * 2.0, rad * 2.0), rad, c, w) }
    /// the light on the edge of a pill, `ms` after it started
    pub fn edge(&self, q: R, rad: f32, g: &crate::model::Glow, ms: f64, k: f32) {
        use crate::anim::*; let end = g.end(); let a = atf(ms, &[(0.0, 0.0, E::Lin), (160.0, 1.0, E::Lin), (end - 100.0, 1.0, E::Lin), (end + 300.0, 0.0, E::Lin)]); if a <= 0.0 { return; }
        let (st, x0, w) = match g.c {
            Some(c) => { let t = ((ms - 120.0) / g.ms).clamp(0.0, g.passes); let t = if t >= g.passes { 1.0 } else { t.fract() }; (vec![(0.0, c.a(0.0)), (0.5, c), (1.0, c.a(0.0))], (-0.6 + 1.6 * t) as f32, 0.6) }
            None => ([0xFF453A, 0xFF9F0A, 0xFFD60A, 0x30D158, 0x64D2FF, 0x0A84FF, 0xBF5AF2, 0xFF453A].iter().enumerate().map(|(i, h)| (i as f32 / 7.0, C::rgb(*h))).collect(), (ms / 1600.0 * 0.5) as f32, 0.5),
        };
        unsafe {
            let st: Vec<_> = st.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: s.1.a(a).d() }).collect();
            let Ok(col) = self.c.CreateGradientStopCollection(&st, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, if g.c.is_none() { D2D1_EXTEND_MODE_WRAP } else { D2D1_EXTEND_MODE_CLAMP }, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT) else { return };
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: q.x + q.w * x0, y: q.y }, endPoint: D2D_POINT_2F { x: q.x + q.w * (x0 + w), y: q.y } };
            let Ok(b) = self.c.CreateLinearGradientBrush(&p, None, &col) else { return }; let line = 1.6 * k; let e = rrect(q.inset(line / 2.0), rad - line / 2.0);
            // the glow stays inside the pill, like before
            self.layer(q, rad, 1.0, || { self.blurred(g.blur * k * 0.67, |p| p.c.DrawRoundedRectangle(&e, &b, line * 1.6, None)); self.c.DrawRoundedRectangle(&e, &b, line, None); });
        }
    }
    pub fn moved(&self, x: f32, y: f32, draw: impl FnOnce()) { self.with(Matrix3x2::translation(x, y), draw) }
    fn with(&self, m: Matrix3x2, draw: impl FnOnce()) {
        unsafe { let mut o = Matrix3x2::default(); self.c.GetTransform(&mut o); self.c.SetTransform(&(m * o)); draw(); self.c.SetTransform(&o); }
    }
    /// a drawing as a picture, in the coordinates it was drawn in
    pub fn recorded(&self, draw: impl FnOnce(&Pen)) -> Result<ID2D1CommandList> { unsafe {
        let old = self.c.GetTarget()?; let cl = self.c.CreateCommandList()?; let mut o = Matrix3x2::default(); self.c.GetTransform(&mut o); self.c.SetTarget(&cl); self.c.SetTransform(&Matrix3x2::identity()); draw(self); self.c.SetTarget(&old); self.c.SetTransform(&o); cl.Close()?; Ok(cl)
    } }
    /// clipped to any shape
    pub fn masked(&self, m: &ID2D1Geometry, all: R, draw: impl FnOnce()) { unsafe {
        let p = D2D1_LAYER_PARAMETERS1 { contentBounds: all.f(), geometricMask: std::mem::ManuallyDrop::new(Some(m.clone())), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        self.c.PushLayer(&p, None); draw(); self.c.PopLayer(); drop(std::mem::ManuallyDrop::into_inner(p.geometricMask));
    } }
    /// records a drawing and shows it blurred: used for short fades only, never while still
    pub fn blurred(&self, radius: f32, draw: impl FnOnce(&Pen)) {
        if radius < 0.3 { return draw(self); }
        unsafe {
            let Ok(old) = self.c.GetTarget() else { return draw(self) }; let Ok(cl) = self.c.CreateCommandList() else { return draw(self) };
            self.c.SetTarget(&cl); draw(self); self.c.SetTarget(&old); let _ = cl.Close();
            let mut o = Matrix3x2::default(); self.c.GetTransform(&mut o); self.c.SetTransform(&Matrix3x2::identity());
            if let Ok(e) = self.blur_fx(radius, false) { e.SetInput(0, &cl, true); if let Ok(out) = e.GetOutput() { self.c.DrawImage(&out, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); } }
            self.c.SetTransform(&o);
        }
    }
    pub fn blur_fx(&self, radius: f32, hard: bool) -> Result<ID2D1Effect> {
        unsafe {
            let e = self.c.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            e.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &(radius / 2.0).to_le_bytes())?;
            if hard { e.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?; }
            Ok(e)
        }
    }
}
pub fn rrect(q: R, rad: f32) -> D2D1_ROUNDED_RECT { let k = rad.min(q.w / 2.0).min(q.h / 2.0).max(0.0); D2D1_ROUNDED_RECT { rect: q.f(), radiusX: k, radiusY: k } }

/// a blurred copy, made once and kept small (blur hides the lower resolution)
pub fn blurred_copy(g: &Gfx, b: &Bmp, w: u32, h: u32, radius: f32) -> Result<Bmp> {
    let c = g.ctx()?; let small = g.target(&c, w, h)?; let out = g.target(&c, w, h)?;
    unsafe {
        c.SetTarget(&small); c.BeginDraw(); Pen::new(g, &c).image(b, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); c.EndDraw(None, None)?;
        c.SetTarget(&out); c.BeginDraw(); let e = Pen::new(g, &c).blur_fx(radius, true)?; e.SetInput(0, &small, true);
        c.DrawImage(&e.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); c.EndDraw(None, None)?; c.SetTarget(None);
    }
    Ok(out)
}
/// Where the real cover is. Spotify can send it with see-through sides and its logo below; YouTube sends 4:3 pictures with black bars above and below
fn inside(w: usize, h: usize, px: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let at = |x: usize, y: usize| &px[(y * w + x) * 4..(y * w + x) * 4 + 4]; if w < 32 || h < 32 { return None; }
    let empty = |x: usize| (0..h).all(|y| at(x, y)[3] < 8); let (l, r) = ((0..w / 3).take_while(|x| empty(*x)).count(), (0..w / 3).take_while(|x| empty(w - 1 - x)).count());
    if l * 25 > w && r * 25 > w { let n = w - l - r; let top = (0..h).take_while(|y| at(w / 2, *y)[3] < 8).count(); return (top + n <= h).then_some((l, top, n, n)); }
    let bar = h / 8; let black = |y: usize| (0..w).step_by(4).all(|x| at(x, y)[..3].iter().all(|v| *v < 24)); (w * 3).abs_diff(h * 4).le(&8).then_some(()).filter(|_| (0..bar - 1).all(|y| black(y) && black(h - 1 - y))).map(|_| (0, bar, w, h - 2 * bar))
}
#[cfg(test)]
#[test] fn frames_around_covers_are_cut() {
    let pic = |w: usize, h: usize, f: &dyn Fn(usize, usize) -> [u8; 4]| (0..w * h).flat_map(|i| f(i % w, i / w)).collect::<Vec<u8>>(); let c = [90, 120, 200, 255];
    assert_eq!(inside(300, 300, &pic(300, 300, &|x, y| if (34..267).contains(&x) && (1..234).contains(&y) || (60..200).contains(&x) && y > 250 { c } else { [0; 4] })), Some((34, 1, 233, 233)));
    assert_eq!(inside(480, 360, &pic(480, 360, &|_, y| if (45..315).contains(&y) { c } else { [0, 0, 0, 255] })), Some((0, 45, 480, 270)));
    assert_eq!(inside(300, 300, &pic(300, 300, &|_, _| c)), None); assert_eq!(inside(480, 360, &pic(480, 360, &|_, _| c)), None); assert_eq!(inside(300, 300, &pic(300, 300, &|_, _| [0, 0, 0, 255])), None);
}
/// a strong colour of a cover, for the waveform
pub fn accent(g: &Gfx, b: &Bmp) -> C {
    (|| -> Result<C> {
        let c = g.ctx()?; let t = g.target(&c, 12, 12)?;
        unsafe { c.SetTarget(&t); c.BeginDraw(); Pen::new(g, &c).image(b, r(0.0, 0.0, 12.0, 12.0), 0.0, 1.0); c.EndDraw(None, None)?; }
        let (_, _, px) = g.pixels(&c, &t)?;
        let best = px.chunks_exact(4).max_by_key(|p| { let (hi, lo) = (p[0].max(p[1]).max(p[2]) as i32, p[0].min(p[1]).min(p[2]) as i32); (hi - lo) * 2 + hi }).unwrap();
        let hi = best[0].max(best[1]).max(best[2]).max(1) as f32; let k = (235.0 / hi).max(1.0) / 255.0;
        Ok(C((best[2] as f32 * k).min(1.0), (best[1] as f32 * k).min(1.0), (best[0] as f32 * k).min(1.0), 1.0).mix(WHITE, 0.18)) // a dark cover must not give a colour that is lost on black
    })().unwrap_or(WHITE)
}
impl Pen<'_> {
    pub fn clip(&self, q: R, draw: impl FnOnce()) { unsafe { self.c.PushAxisAlignedClip(&q.f(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); draw(); self.c.PopAxisAlignedClip(); } }
    /// text whose words fill from left to right. `spans`: (first UTF-16 unit, length, filled 0..1). Returns the height.
    pub fn karaoke(&self, l: &IDWriteTextLayout, x: f32, y: f32, dim: C, lit: C, spans: &[(u32, u32, f32)]) {
        self.lay(l, x, y, dim);
        let mut rows: Vec<(f32, f32, f32)> = vec![];   // top, height, filled right edge
        for &(at, n, f) in spans {
            if f <= 0.0 || n == 0 { continue; }
            let (mut a, mut ty, mut b, mut m) = (0.0, 0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            unsafe {
                if l.HitTestTextPosition(at, false, &mut a, &mut ty, &mut m).is_err() { continue; }
                let _ = l.HitTestTextPosition(at + n - 1, true, &mut b, &mut ty, &mut m);
            }
            let e = a + (b - a) * f.min(1.0);
            match rows.iter_mut().find(|q| (q.0 - m.top).abs() < 1.0) { Some(q) => q.2 = q.2.max(e), None => rows.push((m.top, m.height, e)) }
        }
        for (t, h, e) in rows { self.clip(r(x - 2.0, y + t, e + 2.0, h), || self.lay(l, x, y, lit)); }
    }
}
pub fn layout_h(l: &IDWriteTextLayout) -> f32 { let mut m = DWRITE_TEXT_METRICS::default(); unsafe { let _ = l.GetMetrics(&mut m); } m.height }

impl Pen<'_> {
}
/// how bright a picture is on average, 0 to 1
fn brightness(g: &Gfx, b: &Bmp) -> f32 { (|| -> Result<f32> { let c = g.ctx()?; let t = g.target(&c, 12, 12)?; unsafe { c.SetTarget(&t); c.BeginDraw(); Pen::new(g, &c).image(b, r(0.0, 0.0, 12.0, 12.0), 0.0, 1.0); c.EndDraw(None, None)?; } let (_, _, px) = g.pixels(&c, &t)?; Ok(px.chunks_exact(4).map(|p| 0.11 * p[0] as f32 + 0.59 * p[1] as f32 + 0.3 * p[2] as f32).sum::<f32>() / (px.len() as f32 / 4.0) / 255.0) })().unwrap_or(0.5) }
/// the same for the middle column of a wallpaper, where the cards of the lock stand
pub fn middle_brightness(g: &Gfx, b: &Bmp) -> f32 { (|| -> Result<f32> { let c = g.ctx()?; let t = g.target(&c, 12, 12)?; unsafe { c.SetTarget(&t); c.BeginDraw(); Pen::new(g, &c).image(b, r(-30.0, -7.0, 72.0, 24.0), 0.0, 1.0); c.EndDraw(None, None)?; } let (_, _, px) = g.pixels(&c, &t)?; Ok(px.chunks_exact(4).map(|p| 0.11 * p[0] as f32 + 0.59 * p[1] as f32 + 0.3 * p[2] as f32).sum::<f32>() / (px.len() as f32 / 4.0) / 255.0) })().unwrap_or(0.5) }
/// The cover as a full-screen picture: sharp in the middle, its own blurred mirror on both sides (reference V3).
/// `w` x `h` is the screen; the picture is 1.5 screens wide so the split layout can slide it.
pub fn artwork(g: &Gfx, art: &Bmp, w: u32, h: u32) -> Result<Bmp> {
    let c = g.ctx()?; let (sw, sh) = (w * 3 / 8, h / 4); let small = g.target(&c, sw, sh)?; let out = g.target(&c, w * 3 / 2, h)?; let z = unsafe { art.GetSize() };
    let place = |x: f32, s: f32| Matrix3x2 { M11: s / z.width, M12: 0.0, M21: 0.0, M22: s / z.height, M31: x, M32: 0.0 };
    unsafe {
        c.SetTarget(&small); c.BeginDraw(); let s = sh as f32; Pen::new(g, &c).fill_bmp(art, place((sw as f32 - s) / 2.0, s), r(0.0, 0.0, sw as f32, s), 0.0, 1.0); c.EndDraw(None, None)?;
        c.SetTarget(&out); c.BeginDraw(); let p = Pen::new(g, &c); let e = p.blur_fx(sh as f32 * 0.09, true)?; e.SetInput(0, &small, true); c.SetTransform(&Matrix3x2 { M11: 4.0, M12: 0.0, M21: 0.0, M22: 4.0, M31: 0.0, M32: 0.0 });
        c.DrawImage(&e.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); c.SetTransform(&Matrix3x2::identity());
        let s = h as f32; let x = (w as f32 * 1.5 - s) / 2.0; let q = r(x, 0.0, s, s);
        let st: Vec<_> = [(0.0, 0.0), (0.12, 1.0), (0.88, 1.0), (1.0, 0.0)].iter().map(|k| D2D1_GRADIENT_STOP { position: k.0, color: WHITE.a(k.1).d() }).collect();
        let col = c.CreateGradientStopCollection(&st, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)?;
        let lg = c.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x, y: 0.0 }, endPoint: D2D_POINT_2F { x: x + s, y: 0.0 } }, None, &col)?;
        let l = D2D1_LAYER_PARAMETERS1 { contentBounds: q.f(), geometricMask: std::mem::ManuallyDrop::new(None), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(Some(lg.cast()?)), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        c.PushLayer(&l, None); p.image(art, q, 0.0, 1.0); c.PopLayer(); drop(std::mem::ManuallyDrop::into_inner(l.opacityBrush));
        // darker, most at the bottom, so white controls read. A bright cover needs more of it
        let dim = brightness(g, art);
        p.grad(r(0.0, s * 0.45, w as f32 * 1.5, s * 0.55), 0.0, &[(0.0, BLACK.a(0.0)), (0.4, BLACK.a(0.2 + 0.25 * dim)), (1.0, BLACK.a(0.55 + 0.15 * dim))], false); p.rr(r(0.0, 0.0, w as f32 * 1.5, s), 0.0, BLACK.a(0.12 + 0.4 * dim)); c.EndDraw(None, None)?; c.SetTarget(None);
    }
    Ok(out)
}
