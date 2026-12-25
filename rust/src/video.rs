//! The video wallpaper of the lock: muted, looped, played by Windows' own player. On battery it draws straight into a layer below the page,
//! which costs nothing. On the charger its frames are the page's wallpaper, so the glass can bend them.
use crate::{events::*, gfx::{Bmp, Gfx}, util::*};
use std::{path::Path, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{*, Common::*}}, Media::MediaFoundation::*, System::Com::*}};
#[implement(IMFMediaEngineNotify)]
struct Tell(Arc<AtomicBool>);
impl IMFMediaEngineNotify_Impl for Tell_Impl { fn EventNotify(&self, e: u32, a: usize, _: u32) -> Result<()> {
    if e == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY.0 as u32 || e == MF_MEDIA_ENGINE_EVENT_SEEKED.0 as u32 { self.0.store(true, Relaxed); send(Ev::Video); } if e == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { log(&format!("video wallpaper: error {a}")); } Ok(()) } }
pub struct Video { e: IMFMediaEngineEx, ready: Arc<AtomicBool>, shown: bool, size: (u32, u32), paused: bool, fx: IDCompositionEffectGroup, alpha: f32, /// its layer, where to start, and its frames when the page draws them
    pub layer: IDCompositionVisual, at: f64, film: Option<Film> }
