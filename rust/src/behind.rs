//! The desktop behind an open page, so its glass can bend it: Windows copies the screen (Desktop Duplication) while a page is open, and only then.
//! The island must not see itself, so for that time it is left out of every picture of the screen, screenshots too. A closed island is in them as usual.
use crate::gfx::*;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D11::*, Dxgi::*, Dxgi::Common::*}, UI::WindowsAndMessaging::*}};
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering::Relaxed};
/// the window that is left out now, and until when it is not, in ms
static OUT: AtomicIsize = AtomicIsize::new(0); static SHOW: AtomicU64 = AtomicU64::new(0);
fn ms() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }
/// a screenshot is about to be taken: the island is in it. Its glass keeps the last picture for that time, or it would see itself
pub fn show(for_ms: u64) { let h = OUT.load(Relaxed); if h == 0 { return; } let was = SHOW.swap(ms() + for_ms, Relaxed); if was > ms() { return; } unsafe { let _ = SetWindowDisplayAffinity(HWND(h as _), WDA_NONE); let _ = windows::Win32::Graphics::Dwm::DwmFlush(); } }
/// is this program one that takes pictures of the screen?
pub fn takes_pictures(exe: &str) -> bool { let e = exe.to_lowercase(); ["wacosscreenshot", "screenclipping", "snippingtool", "sharex", "greenshot", "lightshot", "flameshot"].iter().any(|k| e.contains(k)) }
/// the parts of a picture `w` x `h` around the hole `q` (left, top, right, bottom): what is new everywhere but under the mouse
fn around(w: u32, h: u32, q: Option<[i32; 4]>) -> Vec<[u32; 4]> {
    let Some([l, t, r, b]) = q else { return vec![[0, 0, w, h]] }; let c = |v: i32, m: u32| v.clamp(0, m as i32) as u32; let (l, t, r, b) = (c(l, w), c(t, h), c(r, w), c(b, h)); if l >= r || t >= b { return vec![[0, 0, w, h]]; }
    [[0, 0, w, t], [0, b, w, h], [0, t, l, b], [r, t, w, b]].into_iter().filter(|p| p[0] < p[2] && p[1] < p[3]).collect()
}
pub struct Behind { mouse: Option<(i32, i32)>, held: bool, dup: IDXGIOutputDuplication, ic: ID3D11DeviceContext, tex: ID3D11Texture2D, pub bmp: Bmp, hwnd: HWND, at: D3D11_BOX, born: std::time::Instant, /// the first picture is there
    pub ready: bool, pub rect: RECT }
