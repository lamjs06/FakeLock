//! The video wallpaper of the lock: muted, looped, drawn by Windows' own player straight into a layer below the page.
use crate::{events::*, util::*};
use std::{path::Path, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::Common::*}, Media::MediaFoundation::*, System::Com::*}};
#[implement(IMFMediaEngineNotify)]
struct Tell(Arc<AtomicBool>);
impl IMFMediaEngineNotify_Impl for Tell_Impl { fn EventNotify(&self, e: u32, a: usize, _: u32) -> Result<()> {
    if e == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY.0 as u32 { self.0.store(true, Relaxed); send(Ev::Video); } if e == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { log(&format!("video wallpaper: error {a}")); } Ok(()) } }
pub struct Video { e: IMFMediaEngineEx, ready: Arc<AtomicBool>, shown: bool, size: (u32, u32), paused: bool, fx: IDCompositionEffectGroup, alpha: f32 }
impl Video {
    /// `v` is an empty layer of the lock window
    pub fn new(file: &Path, dc: &IDCompositionDevice, v: &IDCompositionVisual, size: (u32, u32)) -> Result<Video> { unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let mut d = None; D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        let d: ID3D11Device = d.ok_or_else(Error::empty)?; let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); let (mut t, mut m) = (0, None); MFCreateDXGIDeviceManager(&mut t, &mut m)?; let m = m.ok_or_else(Error::empty)?; m.ResetDevice(&d, t)?;
        let ready = Arc::new(AtomicBool::new(false)); let tell: IMFMediaEngineNotify = Tell(ready.clone()).into(); let mut a = None; MFCreateAttributes(&mut a, 4)?; let a = a.ok_or_else(Error::empty)?;
        a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &tell)?; a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &m)?; a.SetUnknown(&MF_MEDIA_ENGINE_PLAYBACK_VISUAL, v)?; a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let e: IMFMediaEngineEx = CoCreateInstance::<_, IMFMediaEngineClassFactory>(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?.CreateInstance(0, &a)?.cast()?;
        e.SetMuted(true)?; e.SetLoop(true)?; e.SetAutoPlay(true)?; e.SetSource(&BSTR::from(file.to_string_lossy().as_ref()))?; let fx = dc.CreateEffectGroup()?; v.SetEffect(&fx)?;
        Ok(Video { e, ready, shown: false, size, paused: false, fx, alpha: 1.0 })
    } }
    /// true while the video covers the screen, so the page need not draw a wallpaper. `alpha` fades it with the unlock
    pub fn step(&mut self, dc: &IDCompositionDevice, alpha: f32, pause: bool) -> bool { unsafe {
        if !self.ready.load(Relaxed) { return false; }
        if !self.shown { self.shown = true; let (mut x, mut y) = (0u32, 0u32); let _ = self.e.GetNativeVideoSize(Some(&mut x), Some(&mut y)); let q = fill((x, y), self.size); let _ = self.e.UpdateVideoStream(Some(&q), Some(&RECT { left: 0, top: 0, right: self.size.0 as i32, bottom: self.size.1 as i32 }), None); let _ = dc.Commit(); log("video wallpaper plays"); }
        if alpha != self.alpha { self.alpha = alpha; let _ = self.fx.SetOpacity2(alpha); let _ = dc.Commit(); } if pause != self.paused { self.paused = pause; let _ = if pause { self.e.Pause() } else { self.e.Play() }; } true
    } }
}
impl Drop for Video { fn drop(&mut self) { unsafe { let _ = self.e.Shutdown(); let _ = MFShutdown(); } } }
/// the part of the video that fills the screen without black bars, as fractions
fn fill(v: (u32, u32), s: (u32, u32)) -> MFVideoNormalizedRect { let k = (v.0.max(1) as f32 / v.1.max(1) as f32) / (s.0 as f32 / s.1 as f32); let (w, h) = if k > 1.0 { (1.0 / k, 1.0) } else { (1.0, k) }; MFVideoNormalizedRect { left: (1.0 - w) / 2.0, top: (1.0 - h) / 2.0, right: (1.0 + w) / 2.0, bottom: (1.0 + h) / 2.0 } }
/// The first frame as a picture, made once per video: with ffmpeg, like the old app did. Without ffmpeg the desktop picture is used
pub fn still(video: &Path) -> Option<std::path::PathBuf> {
    let f = video.with_file_name("wallpaper-frame.jpg"); let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok(); if when(&f) >= when(video) { return Some(f); }
    let mut c = hidden(std::process::Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-i"]).arg(video).args(["-frames:v", "1", "-q:v", "3"]).arg(&f)).stdin(std::process::Stdio::null()).spawn().map_err(|e| log(&format!("no first frame of the video: {e}"))).ok()?;
    for _ in 0..60 { if let Ok(Some(_)) = c.try_wait() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); } let _ = c.kill(); f.exists().then_some(f)
}
#[cfg(test)]
#[test] fn no_black_bars() { let q = fill((1080, 1920), (1920, 1080)); assert!(q.left == 0.0 && (q.bottom - q.top - 0.3164).abs() < 0.001); let q = fill((3840, 1080), (1920, 1080)); assert!((q.left - 0.25).abs() < 0.001 && q.top == 0.0); }
