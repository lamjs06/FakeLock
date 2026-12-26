//! The language of the island and the lock: English, or Simplified Chinese. `tr` takes the English text, so a missing line shows English.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
static ZH: AtomicBool = AtomicBool::new(false);
pub fn zh() -> bool { ZH.load(Relaxed) }
/// "lang" of style.json, set by the welcome tour and Settings; without it the language of Windows
pub fn set(style: &serde_json::Value) { ZH.store(match style["lang"].as_str() { Some(l) => l == "zh", None => matches!(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }, 0x0804 | 0x1004) }, Relaxed); }
pub fn tr(s: &str) -> &str { if zh() { han(s).unwrap_or(s) } else { s } }
/// a step of an agent: "Read notes.txt". Its own words stay as they are
pub fn step(s: &str) -> String {
    if !zh() { return s.into(); }
    match s.split_once(' ') { Some((v, f)) if !f.contains(' ') && f.contains('.') => match v { "Edit" => format!("编辑 {f}"), "Write" => format!("写入 {f}"), "Read" => format!("读取 {f}"), _ => s.into() }, _ => tr(s).into() }
}
const DAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
pub fn day(i: usize) -> String { if zh() { format!("周{}", DAYS[i]) } else { crate::model::DAYS[i].into() } }
pub fn day1(i: usize) -> &'static str { if zh() { DAYS[i] } else { &crate::model::DAYS[i][..1] } }
/// `mo` is 1 to 12
pub fn month(mo: u32) -> String { if zh() { format!("{mo}月") } else { crate::model::MONTHS[mo.max(1) as usize - 1].into() } }
/// "Dec 24"
pub fn date(mo: u32, d: u32) -> String { if zh() { format!("{mo}月{d}日") } else { format!("{} {d}", month(mo)) } }
/// "24 Dec"
pub fn date2(mo: u32, d: u32) -> String { if zh() { date(mo, d) } else { format!("{d} {}", month(mo)) } }
/// "Thu 24 Dec"
pub fn full(wd: usize, mo: u32, d: u32) -> String { if zh() { format!("{} {}", date(mo, d), day(wd)) } else { format!("{} {}", day(wd), date2(mo, d)) } }
fn han(s: &str) -> Option<&'static str> { Some(match s {
    // calls, music
    "Incoming" => "来电", "Ended" => "已结束", "Call ended" => "通话已结束", "Nothing playing" => "未在播放", "No synced lyrics for this song" => "这首歌没有同步歌词", "Playing Next" => "接下来播放", "Continue Playing" => "继续播放", "Open the music app" => "打开音乐应用",
    // agents and progress
    "Progress" => "进度", "No agent is working" => "没有正在工作的智能体", "Finished" => "已完成", "Needs your approval" => "需要你批准", "Waiting for your answer" => "等待你回答", "Working on your task" => "正在处理你的任务", "Saved" => "已保存", "Saving…" => "正在保存…",
    "Answer" => "回答", "Approve" => "批准", "Done" => "完成", "Run a command" => "运行命令", "Find files" => "查找文件", "Search the code" => "搜索代码", "Search the web" => "搜索网页", "Downloading" => "正在下载", "Downloaded" => "已下载", "Copying" => "正在复制", "Quick Share" => "快速分享", "Week" => "本周",
    "Too long to show here. Answer it in Claude." => "内容太长，请在 Claude 中回答。", "Show with Face ID" => "用面容 ID 显示", "Unlock to answer" => "解锁后回答", "Deny" => "拒绝", "Allow" => "允许", "Needs approval" => "需要批准", "Needs your input" => "需要你输入",
    // Duolingo, Quick Share, the box of an agent
    "Time for your lesson" => "该学习啦", "Well done" => "做得好", "See you tomorrow" => "明天见", "Open" => "打开", "Done today" => "今天已完成", "Received" => "已接收", "Working…" => "正在工作…", "Waiting" => "等待中",
    // the Uninstall page
    "Uninstall" => "卸载", "Drop an app to uninstall" => "拖入要卸载的应用", "Or a folder. You confirm before it goes." => "也可以拖入文件夹。你确认之前不会删除任何内容。", "Choose app…" => "选取应用…", "Choose folder…" => "选取文件夹…", "Choose an app to uninstall" => "选取要卸载的应用", "Choose a folder to delete" => "选取要删除的文件夹", "Finding its size and what runs" => "正在计算大小并查找正在运行的程序",
    "Its uninstaller does not work. Drop its folder instead" => "它的卸载程序无法使用。请改为拖入它的文件夹", "It belongs to an installed app. Uninstall that app instead" => "它属于已安装的应用，请卸载该应用", "Other apps are in its folder too. Its own uninstaller decides what goes." => "它的文件夹里还有其他应用。由它自己的卸载程序决定删除哪些内容。", "App data with settings and saves" => "应用数据，含设置和存档", "Files of a Windows user or of apps" => "Windows 用户或应用的文件", "Windows does not say how much the Recycle Bin of this drive takes, and this is a lot. It stays" => "Windows 没有说明此驱动器回收站的上限，而此内容较大，所以没有删除", "Windows did not say how full the Recycle Bin is, so it stays" => "Windows 没有说明回收站的使用情况，所以没有删除", "Some folders in it cannot be read, so its size is not known. It stays" => "其中有些文件夹无法读取，大小未知，所以没有删除", "Its uninstaller closed, but Windows still lists the app. It may still be at work" => "它的卸载程序已关闭，但 Windows 仍列出该应用。它可能仍在运行", "This folder is part of it. The whole app goes, with its own uninstaller." => "这个文件夹是它的一部分。整个应用将由它自己的卸载程序卸载。", "Its own uninstaller opens." => "将打开它自己的卸载程序。", "You can put it back until you empty the bin" => "清空回收站前都可以放回", "It may ask you to save" => "它可能会问你是否保存", "If you force it, what is not saved is lost." => "强制结束会丢失未保存的内容。", "Moving to the Recycle Bin…" => "正在移到回收站…", "Follow the steps in its window" => "请按照其窗口中的步骤操作",
    "Empty the Recycle Bin to free the space, or put it back." => "清空回收站即可释放空间，也可以放回。", "It is back" => "已放回", "End task" | "End tasks" => "结束任务", "Move to Recycle Bin" => "移到回收站", "Force End" => "强制结束", "Put Back" => "放回", "Open bin" => "打开回收站", "Installed apps" => "已安装的应用", "Stop waiting" => "不再等待", "OK" => "好",
    "Windows or your own files need this folder" => "Windows 或你的文件需要这个文件夹", "Something still uses it" => "仍有程序在使用它", "It does not fit into the Recycle Bin, so it stays" => "回收站放不下，所以没有删除", "The Recycle Bin is too full for it. Empty it first" => "回收站剩余空间不够，请先清空", "PlayIsland is uninstalled in its Settings" => "请在 PlayIsland 的设置中卸载它", "Windows knows no uninstaller for it" => "Windows 没有它的卸载程序", "It is only a link to another folder" => "这只是指向另一个文件夹的链接",
    "It is not on this PC" => "它不在这台电脑上", "Installed apps are in it. Uninstall them first" => "其中有已安装的应用，请先卸载它们", "Windows did not let it close" => "Windows 不允许关闭它", "Its uninstaller did not start" => "它的卸载程序没有启动", "Something with this name is there again" => "那里又有同名的内容", "It is not in the Recycle Bin any more" => "它已不在回收站中",
    "More than one" => "多个项目", "Drop one app or folder at a time" => "请一次拖入一个应用或文件夹", "Uninstalled" => "已卸载", "In the Recycle Bin" => "已在回收站中", "Did not close" => "没有关闭", "Not removed" => "未删除", "Not put back" => "未放回", "Use Restore in the Recycle Bin instead" => "请在回收站中使用“还原”", "It is gone, but Windows did not say where to. Look in the Recycle Bin" => "它已不在原处，但 Windows 没有说明去向。请查看回收站",
    // the switches above the tools
    "Folder" => "文件夹", "Not found" => "找不到",
    "Edit" => "编辑",
    // the clipboard page
    "All" => "全部", "Colors" => "颜色", "Links" => "链接", "Images" => "图片", "Code" => "代码", "Color" => "颜色", "Link" => "链接", "Image" => "图片", "Text" => "文字", "Nothing of this kind yet" => "还没有这类内容",
    // calendar
    "All day" => "全天", "Tomorrow" => "明天", "No events coming up" => "近期没有日程", "No events" => "没有日程", "No more events today" => "今天没有其他日程", "New event" => "新建日程",
    // tray, clipboard, tools
    "What you copy shows here" => "你拷贝的内容会显示在这里", "Press one to copy it again" => "点按即可再次拷贝", "Clear" => "清除", "Drop files here" => "将文件拖到这里", "On" => "打开", "Awake" => "保持唤醒", "Stay Awake" => "保持唤醒", "Focus 25" => "专注 25", "Same number in BitChord? Click" => "与 BitChord 数字相同？点按", "BitChord is connected" => "已连接 BitChord", "Break" => "休息", "Teleprompter" => "提词器", "KeyWipe" => "清洁模式", "Translate" => "翻译", "Notes" => "备忘录", "Text Capture" => "文字识别", "System Stats" => "系统状态", "Breather" => "休息提醒", "Edit Home" => "编辑主页", "Add widgets" => "添加小组件", "Only the first 4,500 letters" => "仅前 4,500 个字符", "No picture to read" => "没有可读取的图片", "Something else was copied" => "剪贴板内容已改变", "Cleaning did not start" => "未能开始清洁", "Windows did not allow it" => "Windows 不允许", "Not replaced" => "未替换", "Paste it with Ctrl + V" => "请用 Ctrl + V 粘贴", "Another program holds the clipboard" => "剪贴板被其他程序占用", "Your notes cannot be read now. Trying again…" => "现在无法读取备忘录，正在重试…", "Write something down" => "写点什么", "now" => "现在", "Sent" => "已发送", "Copied. Paste it in the app" => "已拷贝，请在应用中粘贴", "Reply" => "回复", "Shelf" => "文件架", "Copy your script, then press Paste" => "先拷贝稿子，再点按粘贴", "Clean now" => "可以清洁了", "Unlocks by itself" => "到时自动解锁", "Keys are locked" => "键盘已锁定", "Stop" => "停止", "Keyboard" => "键盘", "Touchpad" => "触控板", "Screen" => "屏幕", "Start cleaning" => "开始清洁", "Pair BitChord to see what comes next: Settings, Lock Screen, Music, Connect" => "配对 BitChord 后可查看接下来的歌曲：设置、锁定屏幕、音乐、连接", "Nothing comes next, or this app does not say" => "没有接下来的歌曲，或此应用不提供列表", "Type, or select text and press Ctrl+Alt+T" => "在此输入，或选中文字后按 Ctrl + Alt + T", "Translating" => "正在翻译", "No answer. Check the internet" => "没有回应，请检查网络", "Copy" => "拷贝", "Replace" => "替换", "Reading" => "正在识别", "No text found" => "没有找到文字", "Again" => "重试", "High" => "高", "Busy" => "繁忙", "Normal" => "正常", "Peak" => "峰值", "Average" => "平均", "Used" => "已用", "Free" => "可用", "Now" => "现在", "Charging" => "正在充电", "On battery" => "使用电池", "Disk" => "磁盘", "Network" => "网络", "Battery" => "电池", "Eyes" => "眼睛", "Stretch" => "活动", "Water" => "喝水", "Look 6 m away for 20 seconds" => "看 6 米外的地方 20 秒", "Stand up and move for a minute" => "站起来活动一分钟", "Drink a glass of water" => "喝一杯水", "Focus" => "专注", "Record" => "录屏", "Recording" => "正在录屏", "Timer" => "计时器", "Start" => "开始", "Import" => "导入", "Paste" => "粘贴", "Set up" => "设置", "Plain" => "纯文本", "Eye rest" => "护眼", "Next break" => "下次休息", "Paused" => "已暂停", "Break now" => "现在休息", "Turn on" => "开启", "Calendar" => "日历", "Lock" => "锁定",
    // what needs you
    "Copy code" => "拷贝验证码", "Reminder" => "提醒", "Join" => "加入", "Snooze" => "稍后提醒", "Cancel" => "取消", "Close App" => "关闭应用", "Close…" => "关闭…", "Unsaved work will be lost" => "未保存的内容将丢失", "Not responding" => "没有响应", "Wait" => "等待", "Couldn't close" => "无法关闭",
    "Call mom 6pm" => "下午6点给妈妈打电话", "6pm, in 20 min, tomorrow 9am" => "下午6点、20分钟后、明天上午9点", "Add a time: 6pm, in 20 min" => "请加上时间：下午6点、20分钟后", "Enter to save" => "按回车键保存", "Take a break" => "休息一下", "Recording needs ffmpeg" => "录屏需要 ffmpeg", "Recording failed" => "录屏失败",
    // earbuds
    "Off" => "关闭", "ANC" => "降噪", "ANC off" => "降噪关闭", "Ambient" => "环境音", "Adaptive" => "自适应", "Noise Control Off" => "噪声控制关闭", "Noise Cancelling" => "主动降噪", "Ambient Sound" => "环境音", "Case" => "充电盒", "Buds" => "耳机", "PC" => "电脑", "No battery to show" => "没有可显示的电量", "L" => "左", "R" => "右", "Mouse" => "鼠标", "Listening Mode" => "聆听模式", "Wear your buds to switch" => "戴上耳机才能切换", "Connected" => "已连接", "Disconnected" => "已断开",
    // lock
    "Good" => "优", "Moderate" => "良", "Sensitive" => "轻度污染", "Unhealthy" => "中度污染", "Very bad" => "重度污染", "Checking…" => "正在验证…", "Enter Password" => "输入密码", "Wrong password" => "密码错误", "Password file cannot be read" => "无法读取密码文件", "Password file is damaged" => "密码文件已损坏", "Press any key to open" => "按任意键打开", "Enter Password, or click the island for Face ID" => "输入密码，或点按灵动岛使用面容 ID", "Looking for your face…" => "正在识别面容…",
    "Not recognised. Click the island to try again, or type your password" => "无法识别。点按灵动岛重试，或输入密码", "Mostly clear" => "大致晴朗", "Partly cloudy" => "局部多云", "Cloudy" => "多云", "Drizzle" => "毛毛雨", "Fog" => "雾", "Rain" => "雨", "Snow" => "雪", "Storm" => "雷暴",
    // messages
    "Caps On" => "大写开", "Caps Off" => "大写关", "Numbers" => "数字", "Arrows" => "方向键", "Shortcuts" => "快捷键", "Touchpad on" => "触控板开", "Touchpad off" => "触控板关", "Camera On" => "摄像头开", "Camera Off" => "摄像头关", "Mic On" => "麦克风开", "Mic Off" => "麦克风关", "Copied" => "已拷贝", "Silent" => "静音", "Ring" => "响铃",
    "Quiet" => "安静", "Balance" => "均衡", "Performance" => "性能", "Extreme" => "极致", "Custom" => "自定义", "Aurora" => "极光", "Purple" => "紫色", "Blue" => "蓝色", "Cyan" => "青色", "Orange" => "橙色", "Light" => "灯光", "Low Battery" => "电量不足", "Mouse Battery" => "鼠标电量", "Back online" => "已联网", "No internet" => "无网络",
    "Position your face in the circle" => "将面部置于圆圈内", "Move your head slowly up, right, down and left to complete the circle" => "缓慢地向上、右、下、左转动头部，完成圆圈", "Face ID is set up" => "面容 ID 已设置", "Face ID could not be set up" => "无法设置面容 ID",
    _ => return None }) }
