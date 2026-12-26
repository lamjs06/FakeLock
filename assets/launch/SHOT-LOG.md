# Shots of the launch films, 26 December 2026

Everything was recorded from the running app on the real screen, 1920 x 1080 at 60 pictures a second, and plays at real speed.
To cut again: change a line in `edit/edit.py` and run `python edit.py`. The clips are in `raw/`, which git leaves out, as it does the films and the music.

| Clip | Shows | What was made up |
|---|---|---|
| 01 | Lock screen and its unlock | Unlocked by the app's own `--lock-demo` timer. No face was used |
| 02 | Player and synced lyrics | Our own song, cover and lyrics |
| 03 | Turning the wheel through the pages | - |
| 04 | Claude at work, needs you, done | The steps came through the app's own hook, not from a real session |
| 05 | Sound mode and battery | Nothing: real Galaxy Buds |
| 06 | Clipboard, an older copy is pasted | The copies |
| 07 | Translate | The sentence. The translation came from Google Translate |
| 08, 09, 10 | Notes, timer, reminder | The words |
| 11 | Drag to uninstall | "Puzzle Box", a small app made for this. Its own uninstaller really removed it |
| 12 | Settings, two languages, clock styles | The name Alex |
| 13 | With WacOS | The text in the window |
| 14 | Video wallpaper, four clock styles, live activities, password | The password |

## Differences from the script
- **No face unlock.** Nobody sat at the camera. The films say "Password unlock".
- **No widgets and no reply on the lock screen.** The app does not have them there. The film shows the live activities instead.
- **The glass of the open pages.** Windows hides these pages from screen recorders, because the app looks at the desktop behind them. For the recording a private build got a saved picture of the same desktop. The app that people download is not changed. It looks the same on a desktop that does not move.
- **The desktop icon of Puzzle Box** and the picture under the mouse came from a small helper. The drag and the file were real.
- **Music:** made by `promo/music3.py`, no samples.
- The desktop picture and the canyon video are wallpapers of Apple, chosen by the owner.
