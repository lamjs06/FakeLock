# Decisions

Rust version, branch `feature/rust-island`, 22 December 2026.

## Choices made while building
| Topic | Choice | Why |
|---|---|---|
| Background | Lock screen: real glass. Island: closed pill black, open pages black at the top and see-through at the bottom | Looks like the reference, and needs no screen capture. See `LIQUID_GLASS_PLAN.md` |
| Search | The pill grows into a search field, then WacOS Spotlight opens in its own place | Spotlight belongs to WacOS, so it cannot be drawn inside the island |
| Order in the closed pill | Call, short notes, agent needs you, progress, recording, timer, music, agent working, idle | A call always wins. The others come back after it |
| Opening | Click opens. It closes 0.45 s after the mouse leaves | Same as the reference |
| Lock screen notes | Only calls and short notes on the island | Keeps the lock clean |
| Waveform | 30 frames per second | Less CPU. Shape changes still run at 144 Hz |
| "Saving" on the agent page | A moving bar without a number | Claude gives no real percentage |
| Agents | Claude Code and Copilot in full. Antigravity only usage and alerts | Antigravity has no step events |
| Call buttons | Only Open is shown. Mute and leave appear when Discord is set up | No fake buttons |
| Face ID | The old C# engine in a small helper program | It works and holds your saved face |
| Settings window | The old C# one | It already covers the needed switches |
| Crash or hang | The fake lock closes and the app comes back unlocked | You must never be stuck. It also means a crash opens the desktop, so use the real Windows lock when safety matters: turn off the lock screen in Settings, then Win+L is the Windows lock |
| Agent files | `%USERPROFILE%\.fakelock\agents` | Apps like Claude get a private copy of AppData, so hooks could not reach the app there |
| Old PowerShell app | Kept unchanged for rollback, with its old agent code inside | Cutting it out could break the rollback. Its hooks, scripts and setting are removed, so that code gets no Claude or Copilot data |

- Old activities keep the size, content and motion of the old app. Droppy sets the margins and the new pages.
- Every page uses one gap, `EDGE` in `rust/src/views.rs`. `--shots` writes the real gaps to `gaps.txt`.

- The "Windows lock" button is removed at your request.
- Notifications show the app icon and the app name, not the message. The first letter on a coloured tile stands in for a missing icon.
- Playing Next reads the ytm-rs file and never writes to it. Covers that ytm-rs has not saved come from Google's picture servers.
- The artwork drifts only while music plays and the PC is plugged in.
- The speaker menu uses a private Windows interface, because Windows has no public one. If it breaks, only that menu stops working.

## Bugs found in testing and fixed
- Typing on the lock failed because the key hook swallowed the release of Win. Windows then kept Win held down and every letter was dropped. The hook now lets every release through, and a unit test checks it. The lock also switches the input method off and asks for the keyboard again if it loses it.
- Win+L could be missed when another program, such as WacOS, ate the Win key first. The hook now remembers Win itself and goes back to the front every 15 s.
- Tests opened a real fake lock twice on 22 December, both times without a face or password: at 17:59 a script closed the app, and at 18:08 the timer of `--lock-demo` ran out. `install.ps1` now stops when the screen is locked, and pressing Win+L cancels the demo timer.
- Closing `FakeLockR.exe` by any other means still opens the fake lock. For a lock that cannot be closed this way, turn off the lock screen in Settings: Win+L is then the Windows lock (not tested yet). Ctrl+Alt+Del has no Lock entry while FakeLock is installed, because it sets `DisableLockWorkstation`.
1. After a crash the lock stayed on screen, because the normal program exit hung. The app now ends at once. The lock is gone about 0.27 s after the start of the crash test.
2. Windows notifications were never noticed. Calls use the same path, so they would have been missed too.
3. Download and Quick Share progress would have stayed at the first value.

## Performance
CPU is a share of **one** core. "Before" is the old PowerShell app.

| | Before | Now |
|---|---|---|
| Idle, nothing playing, no agent | not measured | 0.00% CPU, 0% GPU, 4 MB (25 s, final build) |
| Idle with an agent working | 5.5 to 7% CPU | 1.8 to 3.8% CPU |
| Music playing | not measured | 5.8% CPU, 1.4% GPU |
| Island moving without a break | 18 to 24% CPU, 0.2 to 0.7% GPU | 22% CPU, 6% GPU |
| Lock screen | 61% CPU, 478 MB (old log, 10 December) | 0.4% CPU, 150 MB, without the Face ID camera |
| Memory, unlocked | 220 to 245 MB | 4 to 80 MB |
| Frame time while moving | 104 fps average on the lock | 7.1 ms average (144 Hz), 6 of 847 frames late |
| Start of the program to lock on screen | 12 to 18 s | 0.2 to 0.4 s |

