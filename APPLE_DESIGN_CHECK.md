# Apple design check

25 December 2026. The rules are from Apple's Human Interface Guidelines (<https://developer.apple.com/design/human-interface-guidelines/>), written here in short words. I read the rule lines of 37 pages, and the full text where a number mattered. Left out: watchOS, visionOS, tvOS, StandBy, CarPlay and iPad size classes, because PlayIsland has none of them.

Sizes are from the owner's screen (1920 x 1080 at 125 %, island height 103 %, pages at 105 %). Contrast is computed from the colours in the code. Margins come from `--shots`.

**Result: 22 yes, 9 partly, 4 no.** "New" marks what changed on 25 December.

## 1. The closed pill (Live Activities)
| Rule | Done? | What we have |
|---|---|---|
| Show only the one thing that matters now | Yes | One fact per pill; the rest comes after a click |
| Icon and value read as one piece, similar in size | Yes | Icon left, value right |
| As narrow as possible | Yes | The width is computed from the text (`trail` in `views.rs`) |
| A click opens the page about that thing | Yes | Timer opens the timer, a call opens the call |
| It ends at once when the thing ends, and can be turned off | Yes | Every activity has a switch in Settings |

## 2. Layout
| Rule | Done? | What we have |
|---|---|---|
| Same margin on all sides, round parts concentric | Yes | Clipboard 37/37/37/37 px, places for a dragged file 31/31/32/31 px, KeyWipe 31/31/31/31 px, Uninstall picture 32/32/31 px |
| Group what belongs together | Yes, **new** | Each clip is one card: what it is, then its app and time |
| Show details only when needed | Yes, **new** | Card buttons appear only on the card under the mouse |
| Make it plain that a row goes on | Yes, **new** | The next cards wait as thin strips at the side |
| Shorten text, do not cut it | Partly | A long name of an app or a site still ends with "…"; a long text fades out |
| Buttons at least 20 pt on a Mac, 28 pt is the normal size | Partly | Ours are 20 to 25 pt: above the minimum, below the normal size |
| Tabs have a name, not only an icon | **No** | Our tab bar shows icons only |

## 3. Text
| Rule | Done? | What we have |
|---|---|---|
| At least 10 pt on a Mac, 13 pt is the normal size | Partly | Pages 10 to 13 pt. Too small: some words in closed pills (9.8 pt), the "Fn" sign (7 pt) and the digits in the touchpad sign (about 6 pt) |
| Medium weight or heavier | Partly | Titles and labels yes. Notes, Translate and other long text use regular weight |
| Few text sizes | **No** | 17 different sizes. Four or five would be enough |
| One typeface | Yes | SF Pro (Segoe UI without it). Only the clock and program code differ |
| Text can grow to 200 % | Partly | Page size in Settings goes from 100 to 170 % |

## 4. Colour and contrast
| Rule | Done? | What we have |
|---|---|---|
| Contrast 4.5 : 1 for small text | Yes | The grey, blue, red and orange words have 5.4 : 1 or more. Words that are dimmed on purpose (a button you cannot use yet, sung lyrics) were not measured |
| One meaning for each colour | Partly | Red means stop or delete, blue means chosen. Orange has too many jobs: pin, timer, breaks, KeyWipe, microphone, warning |
| Colour is never the only sign | Yes | Always an icon or a word with it |
| Glass only for controls that float or slide, never for content | Yes | Tab bar, sets of choices, slider knobs |

## 5. Motion
| Rule | Done? | What we have |
|---|---|---|
| Short, and it never blocks a click | Yes | A page can be closed or changed while it opens |
| At most 2 seconds | Partly | "Hello" after sign-in takes 2.8 s, which the owner asked for. Messages stay longer, but they stand still; they move for about half a second |
| Motion can be turned off | Partly, **new** | With "Animation effects" off in Windows the island and its pages change at once. The lock screen and small icon animations still move |
| Something that takes long keeps moving and can be stopped | Yes, **new** | Uninstall shows a ring, and Cancel while it looks |

## 6. Actions
| Rule | Done? | What we have |
|---|---|---|
| The main button never deletes | Yes, **new** | Deleting is a red button, never the blue one |
| Prefer undo | Yes, **new** | Put Back returns a folder from the Recycle Bin |
| "…" on a button that opens a window | Yes, **new** | "Choose app…", "Choose folder…" |
| Another way beside drag and drop | Yes, **new** | The same two buttons |
| Every button answers a press | Yes | It swells while you hold it |
| There is always a clear way out | Yes | Pages close when the mouse leaves; Uninstall has Cancel before every step that changes something |
| Follow the settings of the system | Yes | Language and, **new**, Animation effects come from Windows |

## 7. Privacy and access
| Rule | Done? | What we have |
|---|---|---|
| No private text where others can see it | Partly | Pills never show event titles, login codes or copied texts. A notification does show its sender and message for 5 seconds; Settings can turn that off |
| Works with a screen reader | **No** | Narrator cannot read the island |
| Works with the keyboard alone | **No** | A few shortcuts exist, but pages need the mouse |

## What to do next, best first
1. Bring 17 text sizes down to five. This is what makes the app look less like Apple's most.
2. Give orange one meaning. For example: orange only for warnings and the microphone, yellow for timers and breaks, white for pins.
3. Make the buttons in pages 28 pt.
4. Names under the tabs, and the three texts that are too small.
5. Screen reader and keyboard. This is the largest job.
