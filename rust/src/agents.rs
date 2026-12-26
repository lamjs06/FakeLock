//! Agent progress. Claude Code and Copilot run `FakeLock.exe --hook <name>` on each hook event; it writes one small JSON file.
//! The app watches that folder.
use crate::{events::*, model::*, util::*};
use serde_json::{json, Value};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, sync::{atomic::{AtomicU32, Ordering::Relaxed}, mpsc, Mutex, OnceLock}, time::Duration};
use windows::{core::w, Win32::{Foundation::*, Storage::FileSystem::*, System::Pipes::*}};
fn base(s: &str) -> String { s.rsplit(['/', '\\']).next().unwrap_or(s).to_string() }
fn lines(v: &Value) -> u32 { v.as_str().map_or(0, |s| if s.is_empty() { 0 } else { s.lines().count() as u32 }) }
/// the file a command writes to, if it says so plainly: "> file", "tee file", "sed -i … file", "Set-Content file"
fn written(c: &str) -> Option<String> {
    let clean = |t: &str| { let t = t.trim_matches(['"', '\'', ';', ')', '(']); let b = base(t); (b.rsplit_once('.').map_or(false, |(a, e)| !a.is_empty() && (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_alphabetic())) && !t.contains(['$', '*', '&', '=', '|'])).then_some(b) }; let mut last = None;
    // what stands in a here-document is text, not a command
    let mut end: Option<String> = None;
    for l in c.lines().take(400) { if let Some(e) = &end { if l.trim_start().starts_with(e.as_str()) { end = None; } continue; } if let Some((_, r)) = l.split_once("<<") { let e: String = r.trim_start_matches(['-', ' ', '\'', '"']).chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect(); if !e.is_empty() { end = Some(e); } } else if l.trim_end().ends_with("@'") || l.trim_end().ends_with("@\"") { end = Some(if l.trim_end().ends_with('\'') { "'@" } else { "\"@" }.into()); } let v: Vec<&str> = l.split_whitespace().collect(); let sed = v.first() == Some(&"sed") && v.iter().any(|t| t.starts_with("-i")); if sed { last = v.last().and_then(|t| clean(t)).or(last); continue; } for (n, t) in v.iter().enumerate() { let next = || v.get(n + 1).and_then(|t| clean(t)); let f = if matches!(*t, ">" | ">>" | "tee" | "Set-Content" | "Out-File" | "-FilePath") { next() } else { None }; last = f.or(last); } } last
}
/// new state after one hook event; None = nothing to show for this tool
pub fn apply(old: &Value, d: &Value, now: f64) -> Option<Value> {
    let mut s = if old.is_object() { old.clone() } else { json!({}) }; let ev = d["hook_event_name"].as_str().unwrap_or(""); let tool = d["tool_name"].as_str().unwrap_or("");
    let tool = match tool { "bash" => "Bash", "powershell" => "PowerShell", "view" => "Read", "edit" => "Edit", "create" => "Write", "glob" => "Glob", "grep" => "Grep", "web_fetch" => "WebFetch", "task" => "Agent", t => t };
    let i = &d["tool_input"]; let f = ["file_path", "notebook_path", "path"].iter().find_map(|k| i[k].as_str()).map(base).unwrap_or_default(); let edit = matches!(tool, "Edit" | "MultiEdit" | "NotebookEdit" | "Write");
    let work = |s: &mut Value, w: &str| s["work"] = json!(w);
    if tool == "mcp__ccd_turn__wrap_up" { if ev == "PreToolUse" && !i["ask"].is_null() { work(&mut s, "input"); s["at"] = json!(now); return Some(s); } return None; }
    let finish = |s: &mut Value| if let Some(a) = s["steps"].as_array_mut() { for x in a { x[1] = json!(true); } };
    match ev {
        // the file it changed last stays, as long as it is the same session
        "UserPromptSubmit" => { let id = d["session_id"].clone(); let f = if s["session"] == id { s["file"].clone() } else { Value::Null }; s = json!({ "work": "working", "since": now, "steps": [], "session": id }); if !f.is_null() { s["file"] = f; } }
        "Notification" => { if d["notification_type"].as_str().map_or(true, |t| t == "permission_prompt") { work(&mut s, "approval") } else { return None } }
        "PermissionRequest" => if tool == "AskUserQuestion" { return None } else { if s["since"].is_null() { s["since"] = json!(now); } work(&mut s, "approval") },
        "Stop" | "SessionEnd" => { if s["work"] == "input" && ev == "Stop" { return None; } work(&mut s, "done"); finish(&mut s); s["saving"] = json!(false); }
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            let pre = ev == "PreToolUse"; if s["since"].is_null() { s["since"] = json!(now); }
            work(&mut s, if pre && tool == "AskUserQuestion" { "input" } else { "working" });
            if edit { s["saving"] = json!(pre); }
            if ev == "PostToolUse" && edit && !f.is_empty() {
                let (mut a, mut r) = (lines(&i["content"]) + lines(&i["new_string"]) + lines(&i["new_source"]), lines(&i["old_string"])); for e in i["edits"].as_array().into_iter().flatten() { a += lines(&e["new_string"]); r += lines(&e["old_string"]); }
                let same = s["file"][0] == json!(f); let g = |n: usize| if same { s["file"][n].as_u64().unwrap_or(0) as u32 } else { 0 }; s["file"] = json!([f, g(1) + a, g(2) + r]);
            }
            // a command can write a file too; how many lines is not known then
            if ev == "PostToolUse" && matches!(tool, "Bash" | "PowerShell") { if let Some(f) = i["command"].as_str().and_then(written) { if s["file"][0] != json!(f) { s["file"] = json!([f, 0, 0]); } } }
            if !pre { finish(&mut s); }
            else {
                let t = match tool { "Bash" | "PowerShell" | "Agent" => i["description"].as_str().unwrap_or("Run a command").to_string(), "Edit" | "MultiEdit" | "NotebookEdit" => format!("Edit {f}"), "Write" => format!("Write {f}"), "Read" => format!("Read {f}"), "Glob" => "Find files".into(), "Grep" => "Search the code".into(), "WebSearch" | "WebFetch" => "Search the web".into(), _ => String::new() };
                if !t.is_empty() { finish(&mut s); let t: String = t.trim().chars().take(80).collect(); if !s["steps"].is_array() { s["steps"] = json!([]); } let a = s["steps"].as_array_mut().unwrap(); a.push(json!([t, false])); if a.len() > 6 { a.remove(0); } }
            }
        }
        _ => return None,
    }
    s["at"] = json!(now); Some(s)
}
/// what a permission is for, in plain text. None: a question, not a yes or no
fn wants(d: &Value) -> Option<(String, String)> {
    let i = &d["tool_input"]; let t = d["tool_name"].as_str()?; if matches!(t, "AskUserQuestion" | "ExitPlanMode" | "") { return None; }
    // a command as it is, and everything else that goes with it; other tools show all they were given
    let what = match (t, i["command"].as_str()) { ("Bash" | "PowerShell", Some(c)) => { let mut o = i.as_object().cloned().unwrap_or_default(); for k in ["command", "description", "timeout"] { o.remove(k); } if o.is_empty() { c.to_string() } else { format!("{c}  {}", Value::Object(o)) } } _ => i.to_string() };
    // nothing may hide in it: a new line shows as a sign, and characters that turn text around are dropped
    let what = what.trim().chars().map(|c| if c == '\n' { '⏎' } else { c }).filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).take(2000).collect();
    let at = base(d["cwd"].as_str().unwrap_or("").trim_end_matches(['/', '\\'])); let t = t.trim_start_matches("mcp__").replace("__", "  "); Some((if at.is_empty() { t } else { format!("{t}  ·  {at}") }, what))
}
const PIPE: &str = r"\\.\pipe\FakeLockAsk";
/// asks the lock screen. None: the fake lock is not up, or it was opened first. Then Claude's own question decides
fn ask_lock(d: &Value) -> Option<bool> {
    let (tool, what) = wants(d)?; let mut f = std::fs::OpenOptions::new().read(true).write(true).open(PIPE).ok()?; writeln!(f, "{}", json!({ "tool": tool, "what": what })).ok()?;
    let mut s = String::new(); f.read_to_string(&mut s).ok(); match s.as_str() { "allow" => Some(true), "deny" => Some(false), _ => None }
}
fn waiting() -> &'static Mutex<HashMap<u32, mpsc::Sender<Option<bool>>>> { static W: OnceLock<Mutex<HashMap<u32, mpsc::Sender<Option<bool>>>>> = OnceLock::new(); W.get_or_init(Default::default) }
pub fn answer(id: u32, ok: Option<bool>) { if let Some(t) = waiting().lock().unwrap().remove(&id) { let _ = t.send(ok); } }
/// The hook of a Claude session connects here. Only while the fake lock is up; every other end (opened, crash, answered in Claude) gives no answer.
/// shortcut: a question that came before the lock has no button, because its hook already left; keep the hooks waiting when that is missed
pub fn serve() {
    small_thread("asks", || { let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE; loop { unsafe {
        let h = CreateNamedPipeW(w!(r"\\.\pipe\FakeLockAsk"), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 4096, 65536, 0, None);
        if h.is_invalid() { log("asks: the pipe is taken"); return; } first = FILE_FLAGS_AND_ATTRIBUTES(0);
        if ConnectNamedPipe(h, None).is_err() && GetLastError() != ERROR_PIPE_CONNECTED { let _ = CloseHandle(h); continue; }
        if !crate::sys::LOCKED.load(Relaxed) { let _ = CloseHandle(h); continue; } let h = h.0 as isize; small_thread("ask", move || one(h));
    } } });
}
fn one(h: isize) {
    use std::os::windows::io::FromRawHandle; static ID: AtomicU32 = AtomicU32::new(1); let f = unsafe { std::fs::File::from_raw_handle(h as _) }; let mut l = String::new();
    if BufReader::new((&f).take(1 << 20)).read_line(&mut l).is_err() { return; } let Ok(v) = serde_json::from_str::<Value>(&l) else { return }; let (Some(tool), Some(what)) = (v["tool"].as_str(), v["what"].as_str()) else { return };
    let id = ID.fetch_add(1, Relaxed); let (tx, rx) = mpsc::channel(); waiting().lock().unwrap().insert(id, tx); send(Ev::Ask(Ask { id, tool: tool.chars().take(60).collect(), what: what.into() }));
    let a = loop { match rx.recv_timeout(Duration::from_millis(250)) { Ok(a) => break a, Err(mpsc::RecvTimeoutError::Disconnected) => break None, Err(_) => if !crate::sys::LOCKED.load(Relaxed) || unsafe { PeekNamedPipe(HANDLE(h as _), None, 0, None, None, None) }.is_err() { break None } } };
    waiting().lock().unwrap().remove(&id); if let Some(ok) = a { let _ = (&f).write_all(if ok { b"allow" } else { b"deny" }); unsafe { let _ = FlushFileBuffers(HANDLE(h as _)); } } send(Ev::AskGone(id));
}
/// `--approve on|off`: the entry in Claude Code's settings that lets the lock screen answer. Only the owner turns it on; the old file is kept
pub fn approve(on: bool) {
    let p = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".claude").join("settings.json"); let Some(mut v) = read_json(&p) else { return log("approve: settings.json could not be read; nothing changed") };
    if !approve_entry(&mut v, on, &std::env::current_exe().unwrap_or_default().to_string_lossy().replace('\\', "/")) { return log("approve: nothing to change"); }
    let t = p.with_extension("json.fakelock-tmp"); let ok = std::fs::copy(&p, p.with_file_name(format!("settings.json.before-approve-{:.0}", unix()))).is_ok() && serde_json::to_string_pretty(&v).map_or(false, |s| std::fs::write(&t, s).is_ok()) && std::fs::rename(&t, &p).is_ok();
    log(&format!("approve {}: {}", if on { "on" } else { "off" }, if ok { "done" } else { "failed" }));
}
fn approve_entry(v: &mut Value, on: bool, exe: &str) -> bool {
    let ours = |m: &Value| m["hooks"].as_array().map_or(false, |h| h.iter().any(|h| h["command"].as_str().map_or(false, |c| c.contains("FakeLockR.exe"))));
    if !v.is_object() || (!v["hooks"].is_null() && !v["hooks"].is_object()) { return false; } let had = v["hooks"]["PermissionRequest"].as_array().map_or(false, |a| a.iter().any(ours)); if had == on { return false; }
    let list = &mut v["hooks"]["PermissionRequest"]; if on { if !list.is_array() { *list = json!([]); } list.as_array_mut().unwrap().push(json!({ "hooks": [{ "type": "command", "command": format!("\"{exe}\" --hook claude"), "timeout": 3600 }] })); }
    else { list.as_array_mut().unwrap().retain(|m| !ours(m)); if list.as_array().unwrap().is_empty() { v["hooks"].as_object_mut().unwrap().remove("PermissionRequest"); } } true
}
pub fn hook(name: &str, event: Option<String>) {
    let mut b = String::new(); let _ = std::io::stdin().take(16 << 20).read_to_string(&mut b); let mut d = serde_json::from_str::<Value>(b.trim_start_matches('\u{feff}')).ok().filter(|v| v.is_object()).unwrap_or(json!({})); if let (true, Some(e)) = (d["hook_event_name"].is_null(), event) { d["hook_event_name"] = json!(e); }
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); let p = agents_dir().join(format!("{name}.json")); let _ = std::fs::create_dir_all(agents_dir());
    if let Some(mut s) = apply(&read_json(&p).unwrap_or_default(), &d, unix()) { if let Some(n) = d["transcript_path"].as_str().filter(|_| name == "claude").and_then(|t| tokens(std::path::Path::new(t))) { s["tokens"] = json!(n); } let t = p.with_extension(format!("{}.tmp", std::process::id())); if std::fs::write(&t, s.to_string()).is_ok() { let _ = std::fs::rename(t, &p); } }
    if name != "claude" || d["hook_event_name"] != "PermissionRequest" { return; } let Some(ok) = ask_lock(&d) else { return };
    let mut a = json!({ "behavior": if ok { "allow" } else { "deny" } }); if !ok { a["message"] = json!("Denied on the lock screen"); } println!("{}", json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": a } }));
    if let Some(mut s) = read_json(&p) { s["work"] = json!("working"); let _ = std::fs::write(&p, s.to_string()); }
}
/// all tokens of a Claude session, from its own file on this PC. It reads only what is new since the last time
fn tokens(file: &std::path::Path) -> Option<u64> {
    let keep = agents_dir().join("claude-tokens.json"); let mut all = read_json(&keep).filter(|v| v.is_object()).unwrap_or(json!({})); let k = file.to_string_lossy().to_string(); let map = all.as_object_mut()?;
    let old = map.shift_remove(&k).unwrap_or_default(); let mut f = std::fs::File::open(file).ok()?; let v = count(&old, &mut f)?; let n = v["n"].as_u64();
    map.insert(k, v); while map.len() > 8 { let first = map.keys().next()?.clone(); map.shift_remove(&first); }
    let t = keep.with_extension(format!("{}.tmp", std::process::id())); if std::fs::write(&t, all.to_string()).is_ok() { let _ = std::fs::rename(t, &keep); } n
}
/// one answer is written on several lines, each with the same id and the numbers so far: only the last of them counts
fn count(old: &Value, f: &mut (impl Read + std::io::Seek)) -> Option<Value> {
    let end = f.seek(std::io::SeekFrom::End(0)).ok()?; let at = old["at"].as_u64().filter(|a| *a <= end).unwrap_or(0); let old = if at == 0 { &Value::Null } else { old };
    let (mut n, mut id, mut part) = (old["n"].as_u64().unwrap_or(0), old["id"].as_str().unwrap_or("").to_string(), old["part"].as_u64().unwrap_or(0));
    f.seek(std::io::SeekFrom::Start(at)).ok()?; let mut b = vec![]; f.read_to_end(&mut b).ok()?; let whole = b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
    for l in b[..whole].split(|c| *c == b'\n').filter(|l| l.windows(7).any(|w| w == b"\"usage\"")) {
        let Ok(v) = serde_json::from_slice::<Value>(l) else { continue }; if v["type"] != "assistant" { continue } let (m, u) = (&v["message"], &v["message"]["usage"]); if !u.is_object() { continue }
        let sum = ["input_tokens", "output_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"].iter().map(|k| u[k].as_u64().unwrap_or(0)).sum(); let i = m["id"].as_str().unwrap_or("");
        if !i.is_empty() && i == id { n -= part.min(n); } n += sum; part = sum; id = i.to_string();
    }
    Some(json!({ "at": at + whole as u64, "n": n, "id": id, "part": part }))
}
fn usage(id: &str) -> Vec<(String, f32)> {
    let Some(v) = read_json(&agents_dir().join(format!("{id}-usage.json"))) else { return vec![] };
    if let Some(r) = v["rows"].as_array() { return r.iter().filter_map(|r| Some((r["label"].as_str()?.trim_end_matches('…').to_string(), r["left"].as_f64()? as f32))).collect(); }
    [("five_hour", "5 hours"), ("seven_day", "Week")].iter().filter_map(|(k, l)| Some((l.to_string(), 100.0 - v["rate_limits"][k]["used_percentage"].as_f64()? as f32))).collect()
}
/// Claude Code's status line: keeps the usage numbers and prints a short line
pub fn status_line() {
    let mut b = String::new(); let _ = std::io::stdin().take(4 << 20).read_to_string(&mut b); let Ok(v) = serde_json::from_str::<Value>(&b) else { return };
    if v["rate_limits"].is_object() { let _ = std::fs::create_dir_all(agents_dir()); let _ = std::fs::write(agents_dir().join("claude-usage.json"), json!({ "rate_limits": v["rate_limits"] }).to_string()); }
    println!("{}", v["model"]["display_name"].as_str().unwrap_or("Claude"));
}
pub fn read() -> Vec<Agent> {
    [("claude", "Claude"), ("copilot", "Copilot"), ("antigravity", "Antigravity")].iter().filter_map(|(id, name)| {
        let v = read_json(&agents_dir().join(format!("{id}.json"))); let u = usage(id); if v.is_none() && u.is_empty() { return None; } let v = v.unwrap_or_default();
        let at = v["at"].as_f64().unwrap_or(0.0); let mut work = match v["work"].as_str() { Some("working") => Work::Working, Some("approval") => Work::Approval, Some("input") => Work::Input, _ => Work::Done };
        if unix() - at > if work == Work::Working { 900.0 } else { 7200.0 } { work = Work::Done; }   // the agent was closed without a Stop event
        Some(Agent { id: id.to_string(), name: name.to_string(), work, since: v["since"].as_f64().unwrap_or(0.0), saving: v["saving"] == true, usage: u, tokens: v["tokens"].as_u64(), 
            steps: v["steps"].as_array().map_or(vec![], |a| a.iter().map(|s| (s[0].as_str().unwrap_or("").to_string(), s[1] == true)).collect()), file: v["file"][0].as_str().map(|f| (f.to_string(), v["file"][1].as_u64().unwrap_or(0) as u32, v["file"][2].as_u64().unwrap_or(0) as u32)) })
    }).collect()
}
pub fn start() { let _ = std::fs::create_dir_all(agents_dir()); send(Ev::Agents(read())); watch_dir(agents_dir(), false, 60, || send(Ev::Agents(read()))); }
/// Copilot's and Antigravity's limits, asked only when the page opens
pub fn refresh_usage() { let _ = hidden(std::process::Command::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(data_dir().join("agents").join("agent-usage.ps1")).arg("-Dir").arg(agents_dir())).spawn(); }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tokens_are_counted_once() {
        let l = |id: &str, a: u64, o: u64| json!({ "type": "assistant", "message": { "id": id, "usage": { "input_tokens": a, "cache_read_input_tokens": 1000, "output_tokens": o } } }).to_string() + "\n";
        let mut s = l("a", 5, 1) + "{\"type\":\"user\",\"text\":\"\\\"usage\\\"\"}\n" + &l("a", 5, 9) + "{\"half"; let v = count(&Value::Null, &mut std::io::Cursor::new(&s)).unwrap(); assert_eq!(v["n"], 1014);
        s.truncate(s.len() - 6); s += &l("a", 5, 20); s += &l("b", 7, 3); let v = count(&v, &mut std::io::Cursor::new(&s)).unwrap(); assert_eq!(v["n"], 1025 + 1010);
        assert_eq!(count(&v, &mut std::io::Cursor::new(&l("c", 1, 1))).unwrap()["n"], 1002); // a shorter file is a new one
        assert_eq!([940, 85_400, 999_600, 3_140_000, 31_200_000].map(crate::model::short_count), ["940", "85K", "1.0M", "3.1M", "31M"]);
    }
