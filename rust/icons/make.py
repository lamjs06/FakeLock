# Draws the icons of the tools (our own artwork) and saves them as PNG: python make.py. Needs Microsoft Edge, which turns SVG into pixels, and numpy + scipy for the glass.
import math, os, subprocess, sys, tempfile
D = os.path.dirname(os.path.abspath(__file__)); EDGE = next(p for p in (r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe") if os.path.exists(p))
# a rounded square with the soft corner of Apple's icons
def squircle(n=5.0, r=122, c=128):
    p = []
    for i in range(180):
        t = 2 * math.pi * i / 180; x, y = math.cos(t), math.sin(t); p.append("%.1f %.1f" % (c + r * math.copysign(abs(x) ** (2 / n), x), c + r * math.copysign(abs(y) ** (2 / n), y)))
    return "M" + "L".join(p) + "Z"
S = squircle()
def lin(i, a, b, x2=0, y2=1): return '<linearGradient id="%s" x1="0" y1="0" x2="%s" y2="%s"><stop offset="0" stop-color="%s"/><stop offset="1" stop-color="%s"/></linearGradient>' % (i, x2, y2, a, b)
SH = '<filter id="sh" x="-40%" y="-40%" width="180%" height="180%"><feDropShadow dx="0" dy="5" stdDeviation="6" flood-opacity=".38"/></filter><filter id="soft" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="9"/></filter>'
GLASS = lin("gl", "#ffffff", "#ffffff").replace('stop-color="#ffffff"/><stop offset="1" stop-color="#ffffff"/>', 'stop-color="#fff" stop-opacity=".95"/><stop offset="1" stop-color="#fff" stop-opacity=".62"/>')
LT = '<radialGradient id="lt"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>'
def icon(top, low, defs, body, rim=.55):
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256"><defs>' + lin("bg", top, low) + SH + GLASS + LT + '<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="%s"/><stop offset=".4" stop-color="#fff" stop-opacity=".08"/><stop offset="1" stop-color="#fff" stop-opacity="%s"/></linearGradient><clipPath id="c"><path d="%s"/></clipPath>' % (rim, rim * .5, S) + defs + '</defs><g clip-path="url(#c)"><path d="%s" fill="url(#bg)"/>' % S + body + '</g><path d="%s" fill="none" stroke="url(#rim)" stroke-width="3" transform="translate(128 128) scale(.988) translate(-128 -128)"/></svg>' % S
def text(s, x, y, size, fill, w=700, more=''): return '<text x="%s" y="%s" font-family="SF Pro Display,Segoe UI Variable Display,Segoe UI,Microsoft YaHei UI" font-size="%s" font-weight="%s" fill="%s" text-anchor="middle" %s>%s</text>' % (x, y, size, w, fill, more, s)
I = {}
# the pieces of glass on an icon, and what is drawn on top of them. The glass is not painted: it takes the finished picture behind it and bends it
G, TOP = {}, {}
def rounded(d, x, y, w, h, r): d.rounded_rectangle((x, y, x + w, y + h), r, fill=255)
def glass(a, z, shape, at, turn=0, big=1.0, flare=0.0, deep=9.0, bend=7.0, soft=0.0, dark=(0, 0, 0), light=(1, 1, 1), rim=.6, gloss=.2, shade=.3):
    """a: the picture (rows, columns, 3), 0 to 1. z: pixels per unit. shape(draw, z): the piece in white. at: its middle. big: how much it enlarges upwards and downwards, flare: how much more at
    its two ends. deep, bend: how wide the bent edge is and how far it looks aside. dark, light: what black and white behind it look like through it"""
    import numpy as np
    from PIL import Image, ImageDraw
    from scipy import ndimage as nd
    n = a.shape[0]; k = Image.new('L', (n * 2, n * 2)); shape(ImageDraw.Draw(k), z * 2); k = k.rotate(-turn, Image.BICUBIC, center=(at[0] * z * 2, at[1] * z * 2)); m = np.asarray(k.resize((n, n), Image.LANCZOS), float) / 255
    d = nd.gaussian_filter(nd.distance_transform_edt(m > .5), z * .8) / z; gy, gx = np.gradient(d); l = np.hypot(gx, gy) + 1e-6; nx, ny = -gx / l, -gy / l   # d: how far from the edge, n: which way is out
    y, x = np.mgrid[0:n, 0:n] / z; c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn)); u, v = (x - at[0]) * c + (y - at[1]) * s, -(x - at[0]) * s + (y - at[1]) * c
    half = np.abs(u[m > .5]).max(); end = np.clip((np.abs(u) / half - .72) / .28, 0, 1) ** 2; v = v / (big + flare * end); e = np.clip(1 - d / deep, 0, 1) ** 2
    px, py = at[0] + u * c - v * s - nx * e * bend, at[1] + u * s + v * c - ny * e * bend; src = np.stack([nd.map_coordinates(nd.gaussian_filter(a[..., i], soft * z) if soft else a[..., i], [py * z, px * z], order=1, mode='nearest') for i in range(3)], -1)
    see = np.array(dark) + (np.array(light) - np.array(dark)) * (src.mean(-1, keepdims=True) if dark != (0, 0, 0) else src)
    up, down = np.clip(-ny, 0, 1), np.clip(ny, 0, 1); line = np.clip(1.6 - np.abs(d - 1.3), 0, 1); add = lambda q, k: q + (1 - q) * np.clip(k, 0, 1)[..., None]
    see = add(see, gloss * np.clip(1 - d / (deep * 1.5), 0, 1) * up); see = add(see, gloss * 1.5 * np.clip(1 - d / (deep * .55), 0, 1) * down); see = add(see, line * rim * (.45 + .55 * np.maximum(up, down)))
    sh = nd.gaussian_filter(np.roll(m, int(5 * z), 0), 5 * z) * shade; a = a * (1 - sh * (1 - m))[..., None]; return a * (1 - m[..., None]) + see * m[..., None]
