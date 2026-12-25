<div align="center">

# PlayIsland

**A Dynamic Island and a liquid glass lock screen for Windows.**<br>
Free. Open source.

![PlayIsland film: the island turns into the player, lyrics, files, an AI agent, earbuds, a timer and a login code, then the album cover becomes the glass lock screen](assets/film.webp)

[**Download for Windows 11**](https://github.com/lamjs06/PlayIsland/releases/latest) &nbsp;·&nbsp; [What is new](https://github.com/lamjs06/PlayIsland/releases/tag/v2.0.0)

![Windows 11](https://img.shields.io/badge/Windows-11-0078D6?logoColor=white)
![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![C#](https://img.shields.io/badge/C%23-512BD4?logoColor=white)
[![License: MIT](https://img.shields.io/badge/License-MIT-lightgrey.svg)](LICENSE)

</div>

> [!WARNING]
> **PlayIsland is for looks, not for security.** It does not replace the Windows sign-in. Face ID is a 2D check, so a photo of you may open it, and `Ctrl + Alt + Del` still works. Use it on your own PC, where that is fine.

PlayIsland was called FakeLock before version 2.0. The folder and some file names still say FakeLock, so an update keeps your password, face, pictures and settings.

## The island

A small black pill at the top of your screen. It grows when something happens, shows the one thing that matters, and opens when you click it.

### Your music

Cover, controls and lyrics that follow the song. It works with the media players that Windows can control.

![The music pill opens into the player, then the lyrics](assets/loop-island.webp)

### Your AI, at work

While Claude Code works, the pill shows its star and the tokens of the session. Open it to see the steps, the file it edits and the time. It says "Approve" or "Answer" when it needs you. Copilot works too. [Set it up](#connect-an-ai-agent).

![The AI agent page ticks off its steps](assets/loop-ai-agent.webp)

### Your time, your screen, your codes

Right-click the island for a timer. Press `Ctrl + Alt + R` to record the screen. When a notification brings a login code, one click copies it, and the island never shows the digits.

![A timer is set and runs, a recording joins it, and a login code is copied](assets/loop-time.webp)

### Your buds

Batteries and the sound mode of Galaxy Buds, on a glass slider. Tested with Buds4 Pro only. Redmi, Xiaomi and Soundcore buds are built in, but not tested yet.

![The earbuds page with sound modes and batteries](assets/loop-buds.webp)

### And the small things

- **Files:** keep files on the island for a moment, or send them with Quick Share.
- **Clipboard:** your last 24 copies, sorted by kind, each with the app it came from. Pin two of them, or turn a link into a QR code for your phone.
- **Calls:** who is calling on WhatsApp or Discord, and how long you have talked.
- **Meetings and reminders:** join a Meet, Zoom or Teams call in one click. Write `call mom 6pm` and it reminds you.
- **System:** volume, brightness, battery, Wi-Fi, VPN, keyboard language, downloads and copies, apps that stopped responding, and dots for camera, microphone, screen and location use.

Several things at once? The newest is the pill, and the others wait beside it as small balls. You can turn features off in Settings.

## The lock screen

### Real liquid glass

The cards bend the wallpaper behind them, melt together when they come close, and fold into a stack. Use your desktop wallpaper, a picture of your own or a video.

![Glass cards on the lock screen unfold and fold again](assets/loop-glass.webp)

### It knows your face

Your webcam scans, a green tick draws, and the desktop opens. Or just type: the lock opens as soon as the password is right, without Enter.

![Face ID: the face is scanned, a green tick, and the desktop opens](assets/loop-face-id.webp)

## Install

1. Download **PlayIsland.exe** from the [latest release](https://github.com/lamjs06/PlayIsland/releases/latest).
2. Open it. The file is not signed, so Windows may warn you: choose **More info**, then **Run anyway**.
3. Follow the welcome tour. It sets up your password, Face ID and `Win + L`.

No admin rights are needed. To update from 1.8, use **Updates** in Settings or run the new file. To remove it, use **Settings → Apps → Installed apps**.

`FakeLock.exe` in the release is the same file. Version 1.8 looks for that name when it updates.

### What you need

| | |
|---|---|
| **Windows 11** | Windows 10 was not tried |
| **A graphics card** | For the glass. Without it the cards are plain, and everything else works |
| **[ffmpeg](https://ffmpeg.org/)** | For Face ID, screen recording and video wallpapers. The tour can install it, or run `winget install Gyan.FFmpeg` |
| **A webcam** | Only for Face ID |

## Shortcuts

| Press | To |
|---|---|
| `Win + L` | Lock, after you let PlayIsland take it over |
| `Ctrl + Alt + R` | Start and stop a screen recording, saved in `Videos\Recordings` |
| `Ctrl + Alt + M` | Write a quick reminder |
| `Ctrl + Alt + U` | See the AI agent page |
| Right-click the island | Set a timer |
| Scroll on the island | Change what the pill shows |

## Good to know

- **Tested on one PC:** a Lenovo LOQ with Windows 11, 1920 × 1080 at 125 %. If something looks wrong on yours, please [open an issue](https://github.com/lamjs06/PlayIsland/issues) with your Windows version, graphics card and screen scale.
- **Lenovo only:** the power mode pill (`Fn + Q`) and the switch between the two graphics cards were made for the LOQ.
- **Mouse battery:** tested with a Logitech G304 only.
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

Something went wrong? Look in `log-rust.txt` in the same folder.

## Connect an AI agent

Claude Code tells PlayIsland about each step through its hooks. Add this command to `~/.claude/settings.json` for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification` and `Stop`:

```text
"C:/Users/YOU/AppData/Local/FakeLock/FakeLockR.exe" --hook claude
```

`YOU` is the name of your user folder.

Set `statusLine` to the same program with `--statusline` to see your usage limits. For Copilot, use `--hook copilot <event>` in `~/.copilot/hooks/fakelock.json`.

## Build it yourself

You need [Rust](https://rustup.rs/) with the MSVC build tools.

```powershell
git clone https://github.com/lamjs06/PlayIsland.git
cd PlayIsland
powershell -ExecutionPolicy Bypass -File .\installer\build.ps1
.\dist\PlayIsland.exe
```

The app is in `rust` (Direct2D for the island, wgpu for the glass), Settings and the installer are in `installer` (C#), and the face models are in `models`. Run the tests with `cargo test` in `rust`. The old PowerShell version 1.8 (`lock.ps1`) is deprecated: it gets no new features and is only here as the way back.

> [!WARNING]
> Two old setup scripts of 1.8, `fix.ps1` and `autologon.ps1`, turn **off** the lock and the sign-in password of Windows itself. Version 2.0 does not need them.

<details>
<summary><b>Make the film</b></summary>

<br>

The real island and lock code draws the film off screen, with a made-up song, name and numbers. Nothing is recorded from a screen. `promo/music3.py` makes the music, and [Remotion](https://www.remotion.dev/) puts it together. You also need ffmpeg and `pip install -r promo/requirements.txt`.

```powershell
$env:PROMO_DIR = "$PWD\promo\out"; mkdir $env:PROMO_DIR
python promo\wall.py $env:PROMO_DIR
cd rust; cargo test --release promo_ -- --ignored --test-threads 1; cd ..
python promo\music3.py $env:PROMO_DIR\wide.wav 72.5 8 44 52 60 66 "2.6 5.2 8.4 15.8 19 23.9 28.6 30.6 33 36.2 37.7 39.2 40.4 46.9 49.4 62.1"
python promo\music3.py $env:PROMO_DIR\tall.wav 59 6 34 42 48 54 "2 4 6.4 12.6 15 18.8 22.4 24.4 26.2 27.7 29 30 36.6 38.8 50"
cd promo\app; npm install
npx remotion render Wide ..\final\PlayIsland-landscape.mp4 --public-dir $env:PROMO_DIR --color-space=bt709
npx remotion render Tall ..\final\PlayIsland-portrait.mp4 --public-dir $env:PROMO_DIR --color-space=bt709
```

</details>

## Built for WacOS

PlayIsland was made on top of **[WacOS](https://github.com/renzyxreal/WacOS)** by [@renzyxreal](https://github.com/renzyxreal), the Mac-style desktop for Windows. It also runs without it. If you like PlayIsland, please give [WacOS](https://github.com/renzyxreal/WacOS) a star too: it is where this project began. PlayIsland is an independent fan project, not part of WacOS and not connected to Apple.

## License

[MIT](LICENSE)
