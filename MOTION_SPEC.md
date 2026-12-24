# MOTION_SPEC

Measured from the files in `references/`. MEASURED = read from frames or pixels. ESTIMATED = judged by eye or inferred.

Source videos (variable frame rate, about 60 fps):

| ID | File | Frames | Shows |
|---|---|---|---|
| V1 | `Screen_Recording_20261222_084308` | 752 | hover, open player, song change, close |
| V2 | `Screen_Recording_20261222_084329` | 625 | search field and results |
| V3 | `Screen_Recording_20261222_084623` | 2127 | lock screen, lyrics, queue, artist card |
| V4 | `Screen_Recording_20261222_085307` | 1066 | side pills, player, Playing Next |

Unit: `P` = compact pill height (31 px in V1, 30 px in V4). Sizes scale with P. All videos are phone screen recordings of a scaled web video, so allow about 1 px of error.

## Shared springs

| Name | Response | Damping | Stiffness / damping (mass 1) | Overshoot | Use |
|---|---|---|---|---|---|
| GROW | 0.38-0.40 s | 0.75 | 265 / 24.5 | about 3 % | anything that gets bigger |
| COLLAPSE | 0.29-0.31 s | 0.95-1.0 | 440 / 41 | 0 % | anything that gets smaller |

MEASURED: curve fits have 0.4 to 1.4 px RMS error. Individual fits: V1 open W 402 ms / 0.74, V1 open H 381 / 0.77, V1 close W 290 / 0.99, V1 re-grow W 365 / 0.77, V2 field open 378 / 0.75, V4 queue open 399 / 0.76, V4 queue close 308 / 0.95.

Interruption: no reference shows an interrupted animation. ESTIMATED rule, from the request: a new target keeps the current position and velocity. No restart and no jump.

## Island

### I1 Hover (V1 2.89-3.17 s)
- Trigger: pointer enters the pill.
- Size: 4.4P x 1.0P to 4.87P x 1.13P in about 150 ms, then it starts to return at 3.09 s. MEASURED
- Radius: half the height. MEASURED by eye on the frames
- Easing: critically damped. ESTIMATED (one short sample)

### I2 Open pill to player (V1 3.22-3.60 s)
- Trigger: click or hover open. The video does not show which. ESTIMATED
- Size: 4.4P x 1.0P to 9.4P x 4.95P, top edge fixed, centred. GROW on width and height together. MEASURED
- Peak at 270 ms: 9.55P x 5.06P. MEASURED
- Radius: 0.5P to about 1.2P. ESTIMATED
- Content: the pill content is gone by the first moving frame. The box is empty black for about 70 ms, then the player fades in over 65 ms with a slight blur. MEASURED to one frame (17 ms)
- Page tabs (home, tray, grid) appear below the box one frame after the player starts to fade in. MEASURED

### I3 Close player to pill (V1 8.97-9.43 s)
Two stages, one shape:
1. Content fades in 35 ms. The box COLLAPSES to a blob of 1.95P x 1.0P in about 215 ms. MEASURED
2. The blob GROWS in width to 4.4P x 1.0P, starting at 9.19 s. The cover fades and un-blurs in on the left from about 9.33 s, the waveform on the right. MEASURED

### I4 Pill to search field (V2 2.35-3.05 s)
1. Pill 4.4P to blob about 1.9P wide in 230 ms. MEASURED
2. Blob to field: 16.3P x 1.45P, GROW, peak +2.9 %. MEASURED
3. Results panel appears at the first typed key in one frame, no slide. MEASURED. The recording may have dropped frames there

### I5 Playing Next (V4)
- Trigger: list button in the player.
- Open 10.35-10.60 s: only the height grows, +8.9P, GROW. Rows fade in as space appears. MEASURED
- Close 12.70-12.97 s: height COLLAPSES by the same amount. MEASURED
- Width stays 9.7P. MEASURED

### I6 Side pills (V4 4.10-4.24 s)
- Date pill on the left and weather pill on the right, separate from the main pill, each 1.0P high.
- They come out from behind the main pill about 150 ms after it settles and take about 130 ms. MEASURED
- They go back behind it before the main pill opens. ESTIMATED

