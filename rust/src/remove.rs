//! The Uninstall page. A registered app is taken off by its own uninstaller. A plain folder or file goes to the Recycle Bin, never further:
//! what does not fit into the bin stays where it is. What still runs from it is shown first, and you end it here.
use crate::{events::*, gfx::*, lang::{self, tr}, util::*, views::*};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Registry::*, RestartManager::*, Services::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

/// a program from "Installed apps": where it lives, how it is removed, and its key in the registry
#[derive(Clone, Default, Debug, PartialEq)]
pub struct App { pub name: String, pub dir: Option<PathBuf>, pub icon: Option<PathBuf>, pub cmd: String, pub key: (bool, u32, String), /// its uninstaller is missing or cannot be started
    pub dead: bool, /// another folder, from the same app in a second list
    pub also: Vec<PathBuf> }
/// `born` tells a program from a later one with the same number
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Run { pub pid: u32, pub born: u64, pub name: String }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Item { pub path: PathBuf, pub name: String, pub bytes: u64, pub app: Option<App>, pub run: Vec<Run>, /// where the app lives, and the folders of other apps inside of that
    pub homes: Vec<PathBuf>, pub skip: Vec<PathBuf>, /// what else it is than a plain folder: where apps keep settings and saves, for example
    pub data: Option<&'static str>, /// you dropped a folder inside the app, but all of the app goes
    pub part: bool, /// other apps live in the folder of the app too
    pub shared: bool, /// it belongs to this app, which Windows lists, but whose uninstaller does not work
    pub left: Option<String> }
#[derive(Clone, Default, Debug, PartialEq)]
pub enum Step { #[default] Start, Looking, /// found; programs of it may still run
    Ready, Ending, /// it was asked to close and did not
    Stuck, Moving, /// its own uninstaller is open
    Open, /// where it is in the Recycle Bin
    Moved(PathBuf), Back, Gone, /// why not
    No(&'static str), /// it could not be put back: it is still in the bin
    NoBack(&'static str) }
#[derive(Default)]
pub struct Remove { pub step: Step, pub item: Item, /// answers with another number belong to something you left
    pub n: u32 }
impl Remove { pub fn busy(&self) -> bool { matches!(self.step, Step::Looking | Step::Ending | Step::Moving | Step::Open) } }

const PROTECTED: &str = "Windows or your own files need this folder"; const USED: &str = "Something still uses it"; const NO_BIN: &str = "It does not fit into the Recycle Bin, so it stays"; const FULL: &str = "The Recycle Bin is too full for it. Empty it first"; const UNSURE: &str = "Windows did not say how full the Recycle Bin is, so it stays"; const BLIND: &str = "Some folders in it cannot be read, so its size is not known. It stays"; const LISTED: &str = "Its uninstaller closed, but Windows still lists the app. It may still be at work"; const LIMIT: &str = "Windows does not say how much the Recycle Bin of this drive takes, and this is a lot. It stays"; const LOST: &str = "It is gone, but Windows did not say where to. Look in the Recycle Bin";

// ---- what may go ----
/// one spelling for a path: no links, no "\\?\", small letters
fn norm(p: &Path) -> Option<PathBuf> { let s = std::fs::canonicalize(p).ok()?.to_string_lossy().to_lowercase(); let s = s.strip_prefix(r"\\?\").unwrap_or(&s); (!s.starts_with("unc\\") && !s.starts_with('\\')).then(|| s.into()) }
fn known(id: &GUID) -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, HANDLE::default()).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.map(PathBuf::from) } }
/// folders that stay with everything above them, folders that stay with everything inside them, folders with the data of apps,
/// and the folder of all users with the parts of it that are yours
#[derive(Default)]
struct Guard { keep: Vec<PathBuf>, whole: Vec<PathBuf>, data: Vec<PathBuf>, users: Option<(PathBuf, Vec<PathBuf>)> }
impl Guard {
    fn new() -> Guard {
        let mut keep: Vec<PathBuf> = [FOLDERID_Profile, FOLDERID_UserProfiles, FOLDERID_Public, FOLDERID_Desktop, FOLDERID_PublicDesktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos, FOLDERID_SavedGames, FOLDERID_SkyDrive, FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, FOLDERID_RoamingAppData, FOLDERID_ProgramData,
            FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_ProgramFilesCommon, FOLDERID_ProgramFilesCommonX86, FOLDERID_UserProgramFiles, FOLDERID_StartMenu, FOLDERID_CommonStartMenu, FOLDERID_Programs, FOLDERID_CommonPrograms].iter().filter_map(known).collect();
        let under = |id: &GUID, s: &str| known(id).map(|p| p.join(s)); let mut whole: Vec<PathBuf> = [known(&FOLDERID_Windows), under(&FOLDERID_ProgramFiles, "WindowsApps"), under(&FOLDERID_ProgramData, "Microsoft"), under(&FOLDERID_LocalAppData, "Microsoft"), under(&FOLDERID_RoamingAppData, "Microsoft"), under(&FOLDERID_LocalAppData, "Packages"), Some(data_dir()), std::env::current_exe().ok().and_then(|p| Some(p.parent()?.into()))].into_iter().flatten().collect();
        if let Some(p) = std::env::var_os("USERPROFILE") { keep.push(PathBuf::from(p)); } let real = |p: PathBuf| norm(&p).unwrap_or_else(|| p.to_string_lossy().to_lowercase().into()); let all = |v: Vec<PathBuf>| v.into_iter().map(real).collect::<Vec<_>>(); let of = |v: &[GUID]| all(v.iter().filter_map(known).collect());
        let mut data = of(&[FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, FOLDERID_RoamingAppData, FOLDERID_ProgramData, FOLDERID_SavedGames]); data.extend(under(&FOLDERID_Documents, "My Games").map(real));
        Guard { keep: all(keep), whole: all(whole), data, users: known(&FOLDERID_UserProfiles).map(|p| (real(p), of(&[FOLDERID_Profile, FOLDERID_Public]))) }
    }
    /// `p` as `norm` gives it
    fn stays(&self, p: &Path) -> bool {
        let system = p.components().nth(2).map_or(true, |c| ["$recycle.bin", "system volume information", "recovery", "boot", "$windows.~bt", "windows"].contains(&c.as_os_str().to_string_lossy().as_ref()));
        // another Windows on another drive: these stay, what is in them may go
        let system = system || p.components().count() == 3 && ["program files", "program files (x86)", "programdata", "users"].iter().any(|n| p.ends_with(n));
        let other = self.users.as_ref().map_or(false, |(all, mine)| p.starts_with(all) && !mine.iter().any(|m| p.starts_with(m)));
        system || other || self.keep.iter().any(|k| k.starts_with(p)) || self.whole.iter().any(|k| p.starts_with(k) || k.starts_with(p))
    }
    /// settings and saves of an app, not a program. Programs that need no administrator live in AppData\Local\Programs.
    /// On another drive these can be the files of a second Windows, and nobody knows whose
    fn data(&self, p: &Path) -> Option<&'static str> {
        let mine = self.users.as_ref().map_or(&[][..], |u| &u.1); let dot = mine.first().and_then(|m| p.strip_prefix(m).ok()?.components().next()).map_or(false, |c| c.as_os_str().to_string_lossy().starts_with('.'));
        if dot || self.data.iter().any(|d| p.starts_with(d) && !p.starts_with(d.join("programs"))) { return Some("App data with settings and saves"); }
        let top = p.components().nth(2).map(|c| c.as_os_str().to_string_lossy().to_string()); (matches!(top.as_deref(), Some("users" | "programdata")) && !mine.iter().any(|m| p.starts_with(m))).then_some("Files of a Windows user or of apps")
    }
}

/// how many bytes the Recycle Bin of this drive takes at most, and how many are in it, if Windows says so: to make room Windows would delete the oldest things in it for good. None = the drive has none, or it is turned off: there Windows deletes for good.
/// Windows does not tell in time: for a file of 15 TB `PreDeleteItem` still says it can go to the bin
fn bin_room(p: &Path) -> Option<(u64, Option<u64>, bool)> { unsafe {
    use windows::Win32::Storage::FileSystem::*; let (mut root, mut vol) = ([0u16; 261], [0u16; 64]); GetVolumePathNameW(&HSTRING::from(p), &mut root).ok()?; let root = PCWSTR(root.as_ptr()); if GetDriveTypeW(root) != 3 { return None; } GetVolumeNameForVolumeMountPointW(root, &mut vol).ok()?;
    let id = String::from_utf16_lossy(&vol[..vol.iter().position(|c| *c == 0)?]); let id = id.trim_start_matches(r"\\?\Volume").trim_end_matches('\\'); let key = HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{id}"));
    let get = |n: PCWSTR| { let (mut v, mut z) = (0u32, 4u32); RegGetValueW(HKEY_CURRENT_USER, &key, n, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut z)).is_ok().then_some(v) }; if get(w!("NukeOnDelete")) == Some(1) { return None; }
    // a bin that was never used has no number yet; Windows then takes at least 5 % of the drive
    let set = get(w!("MaxCapacity")).map(|m| (m as u64) << 20); let sure = set.is_some(); let most = set.or_else(|| { let mut all = 0; GetDiskFreeSpaceExW(root, None, Some(&mut all), None).ok()?; Some(all / 20) })?;
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; // on a drive where nothing was ever deleted there is no bin yet, and nothing in it
    let used = SHQueryRecycleBinW(root, &mut q).ok().map(|_| q.i64Size.max(0) as u64).or_else(|| matches!(std::fs::metadata(Path::new(&root.to_string().ok()?).join("$Recycle.Bin")), Err(e) if e.kind() == std::io::ErrorKind::NotFound).then_some(0)); Some((most, used, sure))
} }
/// the last one in `room`: the limit is known, not guessed
fn fits(bytes: u64, room: Option<(u64, Option<u64>, bool)>) -> std::result::Result<(), &'static str> { match room { Some((most, _, false)) if bytes > most => Err(LIMIT), Some((most, used, _)) if bytes <= most => match used { None => Err(UNSURE), Some(u) if bytes <= most.saturating_sub(u) => Ok(()), _ => Err(FULL) }, _ => Err(NO_BIN) } }

