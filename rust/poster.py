"""One picture with one still of every activity of PlayIsland. Sized for a phone: under 8000 px tall, readable without zoom.

    FAKELOCK_POSTER=1 fakelock --shots <stills> <cover>       the island (list.txt + stills on black and on white)
    fakelock --lock-shots <lock> <wallpaper> <cover> --glass  the lock screen
    python poster.py <out.png> <stills> <lock>
"""
import os, sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont
W, SIDE, PAD, GAP, LINE = 2160, 50, 50, 32, 50
INK, SOFT = (29, 29, 31), (99, 99, 104)
fonts = os.environ['LOCALAPPDATA'] + '/Microsoft/Windows/Fonts/'
def font(name, size):
    for f in (fonts + name, 'C:/Windows/Fonts/seguisb.ttf'):
        if os.path.exists(f): return ImageFont.truetype(f, size)
H1, H2, LAB = font('SF-Pro-Display-Bold.otf', 130), font('SF-Pro-Display-Bold.otf', 62), font('SF-Pro-Text-Semibold.otf', 31)

def cut(path):
    """The strip drawn on black and on white gives its own transparency."""
    i = Image.open(path).convert('RGB'); w, h = i.size; b, wh = i.crop((0, 0, w, h // 2)), i.crop((0, h // 2, w, h))
    a = ImageChops.invert(ImageChops.subtract(wh, b)).split(); a = ImageChops.lighter(ImageChops.lighter(a[0], a[1]), a[2])
    out = b.convert('RGBA'); out.putalpha(a); return out   # the colour is already times alpha, see paste()
def paste(to, im, at):
    """Adds a picture whose colour is already multiplied with its transparency."""
    box = (*at, at[0] + im.width, at[1] + im.height); under = to.crop(box); r = under.split(); k = ImageChops.invert(im.getchannel('A')); c = im.split()
    to.paste(Image.merge('RGB', [ImageChops.add(ImageChops.multiply(r[n], k), c[n]) for n in range(3)]), at)
def rounded(im, rad, width=None):
    im = im.convert('RGB')
    if width: im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    m = Image.new('L', (im.width * 2, im.height * 2)); ImageDraw.Draw(m).rounded_rectangle((0, 0, m.width - 1, m.height - 1), rad * 2, fill=255); m = m.resize(im.size, Image.LANCZOS)
    out = Image.composite(im, Image.new('RGB', im.size), m).convert('RGBA'); out.putalpha(m); return out

COLS = {'Pages': 2}   # the others: 3
def main(out, stills, lock):
    secs = {}
    for line in open(stills + '/list.txt', encoding='utf-8'): sec, name, f = line.strip().split('|'); secs.setdefault(sec, []).append((name, cut(f'{stills}/{f}')))
    inner = W - 2 * SIDE - 2 * PAD; col = lambda s: (inner + GAP) // COLS.get(s, 3)
    secs['Lock screen'] = [(l, rounded(Image.open(f'{lock}/{n}.png'), 28, col('Lock screen') - GAP)) for n, l in dict(lock1='Music', lock2='Password and timer', lock3='Artwork', lock4='Lyrics', stack1='Activity cards', ask1='AI agent asks').items()]
    rows = {s: [i[k:k + COLS.get(s, 3)] for k in range(0, len(i), COLS.get(s, 3))] for s, i in secs.items()}
    for s, i in secs.items():
        for l, im in i: assert max(im.width, LAB.getlength(l)) <= col(s), (l, im.width, col(s))
    high = lambda r: max(im.height for _, im in r) + LINE + 18; tall = lambda s: sum(map(high, rows[s])) + PAD + 125
    H = 270 + sum(tall(s) + 40 for s in rows) + 20
    small = Image.new('RGB', (W // 20, H // 20), (243, 244, 248)); d = ImageDraw.Draw(small)   # soft light in the colours of the hello
    for x, y, c in ((.05, .03, (196, 224, 255)), (.95, .15, (226, 210, 255)), (.05, .35, (255, 214, 226)), (.95, .5, (255, 229, 200)), (.05, .7, (205, 229, 255)), (.95, .88, (228, 214, 255))):
        a, b, k = x * small.width, y * small.height, .55 * small.width; d.ellipse((a - k, b - k, a + k, b + k), fill=c)
    page = small.filter(ImageFilter.GaussianBlur(24)).resize((W, H), Image.BICUBIC); ImageDraw.Draw(page).text((SIDE + 20, 75), 'PlayIsland', font=H1, fill=INK); y = 270
    for s in rows:
        box = (SIDE, y, W - SIDE, y + tall(s)); panel = page.crop(box); lit = Image.blend(panel, Image.new('RGB', panel.size, 'white'), .62); m = Image.new('L', panel.size); ImageDraw.Draw(m).rounded_rectangle((0, 0, m.width - 1, m.height - 1), 56, fill=255)
        shade = Image.new('L', panel.size); at = []; yy = 125
        for r in rows[s]:
            for k, (l, im) in enumerate(r): x = PAD + k * col(s); at.append((l, im, x, yy)); shade.paste(im.getchannel('A'), (x, yy + LINE + 9))
            yy += high(r)
        lit = Image.composite(Image.new('RGB', lit.size, (40, 40, 70)), lit, shade.filter(ImageFilter.GaussianBlur(13)).point(lambda v: v * .26)); d = ImageDraw.Draw(lit); d.text((PAD, 32), s, font=H2, fill=INK)
        for l, im, x, yy in at: d.text((x + 8, yy), l, font=LAB, fill=SOFT); paste(lit, im, (x, yy + LINE))
        page.paste(lit, box[:2], m); y += tall(s) + 40
    if H > 7800: page = page.resize((W * 7800 // H, 7800), Image.LANCZOS)   # phones shrink a taller picture until it cannot be read
    page.save(out, optimize=True); print(page.size, os.path.getsize(out) / 1e6, 'MB')
if __name__ == '__main__': main(*sys.argv[1:])