/// the player's side of a shared picture, ours, and a copy of ours to draw with; the number of the frame in it
struct Film { out: ID3D11Texture2D, inn: ID3D11Texture2D, copy: ID3D11Texture2D, ic: ID3D11DeviceContext, bmp: Bmp, last: i64, n: u64 }
impl Video {
    /// `v` is an empty layer of the lock window. `film`: the page draws the frames, and the layer stays empty. `at`: seconds to start from
    pub fn new(g: &Gfx, file: &Path, dc: &IDCompositionDevice, v: IDCompositionVisual, size: (u32, u32), film: bool, at: f64) -> Result<Video> { unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let mut d = None; D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        let d: ID3D11Device = d.ok_or_else(Error::empty)?; let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); let (mut t, mut m) = (0, None); MFCreateDXGIDeviceManager(&mut t, &mut m)?; let m = m.ok_or_else(Error::empty)?; m.ResetDevice(&d, t)?;
        let ready = Arc::new(AtomicBool::new(false)); let tell: IMFMediaEngineNotify = Tell(ready.clone()).into(); let mut a = None; MFCreateAttributes(&mut a, 4)?; let a = a.ok_or_else(Error::empty)?;
        a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &tell)?; a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &m)?; if !film { a.SetUnknown(&MF_MEDIA_ENGINE_PLAYBACK_VISUAL, &v)?; } a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let e: IMFMediaEngineEx = CoCreateInstance::<_, IMFMediaEngineClassFactory>(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?.CreateInstance(0, &a)?.cast()?;
        e.SetMuted(true)?; e.SetLoop(true)?; e.SetAutoPlay(true)?; e.SetSource(&BSTR::from(file.to_string_lossy().as_ref()))?; let fx = dc.CreateEffectGroup()?; v.SetEffect(&fx)?;
        let film = if film { Some(Film::new(g, &d, size)?) } else { None };
        Ok(Video { e, ready, shown: false, size, paused: false, fx, alpha: 1.0, layer: v, at, film })
    } }
    pub fn is_film(&self) -> bool { self.film.is_some() }
    pub fn time(&self) -> f64 { unsafe { self.e.GetCurrentTime() } }
    /// it can take over from the video before it: there is a picture, from the right moment
    pub fn can_show(&mut self) -> bool {
        if !self.ready.load(Relaxed) { return false; } if self.at > 0.0 { let t = std::mem::take(&mut self.at); self.ready.store(false, Relaxed); if unsafe { self.e.SetCurrentTime(t) }.is_ok() { return false; } self.ready.store(true, Relaxed); }
        self.film.is_none() || self.grab()
    }
    /// the page has to look for new frames
    pub fn rolls(&self) -> bool { self.film.is_some() && !self.paused && self.ready.load(Relaxed) }
    pub fn frame(&self) -> Option<(Bmp, u64)> { self.film.as_ref().filter(|f| f.n > 0).map(|f| (f.bmp.clone(), f.n)) }
    /// takes the next frame for the page. False: there is none yet
    pub fn grab(&mut self) -> bool { unsafe {
        if !self.rolls() { return false; } let Ok(t) = self.e.OnVideoStreamTick() else { return false }; if t < 0 || self.film.as_ref().map_or(true, |f| f.last == t) { return false; } let (q, all) = (self.part(), self.all()); let Some(f) = &mut self.film else { return false };
        // one picture goes between the two graphics devices, locked by whoever uses it
        let held = |t: &ID3D11Texture2D, go: &dyn Fn() -> bool| { let Ok(k) = t.cast::<IDXGIKeyedMutex>() else { return false }; if (Interface::vtable(&k).AcquireSync)(k.as_raw(), 0, 8) != HRESULT(0) { return false; } let ok = go(); let _ = k.ReleaseSync(0); ok };
        let ok = held(&f.out, &|| self.e.TransferVideoFrame(&f.out, Some(&q), &all, None).is_ok()) && held(&f.inn, &|| { f.ic.CopyResource(&f.copy, &f.inn); true });
        if ok { f.last = t; f.n += 1; if f.n == 1 { log("video wallpaper plays under glass"); } } ok
    } }
    fn all(&self) -> RECT { RECT { left: 0, top: 0, right: self.size.0 as i32, bottom: self.size.1 as i32 } }
    fn part(&self) -> MFVideoNormalizedRect { let (mut x, mut y) = (0u32, 0u32); let _ = unsafe { self.e.GetNativeVideoSize(Some(&mut x), Some(&mut y)) }; fill((x, y), self.size) }
    /// true while the video covers the screen, so the page need not draw a wallpaper. `alpha` fades it with the unlock
    pub fn step(&mut self, dc: &IDCompositionDevice, alpha: f32, pause: bool) -> bool { unsafe {
        if !self.ready.load(Relaxed) { return false; }
        if !self.shown && self.film.is_none() { self.shown = true; let _ = self.e.UpdateVideoStream(Some(&self.part()), Some(&self.all()), None); let _ = dc.Commit(); log("video wallpaper plays"); }
        if alpha != self.alpha { self.alpha = alpha; let _ = self.fx.SetOpacity2(alpha); let _ = dc.Commit(); } if pause != self.paused { self.paused = pause; let _ = if pause { self.e.Pause() } else { self.e.Play() }; } self.film.is_none()
    } }
}
impl Film {
    unsafe fn new(g: &Gfx, d: &ID3D11Device, size: (u32, u32)) -> Result<Film> {
        let td = D3D11_TEXTURE2D_DESC { Width: size.0, Height: size.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32 };
        let mut x = None; d.CreateTexture2D(&td, None, Some(&mut x))?; let out = x.ok_or_else(Error::empty)?; let mut inn: Option<ID3D11Texture2D> = None; g.d3d.OpenSharedResource(out.cast::<IDXGIResource>()?.GetSharedHandle()?, &mut inn)?; let inn = inn.ok_or_else(Error::empty)?;
        let mut x = None; g.d3d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { MiscFlags: 0, ..td }, None, Some(&mut x))?; let copy = x.ok_or_else(Error::empty)?; let bmp = g.wrap(&g.ctx()?, &copy.cast()?)?;
        Ok(Film { out, inn, copy, ic: g.d3d.GetImmediateContext()?, bmp, last: -1, n: 0 })
    }
}
impl Drop for Video { fn drop(&mut self) { unsafe { let _ = self.e.Shutdown(); let _ = MFShutdown(); } } }
/// the part of the video that fills the screen without black bars, as fractions
fn fill(v: (u32, u32), s: (u32, u32)) -> MFVideoNormalizedRect { let k = (v.0.max(1) as f32 / v.1.max(1) as f32) / (s.0 as f32 / s.1 as f32); let (w, h) = if k > 1.0 { (1.0 / k, 1.0) } else { (1.0, k) }; MFVideoNormalizedRect { left: (1.0 - w) / 2.0, top: (1.0 - h) / 2.0, right: (1.0 + w) / 2.0, bottom: (1.0 + h) / 2.0 } }
/// What Windows' own player opens: .mov is the same container as .mp4
pub fn playable(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map_or(false, |e| ["mp4", "mov", "m4v"].contains(&e.to_lowercase().as_str())) }
/// The first frame as a picture, made once per video: with ffmpeg, like the old app did. Without ffmpeg the desktop picture is used.
/// It lies in our own folder, and a note beside it says which video it shows: another video can be older than the frame
pub fn still(video: &Path) -> Option<std::path::PathBuf> {
    let (f, note) = (data_dir().join("wallpaper-frame.jpg"), data_dir().join("wallpaper-frame.txt")); let m = std::fs::metadata(video).ok()?; let stamp = format!("{}|{:?}|{}", video.display(), m.modified().ok()?, m.len());
    if f.exists() && std::fs::read_to_string(&note).map_or(false, |s| s == stamp) { return Some(f); } let _ = std::fs::remove_file(&note); let _ = std::fs::remove_file(&f);
    let mut c = hidden(std::process::Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-i"]).arg(video).args(["-frames:v", "1", "-q:v", "3"]).arg(&f)).stdin(std::process::Stdio::null()).spawn().map_err(|e| log(&format!("no first frame of the video: {e}"))).ok()?;
    for _ in 0..60 { if let Ok(Some(s)) = c.try_wait() { if s.success() { let _ = std::fs::write(&note, &stamp); } break; } std::thread::sleep(std::time::Duration::from_millis(50)); } let _ = c.kill(); f.exists().then_some(f)
}
#[cfg(test)]
#[test] fn mov_plays_too() { assert!(playable(Path::new("a.MOV")) && playable(Path::new("a b.mp4")) && !playable(Path::new("a.jpg")) && !playable(Path::new("mov"))); }
#[cfg(test)]
#[test] fn no_black_bars() { let q = fill((1080, 1920), (1920, 1080)); assert!(q.left == 0.0 && (q.bottom - q.top - 0.3164).abs() < 0.001); let q = fill((3840, 1080), (1920, 1080)); assert!((q.left - 0.25).abs() < 0.001 && q.top == 0.0); }
/// the real video wallpaper with glass, then the charger out and in again. Needs a wallpaper.mp4 and a graphics card:
/// `cargo test --release film_and_layer -- --ignored --nocapture`. FAKELOCK_SHOT: a folder for pictures of the page. FAKELOCK_FILM: another video
#[cfg(test)]
#[test] #[ignore] fn film_and_layer() { unsafe {
    use windows::Win32::{Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*}; use crate::{gfx::*, lock::Lock, model::*}; use std::time::{Duration, Instant};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let g = Gfx::new().unwrap(); let file = std::env::var_os("FAKELOCK_FILM").map_or_else(|| data_dir().join("wallpaper.mp4"), Into::into); let (w, h) = (1920u32, 1080u32); let c = g.ctx().unwrap();
    // a small window with a magenta one behind it: magenta on the screen means the lock shows what is behind it
    let win = |ex| { let h = CreateWindowExW(ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, 40, 400, 320, 180, None, None, None, None).unwrap(); SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW).unwrap(); h };
    let pump = || { let mut msg = MSG::default(); while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&msg); } };
    let behind = win(WS_EX_NOREDIRECTIONBITMAP); let pink = Surface::new(&g, behind, 320, 180).unwrap(); for _ in 0..3 { pink.frame(&g, |p| p.rr(r(0.0, 0.0, 320.0, 180.0), 0.0, C(1.0, 0.0, 1.0, 1.0))).unwrap(); } pump(); 
    fn pinkish(c: u32) -> bool { c & 255 > 200 && c >> 8 & 255 < 70 && c >> 16 & 255 > 200 }
    let magenta = || { let dc = GetDC(None); let c = GetPixel(dc, 200, 490); ReleaseDC(None, dc); pinkish(c.0) }; let t = Instant::now(); while !magenta() && t.elapsed().as_secs() < 3 { pump(); std::thread::sleep(Duration::from_millis(10)); } println!("marker on screen after {} ms", t.elapsed().as_millis()); assert!(magenta(), "the test cannot see the screen: {:06x}", { let dc = GetDC(None); let c = GetPixel(dc, 200, 490).0; ReleaseDC(None, dc); c }); let hw = win(WS_EX_NOREDIRECTIONBITMAP);
    let mut l = Lock::new(); l.wall = still(&file).and_then(|f| g.load(&c, &f, Some((w, h))).ok()); l.blur = l.wall.as_ref().and_then(|b| blurred_copy(&g, b, w / 4, h / 4, 14.0).ok()); let mut m = Model { timer: Some((1470.0, 1500.0)), ..Default::default() }; m.track(&[Live::Timer]); for _ in 0..300 { l.step(1.0 / 144.0, &m); }
    let mut s = Surface::new(&g, hw, w, h).unwrap(); let mut gl = crate::glass::now(&g, w, h).expect("glass").on(&g, l.wall.as_ref());
    let cpu = || { let mut t = [FILETIME::default(); 4]; let [a, b, k, u] = &mut t; GetProcessTimes(GetCurrentProcess(), a, b, k, u).unwrap(); let n = |f: &FILETIME| (((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) as f64 / 1e7; n(k) + n(u) };
    l.live = false; for _ in 0..3 { assert!(s.frame_glass(&g, &mut gl, |p| { l.draw(p, &m, w as f32, h as f32); l.back(&m, w as f32, h as f32) }).unwrap()); } let t = Instant::now(); while magenta() && t.elapsed().as_secs() < 3 { std::thread::sleep(Duration::from_millis(10)); } std::thread::sleep(Duration::from_millis(100)); assert!(!magenta(), "the lock does not cover");
    // looks at the screen all the time, on its own thread
    let (stop, seen, looks) = (Arc::new(AtomicBool::new(false)), Arc::new(std::sync::atomic::AtomicU32::new(0)), Arc::new(std::sync::atomic::AtomicU32::new(0))); let eye = { let (stop, seen, looks) = (stop.clone(), seen.clone(), looks.clone()); std::thread::spawn(move || while !stop.load(Relaxed) { let dc = GetDC(None); if pinkish(GetPixel(dc, 200, 490).0) { seen.fetch_add(1, Relaxed); } ReleaseDC(None, dc); looks.fetch_add(1, Relaxed); std::thread::sleep(Duration::from_millis(1)); }) };
    for (n, film, secs) in [("charger", true, 4.0), ("battery", false, 3.0), ("charger again", true, 3.0), ("battery again", false, 2.0), ("and back", true, 5.0)] {
        s.play(&g, &file, (w, h), film); let t = Instant::now(); let (mut frames, mut wait, mut cpu0, mut drawn0) = (0, None, cpu(), gl.drawn); let mut dirty = true;
        while t.elapsed().as_secs_f64() < secs {
            pump(); let new = s.roll().0; if new || dirty || wait.is_none() { l.live = s.video(1.0, false); l.film = s.film_frame(); dirty = false;
                if wait.is_none() && (l.live != film && l.film.is_some() == film) { wait = Some(t.elapsed().as_secs_f64()); cpu0 = cpu(); drawn0 = gl.drawn; frames = 0; dirty = true; }
                let (ww, hh) = (w as f32, h as f32); if l.live { s.frame(&g, |p| l.draw(p, &m, ww, hh)).unwrap(); } else { assert!(s.frame_glass(&g, &mut gl, |p| { l.draw(p, &m, ww, hh); l.back(&m, ww, hh) }).unwrap()); } frames += 1; }
            std::thread::sleep(Duration::from_millis(if film { 8 } else { 50 }));
        }
        let start = wait.expect("the video never took over"); let secs = t.elapsed().as_secs_f64() - start; let glass = gl.drawn - drawn0; println!("{n}: magenta {} of {} looks; took over after {start:.2} s, {:.1} pages/s, {:.1} glass/s, {:.1} % of a core", seen.load(Relaxed), looks.load(Relaxed), frames as f64 / secs, glass as f64 / secs, (cpu() - cpu0) / secs * 100.0);
        if film { assert!(glass as f64 / secs > 20.0); } else { assert!(glass <= 1); }
        if let (true, Some(d)) = (film, std::env::var_os("FAKELOCK_SHOT")) { let t = g.target(&c, w, h).unwrap(); let (ww, hh) = (w as f32, h as f32); let list = record(&g, &c, &t, &mut gl, |p| { l.draw(p, &m, ww, hh); l.back(&m, ww, hh) }).unwrap().unwrap(); c.SetTarget(None); crate::shots::canvas(&g, w, h, &Path::new(&d).join(format!("{n}.png")), (0.0, 0.0, 0.0), |p| p.replay(&list)); }
    } stop.store(true, Relaxed); let _ = eye.join(); let _ = DestroyWindow(hw); let _ = DestroyWindow(behind); assert_eq!(seen.load(Relaxed), 0, "the desktop showed through");
} }