// ---- which app it is ----
unsafe fn text(k: HKEY, sub: &HSTRING, name: PCWSTR) -> Option<String> { let mut b = vec![0u16; 2048]; let n = loop { let mut n = b.len() as u32 * 2; match RegGetValueW(k, sub, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) { ERROR_SUCCESS => break n, ERROR_MORE_DATA if b.len() < 1 << 20 => b.resize(b.len() * 4, 0), _ => return None } }; let s = String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]); let s = s.trim_matches(['\0', ' ']); (!s.is_empty()).then(|| s.to_string()) }
const LIST: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall");
unsafe fn list(user: bool, view: u32) -> Option<HKEY> { let mut k = HKEY::default(); RegOpenKeyExW(if user { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }, LIST, 0, KEY_READ | REG_SAM_FLAGS(view), &mut k).is_ok().then_some(k) }
fn apps() -> Vec<App> { unsafe {
    let mut out = vec![];
    for (user, view) in [(false, KEY_WOW64_64KEY.0), (false, KEY_WOW64_32KEY.0), (true, 0)] {
        let Some(k) = list(user, view) else { continue };
        for i in 0.. {
            let mut n = [0u16; 512]; let mut l = 512; if RegEnumKeyExW(k, i, PWSTR(n.as_mut_ptr()), &mut l, None, PWSTR::null(), None, None).is_err() { break; } let id = String::from_utf16_lossy(&n[..l as usize]); let sub = HSTRING::from(&id);
            let (mut hide, mut z) = (0u32, 4u32); let _ = RegGetValueW(k, &sub, w!("SystemComponent"), RRF_RT_REG_DWORD, None, Some(&mut hide as *mut u32 as _), Some(&mut z)); if hide == 1 || text(k, &sub, w!("ParentKeyName")).is_some() { continue; }
            let Some(name) = text(k, &sub, w!("DisplayName")) else { continue }; let path = |s: String| Some(s.trim_matches('"').trim_end_matches('\\').to_string()).filter(|s| s.len() > 3).map(PathBuf::from);
            let icon = text(k, &sub, w!("DisplayIcon")).and_then(|s| path(s.rsplit_once(',').filter(|(_, n)| n.trim().trim_start_matches('-').bytes().all(|b| b.is_ascii_digit())).map_or(s.clone(), |(a, _)| a.to_string()))); let dir = text(k, &sub, w!("InstallLocation")).and_then(path); let v = [w!("UninstallString"), w!("QuietUninstallString")].map(|n| beside(text(k, &sub, n).unwrap_or_default(), dir.as_deref())); let cmd = v.iter().find(|c| works(c)).unwrap_or(&v[0]).clone(); /* some have only the quiet one */ once(&mut out, App { name, dead: !works(&cmd), cmd, dir, icon, key: (user, view, id), also: vec![] });
        } let _ = RegCloseKey(k);
    } out
} }
fn there(a: &App) -> bool { unsafe { let Some(k) = list(a.key.0, a.key.1) else { return false }; let on = text(k, &HSTRING::from(&a.key.2), w!("DisplayName")).is_some(); let _ = RegCloseKey(k); on } }
/// the folders an app lives in, by what it says itself. `ok`: a folder that can belong to one app
fn homes(a: &App, ok: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let own = command(&a.cmd).map(|c| PathBuf::from(c.0)).filter(|p| p.file_name().map_or(false, |n| n.to_string_lossy().to_lowercase().contains("unins")));
    a.also.iter().cloned().map(Some).chain([a.dir.clone(), a.icon.as_ref().and_then(|p| Some(p.parent()?.to_path_buf())), own.and_then(|p| Some(p.parent()?.to_path_buf()))]).flatten().filter_map(|p| norm(&p)).filter(|p| ok(p)).collect()
}
/// where to look for the files and programs of an app, and what to leave out there because it belongs to another one. Some apps name a folder
/// such as D:\Apps, where other apps live and no program lies directly: that one is not theirs alone and is not looked at
fn places(a: &App, all: &[App], ok: &dyn Fn(&Path) -> bool) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mine = homes(a, ok); let mut skip: Vec<PathBuf> = all.iter().filter(|o| o.key != a.key).flat_map(|o| homes(o, ok)).filter(|o| !mine.contains(o) && mine.iter().any(|h| o.starts_with(h))).collect();
    let bare = |h: &Path| !std::fs::read_dir(h).into_iter().flatten().flatten().any(|e| e.path().extension().map_or(false, |x| x.eq_ignore_ascii_case("exe") || x.eq_ignore_ascii_case("dll")));
    let v: Vec<PathBuf> = mine.into_iter().filter(|h| !(skip.iter().any(|o| o.starts_with(h)) && bare(h))).collect(); let mut top: Vec<PathBuf> = vec![]; for h in &v { if !top.contains(h) && !v.iter().any(|o| o != h && h.starts_with(o)) { top.push(h.clone()); } }
    skip.retain(|o| top.iter().any(|h| o.starts_with(h))); (top, skip)
}
/// the app a file or folder belongs to: the one whose folder lies nearest around it, or, for a shortcut only, the one with its name: a folder "Git" of yours is not Git. More than one = no guess
fn owner<'a>(list: &'a [App], p: Option<&Path>, name: &str, link: bool, ok: &dyn Fn(&Path) -> bool) -> Option<&'a App> {
    let near: Vec<(usize, &App)> = p.map_or(vec![], |p| list.iter().filter_map(|a| homes(a, ok).iter().filter(|h| p.starts_with(h)).map(|h| h.components().count()).max().map(|n| (n, a))).collect()); let most = near.iter().map(|n| n.0).max().unwrap_or(0);
    let v: Vec<&App> = near.iter().filter(|n| n.0 == most).map(|n| n.1).collect(); let same = |a: &&&App| a.name.eq_ignore_ascii_case(name); match v[..] { [a] => Some(a), [] if !link => None, [] => { let all: Vec<&App> = list.iter().collect(); let m: Vec<_> = all.iter().filter(same).collect(); (m.len() == 1).then(|| *m[0]) } _ => { let m: Vec<_> = v.iter().filter(same).collect(); (m.len() == 1).then(|| *m[0]) } }
}
/// a bare name such as unins000.exe that is no program of Windows stands for the one in the folder of the app
fn beside(cmd: String, dir: Option<&Path>) -> String { if let (false, Some(d), Some((f, a))) = (works(&cmd), dir, command(&cmd)) { let p = d.join(&f); if !f.contains(['\\', '/', ':']) && p.is_file() { return format!("\"{}\" {a}", p.display()); } } cmd }
/// its uninstaller is there. Some folders were deleted by hand and only their entry is left
fn works(cmd: &str) -> bool { command(cmd).map_or(false, |c| program(&c.0).is_some()) }
/// an address such as steam://uninstall/1
fn address(s: &str) -> Option<&str> { s.split_once("://").map(|(k, _)| k).filter(|k| k.len() > 1 && k.starts_with(|c: char| c.is_ascii_alphabetic()) && k.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) }
/// the file that runs, or an address that a program on this PC takes. A bare name, such as MsiExec.exe or winget, counts only in the folders of Windows for programs: Windows itself would look in the current folder too
fn program(f: &str) -> Option<PathBuf> {
    if let Some(k) = address(f) { return unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(k), w!("URL Protocol"), RRF_RT_ANY, None, None, None) }.is_ok().then(|| f.into()); }
    // the entries in WindowsApps are links that `exists` cannot follow
    let there = |p: &PathBuf| std::fs::symlink_metadata(p).is_ok(); let p = PathBuf::from(f); if p.is_absolute() { return Some(p).filter(there); } if f.contains(['\\', '/', ':']) { return None; } let name = if f.to_ascii_lowercase().ends_with(".exe") { f.to_string() } else { format!("{f}.exe") }; let sys = known(&FOLDERID_System)?;
    [Some(sys.clone()), known(&FOLDERID_Windows), Some(sys.join(r"WindowsPowerShell\v1.0")), known(&FOLDERID_LocalAppData).map(|p| p.join(r"Microsoft\WindowsApps"))].into_iter().flatten().map(|d| d.join(&name)).find(there)
}
/// %NAME% becomes what it stands for. The registry does it only for one of its two kinds of text
fn expand(s: &str) -> String { use windows::Win32::System::Environment::ExpandEnvironmentStringsW; if !s.contains('%') { return s.into(); } let mut b = vec![0u16; 32768]; let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) } as usize; if n == 0 || n > b.len() { s.into() } else { String::from_utf16_lossy(&b[..n - 1]) } }
/// the same app can stand in two lists of the registry. Two of them would look like a guess to `owner`; the first one also gets what only the other one says
fn once(out: &mut Vec<App>, a: App) {
    // spaces, letters and short names such as PROGRA~1 do not make it another one
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase(); let key = |a: &App| command(&a.cmd).map(|(f, x)| (program(&f).and_then(|p| norm(&p)).unwrap_or_else(|| words(&f).into()), words(&x)));
    match out.iter_mut().find(|o| words(&o.name) == words(&a.name) && key(o) == key(&a)) { Some(o) => { match (&o.dir, a.dir) { (Some(d), Some(b)) => if *d != b { o.also.push(b) }, (None, b) => o.dir = b, _ => {} } o.icon = o.icon.take().or(a.icon); } None => out.push(a) } }
