# Liquid Glass plan

**Lock screen: built on 2026-12-22. Controls of the island and the Home editor: 2026-12-25.**

## Where glass is used, and why
Apple's rule (Human Interface Guidelines, Materials and Buttons): Liquid Glass is a layer for controls and navigation that floats above the content. Not in the content itself, and only for the most important parts. Sliders and switches turn to glass while you touch them. A drawn gradient with a light edge is not glass; `Pen::glass`, `Pane` and `GlassBox`, which did that, are gone.

| Place | What it is | Made by |
|---|---|---|
| Lock screen: cards, menu, round buttons, password box | glass that bends the wallpaper | `liquid-rust` through `glass.rs` |
| Tab bar; sets of choices (Plain / MD, Focus / Break, languages, seconds) | a flat mark at rest, a drop of glass while it moves; it is larger than its row, sharp, and bends the words it passes, as in Settings | `Ui::tab_bar`, `Ui::segment`, `drop.rs` |
| Song bar, keyboard light, earbud slider | a drop of glass while you hold it | `slide`, `drop.rs` |
| Copy in Text Capture | **no bending** (owner's choice): a soft Gaussian blur of the text under it | `Ui::frosted` |
| Home editor: tabs, 1 to 4, Reset, Cancel, Done, search, the handle of a widget | glass over the blurred wallpaper | `Liquid.cs` (`Plate`, `Choice`, `Drop`), `lens.hlsl` |
| Buttons inside a page, cards, widgets, fields, the gallery | **no glass**: one flat colour, lighter under the mouse, swells while pressed | `Ui::button`, `Ui::cap`; `Flat` in `Edit.cs` |
| Icons with a glass part | the finished picture behind it is bent and tinted | `glass` in `rust/icons/make.py` |

**The desktop behind an open page (`rust/src/behind.rs`, 25 December):** Desktop Duplication copies the screen under the island's window while a page is open, and `drop.rs` bends it. `WDA_EXCLUDEFROMCAPTURE` keeps the island from seeing itself, only for that time. On any error Windows' own blur (`blur.rs`) is there again. Settings: "bend" for this, "glass" for all glass; both are on without a choice.

The look on dark pages follows the owner's iPhone (25 December): the track is dark grey (#1C1C1C) with an edge you hardly see, the chosen place is a black pill with a coloured word, and on its way the drop is clear: only what lies inside it has the colour, with a small colour split at the edge. No white fill and no bright outline.

Proof before use: `FAKELOCK_TOOLS=1 FAKELOCK_WALL=<picture> fakelock.exe --shots <dir>` writes every page alone and `drop-*.png`, the drops on their way.

## How the lock screen does it (`rust/src/glass.rs`)
- `material::paint` stays the only place that paints a card. On the lock it asks for a pane of glass; without glass it paints the plain card.
- The page is recorded first, then the glass is drawn, then the page goes on screen. Glass is drawn again only if a pane moved or the wallpaper changed.
- The engine loads on its own thread at the start of the app (about 2 to 3 s). Until then cards are blurred wallpaper, then they fade to glass.
- Any error turns the glass off, and the cards are black again. Our drawing waits only for work that D3D12 really took: without that check a lost engine froze the lock (found by `FAKELOCK_GLASS_BREAK`, a test switch).
- A bright wallpaper gets up to 50 % black over the glass, so grey, orange and green text stays readable. The command in a Claude request has its own dark box.
- `"glass": false` in `style.json` turns it off and saves the memory.

| Measured, 1920x1080, one card with a running clock | Glass | Black |
|---|---|---|
| Processor, share of one core | 3.4 % | 3.4 % |
| Private memory while locked | 231 to 269 MB | 111 MB |

**Video wallpaper:** on the charger the glass bends the video itself. The page is then drawn for each video frame (30 a second), which costs 26 to 36 % of a core. On battery the video plays below the page (2 to 8 %) and the cards are frosted. When the charger goes in or out while locked, the old video plays on until the new one has a picture (0.2 to 0.7 s), and stays 6 frames more so the desktop never shows through. `cargo test --release film_and_layer -- --ignored --nocapture` measures it.

## Drops of glass (`rust/src/drop.rs`, `installer/Liquid.cs`)
Moving knobs do not use liquid-rust. A drop is drawn in Direct2D: what lies under it is recorded, then bent at the edge with a displacement map.
- Lock: lyrics/queue slider, song bar, volume bar. The "…" menu pours out of its button as real glass, with a neck between them.
- Island: tab bar, sets of choices, song bar, keyboard light, earbud slider. The tab bar drips out of the island and sinks back.
- Settings and Home editor: switches, sliders, sidebar and choices, with a small WPF shader (`lens.hlsl`).
- At rest a drop is a plain shape and draws without masks. With masks an open island page took 20 % of a core, without them 6.7 %, the same as before.

## Island
Open pages are black at the top and see-through at the bottom. The window itself is see-through, so nothing is captured and the island stays in screenshots. Windows blurs what is behind it (`blur.rs`); it is not bent. Over a bright screen the bottom gets darker so text stays readable; the brightness is read beside the island once a second.
Real refraction on the desktop needs a picture of the screen. The Magnification API gives only black on this Windows build, and Desktop Duplication hides the island from screenshots; since 25 December it is used only while a page is open.

## Goal
- Island: black at the top, fading into real glass at the bottom.
- Lock screen: controls and cards are real glass.

## Where it goes
All backgrounds are drawn by `paint` in `rust/src/material.rs`. No page draws its own black.

## Library
| Choice | Licence | Notes |
|---|---|---|
| **liquid-rust 0.2.6** (your choice) | MIT or Apache-2.0 in its `Cargo.toml` | Real lens shape, colour split, frost. Has `content_changed`, so the blur is reused while the background stands still. Needs `wgpu` 30.0.1 and Rust 1.99 |
| **Wacisland** (backup) | MIT | Same drawing system as FakeLock (D3D11 and D2D). Gets the desktop with Desktop Duplication |
| rust-glass | MIT or Apache-2.0 | A whole UI framework, so not a good fit. Good idea to copy: half-size blur for large glass |
| DynamicRust | GPL-3.0 | Ideas only. Do not copy its code |

## Method
1. **Lock screen first.** The background is our own wallpaper, artwork or video, so nothing has to be captured. For a still picture the blur is made once.
2. **liquid-rust runs on DX12, FakeLock draws on D3D11.** Share one texture between them: `wgpu` draws the glass, Direct2D draws text and icons on top. Try this in a small test program first. This is the main risk.
3. **If sharing fails or costs too much:** write the glass as one HLSL shader inside the current D3D11 device, as Wacisland does.
4. **Island second.** It floats over live windows, so it needs the picture behind it. Use Desktop Duplication on a small area around the island. FakeLock must be left out of the capture (`WDA_EXCLUDEFROMCAPTURE`), or the glass shows itself. Side effect: the island is then missing from screenshots and recordings.
5. **Black to glass:** a top-to-bottom mask, 100% black at the top edge to 0% at the bottom.

## Test on this PC (2026-12-22)
**Sharing works.** `rust/glasstest` draws a wallpaper with Direct2D, glass with liquid-rust 0.2.6 (wgpu 30, D3D12), then text with Direct2D, all in shared pictures and without copies through the processor. Shared fences keep the order. Of 200 frames with a new colour each, 0 were wrong; with the fences off, 9 were. It draws offscreen, so nothing was tested in a window. AMD Radeon 780M, 1920x1080, 430 frames per row, paced at 144 Hz:

| Scene | Glass on the GPU, middle / worst | Whole frame, middle / worst | Over 6.94 ms |
|---|---|---|---|
| Lock, still wallpaper, one card moving | 1.3 / 1.9 ms | 2.5 / 3.4 ms | 0 |
| Lock, moving wallpaper | 1.6 / 2.6 ms | 3.4 / 4.9 ms | 0 |
| Island, 560x260, moving content | 0.4 / 1.3 ms | 1.3 / 2.5 ms | 0 |

In the first of three runs, one frame with a moving wallpaper took 12.7 ms. Idle is 0.00% of one core.

| Price | Number |
|---|---|
| Private memory | 26 MB before, 195 to 212 MB with glass, so 170 to 185 MB more. FakeLock uses about 155 MB today, so about 325 to 340 MB (estimate) |
| Graphics memory | 5 MB before, 95 to 138 MB with glass |
| Start | 2 to 4 s, once per start of the app. Load it on another thread and show black until it is ready |
| Other graphics card | wgpu opens every card when it starts, the RTX too. Opening all cards costs about 60 MB more than opening one. Not known: whether the RTX goes back to sleep, because it was already awake before the test |

For the build:
- D3D11 texture with `SHARED` and `SHARED_NTHANDLE`, wrapped as `Bgra8UnormSrgb` with the start state `PRESENT` (the same as `COMMON`).
- `add_wait_fence` and `add_signal_fence` on the wgpu queue; `Signal` and `Wait` on the D3D11 context.
- New glass fades in by itself, so the first frame shows none.
- Set `appearance.adapt_to_content = false`. Otherwise small glass turns light over a bright picture, and our white text is hard to read (tried both ways).
- The video wallpaper (`wallpaper.mp4`) is its own layer below the page, on its own D3D11 device, so glass cannot see it. See the top of this file.

If the price is too high: move the glass shader (MIT or Apache-2.0) into the D3D11 device as HLSL. That avoids D3D12 and the RTX, but it is not tested.

## Cost
The authors' own numbers:

| Source | Number |
|---|---|
| liquid-rust, 1206x2622 | 0.7 ms per frame still, 0.8 ms moving |
| rust-glass, Intel UHD, 1770x1170 | 3 to 6 ms GPU |

One frame at 144 Hz is 6.9 ms. The lock screen should fit easily. The island is the harder one: moving content behind it means new frames all the time.

Rules to keep idle near 0:
- Capture only while the island is open or moving. The closed pill stays black.
- Redraw only when Windows reports a change inside the glass area.
- Stop when the island is hidden or a fullscreen app runs (already detected in `app.rs`).

## Low-power fallback
| When | Material |
|---|---|
| Normal | Real glass |
| On battery saver, or glass takes over 3 ms per frame | Half-size blur, no lens effect |
| No capture, remote desktop, or an error | Solid black, as today |

## Done when
- Idle stays under 1% of one CPU core and about 0% GPU.
- No more late frames than in the table in `DECISIONS.md`.
- Text stays readable over a white and a busy background.
