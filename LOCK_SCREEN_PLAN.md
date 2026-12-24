# Lock screen plan

Built on 22 December 2026. All four steps are in the app.

Reference: getdroppy.app/features/lock-screen, the Droppy blog post and your pictures 6 and 7. Ideas and motion only. No Droppy code, logo or images.

## What stays as it is
- Clock, date and status row (battery, air quality, weather, sunset).
- Face ID island, password box, wrong-password shake, unlock on match.
- The watchdog that takes the fake lock away if the app hangs.
- The real Windows lock.

## Steps
Each step is one commit and can be used alone.

### 1. Artwork page (picture 6)
| Part | Now | New |
|---|---|---|
| Time and date | Top centre | Same |
| Title and artist | Left | Left, with a round "…" button at the right |
| Row of controls | Previous, pause, next | Shuffle, previous, pause, next, repeat |
| Volume | Bar | Same |
| Bottom left | Button back to the wallpaper | Same |
| Bottom right | One lyrics button | One pill: lyrics, queue |

- Shuffle and repeat use the Windows media controls. If the music app does not offer them, the buttons are not shown.
- "…" opens a small menu: open the music app, choose the speaker.
- No star and no microphone button: Windows cannot tell the music app to like a song, and a button that does nothing is not allowed.

### 2. Card stack (V3)
- Player card in the low centre. A Focus card or a Stay Awake card comes out from under it and pushes it up. Equal gaps between cards.
- Focus: round pause and close buttons at the left, "Focus 24:53" in orange at the right.
- Stay Awake: close button at the left, "Stay Awake 41:54" in orange at the right.
- Digits roll when they change.
- Agent, copy and recording cards are already there. They get the same movement.

### 3. Playing Next (picture 7)
- Artwork and controls slide left, the list is on the right. Same movement as the lyrics page.
- ytm-rs has no interface for other programs. It does save its song list in `data/app.ron`. FakeLock can read that file and never writes to it.
- Tested: ytm-rs saves the file about every 30 s while it plays, with the current position. The song title decides the place. If the title is not in the list, the queue button is hidden.
- Tapping a song presses Next until it plays, and gives up 10 s after the last step.
- Other music apps: no list, so no queue button.

### 4. Background
- Blurred artwork that drifts slowly. The whole drift is one large picture moved by the graphics card, so it costs little.
- Real moving covers are not possible: Windows does not provide them.

## Motion
| Movement | Timing | Source |
|---|---|---|
| Wallpaper to artwork | Cross fade, 50 % at 66 ms, 95 % at 216 ms. The card fades out at the same time | K1, measured |
| Artwork to wallpaper | 50 % at 51 ms, 95 % at 165 ms | K2, measured |
| Artwork page to split page | Slides left, 307 ms response, no overshoot. Clock goes to the top right corner | K3, measured |
| Lyrics to queue | Old page out in 65 ms, new page in in 65 ms. The white dot swells into a drop of glass, slides to the new icon and settles. It can be dragged | K4, iOS 26 videos |
| Song picked in the list | Its row rises to the top in about 350 ms, the others dim and move down | K5, estimated |
| Song change | Cross fade, 50 % at 200 ms, 95 % at 433 ms | K6, measured |
| Card joins the stack | Comes out from under the player, fades in over 100 to 200 ms | K7, estimated |

## Glass
Built on 2026-12-22: cards, password box, and the buttons and menu of the artwork page. See `LIQUID_GLASS_PLAN.md`.

## Done when
1. Pictures of each page beside pictures 6 and 7 show the same layout and equal gaps.
2. Frame captures match the table above.
3. Processor use while locked, measured with music: wallpaper 0.6 % of a core, artwork page under 1 %, queue page 2.5 %. The desktop compositor takes about 5 % more while the artwork drifts.
4. Face ID, password, Win+L, a crash and a hang still end in a way that never traps you.
