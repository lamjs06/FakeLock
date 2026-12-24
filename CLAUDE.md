# FakeLock / PlayIsland

## Design rule (permanent, set by the owner on 23 December 2026)
Every visual or motion change follows Apple's design guidelines: https://developer.apple.com/design/
Before you design something new, read the page that covers it. Most often that is Live Activities:
https://developer.apple.com/design/human-interface-guidelines/live-activities
The pages need JavaScript. The same text as JSON: `https://developer.apple.com/tutorials/data/design/human-interface-guidelines/<page>.json`

What it means here:
- **Glanceable:** show the one thing that matters now. Details come after a click, and the click opens the page about that thing.
- **Compact pill:** one fact, read as one piece. Icon on the left, value on the right, similar in size. No wider than it needs to be.
- **Margins:** the same on all sides, and round parts concentric with the pill. Pages use `EDGE` in `rust/src/views.rs`; check `gaps.txt` from `--shots`.
- **Text:** medium weight or heavier, few sizes, one typeface. Shorten the text rather than cut it off.
- **Colour:** black background, bold colours, and one meaning for each colour. Colour is never the only sign.
- **Motion:** it explains a change, is short (at most 2 s) and never blocks a click. Nothing moves only to get attention.
- **Privacy:** no private text on a pill others can see, such as event titles or messages.
- **Alerts:** only for what needs the person. Everything can be turned off in Settings.

The owner's own choices win over the guidelines. The old island animations stay as they are; see `MOTION_SPEC.md` and `DECISIONS.md`.
