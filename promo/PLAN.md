# PlayIsland 2.0: films and launch

## What is ready
| File | Use |
|---|---|
| `promo/final/PlayIsland-portrait.mp4` | 59 s, 1080 x 1920, 60 fps, music inside. For stories and TikTok |
| `promo/final/PlayIsland-landscape.mp4` | 72.5 s, 1920 x 1080, 60 fps, music inside. For YouTube, and it goes with the GitHub release |
| `assets/film.webp` | The whole landscape film without sound, at the top of the README |
| `assets/loop-*.webp` | Six silent loops in the README: island, AI agent, time, buds, glass, Face ID |
| `promo/release-notes-2.0.md` | Text of the GitHub release |

The idea: one continuous take. The black island is the only object on an empty light stage. It changes shape instead of being cut, the camera flies into the album cover, the cover becomes the lock screen, and the lock screen folds up into the island, so the film can loop. Colour comes only from the cover.

Everything is drawn off screen by the real app code with a made-up song, name and picture. Nothing of your screen, your face or your chats is in it. The music is made by `promo/music3.py`, so nobody can claim it. How to render again: README, "Promo video".

## Post on TikTok
1. Upload `PlayIsland-portrait.mp4`. Pick the first frame as the cover: it says "This is Windows."
2. Caption: I built a Dynamic Island and a liquid glass lock screen for Windows. Free on GitHub: PlayIsland. Made alongside WacOS by @renzyxreal. #windows11 #dynamicisland #desksetup #opensource
3. Pinned comment: Free download: github.com/lamjs06/PlayIsland. It is a lock screen for looks, not for security. Which feature should I show next?
4. Post after the 2.0 release is public, because the link must lead to the new version.

Other first lines to test later (change the first of the `lines` in `promo/app/src/Promo2.tsx`): "My Windows PC thinks it is a Mac." or "I gave Windows a Dynamic Island."

## Do not claim
- "Secure": it is a lock for looks, and a photo may pass Face ID.
- "Works on every PC": it was used on one Lenovo LOQ only.
- Switching the sound mode of the buds: the film shows the page, not a switch. The last real switch attempts on 23 December were not taken by the buds.