The two lock numbers are not the same test: the old one may include the camera. The camera runs only while Face ID looks for you.

Targets:
- **Idle under 1%: met**, but only when nothing on the island moves. A playing waveform or a working agent keeps it drawing.
- **Idle GPU about 0%: met** when nothing moves.
- **Memory below before: met.**
- **No visible dropped frames: nearly.** 6 of 847 frames were late, the longest 16 ms.
- **Moving uses as much CPU as before and more GPU.** It lasts under a second each time.

## Not done, or not like the reference
| Item | Reason |
|---|---|
| Playing Next, artist page, star, moving artwork | The music app does not give this data to Windows |
| Answer and decline a call | WhatsApp and Discord have no official way. Hidden |
| Spotlight inside the island | See Search above |
| Real delivery tracking | No such data on Windows |
| WacOS volume box | WacOS still shows its own next to ours. I found no switch for it |
| Calendar events in another time zone | Shown at the time written in the calendar |

## Not tested
- Real WhatsApp and Discord calls, and Discord mute and leave.
- Sign-in after shutdown and Restart, and sleep and wake.
- A second monitor (none connected) and live 100% scaling (checked only as drawn pictures).
- Google Calendar (needs your private link), a real browser download with a percentage, Quick Share, and earbuds connecting.
- Changing the desktop wallpaper while the app runs (tested by changing the picture between starts), and a real Copilot run.
- Dragging files into the tray, and the Face ID setup window.
- Tapping a song in Playing Next, and "Open ytm-rs" in the song menu. A tap presses Next until that song plays, so it would have skipped your music.
- Shuffle and repeat. ytm-rs does not offer them, so they are hidden there.
- Waking from sleep while the lock waits for a key. It should close again and start Face ID.

## Claude's permissions on the lock screen

| Decision | Why |
|---|---|
| The request stays hidden until Face ID matched. Without a match only the password opens the PC, and Claude asks there | Anyone can stand in front of a locked PC. They must not read or allow a command |
| The hook waits only while the fake lock is up. Opening the lock, a crash or a timeout gives no answer, so Claude's own question decides | Nothing is ever allowed by accident |
| A command too long for the card can only be denied there | Never allow what you cannot read in full |
| Allow and Deny work only 0.8 s after a request can be read | They stand where the Face ID button was, so a double-click would allow it unread |
| A question that came before the lock has no button | Its hook already left, so nothing listens for the answer |
| The hook entry is off until the owner runs `FakeLockR.exe --approve on` (turned on 2026-12-22). `--approve off` removes it, and both keep a copy of the old file | It lets a program answer for the owner |

A typed password plays the same island animation as Face ID, and the lock opens after the tick (0.7 s). The old app had its own green face and rings in a wide island (9.65 x 1.54); changed on request on 2026-12-22.

## Changes outside this folder
| What | Undo |
|---|---|
| `%LOCALAPPDATA%\FakeLock`: added `FakeLockR.exe`, `FaceHelper.exe`, `cache`, `lyrics`. Settings updated, old one kept as `FakeLock.exe.old` | Rollback below |
| Sign-in task `FakeLock` starts `FakeLockR.exe` | Rollback below |
| `~/.claude/settings.json`: FakeLock hooks and status line replaced | `settings.json.before-fakelock-rust-<date>` in the same folder. Read "old agent pills" below first |
| `~/.copilot/hooks/fakelock.json` replaced | `~/.copilot/fakelock-hooks-before-<date>.json`. Read "old agent pills" below first |
| User setting `FAKELOCK_AGENTS` removed (was `%USERPROFILE%\FakeLock\agents`) | Set it again |
| Windows sign-in picture follows the wallpaper | Old picture: `~/.fakelock/signin-before.jpg` |

## Rollback
```powershell
powershell -ExecutionPolicy Bypass -File %USERPROFILE%\FakeLock\rust\install.ps1 -Rollback
```
This starts the old app, brings back the old Settings and points the sign-in task to it. Run `install.ps1` without `-Rollback` to return. Both ways were tested.