impl Behind {
    /// `rect`: the window of the island on the screen
    pub fn new(g: &Gfx, hwnd: HWND, rect: RECT) -> Result<Behind> { unsafe {
        let a = g.d3d.cast::<IDXGIDevice>()?.GetAdapter()?; let mut n = 0;
        let (o, d) = loop { let o = a.EnumOutputs(n)?; let d = o.GetDesc()?.DesktopCoordinates; if rect.left >= d.left && rect.right <= d.right && rect.top >= d.top && rect.bottom <= d.bottom { break (o, d); } n += 1; };
        if a.EnumOutputs(n)?.GetDesc()?.Rotation.0 > 1 { return Err(Error::new(E_FAIL, "a turned screen")); }
        let (w, h) = ((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32); let mut t = None;
        g.d3d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: 0 }, None, Some(&mut t))?;
        let tex = t.ok_or(Error::from(E_FAIL))?; let bmp = g.wrap(&g.ctx()?, &tex.cast()?)?; let dup = o.cast::<IDXGIOutput1>()?.DuplicateOutput(&g.d3d)?; SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)?; OUT.store(hwnd.0 as isize, Relaxed); SHOW.store(0, Relaxed);
        let (x, y) = ((rect.left - d.left) as u32, (rect.top - d.top) as u32); Ok(Behind { mouse: None, held: false, dup, ic: g.d3d.GetImmediateContext()?, tex, bmp, hwnd, at: D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }, born: std::time::Instant::now(), ready: false, rect })
    } }
    /// takes the newest picture of the screen, if there is one
    pub fn look(&mut self) -> Result<bool> { unsafe {
        if SHOW.load(Relaxed) > ms() { self.held = true; return Ok(false); } if self.held { self.held = false; SetWindowDisplayAffinity(self.hwnd, WDA_EXCLUDEFROMCAPTURE)?; self.born = std::time::Instant::now(); }
        // Windows needs a moment to leave the island out
        if self.born.elapsed().as_millis() < 50 { return Ok(false); } let mut i = DXGI_OUTDUPL_FRAME_INFO::default(); let mut r = None;
        match self.dup.AcquireNextFrame(0, &mut i, &mut r) { Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false), e => e? }
        // only the mouse moved
        let new = !self.ready || i.LastPresentTime != 0; let done = (|| -> Result<()> { if new { if let Some(r) = &r { 
            // the pointer can be painted into the picture: the place where it is and was a moment ago keeps what was there before
            let mut p = POINT::default(); let now = GetCursorPos(&mut p).is_ok().then_some((p.x - self.rect.left, p.y - self.rect.top)); let s = pointer(); let hole = now.map(|n| { let o = self.mouse.unwrap_or(n); [n.0.min(o.0) - s, n.1.min(o.1) - s, n.0.max(o.0) + s, n.1.max(o.1) + s] }); self.mouse = now;
            let src = r.cast::<ID3D11Texture2D>()?; let (w, h) = (self.at.right - self.at.left, self.at.bottom - self.at.top); let part = |q: [u32; 4], dx: i32| self.ic.CopySubresourceRegion(&self.tex, 0, (q[0] as i32 + dx) as u32, q[1], 0, &src, 0, Some(&D3D11_BOX { left: self.at.left + q[0], top: self.at.top + q[1], front: 0, right: self.at.left + q[2], bottom: self.at.top + q[3], back: 1 }));
            // nothing was there before: what is beside it
            if let (false, Some(q)) = (self.ready, hole) { let (x0, y0, x1, y1) = (q[0].max(0), q[1].max(0), q[2].min(w as i32), q[3].min(h as i32)); let n = x1 - x0; if n > 0 && y1 > y0 { let from = if x1 + n <= w as i32 { x1 } else { x0 - n }; if from >= 0 { part([from as u32, y0 as u32, (from + n) as u32, y1 as u32], x0 - from); } } }
            for q in around(w, h, hole) { part(q, 0); } self.ready = true; } } Ok(()) })();
        self.dup.ReleaseFrame()?; done?; Ok(new)
    } }
}
/// how far the pointer reaches from its tip, with some room; a large one is set in Windows
fn pointer() -> i32 { static S: std::sync::OnceLock<i32> = std::sync::OnceLock::new(); *S.get_or_init(|| unsafe { use windows::Win32::System::Registry::*; let (mut v, mut z) = (32u32, 4u32); let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Cursors"), w!("CursorBaseSize"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut z)); (v as i32).max(GetSystemMetrics(SM_CXCURSOR)).clamp(32, 256) * 5 / 4 }) }
impl Drop for Behind { fn drop(&mut self) { OUT.store(0, Relaxed); unsafe { let _ = SetWindowDisplayAffinity(self.hwnd, WDA_NONE); } } }
#[cfg(test)] mod tests {
    #[test] fn the_place_under_the_mouse_stays() { assert_eq!(super::around(100, 50, None), [[0, 0, 100, 50]]); assert_eq!(super::around(100, 50, Some([200, 0, 240, 40])), [[0, 0, 100, 50]]); let v = super::around(100, 50, Some([-5, 10, 20, 30])); assert_eq!(v.iter().map(|q| (q[2] - q[0]) * (q[3] - q[1])).sum::<u32>(), 5000 - 400); assert!(super::takes_pictures("SnippingTool.exe") && !super::takes_pictures("chrome.exe")); }
    use super::*; use windows::Win32::Graphics::Gdi::*;
    /// shows a pattern with a green window over it for a moment: the picture must have the pattern and nothing green
    #[test] #[ignore] fn sees_the_desktop_but_not_itself() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let g = Gfx::new().unwrap(); extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } } RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wp), lpszClassName: w!("BehindTest"), ..Default::default() }); let (w, h) = (700, 340);
        let mk = || { let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BehindTest"), None, WS_POPUP, 300, 300, w, h, None, None, None, None).unwrap(); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); h };
        let back = mk(); let sb = Surface::new(&g, back, w as u32, h as u32).unwrap(); sb.frame(&g, |p| { for y in 0..12 { for x in 0..7 { p.rr(r(x as f32 * 100.0, y as f32 * 30.0, 100.0, 30.0), 0.0, if (x + y) % 2 == 0 { C::rgb(0x1020E0) } else { WHITE }); p.text("Desktop", r(x as f32 * 100.0 + 6.0, y as f32 * 30.0, 100.0, 30.0), Fam::Text, 18.0, 600, Al::L, C::rgb(0xE00010)); } } }).unwrap();
        let top = mk(); let st = Surface::new(&g, top, w as u32, h as u32).unwrap(); st.frame(&g, |p| p.rr(r(0.0, 0.0, 700.0, 340.0), 0.0, C::rgb(0x00FF00))).unwrap(); let pump = |ms: u64| { let t = std::time::Instant::now(); let mut m = MSG::default(); while t.elapsed().as_millis() < ms as u128 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(5)); } }; pump(150);
        let mut b = Behind::new(&g, top, RECT { left: 300, top: 300, right: 300 + w, bottom: 300 + h }).unwrap(); let mut n = 0; for _ in 0..40 { pump(15); if b.look().unwrap() { n += 1; } } super::show(300); pump(60); let mut a = 0u32; GetWindowDisplayAffinity(top, &mut a).unwrap(); assert_eq!(a, 0, "in the screenshot"); assert!(!b.look().unwrap()); pump(320); b.look().unwrap(); GetWindowDisplayAffinity(top, &mut a).unwrap(); assert_eq!(a, WDA_EXCLUDEFROMCAPTURE.0); for _ in 0..10 { pump(15); b.look().unwrap(); } let c = g.ctx().unwrap(); let t = g.target(&c, w as u32, h as u32).unwrap(); c.SetTarget(&t); c.BeginDraw(); Pen::new(&g, &c).image(&b.bmp, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); c.EndDraw(None, None).unwrap(); let (_, _, px) = g.pixels(&c, &t).unwrap(); let green = px.chunks(4).filter(|q| q[1] > 200 && q[0] < 90 && q[2] < 90).count(); println!("pictures {n}, green {green}");
        // the real island over that picture
        if let Some(dir) = std::env::var_os("FAKELOCK_BLUR") { let see = std::env::var_os("FAKELOCK_WALL").and_then(|f| g.load(&c, std::path::Path::new(&f), Some((w as u32, h as u32))).ok()).unwrap_or(b.bmp.clone()); let mut m = crate::shots::demo(&g, None); m.call = None; m.agents.clear(); m.cal_on = false; m.clear = std::env::var("FAKELOCK_CLEAR").ok().and_then(|x| x.parse().ok()).unwrap_or(0.95); m.x.icons = crate::tools::icons(&g, &g.ctx().unwrap(), 33.0); m.timer = Some((1595.0, 1500.0)); m.now = 100.0; m.behind = Some(see.clone()); for (v, n) in [(crate::views::View::Player, "bend-player.png"), (crate::views::View::Grid, "bend-grid.png"), (crate::views::View::TimerSet, "bend-set.png"), (crate::views::View::TimerX, "bend-timer.png")] { let mut i = crate::island::Island::new(); i.go(v, &m); for _ in 0..500 { i.step(1.0 / 144.0, &m); } crate::shots::canvas(&g, w as u32, h as u32, &std::path::Path::new(&dir).join(n), (0.0, 0.0, 0.0), |p| { p.image(&see, r(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); i.draw(p, &m, w as f32 / 2.0, 4.0, 33.0); }); } }
        drop(b); let _ = DestroyWindow(top); let _ = DestroyWindow(back); let _ = UpdateWindow(top); assert!(n > 0 && green == 0);
    } }
}