/// Chinese words for a time become the English ones that the reminder reader knows: "明天下午3点开会" is " tomorrow  15:00 开会". None = a day it cannot name
pub fn times(text: &str, today: i64) -> Option<String> {
    #[derive(Clone, Copy, PartialEq)] enum Part { Am, Noon, Pm, Eve }
    use Part::*; const W: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    let c: Vec<char> = text.chars().map(|c| match c { '：' => ':', '，' | '。' | '、' => ' ', '點' => '点', '後' => '后', '鐘' => '钟', '時' => '时', '週' => '周', c => c }).collect();
    let is = |i: usize, w: &str| w.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    // a number and how many characters it takes: 20, 六, 十二, 三十
    let num = |i: usize| -> Option<(i64, usize)> {
        let n = c[i.min(c.len())..].iter().take_while(|x| x.is_ascii_digit()).count(); if n > 0 { return c[i..i + n].iter().collect::<String>().parse().ok().map(|v| (v, n)); }
        let d = |i: usize| c.get(i).and_then(|x| if *x == '两' { Some(2) } else { "一二三四五六七八九".chars().position(|y| y == *x).map(|p| p as i64 + 1) });
        let (a, k) = d(i).map_or((1, 0), |v| (v, 1)); if c.get(i + k) == Some(&'十') { let e = d(i + k + 1); Some((a * 10 + e.unwrap_or(0), k + 1 + e.is_some() as usize)) } else if k == 1 { Some((a, 1)) } else { None }
    };
    let (mut o, mut i, mut part) = (String::new(), 0, None::<Part>);
    while i < c.len() {
        if ["大后天", "下周", "下个周", "下星期", "下个星期", "下礼拜", "下个月"].iter().any(|w| is(i, w)) { return None; }
        if let Some((w, e, p)) = [("明天", "tomorrow", None), ("明早", "tomorrow", Some(Am)), ("明晚", "tomorrow", Some(Eve)), ("今天", "today", None), ("今早", "today", Some(Am)), ("今晚", "tonight", Some(Eve)), ("后天", W[(today + 5).rem_euclid(7) as usize], None)].into_iter().find(|x| is(i, x.0)) { o += &format!(" {e} "); if p.is_some() { part = p; } i += w.chars().count(); if part == Some(Eve) && is(i, "上") { i += 1; } continue; }
        if let Some(n) = ["周", "星期", "礼拜"].iter().find(|w| is(i, w)).map(|w| w.chars().count()) { if let Some(d) = c.get(i + n).and_then(|x| "一二三四五六日".chars().position(|y| y == *x).or((*x == '天').then_some(6))) { o += &format!(" {} ", W[d]); i += n + 1; continue; } }
        if let Some((w, p)) = [("上午", Am), ("早上", Am), ("早晨", Am), ("凌晨", Am), ("中午", Noon), ("下午", Pm), ("傍晚", Pm), ("晚上", Eve)].into_iter().find(|x| is(i, x.0)) {
            let mut k = i + w.chars().count(); while c.get(k) == Some(&' ') { k += 1; }
            if num(k).map_or(false, |(_, n)| matches!(c.get(k + n), Some('点' | ':'))) { part = Some(p); i = k; continue; } if matches!(p, Noon | Eve) { o += if p == Noon { " 12:00 " } else { " 20:00 " }; i = k; continue; }
        }
        let half = ["半小时", "半个小时"].iter().find(|w| is(i, w)).map(|w| w.chars().count());
        let before = i > 0 && c[i - 1].is_ascii_alphanumeric();
        if let Some((n, k)) = half.map(|h| (30, h)).or_else(|| num(i)).filter(|_| !before) {
            let j = i + k; let unit = if half.is_some() { Some(("min", 0)) } else { [("分钟", "min"), ("个小时", "hour"), ("小时", "hour"), ("天后", "day")].into_iter().find(|u| is(j, u.0)).map(|u| (u.1, u.0.chars().count() - (u.1 == "day") as usize)) };
            if let Some((u, l)) = unit { let mut e = j + l; let after = ["之后", "以后", "后"].into_iter().find(|w| is(e, w)); if let Some(w) = after { e += w.chars().count(); } o += &format!(" {}{n} {u} ", if after.is_some() { "in " } else { "" }); i = e; continue; }
            // "一点" is also "a little": alone it is a time only at the end of a word
            let sure = part.is_some() || c[i] != '一' || k > 1 || c.get(j + 1).map_or(true, |x| " 半钟整".contains(*x)); let mut time = None;
            if is(j, "点") && !is(j, "点心") && sure { let e = j + 1; time = Some(if is(e, "半") { (30, e + 1) } else if is(e, "一刻") { (15, e + 2) } else if is(e, "三刻") { (45, e + 2) } else if is(e, "钟") || is(e, "整") { (0, e + 1) } else if let Some((m, l)) = num(e).filter(|x| is(e + x.1, "分") || c[e].is_ascii_digit()) { (m, e + l + is(e + l, "分") as usize) } else { (0, e) }); }
            else if part.is_some() && is(j, ":") { if let Some((m, l)) = num(j + 1) { time = Some((m, j + 1 + l)); } }
            if let Some((m, e)) = time { if n > 24 || m > 59 { return None; } o += &match part.take() { None => format!(" at {n}:{m:02} "), Some(p) => { let h = match (p, n) { (Eve, 12) => return None, (Am, 12) => 0, (Pm | Eve, 1..=11) | (Noon, 1..=3) => n + 12, _ => n }; format!(" {h:02}:{m:02} ") } }; i = e; continue; }
            o.extend(&c[i..j.max(i + 1)]); i = j.max(i + 1); continue;
        }
        o.push(c[i]); i += 1;
    }
    Some(o)
}
#[cfg(test)]
mod tests {
    #[test] fn reads_chinese_times() {
        let d = crate::model::days(2026, 12, 24); let now = d * 86400 + 15 * 3600; let t = |day: i64, h: i64, m: i64| (d + day) * 86400 + h * 3600 + m * 60;
        for (s, text, at) in [("下午6点给妈妈打电话", "给妈妈打电话", t(0, 18, 0)), ("20分钟后喝茶", "喝茶", t(0, 15, 20)), ("明天上午9点健身", "健身", t(1, 9, 0)), ("明天下午三点半开会", "开会", t(1, 15, 30)), ("今晚8点看电影", "看电影", t(0, 20, 0)), ("明晚7点吃饭", "吃饭", t(1, 19, 0)), ("后天交报告", "交报告", t(2, 9, 0)), ("周一交作业", "交作业", t(4, 9, 0)), ("半小时后关火", "关火", t(0, 15, 30)), ("两个小时后休息", "休息", t(0, 17, 0)), ("晚上十点二十分睡觉", "睡觉", t(0, 22, 20)), ("下午 6:30 跑步", "跑步", t(0, 18, 30)), ("喝水 6点", "喝水", t(0, 18, 0)), ("明天买一点水果", "买一点水果", t(1, 9, 0)), ("明天买3个苹果", "买3个苹果", t(1, 9, 0))] { assert_eq!(crate::needs::remind(s, now), Some((text.into(), at)), "{s}"); }
        for s in ["买一点水果", "下周三6点开会", "大后天6点", "今晚12点", "喝水", "买3个苹果"] { assert_eq!(crate::needs::remind(s, now), None, "{s}"); }
    }
}