`FakeLockR.exe` stays in the folder on purpose: the Claude and Copilot hooks call it, and a missing program would fail on every step.

### Only if you also want the old agent pills
Keep this order. The old hooks call two scripts that are deleted now, and Claude Code can block its own tools when a hook script is missing.
1. `git checkout c8a93f8~1 -- agents/claude-doing.py agents/claude-statusline.sh`
2. Set the user setting `FAKELOCK_AGENTS` to `%USERPROFILE%\FakeLock\agents`.
3. Copy the two hook backups from the table above back. If you changed `settings.json` after 22 December, copy only the FakeLock lines.

## Checklist for you
1. Shut down, then power on: the first picture is the fake lock with today's wallpaper.
2. Restart: the same.
3. Press Win+L 5 times: it locks each time and opens with your face or password.
4. Sleep, then wake.
5. One WhatsApp call and one Discord call: incoming, timer, ended, then music comes back.

If something fails, look at `%LOCALAPPDATA%\FakeLock\log-rust.txt`.

## BitChord and the owner's chooser (24 December 2026)
- BitChord keeps its list of songs in memory only. Its Connect feature sends it to a paired device, so `rust/src/connect.rs` is such a device on the same PC. It answers this PC only, and pairing works only for 5 minutes after Connect was pressed in Settings.
- To test it with BitChord's own code: take `connect/{discovery,link,crypto}.ts` and `shared/connect/protocol.ts` out of the source map in its `app.asar`, run them with `node --experimental-transform-types`, and run `cargo test real_link -- --ignored` with `FAKELOCK_DATA` set to an empty folder.
- The icons in `rust/icons` are our own drawings (`make.py`). The look follows other apps of this kind; their files are not used.
- `owner.txt` beside the installed app is written by `rust/install.ps1` only. With it "Welcome tour" in Settings, General, asks which page to show. It no longer opens by itself after an install (25 December 2026: it came back after every build). Users never have it.

