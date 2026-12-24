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