### I7 Song change (V1 6.80-7.08 s)
- The old cover squeezes horizontally to zero in about 65 ms. Title, artist and time change at the zero point with no fade. MEASURED
- The new cover opens from zero width as a blurred image (about 70 ms), then sharpens (about 100 ms). MEASURED

## Progress bars

| Style | Source | Values |
|---|---|---|
| Segmented | `084937` (volume) | 16 segments. Each 35 px long, 3.5 px gap, 11 px high, white on dark grey. The active segment fills partly. MEASURED |
| Thick bar | V1, `084909` (player) | Height 0.29P, fully round ends, light grey fill on dark grey track, time left and right. MEASURED |
| Knob bar | V1 7.0 s | At 0:00 the fill is a round dot as wide as the bar is high. MEASURED |
| Thin bar | `084202` (agent file card) | 4 px in a 328 px high image, orange fill, dim orange track. MEASURED |
| Ring | `084956` (AirPods) | 104 px outside diameter, green arc, dark track, round ends, bold number inside. MEASURED |
| Delivery bar | `9161_wide` | Blue fill, dark track, round ends, full width under the text. MEASURED by eye |

Fill movement between values is not shown in any reference. ESTIMATED: GROW without overshoot past 0 or 100 %.

## Lyrics

- L1 word fill (V3 6.5-10.8 s): the current line is white and bold. Words fill from grey to white from left to right, and the fill moves inside a word too. MEASURED
- L2 line roll (V3 7.77-8.06 s): critically damped, 280 ms response, no overshoot. MEASURED. All lines move together. ESTIMATED
- L3 other lines: dimmer and more blurred with distance. MEASURED by eye
- L4 lyrics page on the island (`084219`): 4 lines, current one white, the others grey, bottom fades into glass, tabs below. MEASURED

## Lock screen (V3)

- K1 wallpaper to full-screen artwork, 28.98 s: cross fade, 50 % at 66 ms, 95 % at 216 ms. The compact card fades out in the same time. MEASURED
- K2 artwork to wallpaper, 21.06 s: 50 % at 51 ms, 95 % at 165 ms. MEASURED
- K3 split layout, 5.34-5.75 s: artwork and controls slide left, critically damped, 307 ms response. The clock moves to the top right corner and shrinks. The mirrored, blurred artwork fills the right side. Slide MEASURED, clock path ESTIMATED (the fit was poor)
- K4 page change (lyrics, artist, queue), 10.84 s and 14.46 s: old page fades and shrinks slightly in about 65 ms, new page fades and grows in about 65 ms. The white dot slides to the new tab. MEASURED
- K5 song picked in the queue, about 17 s: its row rises to the top above the others, which dim and move down. Order MEASURED, timing ESTIMATED at 300 ms
- K6 song change on the artwork, 19.57 s: cross fade, 50 % at 200 ms, 95 % at 433 ms. MEASURED
- K7 widget stack, 22.3-23.6 s: a Focus card, then a Stay Awake card, comes in under the player and pushes it up. MEASURED order, ESTIMATED timing: GROW
- K8 clock: date above a large glass clock, one status row below (battery, air quality, weather, sunset). MEASURED by eye

## Background material

In every reference the material is solid black at the top and turns to dark glass near the bottom. In the V1 player the change starts at about 60 % of the height. MEASURED. Not built this round.

## Old island animations (from lock.ps1, kept exactly)

P = pill height at rest. Curves (winl.cs): Spring z 0.82, Pop z 0.7 (both w 10), Out = critically damped w 8, Soft = sine in-out. A step with no curve is linear. All times in ms from the start.

**Sizes.** Rest 1.95 x 1. Volume and brightness 1.6 high. Key messages 5.17 x 1.6 (light 7.49 x 1.6; touchpad and Silent 6.72 x 1.6). Copied 6.59 x 1.3 (screenshot 7.02). Battery 7.56 x 1. Network 7.83 x 1. Input language 7.02 x 1. Unlock by password 9.65 x 1.54. Lock screen rest 4.4 x 1, Face ID card 5.17 x 1.6.

