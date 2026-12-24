# What is new in PlayIsland 2.0 (before: FakeLock)

Compared with version 1.8, the PowerShell app. "New" was not there before. "Better" was there and is redrawn or extended.
"Demo first" means it is built but was never tested with the real thing: try it before you film it.

## Best shots for a promo
1. The "..." button on the lock: the menu pours out of it like a drop of water, and flows back.
2. Dragging the lyrics / queue slider at the bottom right: a glass drop that bends the icons under it.
3. The island opening: black at the top, clear glass at the bottom, and the tab bar drips out of it.
4. Lock cards that melt together, fold into a stack and open with the wheel.
5. Win+L, Face ID and unlock in one take, with the frosted clock.

## Liquid glass
- New: real glass on the lock cards, password box and buttons. It bends the wallpaper behind it.
- New: cards that come close melt into each other.
- New: glass knobs on the song, volume and lyrics / queue sliders. They swell when held and settle back to white.
- New: the "..." menu pours out of its button and back.
- New: buttons swell and wobble when clicked.
- New: frosted clock like macOS. It takes the colours of the wallpaper behind it.

## Lock screen
- New: status row with battery, air quality, weather and sunset.
- New: artwork page with the cover over the whole screen, drifting slowly, and a small clock.
- New: Playing Next queue, shuffle and repeat (the queue works with ytm-rs only).
- New: song menu to open the music app and to choose the speaker.
- New: four or more cards fold into a stack. The wheel opens them one by one.
- New: Focus and Stay Awake cards.
- New: earbuds card with battery (demo first).
- New: the island shows the sound mode of Galaxy Buds (ANC, Ambient, Adaptive, off) when they connect and when you switch it, with a small animated icon for each.
- New: the headphones tab shows the battery of the left bud, the right bud and the case.
- New, not yet tested on real buds: sound mode and batteries of Redmi, Xiaomi and Soundcore earbuds.
- New: the battery of a Logitech wireless mouse on the lock screen and in the headphones tab, with one warning at 20 % (tested with a G304 only).
- New: while nothing runs the island shows one icon and one short value, a new one every minute: date, weather or rain, sunset, next event, a low battery.
- New: the calendar page lists coming events below today. Press a date to see its events, press it again to go back; the arrows turn the month.
- Fixed: a WhatsApp call that rings in its own window, without a notification, now shows on the island.
- New: two minutes before a calendar event with a Google Meet, Zoom or Teams link, one click on the island joins it.
- New: a login code in a notification can be copied with one click. The island never shows the digits, and no clipboard history keeps them.
- New: reminders. Press Ctrl + Alt + M, or the bell on the timer page, and write "call mom 6pm". They survive a restart.
- New: pin up to two texts on the clipboard page. Open a copied link, or show it as a QR code for your phone.
- New: the island says when an app does not respond, and can close it.
- New: "No internet" when Wi-Fi is still connected but the internet is gone, and "Back online".
- New, off by default: a reminder to take a break after 50 minutes.
- New: a clipboard tab with your last six copies, and the low battery pill in the look of the iPhone.
- New: the dot also shows screen recording by other apps (red) and location (blue). Google Calendar can be connected in Settings.
- New: a headphones tab in the island with a glass slider that changes the mode of the buds. Not while Samsung's Galaxy Buds app on the PC holds the channel.
- New: Claude's permission requests can be allowed or denied after Face ID. Needs `FakeLockR.exe --approve on` (demo first).
- New: the Windows sign-in picture follows the wallpaper.
- Better: lyrics beside the artwork, now word by word when the song has the timing.
- Better: the digits of the clock roll.

## Music players
- Works with every player that shows up in the Windows media controls: Spotify, YouTube Music, browsers, Apple Music and more.
- New: "Open Spotify" and the like, also for browsers, web apps and Store apps.
- New: two players at once no longer mix up their buttons. Frames around covers and "(Official Video)" in names are removed.
- Playing Next: ytm-rs only. No other player tells Windows its list. (Spotify and Apple Music: demo first.)

## Dynamic Island
- New: opens into pages with a tab bar: home, tray, tools. A glass drop slides between the tabs and can be dragged. The wheel switches tabs too. All three are one size.
- New: open pages turn into clear glass at the bottom and darken over a bright screen, so text stays readable.
- New: file tray. Drop files on the island and keep them there, or send them with Quick Share.
- New: tools page: timer, Focus 25, Awake, Record, Calendar, Lock.
- New: calendar with day list, month and new event. Google Calendar needs your private link in `calendar.txt` (demo first).
- New: agent page with the steps, the changed file with added and removed lines, and usage limits for Copilot and Antigravity.
- New: call island for Discord and WhatsApp (demo first; Discord mute and leave need `discord.json`).
- New: segmented volume bar and a cover that flips when the song changes.
- Better: one shape that morphs between everything, with bouncy springs.
- Better: notifications show the app's icon and name.

## Settings
- New: liquid glass look with see-through cards.
- New: a glass drop moves the switches, sliders, sidebar and choices. Buttons swell and wobble.
- New: the drop in the sidebar, fonts, thickness, clock colours and password box styles can be dragged with the mouse.

## Kept from the old app
- Face ID, its setup that grows out of the island, and unlock at once or wait for a key.
- Side balls, recorder, timer ruler, clipboard, Quick Share, download and copy progress, Fn key messages, video wallpaper.

## Speed and safety
| | Version 1.8 | Now |
|---|---|---|
| Start of the program to lock on screen | 12 to 18 s | 0.2 to 0.4 s |
| Lock screen, share of one processor core | 61 % (may include the camera) | about 3 % with glass, without the camera |
| Lock screen, memory | 478 MB | 250 to 335 MB with glass |
| Moving | 104 fps average | 144 fps, 6 of 847 frames late |

- If the app crashes it closes and starts again, so the lock can never stay stuck on the screen.
- If the glass engine fails, the cards turn black and the lock keeps working.

## New name, new start
- New: the app is called PlayIsland and has a new icon. Password, face and settings of FakeLock stay.
- New: a clean welcome tour with an Auto / Light / Dark glass slider in the corner (also changes Settings), six short animated pages. The island page is a film of the real island and its glass drop. Again any time from Settings > Get started.
- New: on Windows without a menu bar the island can slide away while a window is under it (off by default, asked in the tour), and comes back for news or when the mouse rests at the top edge.

## For other PCs
- The download holds the Rust app; it needs no extra Microsoft runtime. Version 2.0.0.
- Weather follows the city from Settings > Lock Screen. Without a city it is off.
- New: screen recordings have sound, the one your speakers play. A switch in Settings turns it off.
- Recording works with NVIDIA, AMD and Intel graphics, or with the processor alone (Intel not tested).
- Face ID takes the first camera when none is chosen.
- A new screen scale is used at once. The lock was drawn at six screen sizes from 1024x768 to 3840x2160 and 3440x1440.
- Phones no longer show "Connected". Wi-Fi messages wait while Quick Share runs.

## Do not claim in a promo
- "Secure": it is a cosmetic lock. Face ID is a 2D check and a photo may pass it.
- Search in the island, an artist page and moving covers: not in this build.
- "Works on every PC": used on one Lenovo LOQ only (1920x1080, 125 %). Not tried: a second screen, a PC without WacOS, Windows 10.
