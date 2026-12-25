#![cfg_attr(not(test), windows_subsystem = "windows")]
mod agents; mod anim; mod app; mod auth; mod balls; mod bars; mod behind; mod blur; mod buds; mod clip; mod connect; mod covers; mod discord; mod events; mod gfx; mod glance; mod digits; mod drop; mod ears;
mod glass; mod island; mod lang; mod lenovo; mod live; mod lock; mod lyrics; mod material; mod media; mod model; mod mouse; mod needs; mod notes; mod online; mod queue; mod remove; mod shots; mod sound; mod spring; mod stack; mod sys; mod tools; mod util; mod video; mod views; mod work;
#[cfg(test)] mod promo;
use std::path::PathBuf;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let arg = |k: &str| a.iter().position(|x| x == k); let next = |k: &str| arg(k).and_then(|i| a.get(i + 1)).cloned();
    if let Some(n) = next("--hook") { return agents::hook(&n, arg("--hook").and_then(|i| a.get(i + 2)).cloned()); }
    if let Some(s) = next("--approve") { return agents::approve(s == "on"); }
    if arg("--keys").is_some() { return lenovo::probe(); }
    if arg("--statusline").is_some() { return agents::status_line(); }
    if a.get(1).map_or(false, |s| s.ends_with("shots")) {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } let g = gfx::Gfx::new().expect("graphics"); let p = |i: usize| a.get(i).map(PathBuf::from);
        if a[1] == "--shots" { shots::run(&g, &p(2).unwrap(), p(3).as_deref()) } else { shots::lock(&g, &p(2).unwrap(), &p(3).unwrap(), p(4).as_deref(), arg("glass").is_some()) } return;
    }
    if arg("--restarted").is_some() { std::thread::sleep(std::time::Duration::from_secs(2)); }   // the stopped copy still holds the name
    // one copy only; the old PowerShell app uses the same name, so the two never run together
    let _m = unsafe { let m = windows::Win32::System::Threading::CreateMutexW(None, true, windows::core::w!("Local\\FakeLockScreen")); if windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS && arg("--bench").is_none() { util::log("another FakeLock is running"); return; } m };
    std::panic::set_hook(Box::new(|i| { util::log(&format!("error: {i}")); if std::thread::current().name() == Some("main") && !glass::GUARD.load(std::sync::atomic::Ordering::Relaxed) { app::come_back(); app::die(); } }));
    if let Err(e) = app::run(app::Opts { logon: arg("--logon").is_some(), demo: next("--lock-demo").and_then(|s| s.parse().ok()), bench: next("--bench") }) { util::log(&format!("stopped: {e}")); }
}