#[test] fn a_command_that_writes() {
        for (c, f) in [("cat > src/a.rs <<'E'", Some("a.rs")), ("sed -i 's/a/b/' \"C:/x y/b.toml\"", Some("b.toml")), ("cargo build 2>&1 | grep error", None), ("echo hi > /dev/null", None), ("ls -la", None), ("x | Out-File -FilePath out.txt", Some("out.txt")), ("if a > 3: pass", None), ("awk '$3 > 0.5' data", None), ("python - <<'E'\nif a > b.c: x\nE\necho 1 > d.log", Some("d.log")), ("python - <<'E'\nif a > b.c: x\nE", None)] { assert_eq!(written(c).as_deref(), f, "{c}"); }
        let ev = |s: &Value, e: &str, t: &str, i: Value| apply(s, &json!({ "hook_event_name": e, "tool_name": t, "tool_input": i, "session_id": "a" }), 1.0).unwrap(); let s = ev(&Value::Null, "UserPromptSubmit", "", Value::Null); let s = ev(&s, "PostToolUse", "Edit", json!({ "file_path": "/x/a.rs", "old_string": "a", "new_string": "a\nb" })); assert_eq!(s["file"], json!(["a.rs", 2, 1])); let s = ev(&s, "UserPromptSubmit", "", Value::Null); assert_eq!(s["file"], json!(["a.rs", 2, 1]), "the same session goes on");
        let t = apply(&s, &json!({ "hook_event_name": "UserPromptSubmit", "session_id": "b" }), 2.0).unwrap(); assert!(t["file"].is_null()); let s = ev(&s, "PostToolUse", "Bash", json!({ "command": "echo x > b.txt" })); assert_eq!(s["file"], json!(["b.txt", 0, 0]));
    }
        #[test] fn hook_sequence() {
        let e = |s: &Value, d: Value| apply(s, &d, 1.0).unwrap_or(s.clone()); let mut s = e(&Value::Null, json!({"hook_event_name": "UserPromptSubmit"}));
        s = e(&s, json!({"hook_event_name": "PreToolUse", "tool_name": "Read", "tool_input": {"file_path": "C:\\a\\Notes.md"}})); assert_eq!(s["steps"], json!([["Read Notes.md", false]]));
        s = e(&s, json!({"hook_event_name": "PreToolUse", "tool_name": "Edit", "tool_input": {"file_path": "a/b.rs"}})); assert_eq!(s["saving"], true); assert_eq!(s["steps"][0][1], true);
        s = e(&s, json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "a/b.rs", "old_string": "x", "new_string": "x\ny\nz"}})); assert_eq!((&s["file"], &s["saving"]), (&json!(["b.rs", 3, 1]), &json!(false)));
        s = e(&s, json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {}})); assert_eq!(s["work"], "input"); s = e(&s, json!({"hook_event_name": "Stop"})); assert_eq!(s["work"], "input");
        s = e(&s, json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion", "tool_input": {}})); assert_eq!(s["work"], "working"); s = e(&s, json!({"hook_event_name": "Stop"})); assert_eq!(s["work"], "done");
    }
    #[test] fn a_permission_without_a_start_counts_from_now() { let d = json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash"}); let s = apply(&Value::Null, &d, 7.0).unwrap(); assert_eq!((&s["work"], &s["since"]), (&json!("approval"), &json!(7.0))); }
    #[test] fn what_a_permission_is_for() {
        let w = |t: &str, i: Value| wants(&json!({ "tool_name": t, "tool_input": i, "cwd": "C:\\a\\Proj" })); let is = |a: &str, b: &str| Some((format!("{a}  ·  Proj"), b.to_string()));
        assert_eq!(w("Bash", json!({"command": "ls\nrm x\u{202e}", "description": "List"})), is("Bash", "ls⏎rm x")); assert_eq!(w("Bash", json!({"command": "ls", "dangerouslyDisableSandbox": true})), is("Bash", "ls  {\"dangerouslyDisableSandbox\":true}"));
        assert_eq!(w("mcp__mail__send", json!({"url": "a", "body": "b"})), is("mail  send", "{\"url\":\"a\",\"body\":\"b\"}")); assert_eq!(w("AskUserQuestion", json!({})), None);
    }
    #[test] fn the_approve_entry_comes_and_goes() {
        let start = json!({ "model": "x", "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "mine" }] }], "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "mine" }] }] } }); let mut v = start.clone();
        assert!(approve_entry(&mut v, true, "C:/x/FakeLockR.exe") && !approve_entry(&mut v, true, "C:/x/FakeLockR.exe")); assert_eq!(v["hooks"]["PermissionRequest"][1]["hooks"][0]["command"], "\"C:/x/FakeLockR.exe\" --hook claude"); assert!(approve_entry(&mut v, false, "")); assert_eq!(v, start);
        let mut e = json!({}); assert!(approve_entry(&mut e, true, "C:/x/FakeLockR.exe")); assert!(approve_entry(&mut e, false, "")); assert_eq!(e, json!({ "hooks": {} }));
    }
}