/// the program and its arguments out of an uninstall command, also where the quotes are missing. MsiExec /I would ask what to change, /X removes
fn command(s: &str) -> Option<(String, String)> {
    let s = expand(s); let s = s.trim(); let (f, a) = if let Some(r) = s.strip_prefix('"') { r.split_once('"')? } else if address(s).is_some() { (s, "") } else { let l = s.to_ascii_lowercase(); let mut ends: Vec<usize> = [".exe", ".bat", ".cmd"].iter().flat_map(|e| l.match_indices(e)).map(|(i, _)| i + 4).filter(|i| s[*i..].is_empty() || s[*i..].starts_with(' ')).collect(); ends.sort(); let i = ends.iter().find(|i| Path::new(&s[..**i]).is_file()).or(ends.first()).copied().or(s.find(' '))?; s.split_at(i) };
    let a = a.trim(); let msi = f.to_ascii_lowercase().ends_with("msiexec.exe"); Some((f.to_string(), if msi && a.get(..2).map_or(false, |x| x.eq_ignore_ascii_case("/i")) { format!("/X{}", &a[2..]) } else { a.to_string() }))
}
/// where a shortcut points to
fn target(p: &Path) -> Option<PathBuf> { unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p), STGM_READ).ok()?; let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?; let n = b.iter().position(|c| *c == 0)?; (n > 0).then(|| String::from_utf16_lossy(&b[..n]).into()) } }

// ---- what runs ----
unsafe fn born(h: HANDLE) -> u64 { let mut t = [FILETIME::default(); 4]; let [a, b, c, d] = &mut t; if GetProcessTimes(h, a, b, c, d).is_err() { return 0; } (a.dwHighDateTime as u64) << 32 | a.dwLowDateTime as u64 }
unsafe fn image(h: HANDLE) -> Option<PathBuf> { let mut b = [0u16; 1024]; let mut n = 1024; QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).ok()?; Some(String::from_utf16_lossy(&b[..n as usize]).into()) }
/// shortcut: only so many files are asked who holds them, for Windows gets slow with more. One beyond that is not named before, the delete then stops with "Something still uses it"; raise it if that happens often
const FILES: usize = 800;
/// the size of files and folders, without those in `skip`, up to `FILES` of the files, and whether all of it could be read. Links are not followed
fn walk(p: &[PathBuf], skip: &[PathBuf]) -> (u64, Vec<PathBuf>, bool) {
    let (mut bytes, mut files, mut todo, mut whole) = (0, vec![], p.to_vec(), true); let gone = |e: std::io::Error| e.kind() == std::io::ErrorKind::NotFound; let out = |p: &Path| !skip.is_empty() && skip.iter().any(|s| s.as_os_str().eq_ignore_ascii_case(p));
    while let Some(p) = todo.pop() { let m = match std::fs::symlink_metadata(&p) { Ok(m) => m, Err(e) => { whole &= gone(e); continue; } }; if m.is_symlink() { continue; } if m.is_dir() { if out(&p) { continue; } match std::fs::read_dir(&p) { Ok(d) => for e in d { match e { Ok(e) => todo.push(e.path()), Err(e) => whole &= gone(e) } }, Err(e) => whole &= gone(e) } } else { bytes += m.len(); if files.len() < FILES { files.push(p); } } } (bytes, files, whole)
}
/// the processes of all services. Those that Windows starts for each user run in your session
fn services() -> Vec<u32> { unsafe {
    let mut out = vec![]; let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out }; let mut b = vec![0u64; 32 << 10]; let mut at = 0;
    loop { let (mut need, mut n) = (0, 0); let r = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, ENUM_SERVICE_TYPE(0x3FF), SERVICE_ACTIVE, Some(std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8)), &mut need, &mut n, Some(&mut at), None);
        out.extend(std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize).iter().map(|s| s.ServiceStatusProcess.dwProcessId)); if r.map_or_else(|e| e.code() != ERROR_MORE_DATA.to_hresult(), |_| true) || n == 0 { break; } }
    let _ = CloseServiceHandle(m); out
} }
/// the programs that run from the folders `p`, but not from those in `skip`, or hold one of the files. Services, Explorer and parts of Windows are left out: nobody may end those here
fn running(p: &[PathBuf], skip: &[PathBuf], files: &[PathBuf]) -> Vec<Run> { unsafe {
    // services run in a session of their own, or do not say which. Windows starts them again when they are ended
    let me = GetCurrentProcessId(); let session = |pid: u32| { let mut s = 0; windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(pid, &mut s).ok().map(|_| s) }; let mine = session(me); let serve = services(); let mut out: Vec<Run> = vec![]; let mut add = |pid: u32, when: u64, any: bool| { if pid == me || pid < 8 || session(pid) != mine || serve.contains(&pid) || out.iter().any(|r| r.pid == pid) { return; } let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return }; let b = born(h); if let Some(f) = image(h) { if b != 0 && (when == 0 || when == b) && (any || norm(&f).map_or(false, |f| p.iter().any(|h| f.starts_with(h)) && !skip.iter().any(|h| f.starts_with(h)))) { out.push(Run { pid, born: b, name: crate::needs::program(&f.to_string_lossy()) }); } } let _ = CloseHandle(h); };
    for (pid, ..) in crate::sys::processes() { add(pid, 0, false); }
    let (mut s, mut key) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]); if RmStartSession(&mut s, 0, PWSTR(key.as_mut_ptr())).is_ok() {
        let w: Vec<HSTRING> = files.iter().map(|f| HSTRING::from(f.as_path())).collect(); let w: Vec<PCWSTR> = w.iter().map(|f| PCWSTR(f.as_ptr())).collect(); let (mut need, mut n, mut why, mut v) = (0, 64, 0, vec![RM_PROCESS_INFO::default(); 64]);
        // more of them than there is room for: ask again
        let mut all = |need: &mut u32, n: &mut u32, v: &mut Vec<RM_PROCESS_INFO>| { for _ in 0..4 { *n = v.len() as u32; let r = RmGetList(s, need, n, Some(v.as_mut_ptr()), &mut why); if r != ERROR_MORE_DATA { return r.is_ok(); } v.resize(*need as usize + 16, Default::default()); } false };
        if !w.is_empty() && RmRegisterResources(s, Some(&w), None, None).is_ok() && all(&mut need, &mut n, &mut v) { for i in &v[..n as usize] { if matches!(i.ApplicationType, RmMainWindow | RmOtherWindow | RmConsole) { let t = i.Process.ProcessStartTime; add(i.Process.dwProcessId, (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64, true); } } } let _ = RmEndSession(s);
    } out
} }
unsafe fn windows_of(v: &[Run]) -> Vec<(HWND, u32)> {
    struct Find<'a>(&'a [Run], Vec<(HWND, u32)>); unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { let f = &mut *(l.0 as *mut Find); let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); if IsWindowVisible(h).as_bool() && f.0.iter().any(|r| r.pid == p) { f.1.push((h, p)); } TRUE }
    let mut f = Find(v, vec![]); let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize)); f.1
}
/// is it still the same program?
unsafe fn alive(r: &Run) -> bool { let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, r.pid) else { return false }; let on = born(h) == r.born && WaitForSingleObject(h, 0) == WAIT_TIMEOUT; let _ = CloseHandle(h); on }
unsafe fn kill(r: &Run) { let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, r.pid) else { return }; if born(h) == r.born { let _ = TerminateProcess(h, 1); let _ = WaitForSingleObject(h, 2000); } let _ = CloseHandle(h); }

