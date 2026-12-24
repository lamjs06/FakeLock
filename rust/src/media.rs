//! Song, position and artwork from Windows media controls. Windows raises an event for each change; nothing is polled.
use crate::{events::*, model::Media, util::*};
use std::sync::{mpsc::*, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::{core::*, Foundation::TypedEventHandler, Media::Control::*, Storage::Streams::*};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd { Refresh, Toggle, Next, Prev, Seek(f64), Shuffle(bool), Repeat(u8) }
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn cmd(c: Cmd) { if let Some(t) = TX.get() { let _ = t.lock().unwrap().send(c); } }
/// YouTube in a browser puts the channel and "(Official Video)" around the names; lyrics are not found with those
fn tidy(title: &str, artist: &str) -> (String, String) {
    let a = artist.strip_suffix(" - Topic").or(artist.strip_suffix("VEVO")).unwrap_or(artist).trim(); let same = |x: &str, y: &str| { let f = |s: &str| s.to_lowercase().replace(' ', ""); f(x) == f(y) }; let (mut t, mut a) = (title.trim().to_string(), a.to_string());
    if let Some((x, y)) = title.split_once(" - ") { if same(x, &a) { (a, t) = (x.trim().to_string(), y.trim().to_string()); } }
    for (o, c) in [('(', ')'), ('[', ']')] { if let Some((s, e)) = t.rfind(o).zip(t.rfind(c)).filter(|(s, e)| s < e && *s > 0) { let l = t[s..e].to_lowercase(); if ["official", "lyric", "audio", "visualizer", "music video"].iter().any(|k| l.contains(k)) { t = format!("{}{}", t[..s].trim_end(), &t[e + 1..]).trim().to_string(); } } }
    (t, a)
}
#[cfg(test)]
#[test] fn names_from_youtube() { let is = |a: (&str, &str), b: (&str, &str)| assert_eq!(tidy(a.0, a.1), (b.0.to_string(), b.1.to_string()));
    is(("Jessie Ware - Remember Where You Are (Official Video)", "JessieWareVEVO"), ("Remember Where You Are", "Jessie Ware")); is(("Song", "Artist - Topic"), ("Song", "Artist")); is(("Song (Live) [Official Audio]", "A"), ("Song (Live)", "A")); is(("Up - Down", "Other"), ("Up - Down", "Other")); is(("(Official) One", "A"), ("(Official) One", "A")); }
