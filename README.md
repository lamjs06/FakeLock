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

### The island

- **Music:** cover, controls and synced lyrics that follow the song
- **AI agent status:** see Claude Code or Copilot working, waiting or done, right in the pill. [Set it up](#connect-an-ai-agent)
- **Timer and reminders:** right-click for a timer, `Ctrl + Alt + M` for a quick reminder
- **Screen recording:** `Ctrl + Alt + R`, with a live sign in the island
- **Clipboard history:** your last 24 copies; the ones you pin are encrypted
- **Calls and meetings:** WhatsApp and Discord calls, and one click to join the next meeting
- **Notifications:** sender, message and picture. Rest the pointer on one to answer, if the app allows it
- **Galaxy Buds:** battery and sound mode at a glance
- **Shelf and Quick Share:** drag files to the island to keep or share them
- **Drag to uninstall:** drop an app on the island and its own uninstaller removes it, with safety checks
- **Login codes:** copy a one-time code without the digits ever showing on the island
- **System:** volume, brightness, battery and network, in island form
- **Your own Home page:** up to four widgets, such as player, calendar, focus timer and notes

### Tools

Teleprompter · Translate (`Ctrl + Alt + T`) · Text Capture (`Ctrl + Alt + O`) · Notes · KeyWipe (locks the keyboard while you clean it, for 15, 30 or 60 seconds) · Breather · System Stats · Focus and Break timer

### The lock screen

- **Liquid-glass clock** in six styles, which bends your wallpaper
- **Face unlock**, fast and fun (see [Honesty notes](#honesty-notes))
- **Password unlock** on glass, with your own password for PlayIsland
- **Video wallpapers** and wallpaper folders
- **Glass cards** for music, notifications and more, which melt together and fold into a stack

### Also

- English and Simplified Chinese, with a welcome tour in both
- Settings with a live preview
- Scroll on the island to change what the pill shows

## Screenshots

| Music and lyrics | Lock screen |
|---|---|
| ![Music page of the island](docs/music.png) | ![Lock screen with the glass clock](docs/lockscreen.png) |
| **Clipboard** | **Tools** |
| ![Clipboard page of the island](docs/clipboard.png) | ![Tools page of the island](docs/tools.png) |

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