## Page sizes and buttons (25 December 2026)
- Large pages are drawn at 105 % of the pill's scale (`tools::PAGE`), small pages (timer, progress, reminders) at 100 %, as they were made. 135 % for everything stretched the small pages and was wider than the window. "Page size" in Settings still changes the large ones.
- The window of the island is computed from the sizes of all views (`island::room`), with 17 % for the swing of the springs: a page that is closed and opened again at once swings about 12 % too far. The test `nothing_is_cut_off` runs every view at three page sizes with one to four widgets.
- Shelf and clipboard are as wide as your Home (9.4 to 16.2). With a narrow Home the clipboard shows three cards, not six.
- An open page bends the desktop behind it (owner's choice, a switch in Settings). The screen is read only while a page is open, stays in the graphics card and is never saved or sent.
- Buttons follow the owner's pictures: one size in a set, one coloured button for the usual choice. Since 25 December 2026 (owner's wish) their body is the glass of `drop.rs` (`Ui::glass` in `views.rs`), not flat: it bends the desktop where the page is clear, is dark glass on black, and bends its words when pressed. It costs 0 to 0.4 ms a page. Tiles and cards are content and stay flat.
- Signs in the island are solid white shapes from `icons/signs.py`. No coloured tiles there; blue = chosen or on, red = stop. Uninstall is only a place for a dragged file, not a tool in the grid (owner's wish).
- Breather keeps up to 366 days of counts in `tools.json` ("past") for the week and the streak. Nothing of it leaves the PC.

## The clock (25 December 2026)
- Measured on the owner's pictures of macOS and iOS: the glass adds the same light to red, green and blue (0.23 on the Mac, 0.4 on a dark wallpaper), blurs little, bends only at the edge, and has a hairline of light and almost no shadow. `digits.rs` draws it, and `installer/Clock.cs` draws the same for the preview: change both together.
- On battery the video lies below the page and cannot be read. There the light is added by Windows (colour without alpha), so nothing bends, but the picture still moves through the digits.
- New York cannot be shipped. Serif is Noto Serif and Slab is Roboto Slab, cut down to digits and letters (`rust/fonts/make.py`). Stencil and Rail are made from the SF fonts in code. On a PC without SF fonts Classic, Rounded, Stencil and Rail use Segoe UI.
- The colour "Glass" (flat white) is gone: it now means the same as "Liquid Glass". "Mono" still works for those who have it, but is not offered.

## Third review, 26 December 2026

- **S4, checked on the PC of the owner:** 9 apps have an uninstaller that does not work, and for each the file it names is really missing: Steam (`D:\Steam\uninstall.exe`; the folder and Steam itself are there), WizTree, Mem Reduct, Ollama 0.40.21, L4-Notchbar, µTorrent, CATIA B21, Python 3.11.9 and 3.14.5 (both through a `pymanager.exe` that is gone). None was read wrongly. Steam games are listed as `steam.exe steam://uninstall/...` and counted as working before too; none here has only an address or only a quiet command.
- **S5, unknown program:** a picture still counts if nobody is named but a snipping program runs. The Snipping Tool can close its window before anybody asks, and Text Capture would then do nothing at all.
- **S5, pictures that are only PNG are not read:** no such program was at hand to try, and the Snipping Tool hands over the kind we read.
- **S6, a selection from a Store app or an unnamed program** is still accepted, because Windows does not name the app behind the frame. The README says so.
- **S6, a bin without a known limit** keeps the guess of 5 % of the drive. A higher guess could make Windows delete old things for good. The page now says that the limit is not known.

## Second review, 26 December 2026

Every item was real at least in part. What was not real, or was left as it is:

- **R5, two parts not real:** `RegGetValueW` with `RRF_RT_REG_SZ` also gives `REG_EXPAND_SZ` texts, already expanded, and it adds a missing end mark itself, so no letter is lost. The test `both_kinds_of_text_are_read` shows both.
- **R5, a folder whose uninstaller does not work may still go to the bin,** as decided on 25 December. The question now names the app and says that Windows still lists it. On the PC of the owner 9 apps are like that.
- **R9, helpers that a service starts are still offered under End tasks.** Only the services themselves are left out. Store apps and scheduled programs have a service as their parent too, so "started by a service" would hide normal programs. After End tasks the page looks once more and shows what came back.
- **R9, `D:\Users` and `D:\ProgramData`:** a folder in them may go, with its own words in the question. The folders themselves stay.
- **R10, two fields of one web page look the same from here.** Window, program, title and the field of normal Windows programs are compared; more would need to read the page.
- **R12, the lock screen keeps its watchdog as it was.** It still needs a minute after the start, because nothing would start the app again before that.
- **R13, time zones:** still shown as written. Changing only events that do not repeat would show two events of one calendar by two rules. The README says so now.
- **Password file:** only a missing file means "no password". For a damaged one Settings asks for no old password. Whoever can open Settings on this PC could delete the file as well.
- **Not done: the Rust tests have still never run on GitHub.** The list asked for one push, the owner said not to push.

## Review fixes, 26 December 2026

- **Old files, tested** (since the second review the Discord files change over at the start of the app, not at the first call): a bare SHA-256 and a pbkdf2-sha1 password are renewed in Rust, Settings and `lock.ps1` (`auth.rs`, `tests/hash.ps1`). `discord.json` and `discord-token.json`, the script in `tools.json` and `notes.txt` are encrypted, read back and then deleted (`discord.rs` and the app test in `app.rs`). The Discord files were made up; no real Discord app was used.
- **Encrypted files open only for this Windows user.** If somebody else resets the Windows password, Windows can no longer open them. They are then put aside as `.bad`. The same was already true for pinned texts and reminders.
- **Not changed, `restore()` in `remove.rs`:** it moves the folder back first and deletes the small `$I` file after. The other way round, a failed move would lose the old place.
- **Not changed, the key for requests of Settings** (the content of `password.txt`): a random key encrypted with DPAPI opens for every program of the same user, so it would not stop the one that can read `password.txt`.
- **Not changed, time zones in the calendar:** an event with another TZID is shown at its written time. Moving only its start would put weekly events on the wrong day when the day changes; the repeat rules would have to work in the zone of the event.
- **Not changed, graphics cards in `glass.rs`:** the glass already uses the card that draws the island. wgpu opens the others only while it looks for that one, and has no way to open one by its id. Asking for the low-power card would open them all the same.

## KeyWipe when the app dies, tested on 26 December 2026

- **Killed in the middle** (black screen, keys and mouse locked): during it a test key and the mouse did nothing. After the kill the black screen was gone in 3 ms, and key and mouse worked again. Windows takes hooks and windows away with their process.
- **Hung behind the black screen:** the black window has a thread of its own and goes by the same clock as the locks. In the test the window thread of the app never answered again, and black screen, keys and mouse still came back when the 3 seconds were over. The app is not ended for this, so a slow moment (sleep, a new display, a reset of the graphics card) cannot end it, and it works from the first second. The first version of this fix used the watchdog of the lock screen and had both problems.
- **After a crash** the new copy starts before the old one is gone. It waited 2 seconds and gave up if the old one still held the name; now it tries for 20 seconds.
- Run it again with `cargo test keywipe_lets_go -- --ignored` in `rust`. The screen goes black for about 2 and 3 seconds.

## Uninstall and clipboard, 25 December 2026
- An app in "Installed apps" is only ever removed by its own uninstaller. Its folder is never deleted instead. Exception: the uninstaller itself is missing (somebody deleted the app by hand). Then what is left is a plain folder.
- A folder or file only goes to the Recycle Bin. Its size is compared with the limit of the bin before anything is asked (`bin_room` in `remove.rs`), because Windows itself says yes to a file of 15 TB. A drive without a bin is refused.
- Not offered: Microsoft Store apps (they cannot be dragged as files; the page opens Installed apps instead), services, and ending programs of Windows itself.
- The end of an uninstaller is read from the registry, because many of them start a copy of themselves and end at once. The wait also ends when the uninstaller and everything it started have been closed for 30 seconds. That can be Cancel, but a service or a scheduled task can also go on where nobody sees it from here. So the page says that Windows still lists the app, and does not guess. A browser that the uninstaller opened does not count. An address such as `steam://` goes to a program that runs already, so there only the registry counts.
- The wheel over the clipboard cards moves the cards. Beside them it changes the tab, as on the other pages.
- `APPLE_DESIGN_CHECK.md` compares the app with Apple's guidelines.

## Buttons, signs, Quick Share and Duolingo, 26 December 2026
- `rust/src/jelly.rs` holds what a press does. Measured on the owner's iPhone video: +0.36 of the height on every side's sum, back to 0.9, 1.17 times taller than wide when pulled down, a dark neck between neighbours. The pressed button and the ones it touches are one shape (Direct2D union), drawn only while something moves: about 1.2 ms more a frame.
- Only the button that was pressed can act, and only when the mouse is let go on it or close by. Before, the button under the pointer at the end acted.
- Not melted: sets of choices, sliders and the tab bar (they have their own drop), and the cards of the shelf (they can be dragged away). The buttons of the lock screen swell and stretch, but do not melt.
- `rust/icons/signs.py` draws every sign and writes the font `signs.ttf`. A sign has the code of the one it replaces, so code asks for the same number as before; what is missing comes from Windows. The coloured pictures and `make.py` are gone, and with them the folder "icons" for pictures of your own.
- A running Quick Share stands before every live activity and every message, but not over a call, a page you opened or the lock. Without a word in its log for two minutes it counts as closed. Received files are found by the time they were made on this PC, because the phone keeps its own dates.
- Duolingo has no way to tell this app that a lesson is done, so you say it with Done today. It is off until you turn it on in Settings, Activities (decided by the owner on 26 December); the time is then 20:00.

## Comments on the build of 26 December 2026
- **The mascot** (`pip.rs`) is Pip, our own figure: a violet speech bubble with a wave for hair, six moods. Duolingo's owl belongs to Duolingo, so it is not drawn here. The owner asked for the real Duo with several moods and without the rule of the white signs; Pip is what we made instead, and the owner still asks for Duo. We do not draw him or put his pictures in the app. Instead the folder "figure" takes the owner's own PNG files, one for each mood. Moods by the time left: under 3 hours, 2 hours, 1 hour, 30 minutes.
- **Pull of a button.** Measured on the owner's new iPhone video (word "Today", finger across the whole screen): the button moves at most 0.14 of its height and gets about 5 % longer. Before, ours moved 0.20 and stretched 18 %, and along a slant, which tilted wide buttons. Now it only gets wider or taller.
- **The way back** is the sign of Tools in the tab bar: on its pages it is an arrow. It needs no room on the page and is always at the same place. For this the small pages TimerX, TimerSet and Remind have the tab bar too; they still open like a pill.
- **The change of a sign or word** follows the head of the iPhone calendar: the old one goes into a blur, the new one comes out of it, the button takes its new width and swells by about a tenth.
- **Tabs:** Home, Tools, Clipboard, Shelf, and the earbuds when there are some.
- **Slow after the Home editor.** Found in the code and the log, not reproduced on the screen. The editor covers the screen, so it counts as a full-screen app. 20 seconds after the start of one the memory is given back to Windows; that timer went on when the island was back, and emptied the memory while it was used. Coming back now stops it, and it never runs while a page is open or the mouse is on the island. The pictures for the editor are drawn one a frame instead of all at once (150 to 230 ms).
- **Dragging a file out** runs in a thread of its own that shares the input with the window (`AttachThreadInput`), because Windows holds the thread until the other program has taken the file.

## Third round, 26 December 2026
- **The island did not react until Caps Lock.** The WacOS menu bar (`ShellBarraDeMenus`, topmost and clear) was seen lying over our window in the real window order. You see the island through it, but clicks go to the bar. Our click window only came back on top when it changed its size, which a message does. Now `stay_on_top` looks for a bar over it 0.15 s after another window comes to the front, and every 4 s. It only rises over a low bar at the top edge of a desktop program, never over menus or windows. The log says "a bar lay over the island".
- **Pull of a button:** half of the iPhone. It grows by 0.18 of its height and moves by at most 0.08. The owner found the measured values too much under a mouse.
- **The whole bar** (tabs and sets of choices) goes with the hand by at most 0.13 of its height and grows by 3 % on every side.
- **A held button over another one** is a lens: the neighbour and the desktop bend at its edge.
- **Settings:** a row is a title and a control. Its explanation opens with the info button. Long lists are groups with a page of their own and a way back. What belongs to the lock moved from General to Lock Screen; city and calendar moved to Activities.
- **Duolingo has two sizes only:** the pill and the page. The owner did not want the message in between. It stays from the set time until Done today, as a ball beside other activities and as a card on the lock screen with a tick. The preview in Settings runs 20 seconds, can be opened, and never counts as a lesson.

## Fourth round, 26 December 2026: iOS 27 glass
The owner sent pictures of the new Siri cards, Notes, Translate, Health and the Control Center. Numbers are measured in those pictures.
- **One glass for every page,** a copy of Apple's Siri cards: black, then clear glass. A tint all over, a long black fade and a rule of thirds were tried on the pages of the tab bar and dropped by the owner.
- **The melting** takes 0.3 of the width, at most 0.76 of the height, and follows t^1.3. A test compares it with the numbers measured in three of Apple's pictures. Only over a nearly white desktop the black holds longer. The desktop is slightly out of focus where it is dark and sharp at the bottom.
- **The tab bar** is the pill "Show Results" below the Siri field: one smooth tint in the colour of the desktop behind it, no shapes. Over a dark desktop it is a little lighter than that desktop.
- **The edge** is a thin bright line round the lower corners and along the bottom, with a soft glow inside. The upper edge has hardly any light. The rainbow at the edge of pages and resting buttons is gone; only a moving drop still has it. The bent strip goes with the corner (0.9 of its radius) and no longer with the size of the page.
- **Corners** are continuous (`Gfx::skin`), and turn into plain circles while the page shrinks to the pill, so the old animations keep their shape.
- **Tools** follow the Control Center: four capsules with sign, name and state, and round tools below. On is white with a coloured sign. The other signs stay white; colour comes from the wallpaper through the glass. White words keep 4.5 : 1 even over a white window (a test checks it).
- **The chosen tab** stays a dark pill with a blue sign, as the owner chose on 25 December, but lets the bar shine through.
- **Colours:** Notes #FFD119 for its title, caret and Copy; the note itself stays white. Translate #50C8DC for the translation, the language, the caret and Replace.
- **Breather** has one family of mint, turquoise and blue. The flower opens as the day fills up and stands still. The streak, the week and all counts left the page and the widget; `tools.json` still keeps the days.
- **The box on the Claude page** (file, Saved, bar) is gone: the owner found it useless. The steps have its room.

## Earbuds, 26 December 2026
The owner sent pictures of the iPhone, of two battery pages and a drawing of the tab bar.
- **The slider for the sound mode:** the icons never move. Inside the lifted drop they are blue, at rest the drop is a white pill, as on the iPhone. The icon in the middle of the drop is drawn straight, because the edge of the glass mirrored parts of it.
- **Tabs:** Home, Tools, Battery, Clipboard, Shelf. The battery is always there, because the PC and the mouse have one too. While earbuds are connected, headphones stand before it and both share one pill. Without any battery the tab is not there.
- **Battery** left the page of the sound mode and has rings on a page of its own. Two buds that are equally full are one ring, otherwise there is one for left and one for right.
