# FakeLock

**A Mac / iPhone-style lock screen and Dynamic-Island notch for Windows, written in PowerShell + WPF.**

![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)
![PowerShell](https://img.shields.io/badge/PowerShell-5.1-5391FE?logo=powershell&logoColor=white)
![C#](https://img.shields.io/badge/C%23-.NET%20Framework-512BD4?logo=dotnet&logoColor=white)
![WPF](https://img.shields.io/badge/UI-WPF%20%2F%20XAML-68217A)
![ffmpeg](https://img.shields.io/badge/ffmpeg-required-007808?logo=ffmpeg&logoColor=white)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)


https://github.com/user-attachments/assets/de993089-9775-44c3-a72c-5a9eac85ed39


**Tech stack:** Windows PowerShell 5.1 · WPF / XAML · C# (compiled on first run with the built-in .NET Framework `csc.exe`) · YuNet + SFace face models (ONNX) on Windows ML · ffmpeg (webcam, screen recording, video wallpaper) · optional Remotion / React promo video in `promo/app`.

> [!WARNING]
> FakeLock is a **cosmetic** lock screen, not real security. The password is stored as an unsalted SHA-256 hash in `password.txt`, Face ID is 2D with no liveness check (a photo can unlock it), and `Ctrl+Alt+Del` still works. The optional setup scripts (`fix.ps1`, `autologon.ps1`) turn **off** Windows' own lock and sign-in password. Only use them on a personal machine where that is acceptable.

## 🍎 Built for WacOS

FakeLock was built on top of **[WacOS](https://github.com/renzyxx/WacOS)** by [@renzyxx](https://github.com/renzyxx), the macOS-style desktop for Windows (dock, menu bar, notch and more). WacOS gives you the Mac desktop; FakeLock adds the lock screen, Face ID and the live Dynamic-Island activities on top of WacOS's notch.

**If you like FakeLock, please go star and support [WacOS](https://github.com/renzyxx/WacOS) ⭐. It's the base this project grew from.**

FakeLock also runs without WacOS (it draws its own notch), but it was designed, tuned and tested alongside it. It's an independent, fan-made add-on, not an official WacOS project.

---

## Overview

FakeLock replaces the look of the Windows lock screen with a macOS / iOS-style one: big clock, round avatar, frosted-glass password box and an animated "notch" at the top of the screen. It runs as one hidden PowerShell process that sleeps in the background and appears when you press **Win + L** or when the PC wakes from sleep.

When unlocked, the same notch becomes a **Dynamic Island**: it springs open into small "live activity" pills for things happening on your PC — screen recording, music, volume, downloads, AI coding agents, earbuds and more. All motion uses tightly damped physics springs, and the app is tuned to keep CPU and RAM low.

## Key Features

### 1. Lock screen
Full-screen lock with date and time, your name and avatar (or initials) and a frosted-glass password box. The wallpaper is your desktop wallpaper, `wallpaper.jpg`, or a live `wallpaper.mp4`.

![Lock screen with clock, avatar and frosted password box](assets/lock-screen.png)

### 2. Password unlock
Type your password and it unlocks the moment it is correct — no Enter needed. The notch widens, a green tick draws and the padlock shackle springs open while the desktop fades in.

![Password unlock animation with green tick and open padlock](assets/password-unlock.png)

### 3. Face ID (webcam)
The notch opens into a card and scans with your webcam: a grey face turns into a spinning blue ball, then a green tick on a match. Press any key or click to open. A miss shakes a frowning face; typing the password after a miss teaches Face ID that look.

![Face ID scanning card in the notch](assets/face-id-scan.png)

### 4. Face ID setup
An iPhone-style setup card with a mirrored live camera preview. Look straight ahead, then nod and turn your head (up, right, down, left); each direction lights one of the four blue arcs round your face. (The screenshot below shows the older tick ring.)

![Face ID setup card with live preview and progress ticks](assets/face-id-setup.png)

### 5. Settings app
Open **FakeLock** from the Start menu (or run `FakeLock.exe`) to change your name, profile picture, clock font, weight and colour, the password box style (Frosted / Clear / Dark) and your password; to set up, test or reset Face ID; and to switch each feature on or off (Face ID scan, live wallpaper, volume, now playing, earbuds, battery, Wi-Fi, progress, AI agents, notifications). Changes apply to the running FakeLock within a second. **Use FakeLock** switches it all off (Windows lock screen and Win + L come back) and on again, and **Updates** installs new releases from GitHub in one click.

![FakeLock Settings app: Get started checklist](assets/settings-app.png)

### 6. Screen recorder
Press **Ctrl + Alt + R** to record the screen with ffmpeg (hardware NVENC encoding). The notch shows a red dot and timer; click it or press the shortcut again to stop. Videos are saved to `Videos\Recordings`.

![Recording pill with red dot and timer in the notch](assets/screen-recording.png)

### 7. Now playing
When music or video starts or changes track, the notch shows the cover art or player icon with animated bars.

![Now playing pill in the notch](assets/now-playing.png)

### 8. Volume and brightness
Volume and brightness changes show an iOS-style bar that springs to the new level.

![Volume / brightness level pill](assets/volume-brightness.png)

### 9. File progress
Copies, zips, extracts, browser downloads and Quick Share transfers show a green progress ring that fills as the job runs.

![Download / copy progress ring in the notch](assets/progress-ring.png)

### 10. AI agent status
Shows when a CLI coding agent (e.g. Claude Code) is working, needs your approval, or is done — with a chime. **Ctrl + Alt + U** shows the latest usage (cost and context) reported by Claude Code's status line.

![AI agent working pill in the notch](assets/ai-agent-status.png)

### 11. Earbuds and devices
Bluetooth earbuds show a turning earbuds image and a battery ring when they connect.

![Earbuds connected with battery ring](assets/earbuds-battery.png)

### 12. Notifications and more
New notifications bud a small ball off the notch with the app's icon. Other pills: clipboard "Copied", keyboard language, Caps Lock, charging / low battery, Wi-Fi and VPN changes, Silent mode, power mode (Quiet / Balance / Performance), and a camera / microphone privacy dot.

> [!NOTE]
> The **power mode** pill (Lenovo **Fn + Q**) and the automatic **charger GPU switching** (NVIDIA when plugged in, AMD on battery) have only been tested on a **Lenovo LOQ** laptop. They rely on Lenovo's own WMI events and on a laptop with both an AMD iGPU and an NVIDIA dGPU, so on other laptops they may not work, or may need changes.

![Notification ball beside the notch](assets/notification-ball.png)

![More notch activities: copied, language, battery, Wi-Fi](assets/notch-activities.png)

### 13. Synced lyrics
Turn on the lyrics button in the expanded player and the music pill shows the current line, rolling to the next one in time with the song. The pill grows to fit the line (up to a set width) and long lines scroll and fade under the visualizer. Lyrics come from Better Lyrics, NetEase and LRCLIB, in the song's own language, and are cached in `lyrics\`. The album cover replaces the app icon, and clicking it (or double-clicking the pill) opens the player app.

![Lyrics rolling in the music pill](assets/lyrics-pill.png)

### 14. Timer
Right-click the notch to set a timer on an iPhone-style minute ruler (scroll or drag, with the picker's tick sound), then **Start Timer**. The pill shows a draining orange ring and the time left; hover for pause and cancel. When it ends, "Done" takes the centre and chimes until you stop it.

![Timer setter: minute ruler, Start Timer and 15:00](assets/timer-setter.png)

![Running timer in the notch](assets/notch-timer.png)

![Expanded timer with pause and cancel](assets/timer-expanded.png)

### 15. Live activities on the lock screen
Whatever is running (timer, music, Claude Code, downloads) shows as cards under the clock, newest first: a frosted player with cover, progress, controls and the current lyric, and solid cards for the timer and Claude. The buttons work without unlocking and typing still goes to the password box.

![Timer and Claude Code cards on the lock screen](assets/lock-live-activities.png)

> Several activities at once: the newest one is the main pill and older ones ride beside it as balls; scroll on the notch to cycle through them.

---

## Prerequisites

| Requirement | Why | Notes |
|---|---|---|
| Windows 10 or 11 | WPF, WinRT face detector | Tested on Windows 11, 1920x1080 at 125 % scaling, Lenovo LOQ only |
| [WacOS](https://github.com/renzyxx/WacOS) | macOS-style desktop FakeLock is built for | Recommended; FakeLock still works without it |
| Windows PowerShell 5.1 | Runs `lock.ps1` | Built into Windows. Not PowerShell 7 |
| .NET Framework 4.x | Compiles the C# helpers on first run | Built into Windows |
| [ffmpeg](https://ffmpeg.org/) on `PATH` | Face ID camera, screen recording, video wallpaper still | `winget install Gyan.FFmpeg` |
| Webcam | Face ID | Optional |
| NVIDIA GPU | Screen recorder uses `h264_nvenc` | Optional; only for recording |

> **Tested hardware:** so far FakeLock has only been tested on one laptop, a **Lenovo LOQ** (AMD iGPU + NVIDIA dGPU). Other laptops should work for the core lock screen and notch, but the power-mode and GPU-switching features are Lenovo-specific. Reports from other machines are welcome in [Issues](https://github.com/lamjs06/FakeLock/issues).

No `npm install` or `pip install` is needed for the app itself. (The optional promo video tools have their own dependencies — see [Promo video](#promo-video-optional).)

## Installation

### Easy way: FakeLock.exe

1. Download **FakeLock.exe** from the [latest release](https://github.com/lamjs06/FakeLock/releases/latest).
2. Double-click it. Windows SmartScreen may say *"Windows protected your PC"* because the exe is not signed: click **More info → Run anyway**.
3. Click **OK** to install. It goes to `%LOCALAPPDATA%\FakeLock`, needs no admin rights, and adds **FakeLock** to the Start menu.
4. The **Get started** page walks you through the rest: start FakeLock, set a password, install ffmpeg, set up Face ID, start with Windows and take over **Win + L**.

Open **FakeLock** from the Start menu any time to change settings. Running a newer FakeLock.exe updates in place and keeps your password, Face ID and pictures. Remove it from **Settings → Apps → Installed apps**, or **About → Uninstall** in FakeLock.

To build the exe yourself: `powershell -ExecutionPolicy Bypass -File .\installer\build.ps1` (writes `dist\FakeLock.exe`).

### Manual way (from source)

Run these in **PowerShell**:

```powershell
# 1. Clone the repo
git clone https://github.com/lamjs06/FakeLock.git
cd FakeLock

# 2. Install ffmpeg (skip if `ffmpeg -version` already works)
winget install --id Gyan.FFmpeg -e

# 3. Copy the example config (reference only: FakeLock has no secrets and does not read .env)
Copy-Item .env.example .env

# 4. Set your lock password (stored as a hash in password.txt)
powershell -NoProfile -STA -ExecutionPolicy Bypass -File .\lock.ps1 -SetPassword

# 5. Start FakeLock (it waits in the background; the first start compiles WinL.dll and FaceCam.dll)
powershell -NoProfile -STA -ExecutionPolicy Bypass -File .\lock.ps1
```

To start it hidden with no console window, double-click `launcher.vbs` instead of step 5.

### Optional: start at sign-in and take over Win + L

Windows reserves **Win + L** for its own lock. `fix.ps1` disables that (so FakeLock's keyboard hook gets the key) and adds a **FakeLock** scheduled task that runs `launcher.vbs` at sign-in. Run it in an **administrator** PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File .\fix.ps1
```

`autologon.ps1` (also admin, optional) turns on automatic sign-in with a blank password: `.\autologon.ps1 -UserName 'Your Windows account name'`. Read the warning at the top before using either script.

## How It Works / Usage

1. **Lock:** press **Win + L** (after turning on **Use Win + L for FakeLock** in Settings, or running `fix.ps1`) or wake the PC from sleep. FakeLock does not lock at sign-in.
2. **Unlock with a password:** start typing. It unlocks as soon as the password matches.
3. **Set up Face ID:** open FakeLock Settings → **Face ID → Set up**. Look straight at the camera, then slowly move your head up, right, down and left until the ring is full.
   - Pick your webcam under **Face ID → Camera** in Settings.
4. **Unlock with Face ID:** the scan starts when the lock appears. After the green tick, press any key or click. If it gives up, click the notch (or the hint) to scan again.
5. **Settings:** open **FakeLock** from the Start menu. From source, build it with `installer\build.ps1` and run the `FakeLock.exe` it puts next to `lock.ps1`. Choices are saved to `style.json`. Put `avatar.jpg`, `wallpaper.jpg` or `wallpaper.mp4` next to `lock.ps1` to use your own pictures; `name.txt` holds the shown name.
6. **Record the screen:** **Ctrl + Alt + R** to start and stop, or click the red pill to stop. A desktop shortcut to `record-toggle.vbs` also toggles recording.
7. **Live activities:** nothing to do — pills appear on their own while unlocked. When several things run at once (e.g. music and a download), click the small side ball to swap which one sits in the notch. Click the pill itself to jump to the app behind it: an AI agent opens Claude (or its terminal), a download brings up its browser, Quick Share opens Quick Share.
8. **AI agent status (optional):** FakeLock watches `agents\<name>.state` files containing `working`, `approval`, `input` or `done`. For Claude Code, add hooks to `~/.claude/settings.json` that write those words, replacing `C:/path/to/FakeLock` with your folder:

   ```json
   {
     "hooks": {
       "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "echo working > C:/path/to/FakeLock/agents/claude.state" }] }],
       "Notification": [{ "matcher": "permission_prompt", "hooks": [{ "type": "command", "command": "echo approval > C:/path/to/FakeLock/agents/claude.state" }] }],
       "Stop": [{ "hooks": [{ "type": "command", "command": "echo done > C:/path/to/FakeLock/agents/claude.state" }] }]
     },
     "statusLine": { "type": "command", "command": "bash C:/path/to/FakeLock/agents/claude-statusline.sh" }
   }
   ```

   The status line script saves usage data for **Ctrl + Alt + U**.
9. **Restart FakeLock:** end the `powershell.exe` process running `lock.ps1` (not while recording), then run `schtasks /run /tn FakeLock` or `launcher.vbs`.
10. **Troubleshooting:** everything is logged to `log.txt` next to `lock.ps1`. Self-tests are listed in `.env.example`.

### Files FakeLock creates (kept out of git)

| File | Contents |
|---|---|
| `password.txt` | SHA-256 hash of your password |
| `face.dat` | Your Face ID data |
| `name.txt`, `style.json` | Shown name, Settings choices |
| `log.txt` | Log |
| `WinL.dll`, `FaceCam.dll` | Compiled helpers (rebuilt automatically when missing or when `winl.cs` / `facecam.cs` changes) |

## Promo video (optional)

`promo/app` is a [Remotion](https://www.remotion.dev/) project that builds the promo video from screen-recorded clips. The clips (`promo/app/public/*.mp4`) are not in the repo because of their size, so add your own recordings there first.

```powershell
cd promo/app
npm install
npm run dev
```

The Python helpers in `promo/` need `pip install -r promo/requirements.txt` and ffmpeg.

## License

Released under the [MIT License](LICENSE).