**Open** width 0-560 Pop; height to 30 % at 120 Out, full at 560 Pop; content fades in 140-320 Out. **Change while open** both 0-560 Pop; old content out 0-140, new 40-220. **Short message over a live activity, and back** folds to the rest size at 260 (cubic in-out), height 30 % at 380, full at 820 Pop; content 330-500. **Same message again** 1.06 h and 1.02 w at 90 Out, back at 420 Pop (not for volume and brightness). **Close** content out 0-120, width 80-520 Spring, height 60-460 Spring. Holds: 3000 for keys, copied, volume; battery 2200 (low 3500); network 2500; input 1600.

**Row** icon scale 0.4 until 120, 1 at 560 Spring. Num Lock keys fade in at 150+35i to 260+35i. Input tile 0.5 until 100, 1 at 520 Spring; new language rolls: old up 0.8 tile in 260, new from below 40-360, name swaps at 110. Battery fill 0.06 until 150, level at 750 Spring. Power mode needle -30 deg until 140, 0 at 520 Spring, pivot (0.5, 0.62). Ring bell 0, 140:0, 240:-24, 340:20, 440:-14, 540:9, 640:-4, 760:0 deg, pivot (0.5, 0.12); Silent 260:-16, 420:0. Refresh rate number rolls over 360 (cubic out), icon peak 1 + 0.18 t at 240 - 60 t. Volume bar 0-380 Spring first time, then 110 Out; at the ends it stretches 1.05 x 0.8 at 90 and is back at 420 Spring. Earbuds battery ring 220-900 Spring.

**Light on the edge** a band 0.6 wide sweeps from -0.6 to 1.0 of the width, from 120, for 1100 (refresh rate 1300 - 650 t, twice at 144 Hz). Fades in 160, out over 300 at the end. Rainbow: 7 colours over half the width, moves 0.5 width per 1600, ends at 1800.

**Face ID** card opens width 620, height 560 Spring. Face seen: ball 0.6 until 100, 1 at 560 Spring, fades in 100-300; turns 360 deg per 1400; rings squash 1 to 0.12 and back every 560 / 700 / 840; breathes 1, 0.45, 1 per 1800. Match: rings open in 200, ball out 180-300, circle draws 170-410 Out, tick 370-570 Out, scale 0.9 to 1 at 550 Spring. Card stays until 600, back to 4.4 x 1 at 1160 / 1100 Spring; content out 600-750; lock presses 0.88 at 510, back at 850 Pop; shackle up -3 at 620, -1.6 at 880, across 4.6 from 570 to 870 Pop (24-unit icon); lock out 1750-1900; pill to rest width 1750-2200. The scene behind starts to fade at 700. No match: grey face, frown in 180, head shakes -2.4, 2.4, -1.7, 1, 0 at 260, 410, 560, 700, 840; island shakes 0.28 P x -1, 1, -0.8, 0.6, -0.3, 0 at 200, 270, 340, 410, 480, 580; closes at 950. Password: 9.65 x 1.54 at 480 / 400 Pop, holds to 1100, rest at 1550 / 1500; shackle from 120, face icon 120-380, rings 460-700, circle 710-890, tick 840-1010, all out 1100-1250.

**Lenovo keys** (`root\WMI`, no admin): `LENOVO_GAMEZONE_SMART_FAN_MODE_EVENT.mode` 1 Quiet, 2 Balance, 3 Performance, 224 Extreme, 255 Custom (Fn+Q). `LENOVO_UTILITY_EVENT.PressTypeDataVal` 16 = Fn+R, 12 / 13 camera on / off, 3 / 2 Fn Lock on / off, 32-37 keyboard light 1-6 (Fn+Space). `LENOVO_GAMEZONE_KEYLOCK_STATUS_EVENT.KeyLockState` 0 touchpad on, 2 off. Keyboard light: HID 048D:Cxxx MI_00 COL02, 960-byte feature report 7, bytes `7, op, C0, 3, value`; op CA = profile, CD = brightness, CE = set brightness 0-9; the answer is byte 4.
