# FEATURES

Done = in the Rust app. See `DECISIONS.md` for what is not tested. Limited = Windows or the other app blocks a part.

## Island
| Feature | Source | State |
|---|---|---|
| Compact music pill, cover and waveform | V1 | Done |
| One shape that morphs, two-stage close | V1 | Done |
| Hover growth | V1 | Done |
| Player with controls and time | V1, `084909` | Done |
| Cover flip on song change | V1 | Done |
| Page tabs below the island (home, tray, tools) | V1, `084202`, `084219` | Done. Lyrics open from the player |
| Date and weather pills beside the island | V4 | Removed on request |
| Playing Next | V4, V3 | Done for ytm-rs, on the lock screen. Other apps have no list to read |
| Search field with calculator and unit conversion | V2 | Removed on request. Comes back with the WacOS merge |
| Calendar day list, month grid, new event | `084909`, `085024` | Done. Google Calendar needs your private link in `calendar.txt` |
| Segmented volume bar | `084937` | Done |
| Earbuds connected, battery ring | `084956` | Done, not tested with real earbuds |
| Delivery style activity | `9161_wide` | Done for progress. Real delivery data: not possible on Windows without each shop's API |
| Audio output button | V1 | Done |
| Side balls for a second and third activity, a notification, the microphone and the camera | Old app | Done |
| Recording pill with "Saved", progress ring with a tick, timer ruler | Old app | Done |
| Num Lock, Caps Lock, power mode (Fn+Q), refresh rate (Fn+R), keyboard light messages | Old app | Done. Fn keys need your key press to confirm |
| Face ID island | Old app | Done |
| Drop zone with moving dashes | Old app | Done. Files go to the tray, with a Quick Share button, instead of being sent at once |

## Agent page
| Feature | Source | State |
|---|---|---|
| Agent name, status line | `084202` | Done |
| Step list with done and current marks | `084202` | Done |
| File card with +lines, -lines | `084202` | Done |
| Saving bar | `084202` | Done without a percentage. No real one exists |
| Usage limits | Droppy | Done for Copilot and Antigravity. Claude limits only arrive from the terminal version |
| Approve in the island | Droppy | Not built. Shows "Needs approval" and Open |

## Lyrics
| Feature | State |
|---|---|
| Synced lines | Done. On the island: centred, one line each, fading at the top and bottom |
| Word-by-word | Done. Falls back to lines |

## Calls
| Feature | State |
|---|---|
| Incoming, active with timer, ended | Built, needs test calls |
| Discord mute and leave | Built, needs your own Discord app in `discord.json` |
| Discord answer, decline | Limited. Not in Discord RPC. Only by pressing the button in the Discord window |
| WhatsApp answer, decline, mute, hang up | Limited. No public API. Only by pressing the button in the WhatsApp window |

## Lock screen
| Feature | Source | State |
|---|---|---|
| Large glass clock with date | V3 | Done |
| Status row: battery, air quality, weather, sunset | V3 | Done |
| Compact player card | V3 | Done |
| Full-screen artwork | V3 | Done |
| Split layout with lyrics | V3 | Done |
| Playing Next | V3 | Done for ytm-rs |
| Artist page | V3 | Limited. Needs a music service API |
| Moving artwork | V3 | Not possible from Windows media controls. Apple's moving covers have no public API |
| Focus and Stay Awake cards | V3 | Done |
| Agent, copy and recording cards | Old app | Done as rows. Four cards or more start folded into a stack. Wheel down brings up one card at a time, wheel up folds them, once more tucks them away |
| Buds and approval cards with buttons | Old app | Done. The buds card stays 5 minutes after they connect. Claude's request shows after Face ID, with Allow and Deny. It needs `FakeLockR.exe --approve on` once |
| Big Face ID after Space | Old app | Done |
| Face setup with the ring of ticks | Old app | Done. It grows out of the island again. A real face setup is not tested yet, only a made-up camera |
| Song menu: open the music app, choose the speaker | V3 | Done. No favourite star: Windows media controls do not have it |
| Stay on the lock after Face ID until a key or click, clock colours, password box styles | Old app | Done |
| Video wallpaper | Old app | Done. The glass clock and password box use its first frame |
