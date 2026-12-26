//! Sources run on their own threads and hand results to the window thread, which sleeps until something arrives.
use crate::model::*;
use std::sync::{atomic::{AtomicIsize, Ordering}, mpsc::*, Mutex, OnceLock};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
pub enum Ev { /// how bright the screen is beside an open page, 0 to 1
    Behind(f32),
    /// the song it belongs to, and what plays after it (with the cover once it is there)
    Queue(String, Vec<(crate::queue::Row, Option<Vec<u8>>)>), /// the video wallpaper has its first frame
    Video, /// the glass engine is ready
    Glass, /// an encoder was found: start the recording
    Record, Media(Option<Media>, bool), Art(Option<Vec<u8>>), /// a larger cover for this song
    Cover(String, Vec<u8>), /// the six numbers BitChord shows too; none = over. Its list of songs changed
    Pair(Option<String>), Upcoming, Lines(String, Vec<Line>), Agents(Vec<Agent>), Weather(Weather), Events(Vec<Event>), Note(Note, f64), Mute(bool, f32), Privacy { cam: bool, mic: bool, /// another app records the screen; an app asks where you are
        screen: bool, place: bool, call: Option<String> },
    Ring(String, String), /// the window of a ringing call is gone
    RingEnd, Prog(Prog), ProgGone(String), /// app, title, text, its icon (a picture file)
    /// app, title, text, its icon as a file, and as an HBITMAP
    Toast(String, String, String, Option<Vec<u8>>, isize, crate::work::Back), /// the app took the reply or not
    Sent(bool), Stats(crate::work::Numbers), /// text, its language, the language it is in now; none = no answer
    Translated(u32, Option<(String, String, String)>), /// text found in a picture; a script for the teleprompter; the picture of a file
    Read(u32, String), /// a picture of the screen for the text reader
    Shot(Option<crate::clip::What>), /// a translation did not go where it came from: it is on the clipboard
    /// is it still there?
    NotPasted(bool), /// the selection to translate: which question, the text, which copy
    Picked(u32, Option<crate::clip::What>, u32), Script(String), Thumb(isize), Key(Key), Face(u8), /// Face ID setup: state, directions done, looked straight, picture
    Enroll(u8, u8, bool, Vec<u8>), /// Claude waits for a permission; it was answered elsewhere
    Ask(Ask), AskGone(u32), /// earbuds: name, battery, sound mode (none = not known any more), and whether this is only how they started
    Hear(String, crate::buds::Heard), /// battery of the mouse and whether it charges; none = its receiver is gone
    Mouse(Option<(u8, bool)>), /// something was copied
    /// and the program it came from: its file, its name
    Clip(crate::clip::What, String, String), /// the picture of a program or a file
    Icon(String, isize), /// a file of the shelf: its picture, its size in words
    File(std::path::PathBuf, isize, String), /// what Quick Share brought to this PC, the newest first
    Received(Vec<std::path::PathBuf>), /// the Uninstall page: which question it answers, how far it is, and what was found; a file or folder you chose for it
    Remove(u32, crate::remove::Step, Option<Box<crate::remove::Item>>), Chosen(std::path::PathBuf), /// a program hangs; none = it answers again
    Hung(Option<crate::needs::Hung>), /// which question, and whether it was right
    Password(u32, bool), Call(CallInfo), Quit,
}
pub struct CallInfo { pub who: Option<String>, pub muted: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Lock, Record, Usage, Remind, Translate, Scan, /// Settings saved something: not a key, it never opens a page
    Saved }
static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
pub static MAIN: AtomicIsize = AtomicIsize::new(0);
pub const WM_EV: u32 = WM_APP + 1;
pub fn channel() -> Receiver<Ev> { let (t, r) = channel_(); let _ = TX.set(Mutex::new(t)); r }
fn channel_() -> (Sender<Ev>, Receiver<Ev>) { std::sync::mpsc::channel() }
pub fn send(e: Ev) {
    if let Some(t) = TX.get() { let _ = t.lock().unwrap_or_else(|p| p.into_inner()).send(e); }
    let h = MAIN.load(Ordering::Relaxed); if h != 0 { unsafe { let _ = PostMessageW(HWND(h as _), WM_EV, WPARAM(0), LPARAM(0)); } }
}