/// a player that closes while it is asked gives an error: skip it, the next event asks again
fn times(s: &S) -> Result<(f64, f64, f64)> { let t = s.GetTimelineProperties()?; Ok(((t.LastUpdatedTime()?.UniversalTime as f64) / 1e7 - 11644473600.0, t.Position()?.Duration as f64 / 1e7, t.EndTime()?.Duration as f64 / 1e7)) }
type S = GlobalSystemMediaTransportControlsSession;
pub fn start(t0: Instant) { let (t, r) = std::sync::mpsc::channel(); let _ = TX.set(Mutex::new(t)); small_thread("media", move || { if let Err(e) = run(r, t0) { log(&format!("media: {e}")); } }); }
fn bytes(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    let s = p.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?; let n = s.Size().ok()? as u32; if n == 0 || n > 20 << 20 { return None; }
    let r = DataReader::CreateDataReader(&s).ok()?; r.LoadAsync(n).ok()?.get().ok()?; let mut v = vec![0; n as usize]; r.ReadBytes(&mut v).ok()?; Some(v)
}
#[derive(PartialEq, Debug)]
enum Pic { Later, Same, New, Gone }
/// The cover often comes a moment after the title. Until then the old one stays, or the lock would leave the artwork page at every new song. `last` = the tries are used up; one that comes even later is still taken
fn cover(got: Option<&[u8]>, have: &[u8], last: bool) -> Pic { match got { Some(b) if b != have => Pic::New, Some(_) if last => Pic::Same, None if last && !have.is_empty() => Pic::Gone, _ => Pic::Later } }
#[cfg(test)]
#[test] fn a_late_cover_keeps_the_old_one() { let (old, new) = (&b"old"[..], &b"new"[..]); assert_eq!(cover(None, old, false), Pic::Later); assert_eq!(cover(Some(old), old, false), Pic::Later); assert_eq!(cover(Some(new), old, false), Pic::New); assert_eq!(cover(None, old, true), Pic::Gone); assert_eq!(cover(None, b"", true), Pic::Later); assert_eq!(cover(Some(new), b"", true), Pic::New); assert_eq!(cover(Some(old), old, true), Pic::Same); }
fn run(rx: Receiver<Cmd>, t0: Instant) -> Result<()> {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let man = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
    man.SessionsChanged(&TypedEventHandler::new(|_, _| { cmd(Cmd::Refresh); Ok(()) }))?; man.CurrentSessionChanged(&TypedEventHandler::new(|_, _| { cmd(Cmd::Refresh); Ok(()) }))?;
    let mut subs: Vec<(S, [windows::Foundation::EventRegistrationToken; 3])> = vec![]; let (mut song, mut art): (String, Vec<u8>) = Default::default(); let mut art_try = 0; let mut wait = false; let mut since = 0.0f64; let (mut last, mut name) = (String::new(), String::new()); cmd(Cmd::Refresh);
    loop {
        // the cover often arrives a moment after the title: look again twice
        let c = if art_try > 0 { match rx.recv_timeout(Duration::from_millis(500)) { Ok(c) => c, Err(RecvTimeoutError::Timeout) => { art_try -= 1; Cmd::Refresh } Err(_) => return Ok(()) } } else { match rx.recv() { Ok(c) => c, Err(_) => return Ok(()) } };
        if c == Cmd::Refresh { while let Ok(Cmd::Refresh) = rx.try_recv() {} }
        let all: Vec<S> = man.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
        if all.len() != subs.len() || all.iter().zip(&subs).any(|(a, b)| *a != b.0) {
            for (s, t) in subs.drain(..) { let _ = (s.RemoveMediaPropertiesChanged(t[0]), s.RemovePlaybackInfoChanged(t[1]), s.RemoveTimelinePropertiesChanged(t[2])); }
            for s in &all { let t = [s.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| { cmd(Cmd::Refresh); Ok(()) })), s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| { cmd(Cmd::Refresh); Ok(()) })), s.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| { cmd(Cmd::Refresh); Ok(()) }))]; subs.push((s.clone(), t.map(|t| t.unwrap_or_default()))); }
        }
        let playing = |s: &S| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).map_or(false, |p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
        // with several players: the one on show stays while it plays, and after a pause the buttons still belong to it
        let shown = all.iter().find(|s| !last.is_empty() && s.SourceAppUserModelId().map_or(false, |a| a == last.as_str())); let Some(s) = shown.filter(|s| playing(s)).or_else(|| all.iter().find(|s| playing(s))).or(shown).cloned().or_else(|| man.GetCurrentSession().ok()) else { if !song.is_empty() { song.clear(); art.clear(); send(Ev::Media(None, false)); } art_try = 0; continue };
        match c {
            Cmd::Toggle => { let _ = s.TryTogglePlayPauseAsync(); continue } Cmd::Next => { let _ = s.TrySkipNextAsync(); continue } Cmd::Prev => { let _ = s.TrySkipPreviousAsync(); continue }
            Cmd::Shuffle(on) => { let _ = s.TryChangeShuffleActiveAsync(on); continue } Cmd::Repeat(n) => { let _ = s.TryChangeAutoRepeatModeAsync(windows::Media::MediaPlaybackAutoRepeatMode(n as i32)); continue }
            Cmd::Seek(t) => { let _ = s.TryChangePlaybackPositionAsync((t * 1e7) as i64); continue } Cmd::Refresh => {}
        }
        let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.get()) else { continue }; let Ok((upd, pos, end)) = times(&s) else { continue }; let str = |h: Result<HSTRING>| h.map(|h| h.to_string()).unwrap_or_default();
        let on = playing(&s); let now = t0.elapsed().as_secs_f64();
        let age = (unix() - upd).clamp(0.0, 86400.0); let age = if upd < 1e9 { 0.0 } else { age };
        let info = s.GetPlaybackInfo().ok(); let can = info.as_ref().and_then(|i| i.Controls().ok());
        let shuffle = can.as_ref().and_then(|c| c.IsShuffleEnabled().ok()).filter(|b| *b).map(|_| info.as_ref().and_then(|i| i.IsShuffleActive().ok()).and_then(|v| v.Value().ok()).unwrap_or(false));
        let repeat = can.as_ref().and_then(|c| c.IsRepeatEnabled().ok()).filter(|b| *b).map(|_| info.as_ref().and_then(|i| i.AutoRepeatMode().ok()).and_then(|v| v.Value().ok()).map_or(0, |v| v.0 as u8));
        let app = str(s.SourceAppUserModelId()); if app != last { name = crate::sys::player_name(&app); last = app.clone(); }
        let (title, artist) = (str(p.Title()), str(p.Artist())); let (title, artist) = if app.eq_ignore_ascii_case("ytm-rs.exe") { (title, artist) } else { tidy(&title, &artist) };
        let m = Media { shuffle, repeat, app, player: name.clone(), title, artist, album: str(p.AlbumTitle()), playing: on, pos, end, at: now - age, rate: s.GetPlaybackInfo().and_then(|p| p.PlaybackRate()).and_then(|r| r.Value()).unwrap_or(1.0) };
        if m.title.is_empty() { continue; }
        let key = format!("{}|{}", m.title, m.artist); let new = key != song; if new { song = key; art_try = 4; wait = true; since = unix(); }
        // the times still belong to the song before: count from the change, without an end
        let m = if on && upd < since - 2.0 && m.end > 0.0 && m.pos + age >= m.end { Media { pos: unix() - since, end: 0.0, at: now, ..m } } else { m };
        send(Ev::Media(Some(m), new));
        if wait { let b = bytes(&p); match cover(b.as_deref(), &art, art_try == 0) { Pic::Later => {} Pic::Same => wait = false, Pic::New => { wait = false; art_try = 0; art = b.unwrap_or_default(); send(Ev::Art(Some(art.clone()))); } Pic::Gone => { art.clear(); send(Ev::Art(None)); } } }
    }
}