// ---- the work, each on its own thread ----
fn job(name: &str, n: u32, f: impl FnOnce() -> (Step, Option<Item>) + Send + 'static) { small_thread(name, move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let (s, i) = f(); send(Ev::Remove(n, s, i.map(Box::new))); }); }
/// what stands on the page for a path, before anything is known
pub fn name(p: &Path) -> String { let s = if p.extension().map_or(false, |e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("exe")) { p.file_stem() } else { p.file_name() }; s.map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string()) }
pub fn look(p: PathBuf, n: u32) { job("uninstall: look", n, move || match find(&p) { Ok(i) => (Step::Ready, Some(i)), Err(s) => (Step::No(s), None) }); }
fn find(p: &Path) -> std::result::Result<Item, &'static str> {
    let g = Guard::new(); let ok = |p: &Path| !g.stays(p); let (dead, list): (Vec<App>, Vec<App>) = apps().into_iter().partition(|a| a.dead); let link = p.extension().map_or(false, |e| e.eq_ignore_ascii_case("lnk")); let real = if link { target(p) } else { Some(p.to_path_buf()) }; let full = real.as_deref().and_then(norm); let mut name = name(p);
    let program = full.as_ref().map_or(link, |f| f.is_dir() || f.extension().map_or(false, |e| e == "exe"));
    if let Some(a) = owner(&list, full.as_deref().filter(|f| program && ok(f)), &name, link, &ok).filter(|_| program) {
        if a.key.2 == "FakeLock" { return Err("PlayIsland is uninstalled in its Settings"); } let all: Vec<App> = list.iter().chain(&dead).cloned().collect(); let (home, skip) = places(a, &all, &ok); let (bytes, files, _) = walk(&home, &skip); let run = running(&home, &skip, &files);
        // the folder of the app nearest around it, and whether others live there too
        let f = full.as_deref().unwrap_or(Path::new("")); let near = homes(a, &ok).into_iter().filter(|h| f.starts_with(h)).max_by_key(|h| h.components().count()); let shared = near.map_or(false, |h| all.iter().any(|o| o.key != a.key && homes(o, &ok).iter().any(|o| *o != h && o.starts_with(&h)))); if shared && home.iter().all(|h| !f.starts_with(h)) && list.iter().any(|o| o.key != a.key && homes(o, &ok).iter().any(|h| h.starts_with(f))) { return Err("Installed apps are in it. Uninstall them first"); }
        return Ok(Item { path: a.icon.clone().filter(|i| i.is_file()).or(real).unwrap_or(p.into()), name: a.name.clone(), bytes, app: Some(a.clone()), run, data: None, part: f.is_dir() && home.iter().any(|h| h != f && f.starts_with(h)), shared, homes: home, skip, left: None });
    }
    if link { return Err(if owner(&dead, full.as_deref().filter(|f| ok(f)), &name, true, &ok).is_some() { "Its uninstaller does not work. Drop its folder instead" } else { "Windows knows no uninstaller for it" }); } if std::fs::symlink_metadata(p).map_or(true, |m| m.is_symlink()) { return Err("It is only a link to another folder"); }
    let full = full.ok_or("It is not on this PC")?; if !ok(&full) { return Err(PROTECTED); } if list.iter().any(|a| homes(a, &ok).iter().any(|h| h.starts_with(&full))) { return Err("Installed apps are in it. Uninstall them first"); }
    // more than one app says it lives here, so nobody can tell whose it is
    if program && list.iter().any(|a| homes(a, &ok).iter().any(|h| full.starts_with(h))) { return Err("It belongs to an installed app. Uninstall that app instead"); }
    let left = dead.iter().find(|a| homes(a, &ok).iter().any(|h| h.starts_with(&full) || full.starts_with(h))).map(|a| a.name.clone());
    if name.is_empty() { name = full.to_string_lossy().to_string(); } let (bytes, files, whole) = walk(&[p.into()], &[]);
    // the bin of the drive where it really lies: a link in the way can lead to another one
    if !whole { return Err(BLIND); } fits(bytes, bin_room(&full))?; Ok(Item { run: running(&[full.clone()], &[], &files), data: g.data(&full), part: false, shared: false, homes: vec![], skip: vec![], left, path: p.into(), name, bytes, app: None })
}
/// what runs from it now
fn again(i: &Item) -> Vec<Run> { let g = Guard::new(); let p = if i.homes.is_empty() { norm(&i.path).filter(|p| !g.stays(p)).into_iter().collect() } else { i.homes.clone() }; running(&p, &i.skip, &walk(&p, &i.skip).1) }
/// what may be ended without asking again: nothing while a window is still open, for the others can hold what that window wants to save
fn leftovers<'a>(run: &'a [Run], open: &[u32]) -> &'a [Run] { if open.is_empty() { run } else { &[] } }
/// asks the programs to close, as their own X does, so they can still save. `force`: you said yes to losing what is not saved
pub fn end(i: Item, force: bool, n: u32) { job("uninstall: end", n, move || unsafe {
    if force { for r in &i.run { kill(r); } } else {
        let first = windows_of(&i.run); for (h, _) in &first { let _ = PostMessageW(*h, WM_CLOSE, WPARAM(0), LPARAM(0)); } let (t, mut shut) = (Instant::now(), None);
        // after its last window closed a program gets two more seconds to write its files
        while !first.is_empty() && t.elapsed() < Duration::from_secs(6) && i.run.iter().any(|r| alive(r)) { if windows_of(&i.run).is_empty() { if shut.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(2) { break; } } else { shut = None; } std::thread::sleep(Duration::from_millis(100)); }
        let open: Vec<u32> = windows_of(&i.run).iter().map(|w| w.1).collect(); for r in leftovers(&i.run, &open) { kill(r); }
    }
    let run: Vec<Run> = i.run.iter().filter(|r| alive(r)).cloned().collect(); if !run.is_empty() { return if force { (Step::No("Windows did not let it close"), None) } else { (Step::Stuck, Some(Item { run, ..i })) }; }
    // some start again by themselves: look once more
    (Step::Ready, Some(Item { run: again(&i), ..i }))
}); }
#[implement(IFileOperationProgressSink)]
struct Sink(Arc<Mutex<Option<PathBuf>>>);
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> Result<()> { Ok(()) } fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) } fn PostRenameItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR, _: HRESULT, _: Option<&IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Option<&IShellItem>, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) } fn PostMoveItem(&self, _: u32, _: Option<&IShellItem>, _: Option<&IShellItem>, _: &PCWSTR, _: HRESULT, _: Option<&IShellItem>) -> Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Option<&IShellItem>, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) } fn PostCopyItem(&self, _: u32, _: Option<&IShellItem>, _: Option<&IShellItem>, _: &PCWSTR, _: HRESULT, _: Option<&IShellItem>) -> Result<()> { Ok(()) }
    /// without this flag Windows would delete it for good: then nothing happens. The size was checked before (`bin_room`)
    fn PreDeleteItem(&self, f: u32, _: Option<&IShellItem>) -> Result<()> { if f & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 { Ok(()) } else { Err(E_ABORT.into()) } }
    fn PostDeleteItem(&self, _: u32, _: Option<&IShellItem>, r: HRESULT, new: Option<&IShellItem>) -> Result<()> { if r.is_ok() { if let Some(p) = new.and_then(|n| unsafe { let p = n.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s }) { *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.into()); } } Ok(()) }
    fn PreNewItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) } fn PostNewItem(&self, _: u32, _: Option<&IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Option<&IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) } fn ResetTimer(&self) -> Result<()> { Ok(()) } fn PauseTimer(&self) -> Result<()> { Ok(()) } fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}
