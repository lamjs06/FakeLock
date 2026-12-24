# The two pictures of the promo, computed: graphite folds of silk (wallpaper) and a soft ball of colour (song cover). No third-party picture.
# usage: python wall.py <folder>   (the folder is PROMO_DIR of rust/src/promo.rs)
import os, sys
import numpy as np
from PIL import Image
OUT = sys.argv[1]; rng = np.random.default_rng(3)
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def save(img, name): Image.fromarray(np.clip(img * 255 + rng.uniform(-.7, .7, img.shape[:2] + (1,)), 0, 255).astype("uint8")).save(os.path.join(OUT, name))   # the noise hides colour steps
def silk(w, h):
    y, x = np.mgrid[0:h, 0:w].astype(np.float32); x = (x - w / 2) / h; y = (y - h / 2) / h; img = np.zeros((h, w, 3), np.float32) + np.array([.035, .037, .043])
    # sheets of silk, far to near: each has a bright upper edge that falls off softly, and a shadow on the one behind it
    for i, (base, amp, tilt, ph, lit) in enumerate([(-.30, .16, .22, .4, .34), (-.10, .15, .10, 1.7, .44), (.10, .14, -.04, 2.9, .56), (.30, .12, -.16, 4.3, .70)]):
        edge = base + tilt * x + amp * np.sin(1.9 * x + ph) + .035 * np.sin(4.3 * x + 2.1 * ph); d = y - edge
        img *= (1 - .55 * np.exp(-np.maximum(-d, 0) / .07) * (d < 0))[..., None]
        light = lit * (.16 + .84 * np.exp(-np.maximum(d, 0) / .11)) * (.55 + .45 * np.sin(1.3 * x + ph * 1.7 + 1.2)) + .02
        tone = np.array([.86, .90, 1.0]) * (1 - i / 9) + np.array([1.0, .96, .92]) * (i / 9); m = smooth(-.0012, .0012, d)[..., None]; img = img * (1 - m) + m * light[..., None] * tone
    return img
def ball(n):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n - .5; r = np.hypot(x, y); c = lambda s: np.array([int(s[i:i + 2], 16) / 255 for i in (0, 2, 4)]); img = np.zeros((n, n, 3)) + c("FF5A36")
    for px, py, s, col in [(-.42, -.45, .42, "FFB46B"), (.45, -.35, .45, "FF3D77"), (.40, .48, .50, "5B3DF5"), (-.45, .42, .42, "FF2D55"), (.02, .05, .20, "FFE1B8")]: k = np.exp(-((x - px) ** 2 + (y - py) ** 2) / (2 * (s * .62) ** 2))[..., None]; img = img * (1 - k) + c(col) * k
    return img * (1 - .18 * smooth(.35, .75, r))[..., None]
save(silk(3840, 2160), "wallL.png"); save(ball(1536), "cover.png")
