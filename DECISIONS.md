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