unsafe fn delete(p: &Path, sink: &IFileOperationProgressSink) -> Result<()> { let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?; o.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOFX_EARLYFAILURE | FOFX_SHOWELEVATIONPROMPT)?; let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None)?; o.DeleteItem(&i, sink)?; o.PerformOperations() }
/// to the Recycle Bin; gives the place of it there
fn recycle(p: &Path) -> std::result::Result<PathBuf, &'static str> { unsafe {
    let bin = Arc::new(Mutex::new(None)); let done = delete(p, &Sink(bin.clone()).into());
    if let Err(e) = &done { log(&format!("uninstall: not moved: {e}")); } let got = bin.lock().unwrap_or_else(|e| e.into_inner()).take(); match got { Some(b) if !p.exists() => Ok(b), _ if !p.exists() => Err(LOST), _ => Err(if done.as_ref().err().map_or(false, |e| e.code() == E_ABORT) { NO_BIN } else { USED }) }
} }
/// does one of these programs still run, or one that they started? `all`: every process with its parent. New ones join `tree`. Numbers are given out again,
/// so each stands with the time it started. `look`: that time, 0 = unknown, and whether it can be a part of the uninstaller and not, say, a browser it opened
fn family(tree: &mut Vec<(u32, u64)>, all: &[(u32, u32, String)], look: &dyn Fn(u32) -> (u64, bool)) -> bool {
    let is = |t: &(u32, u64), pid: u32, born: u64| t.0 == pid && (t.1 == born || t.1 == 0 || born == 0);
    loop {
        let more: Vec<(u32, u64)> = all.iter().filter(|p| tree.iter().any(|t| t.0 == p.1)).filter_map(|p| { let (b, ours) = look(p.0); let first = |t: &(u32, u64)| t.0 == p.1 && (b == 0 || b >= t.1) && all.iter().find(|x| x.0 == t.0).map_or(true, |x| { let now = look(x.0).0; is(t, x.0, now) || b < now }); (ours && !tree.iter().any(|t| is(t, p.0, b)) && tree.iter().any(first)).then_some((p.0, b)) }).collect();
        if more.is_empty() { break; } tree.extend(more);
    }
    all.iter().any(|p| tree.iter().any(|t| t.0 == p.0 && is(t, p.0, look(p.0).0)))
}
/// until the app is off the list. Many uninstallers start a copy of themselves and end at once, so only the list tells when it is done.
/// But when all of them are closed for `quiet` and it is still there, you chose Cancel, or something nobody can see from here goes on. An hour is enough for any of them.
/// `root`: the uninstaller, None = nobody to watch. `near`: where the programs lie that count as a part of it
fn wait(root: Option<(u32, u64)>, near: &[PathBuf], quiet: Duration, there: impl Fn() -> bool) {
    let look = |pid: u32| unsafe { let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (0, true) }; let (b, f) = (born(h), image(h).and_then(|f| norm(&f))); let _ = CloseHandle(h); (b, f.map_or(true, |f| near.iter().any(|n| f.starts_with(n)) && !f.ends_with("explorer.exe") && !f.ends_with("notepad.exe"))) };
    let (t, mut tree, mut shut) = (Instant::now(), root.into_iter().collect(), None); while there() && t.elapsed() < Duration::from_secs(3600) { std::thread::sleep(Duration::from_millis(250)); if root.is_none() || family(&mut tree, &crate::sys::processes(), &look) { shut = None; } else if shut.get_or_insert_with(Instant::now).elapsed() > quiet { return; } }
}
/// everything is checked again, for time has passed since the page was drawn
pub fn go(i: Item, n: u32) { job("uninstall: go", n, move || take(i)); }
fn take(i: Item) -> (Step, Option<Item>) { match &i.app {
    None => match find(&i.path) { Err(s) => (Step::No(s), None), Ok(k) if !k.run.is_empty() || k.app.is_some() => (Step::Ready, Some(k)), Ok(k) => match recycle(&k.path) { Ok(b) => { log("uninstall: a folder or file went to the Recycle Bin"); (Step::Moved(b), Some(k)) } Err(s) => (Step::No(s), None) } },
    Some(a) => { let run = again(&i); if !run.is_empty() { return (Step::Ready, Some(Item { run, ..i })); } let Some((f, args)) = command(&a.cmd).and_then(|(f, a)| Some((program(&f)?, a))) else { return (Step::No("Windows knows no uninstaller for it"), None) }; let url = args.contains("://") || address(&f.to_string_lossy()).is_some(); let home = HSTRING::from(known(&FOLDERID_System).unwrap_or_default().as_path()); /* not our folder, where it would look for its DLLs too, and not its own, which it has to delete */ let own = f.parent().map(|p| p.to_path_buf()); let (f, args) = (HSTRING::from(f.as_path()), HSTRING::from(args));
        let mut e = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpFile: PCWSTR(f.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), lpDirectory: PCWSTR(home.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        if unsafe { ShellExecuteExW(&mut e) }.is_err() { return (Step::No("Its uninstaller did not start"), None); } log("uninstall: the uninstaller of an app was started");
        // an address such as steam://uninstall/1 goes to a program that runs already
        let root = (!e.hProcess.is_invalid() && !url).then(|| unsafe { (GetProcessId(e.hProcess), born(e.hProcess)) }); let mut near: Vec<PathBuf> = [Some(std::env::temp_dir()), known(&FOLDERID_Windows), own].into_iter().flatten().filter_map(|p| norm(&p)).collect(); near.extend(i.homes.iter().cloned()); wait(root, &near, Duration::from_secs(30), || there(a)); unsafe { let _ = CloseHandle(e.hProcess); } if there(a) { (Step::No(LISTED), None) } else { (Step::Gone, None) } }
} }
/// out of the bin again, to where it was
pub fn back(from: PathBuf, to: PathBuf, n: u32) { job("uninstall: back", n, move || (restore(&from, &to).map_or_else(Step::NoBack, |_| Step::Back), None)); }
fn restore(from: &Path, to: &Path) -> std::result::Result<(), &'static str> {
    if to.exists() { return Err("Something with this name is there again"); } std::fs::rename(from, to).map_err(|e| { log(&format!("uninstall: not put back: {e}")); if e.kind() == std::io::ErrorKind::NotFound { "It is not in the Recycle Bin any more" } else { "Use Restore in the Recycle Bin instead" } })?;
    // the bin keeps a small file beside it with the old place: "$R1234" has "$I1234"
    if let (Some(d), Some(n)) = (from.parent(), from.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R"))) { let _ = std::fs::remove_file(d.join(format!("$I{n}"))); } Ok(())
}
/// an app from the Start menu, or any folder
pub fn pick(folder: bool) { small_thread("uninstall: pick", move || unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let p = (|| -> Result<PathBuf> { let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?; d.SetOptions(if folder { FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM } else { FOS_NODEREFERENCELINKS | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST })?; d.SetTitle(&HSTRING::from(tr(if folder { "Choose a folder to delete" } else { "Choose an app to uninstall" })))?;
        if !folder { if let Some(s) = known(&FOLDERID_CommonPrograms) { d.SetFolder(&SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(s.as_path()), None)?)?; } } d.Show(None)?; let s = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?; let p = s.to_string().unwrap_or_default().into(); CoTaskMemFree(Some(s.0 as _)); Ok(p) })(); if let Ok(p) = p { send(Ev::Chosen(p)); }
}); }