# in the manner of Apple's icons of 2025: a bright gradient tile with a thin light edge, and on it one large piece of milky glass, whiter above, with a soft shadow in the colour of the tile
def tile(a, b, body, d=''): return icon(a, b, lin('m', '#fff', '#fff').replace('stop-color="#fff"/><stop offset="1" stop-color="#fff"/>', 'stop-color="#fff" stop-opacity=".98"/><stop offset="1" stop-color="#fff" stop-opacity=".66"/>') + '<linearGradient id="e" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset=".5" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity=".8"/></linearGradient><filter id="s" x="-30%%" y="-30%%" width="160%%" height="170%%"><feDropShadow dx="0" dy="5" stdDeviation="6" flood-color="%s" flood-opacity=".55"/></filter>' % shade(b) + d, body, rim=.75)
def shade(c): return '#' + ''.join('%02x' % int(int(c[i:i + 2], 16) * .55) for i in (1, 3, 5))
# milky glass in the shape of a path; k: how solid
def milk(p, k=1, more=''): return '<g filter="url(#s)" opacity="%s" %s><path d="%s" fill="url(#m)"/><path d="%s" fill="none" stroke="url(#e)" stroke-width="2.5"/></g>' % (k, more, p, p)
def box(x, y, w, h, r): return 'M%s %sh%sa%s %s 0 0 1 %s %sv%sa%s %s 0 0 1 -%s %sh-%sa%s %s 0 0 1 -%s -%sv-%sa%s %s 0 0 1 %s -%sZ' % (x + r, y, w - 2 * r, r, r, r, r, h - 2 * r, r, r, r, r, w - 2 * r, r, r, r, r, h - 2 * r, r, r, r, r)
def ball(x, y, r): return 'M%s %sa%s %s 0 1 1 %s 0a%s %s 0 1 1 -%s 0Z' % (x - r, y, r, r, 2 * r, r, r, 2 * r)
def bar(x, y, w, h, c, o=1): return '<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="%s" opacity="%s"/>' % (x, y, w, h, h / 2, c, o)
def bubble(x, y, w, h, t): r = 20; return 'M%s %sh%sa%s %s 0 0 1 %s %sv%sa%s %s 0 0 1 -%s %s%sa%s %s 0 0 1 -%s -%sv-%sa%s %s 0 0 1 %s -%sZ' % (x + r, y, w - 2 * r, r, r, r, r, h - 2 * r, r, r, r, r, t, r, r, r, r, h - 2 * r, r, r, r, r)
def spark(x, y, s): return 'M%s %sq%s %s %s %sq-%s %s -%s %sq-%s -%s -%s -%sq%s -%s %s -%sZ' % (x, y - s, s * .18, s * .82, s, s, s * .82, s * .18, s, s, s * .18, s * .82, s, s, s * .82, s * .18, s, s)
PAPER = ('#ffffff', '#ececf0')
I['focus'] = tile('#8f8bff', '#5148dc', milk('M112 56a76 76 0 1 0 90 98a62 62 0 0 1 -90 -98Z'))
I['calendar'] = tile(*PAPER, '')   # the app writes today's date on it (Ui::picture, IconOf)
I['notes'] = tile(*PAPER, '<rect width="256" height="76" fill="url(#y)"/><rect y="74" width="256" height="3" fill="#d9a400" opacity=".5"/>' + ''.join('<circle cx="%s" cy="94" r="3.6" fill="#b4b4ba"/>' % (20 + i * 14.4) for i in range(16)) + ''.join(bar(36, y, 184, 5, '#c6c6cc') for y in (134, 174, 214)), lin('y', '#ffe15a', '#ffc400'))
I['translate'] = tile('#3ddbe2', '#6c97d2', milk(bubble(30, 58, 112, 88, 'h-30 l-24 24 v-24 h-18')) + text('A', 86, 126, 66, '#1c1c1e', 500))
G['translate'] = [dict(shape=lambda d, z: (rounded(d, 118 * z, 102 * z, 108 * z, 86 * z, 20 * z), d.polygon([(166 * z, 184 * z), (194 * z, 210 * z), (194 * z, 184 * z)], fill=255)), at=(172, 145), big=1.0, soft=5, deep=9, bend=6, dark=(.05, .09, .11), light=(.17, .23, .25), rim=.42, gloss=.1, shade=.32)]
TOP['translate'] = text('文', 172, 165, 56, '#fff', 500)
I['reminder'] = tile(*PAPER, ''.join('<circle cx="58" cy="%s" r="20" fill="none" stroke="%s" stroke-width="6"/><circle cx="58" cy="%s" r="12" fill="%s"/>' % (y, c, y, c) + bar(94, y - 3, 126, 6, '#c6c6cc') for y, c in ((68, '#0a84ff'), (128, '#ff3b30'), (188, '#ff9500'))))
I['teleprompter'] = tile('#5a5a60', '#1f1f22', bar(70, 62, 116, 17, '#fff', .38) + bar(48, 119.5, 160, 17, '#fff') + bar(70, 177, 116, 17, '#fff', .38))
G['teleprompter'] = [dict(shape=lambda d, z: rounded(d, 34 * z, 94 * z, 188 * z, 68 * z, 34 * z), at=(128, 128), big=1.3, deep=15, bend=13, dark=(.30, .30, .33), light=(1.05, 1.05, 1.06), rim=.75, gloss=.22, shade=.4)]
I['ocr'] = tile(*PAPER, ''.join('<path d="M50 94V80A30 30 0 0 1 80 50H94" fill="none" stroke="#9a9aa1" stroke-width="13" stroke-linecap="round" transform="rotate(%s 128 128)"/>' % a for a in (0, 90, 180, 270)) + bar(72, 86, 112, 14, '#1c1c1e') + bar(60, 121, 136, 14, '#1c1c1e') + bar(72, 156, 72, 14, '#1c1c1e'))
G['ocr'] = [dict(shape=lambda d, z: rounded(d, 80 * z, 104 * z, 96 * z, 48 * z, 22 * z), at=(128, 128), big=1.15, flare=.5, deep=11, bend=6, dark=(.68, .04, .28), light=(1, .33, .55), rim=.6, gloss=.3, shade=.22)]
I['keywipe'] = tile('#5fd0ff', '#1787e6', milk(box(44, 84, 124, 124, 32), .5) + milk(spark(180, 76, 42)))
G['keywipe'] = [dict(shape=lambda d, z: rounded(d, 100 * z, 104 * z, 100 * z, 100 * z, 28 * z), at=(150, 154), big=1, soft=4, deep=10, bend=8, dark=(.62, .86, 1), light=(1.12, 1.12, 1.12), rim=.7, gloss=.25, shade=.22)]
I['stats'] = tile('#5ee06f', '#0fae37', milk(box(50, 128, 44, 76, 16), .62) + milk(box(106, 90, 44, 114, 16), .8) + milk(box(162, 52, 44, 152, 16)))
I['breather'] = tile('#4fe3cf', '#0a9fb0', ''.join(milk('M128 40c28 22 30 58 0 88c-30 -30 -28 -66 0 -88Z', .62, 'transform="rotate(%s 128 132)"' % a) for a in range(0, 360, 60)))
I['player'] = tile('#ff6176', '#f0123c', milk('M96 78a12 12 0 0 1 9 -12l78 -18a10 10 0 0 1 13 10v104a30 25 0 1 1 -16 -22v-60l-68 16v82a30 25 0 1 1 -16 -22Z'))
# a blue folder: the back with its tab, a sheet of paper, and the front
def folder(x, y, k): return '<g transform="translate(%s %s) scale(%s)"><path d="M0 20a20 20 0 0 1 20 -20h42a18 18 0 0 1 12 5l10 9a14 14 0 0 0 9 4h67a20 20 0 0 1 20 20v80h-180Z" fill="url(#fb)"/><rect x="9" y="30" width="162" height="40" rx="9" fill="#fff"/><path d="%s" fill="url(#ff)"/><path d="%s" fill="none" stroke="#fff" stroke-opacity=".45" stroke-width="2"/></g>' % (x, y, k, box(0, 40, 180, 100, 20), box(1, 41, 178, 98, 19))
FOLD = lin('fb', '#27a5f7', '#0b84ee') + lin('ff', '#5cc9ff', '#0a7cf5')
I['files'] = tile(*PAPER, folder(38, 58, 1), FOLD)
# rings that open downwards, as waves from a point
def fan(r): x, y = r * .5, r * .866; return 'M128 128L%.1f %.1fA%s %s 0 1 1 %.1f %.1fZ' % (128 - x, 128 + y, r, r, 128 + x, 128 + y)
I['share'] = tile('#46a0ff', '#007aff', milk(fan(102), .42) + milk(fan(63), .72) + milk(ball(128, 128, 26)))
I['tools'] = tile('#5a5a60', '#1f1f22', ''.join(milk(box(x, y, 68, 68, 21), k) for x, y, k in ((52, 52, 1), (136, 52, .62), (52, 136, .62), (136, 136, 1))))
# alone, without a tile, like things that stand in the Dock
def alone(defs, body): return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256"><defs>%s</defs>%s</svg>' % (defs, body)
BIN = 'M42 58L62 214a22 22 0 0 0 22 20h88a22 22 0 0 0 22 -20L214 58Z'
I['uninstall'] = alone(lin('bi', '#5c6070', '#3d404c') + lin('bf', '#d7dae2', '#aeb3c0').replace('<stop offset="1"', '<stop offset=".55" stop-color="#c3c7d1"/><stop offset="1"').replace('#aeb3c0', '#f4f5f8') + '<linearGradient id="bs"><stop offset="0" stop-color="#fff" stop-opacity=".75"/><stop offset=".14" stop-color="#fff" stop-opacity="0"/><stop offset=".86" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff" stop-opacity=".6"/></linearGradient>' + lin('p1', '#ff5f8f', '#ffb13d', 1, 0) + lin('p2', '#49d3ff', '#2f7bff'),
    '<path d="%s" fill="url(#bi)"/>' % box(40, 40, 176, 38, 19) + '<path d="M54 62l12 -34 34 6 6 32Z" fill="#e4e6ec"/><path d="M66 28l20 14 14 -8" fill="none" stroke="#b4b8c4" stroke-width="3"/><path d="M92 64l8 -26 34 4 -4 26Z" fill="#ffd23c"/><path d="M122 66l10 -48 44 12 -8 40Z" fill="url(#p1)"/><path d="M164 66l10 -30 28 8 -6 26Z" fill="url(#p2)"/>'
    + '<path d="M40 59c0 11 9 19 19 19h138c10 0 19 -8 19 -19L195 214a22 22 0 0 1 -22 20h-90a22 22 0 0 1 -22 -20Z" fill="url(#bf)"/><path d="M40 59c0 11 9 19 19 19h138c10 0 19 -8 19 -19L195 214a22 22 0 0 1 -22 20h-90a22 22 0 0 1 -22 -20Z" fill="url(#bs)"/><path d="%s" fill="none" stroke="#fff" stroke-width="5"/>' % box(40, 40, 176, 38, 19))
