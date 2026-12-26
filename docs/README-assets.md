# Pictures for the README

Recorded from the running app on 26 December 2026 with made-up data (`assets/launch/SHOT-LOG.md` says how). Keep the names, because `README.md` links to them.

| File | Shows | Format |
|---|---|---|
| `hero.gif` | The island opens for a song, with synced lyrics, 3 to 5 seconds, as a loop | GIF, 800 px wide, less than 10 MB |
| `wacos-combo.png` | The whole desktop with PlayIsland and WacOS | PNG, 1920 x 1080 |
| `features/*.webp` | One picture for every feature, drawn by the app itself with made-up data. `features/make.py` says how to make them again | WebP |

Before you save a picture:

- Clean desktop: no icons, other apps closed, Do Not Disturb on.
- No personal data: no real name, photo, message, file path, e-mail or notification.
- Look at every picture again at full size before you commit it. A picture on GitHub stays in the history.

A GIF of the right size from a recording:

```powershell
ffmpeg -i in.mp4 -vf "fps=30,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" -loop 0 docs\hero.gif
```
