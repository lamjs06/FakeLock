# PlayIsland

**A Dynamic Island and liquid-glass lock screen for Windows 11, with Apple-like animation.**

![The island opens for a song and shows synced lyrics](docs/hero.gif)

PlayIsland brings the island to your Windows desktop: a living pill at the top of your screen that expands with springy, physical animation for music, calls, timers, AI agents and more. With it comes a full liquid-glass lock screen with face unlock and video wallpapers.

Free and open source (MIT). Inspired by Dynamic Island; not affiliated with Apple.

[**Download the latest release**](https://github.com/lamjs06/PlayIsland/releases/latest) · [What is new](https://github.com/lamjs06/PlayIsland/releases/latest) · [Report a bug](https://github.com/lamjs06/PlayIsland/issues) · English / 简体中文

> [!WARNING]
> **PlayIsland is for looks, not for security.** It does not replace the Windows sign-in. Face unlock is a 2D check, so a photo of you may open it, and `Ctrl + Alt + Del` always works.

## Why PlayIsland

Most island apps for Windows are piles of features with a default look. PlayIsland is built the other way around: **animation and material first**. The island moves on springs, the glass really bends and blurs what is behind it, and the lock screen looks like it belongs on the same device.

## Features

**[The island](#the-island)** · **[Tools](#tools)** · **[Indicators](#indicators)** · **[The lock screen](#the-lock-screen)** · **[Settings](#settings)**

Every picture is drawn by the app itself, with made-up names, songs and messages.

### The island

A small black pill at the top of your screen. It shows the one thing that matters now, and opens when you click it. Turn the wheel over it to change pages.

#### Pages

| | |
|:---:|:---:|
| ![Player](docs/features/player.webp)<br>**Player**<br>Cover, controls and time for any player Windows can control | ![Synced lyrics](docs/features/lyrics.webp)<br>**Synced lyrics**<br>They follow the song, word by word when it has the timing |
| ![AI agent](docs/features/agent.webp)<br>**AI agent**<br>Claude Code and Copilot: steps, the file it edits, time and tokens | ![Calendar](docs/features/calendar.webp)<br>**Calendar**<br>Your day, the month and new events. Google Calendar can be connected |
| ![Clipboard](docs/features/clipboard.webp)<br>**Clipboard**<br>Your last 24 copies, sorted by kind. The ones you pin are saved, encrypted | ![Link to your phone](docs/features/qr.webp)<br>**Link to your phone**<br>Turn a copied link into a QR code |
| ![Shelf](docs/features/shelf.webp)<br>**Shelf**<br>Keep files on the island, then drag them out, share or delete them | ![Drop places](docs/features/drop.webp)<br>**Drop places**<br>Drag a file to the island: Shelf, Quick Share or Uninstall |
| ![Drag to uninstall](docs/features/uninstall.webp)<br>**Drag to uninstall**<br>Runs the app's own uninstaller. Folders go to the Recycle Bin | ![It checks first](docs/features/uninstall-busy.webp)<br>**It checks first**<br>Shows what still runs and ends it before anything goes |
| ![Earbuds](docs/features/buds.webp)<br>**Earbuds**<br>Off, Ambient, Adaptive and ANC for Galaxy Buds | ![Batteries](docs/features/battery.webp)<br>**Batteries**<br>PC, both buds, their case and the mouse |
| ![Focus and Break timer](docs/features/timer-set.webp)<br>**Focus and Break timer**<br>Drag the ruler. Right-click the island to open it | ![Reminders](docs/features/remind.webp)<br>**Reminders**<br>Write "Buy milk 8pm". `Ctrl + Alt + M` opens it anywhere |

#### Your own Home page

Up to four of eight widgets: player, calendar, timer, notes, stats, Breather, files and tools. Drag them into order and pull an edge to resize them.

![The Home editor with its gallery of widgets](docs/features/home-editor.webp)

| | |
|:---:|:---:|
| ![Player, timer and stats](docs/features/home-1.webp)<br>**Player, timer and stats** | ![Calendar and notes](docs/features/home-2.webp)<br>**Calendar and notes** |
| ![Stats and Breather](docs/features/home-3.webp)<br>**Stats and Breather** | ![Files and tools](docs/features/home-4.webp)<br>**Files and tools** |

#### When something happens

| | |
|:---:|:---:|
| ![Notifications](docs/features/message.webp)<br>**Notifications**<br>Sender, message and picture for five seconds | ![Reply](docs/features/reply.webp)<br>**Reply**<br>Rest the pointer on a message to answer, if the app allows it |
| ![Incoming call](docs/features/call-ring.webp)<br>**Incoming call**<br>WhatsApp and Discord | ![Running call](docs/features/call.webp)<br>**Running call**<br>Time, microphone and hang up. Discord needs a one-time setup |
| ![Duolingo reminder](docs/features/duo.webp)<br>**Duolingo reminder**<br>Counts down in the evening until you press Done today. Off until you turn it on | ![Reminder due](docs/features/due.webp)<br>**Reminder due**<br>Snooze or Done |
| ![Downloads and copies](docs/features/download.webp)<br>**Downloads and copies**<br>Progress of your browser and of Windows | ![Quick Share received](docs/features/received.webp)<br>**Quick Share received**<br>Click to show the file in its folder |
| ![App does not respond](docs/features/frozen.webp)<br>**App does not respond**<br>Wait for it or close it | ![Time for a break](docs/features/break.webp)<br>**Time for a break**<br>From Breather: eyes, back and water |

#### The small pill

| | | |
|:---:|:---:|:---:|
| ![Music](docs/features/pill-music.webp)<br>**Music** | ![AI agent at work](docs/features/pill-agent.webp)<br>**AI agent at work** | ![AI agent needs you](docs/features/pill-approve.webp)<br>**AI agent needs you** |
| ![Timer](docs/features/pill-timer.webp)<br>**Timer** | ![Call](docs/features/pill-call.webp)<br>**Call** | ![Screen recording](docs/features/pill-rec.webp)<br>**Screen recording** |
| ![Download](docs/features/pill-download.webp)<br>**Download** | ![Duolingo](docs/features/pill-duo.webp)<br>**Duolingo** | ![Reminder](docs/features/pill-reminder.webp)<br>**Reminder** |
| ![Login code](docs/features/code.webp)<br>**Login code**<br>One click copies it. The digits never show | ![Meeting](docs/features/meet.webp)<br>**Meeting**<br>One click joins Meet, Zoom or Teams | ![Several at once](docs/features/balls.webp)<br>**Several at once**<br>The others wait as small balls |

When nothing runs, it shows one small fact, a new one every minute:

| | | |
|:---:|:---:|:---:|
| ![Date](docs/features/glance-date.webp)<br>**Date** | ![Weather](docs/features/glance-weather.webp)<br>**Weather** | ![Rain soon](docs/features/glance-rain.webp)<br>**Rain soon** |
| ![Sunset](docs/features/glance-sunset.webp)<br>**Sunset** | ![Next event](docs/features/glance-next.webp)<br>**Next event** | ![Low battery](docs/features/glance-laptop.webp)<br>**Low battery** |

### Tools

| | |
|:---:|:---:|
| ![Tools](docs/features/tools.webp)<br>**Tools**<br>All of them on one page | ![Awake and Record](docs/features/awake.webp)<br>**Awake and Record**<br>Keep the PC awake, record the screen (`Ctrl + Alt + R`) |
| ![Translate](docs/features/translate.webp)<br>**Translate**<br>Select text and press `Ctrl + Alt + T`. 24 languages | ![Text Capture](docs/features/ocr.webp)<br>**Text Capture**<br>`Ctrl + Alt + O` reads text from the screen, also as Markdown |
| ![Notes](docs/features/notes.webp)<br>**Notes**<br>A notepad that stays on this PC, encrypted | ![Teleprompter](docs/features/teleprompter.webp)<br>**Teleprompter**<br>Your script below the camera, at your speed |
| ![KeyWipe](docs/features/keywipe.webp)<br>**KeyWipe**<br>Locks keyboard, touchpad and screen while you clean them | ![Breather](docs/features/breather.webp)<br>**Breather**<br>Breaks for eyes, back and water, and your day as rings |
| ![System Stats](docs/features/stats.webp)<br>**System Stats**<br>Two of CPU, memory, GPU, disk, network and battery | ![Keyboard light](docs/features/keys.webp)<br>**Keyboard light**<br>Profile and brightness, on a Lenovo LOQ |

### Indicators

Short messages that go away by themselves. Each group can be turned off in Settings.

#### Keyboard and Fn keys

| | | |
|:---:|:---:|:---:|
| ![Caps Lock](docs/features/i-caps.webp)<br>**Caps Lock** | ![Num Lock](docs/features/i-num.webp)<br>**Num Lock** | ![Fn Lock](docs/features/i-fnlock.webp)<br>**Fn Lock** |
| ![Input language](docs/features/i-input.webp)<br>**Input language** | ![Touchpad](docs/features/i-touchpad.webp)<br>**Touchpad** | ![Camera key](docs/features/i-camkey.webp)<br>**Camera key** |
| ![Microphone key](docs/features/i-mickey.webp)<br>**Microphone key** | ![Keyboard light](docs/features/i-light.webp)<br>**Keyboard light**<br>`Fn + Space` on a Lenovo LOQ | ![Power mode](docs/features/i-mode.webp)<br>**Power mode**<br>`Fn + Q` on a Lenovo LOQ |

Caps Lock, Num Lock, the input language and the microphone work on every PC. The messages for Fn Lock (`Fn + Esc`), touchpad, camera key, keyboard light, power mode and refresh rate (`Fn + R`) were made for a Lenovo LOQ.

#### This PC

| | | |
|:---:|:---:|:---:|
| ![Volume](docs/features/i-volume.webp)<br>**Volume** | ![Silent](docs/features/i-mute.webp)<br>**Silent** | ![Brightness](docs/features/i-brightness.webp)<br>**Brightness** |
| ![Refresh rate](docs/features/i-refresh.webp)<br>**Refresh rate** | ![Charging](docs/features/i-charging.webp)<br>**Charging** | ![Low battery](docs/features/i-low.webp)<br>**Low battery** |
| ![Mouse battery](docs/features/i-mouselow.webp)<br>**Mouse battery** | ![Earbuds connected](docs/features/i-budson.webp)<br>**Earbuds connected** | ![Sound mode](docs/features/i-budsmode.webp)<br>**Sound mode** |
| ![Wi-Fi](docs/features/i-wifi.webp)<br>**Wi-Fi** | ![VPN](docs/features/i-vpn.webp)<br>**VPN** | ![No internet](docs/features/i-offline.webp)<br>**No internet** |
| ![Back online](docs/features/i-online.webp)<br>**Back online** | ![Copied](docs/features/i-copied.webp)<br>**Copied** | ![Screenshot copied](docs/features/i-screenshot.webp)<br>**Screenshot copied** |
| ![Recording saved](docs/features/i-saved.webp)<br>**Recording saved** | ![AI agent finished](docs/features/i-done.webp)<br>**AI agent finished** | ![Hello, after sign-in](docs/features/hello.webp)<br>**Hello, after sign-in** |

#### Privacy dots

A coloured dot beside the pill, as long as something is in use:

| | |
|:---:|:---:|
| ![Camera in use](docs/features/i-dot-camera.webp)<br>**Camera in use** | ![Microphone in use](docs/features/i-dot-microphone.webp)<br>**Microphone in use** |
| ![Screen is recorded](docs/features/i-dot-screen.webp)<br>**Screen is recorded** | ![Location in use](docs/features/i-dot-location.webp)<br>**Location in use** |

### The lock screen

![The lock screen with the glass clock, battery, air quality, weather and sunset, and the player](docs/features/lock-main.webp)

The clock is liquid glass that bends your wallpaper, also a video. Below it: battery, air quality, weather and sunset.

**Six clock styles, a weight slider and eight colours**

![Classic, Rounded, Stencil, Serif, Slab and Rail, and two of the colours](docs/features/lock-clocks.webp)

**Four password boxes: Glass, Frosted, Clear and Dark**

![The four looks of the password box](docs/features/lock-boxes.webp)

#### Your music

| | |
|:---:|:---:|
| ![Full-screen player](docs/features/lock-player.webp)<br>**Full-screen player**<br>Cover art, glass controls, volume | ![Lyrics](docs/features/lock-lyrics.webp)<br>**Lyrics**<br>Beside the cover, word by word |
| ![Playing Next](docs/features/lock-queue.webp)<br>**Playing Next**<br>From BitChord or ytm-rs | ![Song menu](docs/features/lock-menu.webp)<br>**Song menu**<br>Open the music app or choose the speaker |

#### Cards and unlocking

| | |
|:---:|:---:|
| ![Live cards](docs/features/lock-cards.webp)<br>**Live cards**<br>Music, AI agent, timer, downloads and recording | ![Stack](docs/features/lock-stack.webp)<br>**Stack**<br>Many cards fold together. The wheel opens them |
| ![Approve your AI agent](docs/features/lock-ask.webp)<br>**Approve your AI agent**<br>Allow or deny after face unlock. Needs `FakeLockR.exe --approve on` once | ![Earbuds](docs/features/lock-buds.webp)<br>**Earbuds**<br>Their battery when they connect |
| ![Duolingo](docs/features/lock-duo.webp)<br>**Duolingo**<br>Tick it off without unlocking | ![Face unlock](docs/features/lock-face.webp)<br>**Face unlock**<br>Press Space: everything else goes away while it looks |

Face unlock is set up inside the island, by turning your head once in a circle. It is for looks, not for security: see [Honesty notes](#honesty-notes).

![Setting up face unlock](docs/features/enroll.webp)

### Settings

| | |
|:---:|:---:|
| ![Dynamic Island](docs/features/settings-island.webp)<br>**Dynamic Island**<br>Shape, size, position, glass | ![Activities](docs/features/settings-activities.webp)<br>**Activities**<br>Turn every part on or off |
| ![Clock](docs/features/settings-clock.webp)<br>**Clock**<br>Style, weight and colour | ![Wallpaper](docs/features/settings-wallpaper.webp)<br>**Wallpaper**<br>Pictures, videos and whole folders |

**And also**

- English and Simplified Chinese, with a welcome tour in both
- A notch or a floating pill, 100 to 170 % page size, any height
- Liquid glass, or a soft blur that uses less power
- The island can slide away while a window is under it
- `Win + L` opens the PlayIsland lock screen, and it can also show at sign-in
- Updates with a checksum test, inside Settings

With [WacOS](https://github.com/renzyxreal/WacOS) it becomes a full Mac-style desktop:

![PlayIsland together with WacOS](docs/wacos-combo.png)

## Install

1. Download **PlayIsland.exe** from the [latest release](https://github.com/lamjs06/PlayIsland/releases/latest).
2. Open it. **The file is not code-signed yet, so Windows SmartScreen will warn you:** choose **More info**, then **Run anyway**.
3. Follow the welcome tour. It sets up your password, face unlock and `Win + L`.

No admin rights are needed. To update, use **Updates** in Settings or run the new file. To remove it, use **Settings → Apps → Installed apps**. `PlayIsland.zip` holds the same file, for browsers that block an exe. `FakeLock.exe` is the same file too; version 1.8 looks for that name. `SHA256SUMS.txt` holds the checksums.

| You need | |
|---|---|
| **Windows 11, 64-bit** | Windows 10 was not tried |
| **A graphics card** | For the glass. Without it the cards are plain, and everything else works |
| **[ffmpeg](https://ffmpeg.org/)** | For face unlock, screen recording and video wallpapers. The tour can install it, or run `winget install Gyan.FFmpeg` |
| **A webcam** | Only for face unlock |

## Honesty notes

- **Face unlock is cosmetic, not security.** It is 2D camera matching; a photo of you may open it. `Ctrl + Alt + Del` always works, and your Windows password still protects your account. Do not rely on PlayIsland to keep people out.
- **Privacy:** clipboard pins, reminders, notes and teleprompter scripts stay on your PC, encrypted with Windows DPAPI. Translate sends the selected text to Google Translate. A reply to a notification goes through the app it came from. There are no analytics and no tracking. The full list is in [Your data](#your-data).
- PlayIsland is a young project by one student developer. There are bugs. Please [report them](https://github.com/lamjs06/PlayIsland/issues) with your Windows version, screen scale and monitors.

## Shortcuts

| Press | To |
|---|---|
| `Win + L` | Lock, after you let PlayIsland take it over |
| `Ctrl + Alt + R` | Start and stop a screen recording, saved in `Videos\Recordings` |
| `Ctrl + Alt + M` | Write a quick reminder |
| `Ctrl + Alt + T` | Translate the selected text |
| `Ctrl + Alt + O` | Capture text from the screen |
| `Ctrl + Alt + U` | See the AI agent page |
| Right-click the island | Set a timer |
| Scroll on the island | Change what the pill shows |

## Good to know

- **Tested on one PC:** a Lenovo LOQ with Windows 11, 1920 × 1080 at 125 %. If something looks wrong on yours, please [open an issue](https://github.com/lamjs06/PlayIsland/issues) with your Windows version, graphics card and screen scale.
- **Lenovo only:** the power mode pill (`Fn + Q`) and the switch between the two graphics cards were made for the LOQ.
- **Mouse battery:** tested with a Logitech G304 only.
- **Not tried yet:** a second screen. It was used mostly together with WacOS.
- **Glass on open pages** needs "Transparency effects" in Windows, and battery saver off. Without them the page is black, so text stays readable.
- **Calendar and time zones:** an event that was made in another time zone is shown at the time written in it, not in your time.
- **Galaxy Buds app:** it uses the same Bluetooth channel, so only one of the two can control the buds at a time.

## Your data

Your password, face, clips, notes and reminders stay on your PC, in `%LOCALAPPDATA%\FakeLock`. The password is a salted PBKDF2 hash. Pinned texts, reminders, notes and the teleprompter script are encrypted for your Windows user. If you set up Discord, `discord.json` with its app secret is encrypted when PlayIsland starts and the readable file is deleted, and so is its access token. A `discord.json` that is not complete is not used and stays readable; `log-rust.txt` says so. Other clips are never saved.

What some tools do with your text and pictures:

- **Translate:** nothing is sent before you ask. `Ctrl + Alt + T` presses Copy in the window you are in. It then sends this text, up to 4,500 letters, and the language you want to Google Translate, and puts back what was on the clipboard before, if it was text or a picture (files and what password managers copy cannot be put back). Only what the program you are in copies within 3 seconds counts as the selection. If Windows does not say who copied, and for apps from the Microsoft Store, any copy in this time counts. The clipboard page does not keep it, but the clipboard history of Windows (`Win + V`) can, if you turned it on. If the text is in your language already, it is sent a second time to be translated the other way. **Replace** pastes only if the window still shows the same title. It cannot tell two fields of one web page apart. The translation then stays on the clipboard.
- **Text Capture:** Windows reads the text on your PC, nothing is sent. PlayIsland does not save the picture. The Snipping Tool of Windows takes it, and it can save its own copy in `Pictures\Screenshots`; you can turn that off in its settings. The picture also stays on the clipboard, so the clipboard history of Windows can keep it and, if you turned that on, copy it to your other devices. For 90 seconds after you start, the next picture from a screenshot program is the one that is read. A program that copies its pictures only as PNG is not noticed.
- **Reply to a notification:** your text goes to the app the message came from, as soon as you press Enter or Send. There is no second question. PlayIsland does not save it or write it into the log. If the app does not take it, your text is put on the clipboard so it is not lost, and there the clipboard history of Windows can keep it.

PlayIsland goes online for these things only:

- **Lyrics:** the title and artist of the song go to Better Lyrics, NetEase and LRCLIB.
- **Covers:** to find a large cover, the title and artist go to the music search of Apple. The picture comes from Apple or Google.
- **Weather and air quality:** the place you chose, and what you type to find it, goes to Open-Meteo.
- **Translate:** the text you translate goes to Google Translate.
- **Updates:** it asks GitHub for the latest release. A download only runs if its SHA-256 is the one GitHub shows for it. That finds a damaged file, but it would not help if somebody took over the GitHub account, because the file and its SHA-256 come from the same place. The file is not signed.
- **Copilot limits:** if you use the GitHub command line tool `gh`, it asks GitHub for them when you open the AI agent page.
- **Google Calendar and Discord controls:** only if you set them up.

BitChord is not on this list: if you connect it, PlayIsland talks only to the BitChord on the same PC.

Something went wrong? Look in `log-rust.txt` in the same folder.

## Connect an AI agent

Claude Code tells PlayIsland about each step through its hooks. Add this command to `~/.claude/settings.json` for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification` and `Stop`:

```text
"C:/Users/YOU/AppData/Local/FakeLock/FakeLockR.exe" --hook claude
```

`YOU` is the name of your user folder.

Set `statusLine` to the same program with `--statusline` to see your usage limits. For Copilot, use `--hook copilot <event>` in `~/.copilot/hooks/fakelock.json`.

## Build from source

You need [Rust](https://rustup.rs/) with the MSVC build tools.

```powershell
git clone https://github.com/lamjs06/PlayIsland.git
cd PlayIsland
git config core.hooksPath .githooks
powershell -ExecutionPolicy Bypass -File .\installer\build.ps1
.\dist\PlayIsland.exe
```

The app is in `rust` (Direct2D for the island, wgpu for the glass), Settings and the installer are in `installer` (C#), and the face models are in `models`. Run the tests with `cargo test` in `rust`. `installer\release.ps1` makes the files of a release and checks that nothing private is inside. The old PowerShell version 1.8 (`lock.ps1`) gets no new features and is only here as the way back.

> [!WARNING]
> Two old setup scripts of 1.8, `fix.ps1` and `autologon.ps1`, turn **off** the lock and the sign-in password of Windows itself. PlayIsland does not need them.

## Contributing

Issues and pull requests are welcome. If PlayIsland looks good on your setup, a screenshot in an [issue](https://github.com/lamjs06/PlayIsland/issues) makes my day.

## Built for WacOS

PlayIsland was made on top of **[WacOS](https://github.com/renzyxreal/WacOS)** by [@renzyxreal](https://github.com/renzyxreal), the Mac-style desktop for Windows. It also runs without it. If you like PlayIsland, please give [WacOS](https://github.com/renzyxreal/WacOS) a star too: it is where this project began. PlayIsland is an independent fan project, not part of WacOS and not connected to Apple.

## License

[MIT](LICENSE). Inspired by Dynamic Island; not affiliated with or endorsed by Apple Inc.