I['folder'] = alone(FOLD, folder(20, 44, 1.2))
I['clipboard'] = tile('#ffb84a', '#ff8412', milk(box(62, 62, 132, 146, 26), .8) + milk(box(94, 44, 68, 38, 16)) + ''.join(bar(88, y, w, 11, '#ff8412', .75) for y, w in ((108, 80), (136, 80), (164, 50))))
I['message'] = tile('#63f06e', '#06bd2d', milk('M128 52c-48 0 -86 30 -86 68c0 22 12 41 32 53c0 13 -7 24 -17 33c20 1 36 -8 47 -20c8 2 16 2 24 2c48 0 86 -30 86 -68c0 -38 -38 -68 -86 -68Z'))
I['home'] = tile('#5db8ff', '#0a6cf0', milk(box(36, 84, 92, 88, 24)) + milk(box(138, 84, 36, 88, 16), .7) + milk(box(184, 84, 36, 88, 16), .45))
if __name__ == '__main__':
    t = tempfile.mkdtemp(); W = 5; Z = 3; J = dict(I, **{'on-' + k: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">%s</svg>' % v for k, v in TOP.items()}); n = list(J); H = -(-len(n) // W)
    html = '<body style="margin:0;background:transparent">' + ''.join('<div style="position:absolute;left:%dpx;top:%dpx;width:256px;height:256px">%s</div>' % (i % W * 256, i // W * 256, s.replace('id="', 'id="%s-' % k).replace('url(#', 'url(#%s-' % k)) for i, (k, s) in enumerate(J.items())); f = os.path.join(t, 'a.html'); open(f, 'w', encoding='utf-8').write(html); o = os.path.join(t, 'a.png')
    subprocess.run([EDGE, '--headless=new', '--disable-gpu', '--no-first-run', '--user-data-dir=' + os.path.join(t, 'p'), '--default-background-color=00000000', '--hide-scrollbars', '--force-device-scale-factor=%d' % Z, '--window-size=%d,%d' % (W * 256, H * 256), '--screenshot=' + o, 'file:///' + f.replace('\\', '/')], timeout=100, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    from PIL import Image
    import numpy as np
    a = Image.open(o).convert('RGBA'); e = 256 * Z; out = Image.new('RGBA', (W * 192, -(-len(I) // W) * 192)); cell = lambda k: a.crop((n.index(k) % W * e, n.index(k) // W * e, n.index(k) % W * e + e, n.index(k) // W * e + e))
    for i, k in enumerate(I):
        c = cell(k)
        for g in G.get(k, []): p = np.asarray(c, float) / 255; q = np.clip(glass(p[..., :3], Z, **g), 0, 1); c = Image.fromarray((np.dstack([q, p[..., 3]]) * 255).round().astype('uint8'), 'RGBA')
        if k in TOP: c.alpha_composite(cell('on-' + k))
        c = c.resize((192, 192), Image.LANCZOS); c.save(os.path.join(D, k + '.png'), optimize=True); out.paste(c, (i % W * 192, i // W * 192))
    a = out
    if len(sys.argv) > 1: b = Image.new('RGBA', a.size, (28, 28, 30, 255)); b.alpha_composite(a); b.save(sys.argv[1])