// ---- the page ----
pub fn size(b: u64) -> String { let m = b as f64 / 1048576.0; if m >= 1024.0 { format!("{:.2} GB", m / 1024.0) } else if m >= 1.0 { format!("{m:.0} MB") } else { format!("{:.0} KB", (b as f64 / 1024.0).ceil()) } }
/// "Word, Excel and 2 more"
fn names(v: &[Run]) -> String { let mut n: Vec<&str> = vec![]; for r in v { if !n.contains(&r.name.as_str()) { n.push(&r.name); } } let more = n.len().saturating_sub(2); let s = n[..n.len().min(2)].join(if lang::zh() { "、" } else { ", " }); if more == 0 { s } else if lang::zh() { format!("{s} 等 {} 个", n.len()) } else { format!("{s} and {more} more") } }
impl Ui<'_, '_> {
    pub(crate) fn remove_page(&mut self, q: R) {
        let (u, m, p) = (self.u, self.m, self.p); let x = &m.x.remove; let i = &x.item; let k = q.inset(EDGE * u); let zh = lang::zh(); let t = r(k.x, k.y, k.h, k.h); p.rr(t, 0.6 * u, WHITE.a(0.1));
        // the picture of it, with a ring while something is on its way and a sign for what comes next
        let (cx, cy, d) = (t.cx(), t.cy(), 1.5 * u); let pic = r(cx - d / 2.0, cy - d / 2.0, d, d); let good = matches!(x.step, Step::Moved(_) | Step::Back | Step::Gone);
        if good { p.dot(cx, cy, 0.8 * u, GREEN.a(0.25)); p.icon(0xE73E, cx, cy, 0.8 * u, GREEN); } else if x.step == Step::Start { self.mark(0xE74D, cx, cy, 1.5 * u, 1.0); } else if let Some(Some(b)) = m.icons.get(i.path.to_string_lossy().as_ref()) { p.image(b, pic, 0.0, 1.0); } else { self.mark(if i.app.is_some() { crate::signs::SQUARES } else { 0xE8B7 }, cx, cy, 1.3 * u, 0.9); }
        if x.busy() { p.ring(cx, cy, 1.28 * u, 0.12 * u, WHITE.a(0.14)); p.arc(cx, cy, 1.28 * u, (m.now / 1.1).fract() as f32, 0.3, 0.12 * u, WHITE); }
        let run = !i.run.is_empty(); let name = crate::needs::short(&i.name, 22); let bin = x.step == Step::Ready && !run && i.app.is_none(); let badge = |c: C, ic: u32| { p.dot(pic.x + d - 0.05 * u, pic.y + d - 0.05 * u, 0.42 * u, C::rgb(0x141414)); p.dot(pic.x + d - 0.05 * u, pic.y + d - 0.05 * u, 0.36 * u, c); p.icon(ic, pic.x + d - 0.05 * u, pic.y + d - 0.05 * u, 0.4 * u, if c == RED { WHITE } else { BLACK }); };
        if bin { badge(RED, 0xE74D); } else if matches!(x.step, Step::No(_) | Step::NoBack(_) | Step::Stuck) { badge(ORANGE, 0xE783); }
        let two = |en: String, cn: String| if zh { cn } else { en }; let undo = tr("You can put it back until you empty the bin").to_string();
        let (a, b): (String, String) = match &x.step {
            Step::Start => (tr("Drop an app to uninstall").into(), tr("Or a folder. You confirm before it goes.").into()), Step::Looking => (two(format!("Looking at {name}…"), format!("正在查看 {name}…")), tr("Finding its size and what runs").into()),
            Step::Ready if run => (two(format!("{name} is running"), format!("{name} 正在运行")), names(&i.run)), Step::Ready if i.shared => (two(format!("Uninstall {name}?"), format!("卸载 {name}？")), tr("Other apps are in its folder too. Its own uninstaller decides what goes.").into()), Step::Ready if i.part => (two(format!("Uninstall {name}?"), format!("卸载 {name}？")), tr("This folder is part of it. The whole app goes, with its own uninstaller.").into()), Step::Ready if i.app.is_some() => (two(format!("Uninstall {name}?"), format!("卸载 {name}？")), if i.bytes > 0 { two(format!("{}. Its own uninstaller opens.", size(i.bytes)), format!("{}。将打开它自己的卸载程序。", size(i.bytes))) } else { tr("Its own uninstaller opens.").into() }),
            Step::Ready if i.left.is_some() => { let l = crate::needs::short(i.left.as_deref().unwrap_or(""), 22); (two(format!("Delete {name}?"), format!("删除 {name}？")), two(format!("The uninstaller of {l} does not work. Only these files go, {}. Windows still lists the app.", size(i.bytes)), format!("{l} 的卸载程序无法使用。只会删除这些文件，{}。Windows 仍会列出该应用。", size(i.bytes)))) }
            Step::Ready if i.data.is_some() => { let d = tr(i.data.unwrap_or("")); (two(format!("Delete {name}?"), format!("删除 {name}？")), two(format!("{d}, {}. {undo}.", size(i.bytes)), format!("{d}，{}。{undo}。", size(i.bytes)))) }
            Step::Ready => (two(format!("Delete {name}?"), format!("删除 {name}？")), two(format!("{}. {undo}.", size(i.bytes)), format!("{}。{undo}。", size(i.bytes)))), Step::Ending => (two(format!("Closing {name}…"), format!("正在关闭 {name}…")), tr("It may ask you to save").into()),
            Step::Stuck => (two(format!("{name} did not close"), format!("{name} 没有关闭")), tr("If you force it, what is not saved is lost.").into()), Step::Moving => (tr("Moving to the Recycle Bin…").into(), name.clone()), Step::Open => (two(format!("Uninstalling {name}…"), format!("正在卸载 {name}…")), tr("Follow the steps in its window").into()),
            Step::Moved(_) => (two(format!("Moved {} to the bin", size(i.bytes)), format!("已将 {} 移到回收站", size(i.bytes))), tr("Empty the Recycle Bin to free the space, or put it back.").into()), Step::Back => (tr("It is back").into(), name.clone()), Step::Gone => (two(format!("{name} is uninstalled"), format!("{name} 已卸载")), String::new()), Step::No(s) => (if *s == LOST { name.clone() } else { two(format!("{name} stays"), format!("{name} 保留")) }, tr(s).into()), Step::NoBack(s) => (tr("Not put back").into(), tr(s).into()),
        };
        let red = (RED.a(0.32), C::rgb(0xFF8A80)); let blue = tinted(BLUE); let mut v: Vec<(Act, String, (C, C))> = vec![]; let mut add = |a: Act, s: &str, c| v.push((a, tr(s).into(), c));
        match &x.step {
            Step::Start => { add(Act::RmPick(false), "Choose app…", blue); add(Act::RmPick(true), "Choose folder…", GREYS); } Step::Ready if run => { add(Act::RmEnd, if i.run.len() == 1 { "End task" } else { "End tasks" }, blue); add(Act::RmNew, "Cancel", GREYS); } Step::Ready if i.app.is_some() => { add(Act::RmGo, "Uninstall", red); add(Act::RmNew, "Cancel", GREYS); }
            Step::Ready => { add(Act::RmNew, "Cancel", GREYS); add(Act::RmGo, "Move to Recycle Bin", red); } Step::Stuck => { add(Act::RmNew, "Cancel", GREYS); add(Act::RmForce, "Force End", red); } Step::Moved(_) => { add(Act::RmBack, "Put Back", GREYS); add(Act::RmBin, "Open bin", GREYS); add(Act::RmNew, "Done", blue); }
            Step::Back | Step::Gone => add(Act::RmNew, "Done", blue), Step::No(s) => { if matches!(*s, "Windows knows no uninstaller for it" | "It belongs to an installed app. Uninstall that app instead" | LISTED) { add(Act::RmList, "Installed apps", blue); } if *s == LOST || *s == FULL { add(Act::RmBin, "Open bin", blue); } add(Act::RmNew, "OK", GREYS); } Step::NoBack(_) => { add(Act::RmBin, "Open bin", blue); add(Act::RmNew, "OK", GREYS); } Step::Looking => add(Act::RmNew, "Cancel", GREYS), Step::Open => add(Act::RmNew, "Stop waiting", GREYS), _ => {}
        }
        // title, words and buttons as one block in the middle of the height
        let tx = t.x + t.w + 0.5 * u; let w = k.x + k.w - tx; let rows = if b.is_empty() { 0.0 } else { p.g.layout(&b, Fam::Text, 0.38 * u, 500, w, true).map_or(0.5 * u, |l| layout_h(&l)) }; let h = 0.6 * u + rows + if v.is_empty() { 0.0 } else { (0.32 + TALL) * u }; let mut y = k.cy() - h / 2.0;
        self.t(&a, tx, y + 0.27 * u, w, 0.48, 700, Al::L, WHITE); y += 0.6 * u; p.para(&b, r(tx, y, w, rows + 0.1 * u), Fam::Text, 0.38 * u, 500, Al::L, C(0.68, 0.68, 0.7, 1.0)); y += rows + 0.32 * u; let mut bx = tx; for (a, s, c) in v { let w = self.cap_w(0, &s); self.cap(r(bx, y, w, TALL * u), a, 0, &s, c); bx += w + 0.18 * u; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> PathBuf { s.into() }
    #[test] fn guards() {
        let g = Guard { keep: vec![p(r"c:\users\me\downloads"), p(r"c:\program files")], whole: vec![p(r"c:\windows"), p(r"c:\users\me\appdata\local\fakelock")], data: vec![p(r"c:\users\me\appdata\local")], users: Some((p(r"c:\users"), vec![p(r"c:\users\me"), p(r"c:\users\public")])) };
        for s in [r"c:\users\other", r"c:\users\other\desktop\app", r"c:\users\me2\app"] { assert!(g.stays(&p(s)), "of somebody else: {s}"); } assert!(!g.stays(&p(r"c:\users\public\app")));
        for (s, on) in [(r"c:\users\me\appdata\local\app", true), (r"c:\users\me\appdata\local\app\saves", true), (r"c:\users\me\appdata\local\programs\app", false), (r"c:\users\me\downloads\app", false), (r"d:\games", false), (r"c:\users\me\.vscode", true), (r"c:\users\me\.vscode\extensions", true), (r"c:\users\me\downloads\.git", false)] { assert_eq!(g.data(&p(s)).is_some(), on, "{s}"); }
        for (s, on) in [(r"d:\users\bob\documents", true), (r"d:\programdata\vendor", true), (r"d:\games\users\bob", false), (r"c:\users\public\app", false)] { assert_eq!(g.data(&p(s)) == Some("Files of a Windows user or of apps"), on, "{s}"); assert!(!g.stays(&p(s)), "{s}"); }
        for s in [r"c:\", r"d:\", r"c:\users", r"c:\users\me", r"c:\users\me\downloads", r"c:\program files", r"c:\windows", r"c:\windows\system32\x", r"c:\users\me\appdata", r"c:\users\me\appdata\local\fakelock\a", r"d:\$recycle.bin\a", r"d:\system volume information", r"d:\windows", r"d:\windows\system32", r"e:\program files", r"d:\program files (x86)", r"d:\programdata", r"d:\users"] { assert!(g.stays(&p(s)), "{s}"); }
        for s in [r"d:\program files\app", r"d:\games\windows", r"d:\games\users", r"c:\windows2", r"c:\program files\app", r"c:\program files (x86)\app", r"c:\users\me\downloads\app", r"d:\games", r"c:\users\me\appdata\local\fakelock2"] { assert!(!g.stays(&p(s)), "{s}"); }
        // the real one of this PC
        let g = Guard::new(); let real = |id: &GUID| norm(&known(id).unwrap()).unwrap(); for id in [FOLDERID_Profile, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_ProgramData, FOLDERID_Windows, FOLDERID_System, FOLDERID_LocalAppData, FOLDERID_RoamingAppData] { assert!(g.stays(&real(&id)), "{:?}", real(&id)); }
        for id in [FOLDERID_LocalAppData, FOLDERID_RoamingAppData, FOLDERID_ProgramData] { assert!(g.data(&real(&id).join("app")).is_some()); } assert!(g.data(&norm(&known(&FOLDERID_Documents).unwrap()).unwrap().join(r"my games\one")).is_some()); assert!(g.data(&real(&FOLDERID_Downloads).join("app")).is_none()); assert!(!g.stays(&real(&FOLDERID_Profile).join("app")) && g.stays(&real(&FOLDERID_UserProfiles).join("somebody else")));
    }
    #[test] fn commands() {
        let c = |s: &str| command(s).unwrap(); let e = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(c(r#""C:\A b\unins000.exe" /S"#), e(r"C:\A b\unins000.exe", "/S")); assert_eq!(c("MsiExec.exe /I{12-3}"), e("MsiExec.exe", "/X{12-3}")); assert_eq!(c("MsiExec.exe /X{12-3}"), e("MsiExec.exe", "/X{12-3}")); assert_eq!(c(r"C:\No such\un.exe --a b.exe"), e(r"C:\No such\un.exe", "--a b.exe")); assert_eq!(command("nothing"), None);
        // addresses and scripts. http is on every PC
        assert_eq!(c("steam://uninstall/431960"), e("steam://uninstall/431960", "")); assert_eq!(c(r#""steam://uninstall/1""#), e("steam://uninstall/1", "")); assert!(works("http://localhost/a.exe b") && !works("no-such-kind-of-address://a") && !works(r"C:\No such\a://b")); assert_eq!(c(r"C:\No such\un it.bat /x"), e(r"C:\No such\un it.bat", "/x")); assert_eq!(c(r"C:\a.cmd"), e(r"C:\a.cmd", "")); assert_eq!(c("winget uninstall --id a"), e("winget", "uninstall --id a")); assert!(!works(r"C:\No such\un.exe /S") && !works(r"%WINDIR%\no-such-program.exe"));
        // names are looked up in the folders of Windows only, never in the current one
        let w = known(&FOLDERID_System).unwrap(); assert_eq!(program("MsiExec.exe"), Some(w.join("MsiExec.exe"))); assert_eq!(program("msiexec"), Some(w.join("msiexec.exe"))); assert!(Path::new("Cargo.toml").exists() && program("Cargo.toml").is_none()); assert_eq!((program(r".\msiexec.exe"), program(r"..\a.exe"), program("C:a.exe")), (None, None, None));
        assert!(works(r"%WINDIR%\explorer.exe /x") && works(r#""%windir%\explorer.exe" /x"#)); assert_eq!(expand("50% of %no-such-name% 100%"), "50% of %no-such-name% 100%"); assert_eq!(expand("a 5% b"), "a 5% b");
        // a single % before or after a name does not hide the name
        let win = std::env::var("WINDIR").unwrap(); assert_eq!(expand(r#""%WINDIR%\un.exe" 50% off"#), format!(r#""{win}\un.exe" 50% off"#)); assert_eq!(expand("5% x %WINDIR% y"), format!("5% x {win} y"));
        // the longer path is the real one: the shorter does not exist
        let w = std::env::var("WINDIR").unwrap(); assert_eq!(c(&format!(r"{w}\explorer.exe /x")), (format!(r"{w}\explorer.exe"), "/x".into()));
    }
    #[test] fn owners() {
        let d = std::env::temp_dir().join("playisland-owner-test"); let _ = std::fs::remove_dir_all(&d); for s in ["one/bin", "two", "both"] { std::fs::create_dir_all(d.join(s)).unwrap(); } let a = |n: &str, dir: &str| App { name: n.into(), dir: Some(d.join(dir)), ..Default::default() };
        let l = [a("One", "one"), a("Two", "two"), a("Three", "both"), a("Four", "both")]; let ok = |_: &Path| true; let f = |s: &str, n: &str| owner(&l, norm(&d.join(s)).as_deref(), n, false, &ok).map(|a| a.name.clone()); assert_eq!([f("one/bin", ""), f("two", ""), f("both", ""), f("both", "four"), f("", "")], [Some("One".into()), Some("Two".into()), None, Some("Four".into()), None]);
        assert_eq!(owner(&l, None, "two", true, &ok).map(|a| a.name.as_str()), Some("Two")); assert_eq!(owner(&l, norm(&d.join("one")).as_deref(), "", false, &|_| false), None);
        // one app in two lists of the registry is one app, two versions of it are two
        let mut o = vec![]; let two = |cmd: &str, dir: Option<&str>, user: bool| App { name: "Two".into(), cmd: cmd.into(), dir: dir.map(|x| d.join(x)), key: (user, 0, "k".into()), ..Default::default() }; once(&mut o, two("MsiExec.exe /I{2}", None, false)); once(&mut o, two("MsiExec.exe /X{2}", Some("two"), true)); assert_eq!((o.len(), o[0].key.0, o[0].dir.clone()), (1, false, Some(d.join("two")))); assert_eq!(owner(&o, None, "two", true, &ok), Some(&o[0])); once(&mut o, two("msiexec  /x{2} ", Some("one"), true)); assert_eq!((o.len(), o[0].also.clone()), (1, vec![d.join("one")])); assert_eq!(homes(&o[0], &ok).len(), 2, "no folder is lost"); once(&mut o, two("MsiExec.exe /X{3}", None, false)); assert_eq!(o.len(), 2);
        // D:\Apps as the folder of an app: only what is its own is looked at. A folder with programs of its own counts, without the other apps in it
        let k = |n: u32, dir: &str, icon: &str| App { name: n.to_string(), dir: Some(d.join(dir)), icon: Some(d.join(icon)), key: (false, n, String::new()), ..Default::default() }; for (s, n) in [("apps/foo/foo.exe", 10), ("apps/bar/bar.exe", 200), ("far/x.exe", 3000)] { std::fs::create_dir_all(d.join(s).parent().unwrap()).unwrap(); std::fs::write(d.join(s), vec![0u8; n]).unwrap(); } let at = |s: &str| norm(&d.join(s)).unwrap();
        let (foo, bar) = (k(1, "apps", "apps/foo/foo.exe"), k(2, "apps/bar", "far/x.exe")); let all = [foo.clone(), bar.clone()]; assert_eq!(places(&foo, &all, &ok), (vec![at("apps/foo")], vec![])); assert_eq!(places(&bar, &all, &ok), (vec![at("apps/bar"), at("far")], vec![]), "both folders of an app count"); assert_eq!(places(&foo, &all[..1], &ok).0, [at("apps")], "alone it is its folder");
        std::fs::write(d.join("apps/start.exe"), [0u8; 1]).unwrap(); let (h, s) = places(&foo, &all, &ok); assert_eq!((&h[..], &s[..]), (&[at("apps")][..], &[at("apps/bar")][..])); assert_eq!(walk(&h, &s).0, 11); assert_eq!(walk(&h, &[]).0, 211);
        // a folder of yours with the name of an app is only a folder
        std::fs::create_dir_all(d.join("mine/Two")).unwrap(); assert_eq!(owner(&l, norm(&d.join("mine/Two")).as_deref(), "Two", false, &ok), None);
        let run = [Run { pid: 8, ..Default::default() }, Run { pid: 9, ..Default::default() }]; assert_eq!((leftovers(&run, &[9]).len(), leftovers(&run, &[]).len()), (0, 2), "a window that still asks keeps all of them");
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// a folder of this test with a program that runs from it: found, ended, moved to the Recycle Bin, put back
    #[test] fn a_folder_goes_and_comes_back() { unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let d = std::env::temp_dir().join(format!("playisland-remove-test-{}", std::process::id())); std::fs::create_dir_all(d.join("sub")).unwrap(); std::fs::write(d.join("sub/a.txt"), "hello").unwrap(); let exe = d.join("sleeper.exe"); std::fs::copy(Path::new(&std::env::var("WINDIR").unwrap()).join(r"System32\ping.exe"), &exe).unwrap();
        let mut c = hidden(&mut std::process::Command::new(&exe)).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap(); std::thread::sleep(Duration::from_millis(300)); let i = find(&d).unwrap(); assert_eq!((i.run.len(), i.run[0].pid, i.app.is_none()), (1, c.id(), true)); assert!(i.run[0].born > 0); assert!(i.bytes > 5);
        assert!(!alive(&Run { born: 1, ..i.run[0].clone() }), "another program with the same number"); kill(&Run { born: 1, ..i.run[0].clone() }); assert!(alive(&i.run[0])); kill(&i.run[0]); let _ = c.wait(); assert!(!alive(&i.run[0])); assert!(find(&d).unwrap().run.is_empty());
        // an app that was opened again after the question: its uninstaller does not start
        let mut c = hidden(&mut std::process::Command::new(&exe)).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap(); std::thread::sleep(Duration::from_millis(300)); let app = Item { app: Some(App { cmd: "no-such-uninstaller.exe".into(), dir: Some(d.clone()), ..Default::default() }), homes: vec![norm(&d).unwrap()], ..i.clone() }; let (s, k) = take(Item { run: vec![], ..app.clone() }); assert_eq!((s, k.unwrap().run[0].pid), (Step::Ready, c.id())); let _ = c.kill(); let _ = c.wait(); assert!(matches!(take(Item { run: vec![], ..app }).0, Step::No(_)));
        // a file that is open is found too, and this program never offers to end itself
        let hold = std::fs::File::open(d.join("sub/a.txt")).unwrap(); assert!(find(&d).unwrap().run.is_empty()); drop(hold);
        let b = recycle(&d).unwrap(); assert!(!d.exists() && b.exists(), "{b:?}"); assert!(bin_room(&d).unwrap().1.unwrap() >= i.bytes, "the bin says how full it is"); restore(&b, &d).unwrap(); assert_eq!(std::fs::read_to_string(d.join("sub/a.txt")).unwrap(), "hello"); assert!(!b.exists()); assert!(restore(&b, &d).is_err()); std::fs::remove_dir_all(&d).unwrap();
    } }
    /// nothing is moved here: a small file fits into the bin, one of 15 TB (an empty, sparse one) is refused before Windows is asked
    #[test] fn too_large_for_the_bin() { unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let d = std::env::temp_dir().join(format!("playisland-large-test-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("small.bin"), d.join("large.bin")); std::fs::write(&a, "x").unwrap(); let f = std::fs::File::create(&b).unwrap(); let sparse = hidden(std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&b)).output().map_or(false, |o| o.status.success()); let large = sparse && f.set_len(15 << 40).is_ok(); drop(f);
        let (one, two) = (find(&a), find(&b)); let room = bin_room(&d); std::fs::remove_dir_all(&d).unwrap(); assert!(large, "the large file could not be made"); assert!(one.is_ok(), "{one:?}"); assert!(matches!(two, Err(NO_BIN | LIMIT)), "{two:?}"); assert!(room.map_or(false, |r| r.0 > 1 << 30), "{room:?}");
        assert_eq!([fits(5, Some((10, Some(5), true))), fits(6, Some((10, Some(5), true))), fits(1, Some((10, Some(12), true))), fits(11, Some((10, Some(0), true))), fits(0, None), fits(1, Some((10, None, true))), fits(11, Some((10, Some(0), false)))], [Ok(()), Err(FULL), Err(FULL), Err(NO_BIN), Err(NO_BIN), Err(UNSURE), Err(LIMIT)]); assert_eq!(bin_room(Path::new(r"\\\\localhost\\c$\\x")), None);
    } }
    /// a value of any length is read, up to 2 MB
    #[test] fn long_texts_in_the_registry() { unsafe {
        let sub = HSTRING::from(format!(r"Software\PlayIslandTest{}", std::process::id())); let s = format!("x{}y", "a".repeat(9000)); let v = wide(&s); RegSetKeyValueW(HKEY_CURRENT_USER, &sub, w!("t"), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok().unwrap(); let got = text(HKEY_CURRENT_USER, &sub, w!("t")); let none = text(HKEY_CURRENT_USER, &sub, w!("no")); RegDeleteKeyW(HKEY_CURRENT_USER, &sub).ok().unwrap(); assert_eq!((got, none), (Some(s), None));
    } }
    /// RegGetValueW gives both kinds of text, puts in what %NAME% stands for, and adds the end mark if it is missing
    #[test] fn both_kinds_of_text_are_read() { unsafe {
        let sub = HSTRING::from(format!(r"Software\PlayIslandKinds{}", std::process::id())); let put = |n: PCWSTR, t: REG_VALUE_TYPE, s: &str| { let b: Vec<u16> = s.encode_utf16().collect(); RegSetKeyValueW(HKEY_CURRENT_USER, &sub, n, t.0, Some(b.as_ptr() as _), b.len() as u32 * 2).ok().unwrap(); };
        put(w!("a"), REG_EXPAND_SZ, "\"%WINDIR%\\explorer.exe\" /x\0"); put(w!("b"), REG_SZ, "no end mark"); put(w!("c"), REG_EXPAND_SZ, "%WINDIR%\\explorer.exe"); let got = [w!("a"), w!("b"), w!("c")].map(|n| text(HKEY_CURRENT_USER, &sub, n)); RegDeleteKeyW(HKEY_CURRENT_USER, &sub).ok().unwrap(); let w = std::env::var("WINDIR").unwrap();
        assert_eq!(got.each_ref().map(|s| s.as_deref().unwrap().to_lowercase()), [format!("\"{w}\\explorer.exe\" /x").to_lowercase(), "no end mark".into(), format!("{w}\\explorer.exe").to_lowercase()]); assert!(works(got[0].as_ref().unwrap()));
    } }
    /// an app in the list of Windows whose uninstaller is gone: its folder is no plain folder. A bare name is looked up in the folder of the app
    #[test] fn an_app_with_a_broken_uninstaller() { unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let d = std::env::temp_dir().join(format!("playisland-dead-test-{}", std::process::id())); std::fs::create_dir_all(d.join("App/sub")).unwrap(); std::fs::write(d.join("App/a.txt"), "x").unwrap(); let a = d.join("App");
        let sub = HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PlayIslandTest{}", std::process::id())); let put = |n: PCWSTR, s: &str| { let v = wide(s); RegSetKeyValueW(HKEY_CURRENT_USER, &sub, n, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok().unwrap(); };
        put(w!("DisplayName"), "PlayIsland Test App"); put(w!("InstallLocation"), &a.to_string_lossy()); put(w!("UninstallString"), "unins000.exe /S"); let left = |p: &Path| find(p).map(|i| (i.left, i.app.is_some())); let name = Some("PlayIsland Test App".to_string());
        let got = [left(&a), left(&a.join("sub")), left(&d)]; put(w!("QuietUninstallString"), "MsiExec.exe /X{0} /qn"); let quiet = find(&a).unwrap().app.map_or(false, |a| a.cmd.contains("/qn")); let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &sub, w!("QuietUninstallString")); std::fs::write(a.join("unins000.exe"), "x").unwrap(); let now = find(&a); let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &sub); let plain = left(&a); std::fs::remove_dir_all(&d).unwrap();
        assert!(quiet, "the quiet one is enough"); assert_eq!(got, [Ok((name.clone(), false)), Ok((name.clone(), false)), Ok((name, false))]); let cmd = now.unwrap().app.unwrap().cmd; assert!(cmd.ends_with("unins000.exe\" /S") && cmd.starts_with('"'), "{cmd}"); assert_eq!(plain, Ok((None, false)));
    } }
    /// a folder in it that nobody may list: its size is a guess, so nothing goes
    #[test] fn what_cannot_be_read_stays() { unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let d = std::env::temp_dir().join(format!("playisland-blind-test-{}", std::process::id())); std::fs::create_dir_all(d.join("shut")).unwrap(); std::fs::write(d.join("shut/a"), "x").unwrap(); assert!(find(&d).is_ok());
        let acl = |a: &[&str]| hidden(std::process::Command::new("icacls").arg(d.join("shut")).args(a)).output().unwrap().status.success(); assert!(acl(&["/deny", "*S-1-1-0:(RD)"])); let got = find(&d).map(|i| i.bytes); assert!(acl(&["/remove:d", "*S-1-1-0"])); std::fs::remove_dir_all(&d).unwrap(); assert_eq!(got, Err(BLIND));
    } }
    #[test] fn waiting_ends_with_the_uninstaller() {
        let mut t = vec![(10, 100)]; let mut f = |v: &[(u32, u32, u64, bool)]| family(&mut t, &v.iter().map(|x| (x.0, x.1, String::new())).collect::<Vec<_>>(), &|p| v.iter().find(|x| x.0 == p).map_or((0, true), |x| (x.2, x.3)));
        assert!(f(&[(10, 1, 100, true), (5, 1, 9, true)])); assert!(f(&[(13, 12, 130, true), (12, 10, 120, true), (5, 1, 9, true)]), "the first one ended, its copy still asks"); assert!(f(&[(13, 12, 130, true)])); assert!(!f(&[(5, 1, 9, true)]));
        assert!(!f(&[(13, 1, 500, true), (20, 13, 510, true)]), "the number went to another program, and that one started something"); assert!(!f(&[(30, 12, 90, true)]), "older than its parent: also another one"); assert!(!f(&[(31, 12, 140, false)]), "a browser it opened"); assert!(f(&[(12, 1, 700, true), (32, 12, 141, true)]), "a child from before the number was given out again");
        // the program ends, the app stays on the list: that was Cancel. Taken off the list: done at once
        let run = || hidden(std::process::Command::new("ping").args(["-n", "2", "127.0.0.1"])).stdout(std::process::Stdio::null()).spawn().unwrap(); let (mut c, t) = (run(), Instant::now()); let of = |c: &std::process::Child| Some((c.id(), 0)); let near = [norm(&known(&FOLDERID_Windows).unwrap()).unwrap()]; wait(of(&c), &near, Duration::from_millis(300), || true); assert!(matches!(c.try_wait(), Ok(Some(_))) && t.elapsed() < Duration::from_secs(10)); let mut c = run(); wait(of(&c), &near, Duration::from_secs(9), || false); let _ = c.kill(); let _ = c.wait();
    }
    /// the icon of an app without a folder of its own can be a file of Windows: whoever uses that file is no part of the app
    #[test] fn users_of_a_windows_file_are_not_the_app() {
        let w = known(&FOLDERID_Windows).unwrap(); for f in [r"System32\shell32.dll", "explorer.exe"] { let i = Item { path: w.join(f), app: Some(App { name: "A".into(), cmd: "MsiExec.exe /X{1}".into(), ..Default::default() }), ..Default::default() }; assert_eq!(again(&i), [], "{f}"); }
    }
    /// svchost runs as a service and, since Windows 10, also for the user: none of the services may be offered
    #[test] fn services_are_left_out() {
        let sys = norm(&known(&FOLDERID_System).unwrap()).unwrap(); let all = crate::sys::processes(); let session = |pid: u32| unsafe { let mut s = 0; windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(pid, &mut s).ok().map(|_| s) };
        let mine = session(std::process::id()); let run = running(&[sys], &[], &[]); assert!(run.iter().all(|r| session(r.pid).map_or(true, |s| Some(s) == mine)), "{run:?}"); let s = services(); assert!(s.len() > 20 && run.iter().all(|r| !s.contains(&r.pid)), "{}", s.len()); if mine.map_or(false, |m| m != 0) { assert!(all.iter().any(|p| p.2.eq_ignore_ascii_case("svchost.exe") && session(p.0) != mine && !run.iter().any(|r| r.pid == p.0))); }
    }
    #[test] fn words() { let r = |n: &str| Run { name: n.into(), ..Default::default() }; assert_eq!(names(&[r("A"), r("A")]), "A"); assert_eq!(names(&[r("A"), r("B"), r("C"), r("D")]), "A, B and 2 more"); assert_eq!([size(10), size(5 << 20), size(1_310_000_000)], ["1 KB", "5 MB", "1.22 GB"]); }
    /// what this PC has: cargo test installed -- --ignored --nocapture
    #[test] #[ignore] fn installed() { let g = Guard::new(); let (dead, l): (Vec<App>, Vec<App>) = apps().into_iter().partition(|a| a.dead); for a in &dead { println!("dead: {} | {} | {:?}", a.name, a.cmd, a.dir); } let ok = |p: &Path| !g.stays(p); for a in &l { let h = homes(a, &ok); println!("{:<44} homes {}", crate::needs::short(&a.name, 42), h.len()); if let (true, Some(p)) = (h.is_empty(), &a.icon) { println!("   no folder; runs: {:?}", again(&Item { path: p.clone(), app: Some(a.clone()), ..Default::default() }).iter().map(|r| r.name.clone()).collect::<Vec<_>>()); } } println!("{} apps", l.len()); }
}
