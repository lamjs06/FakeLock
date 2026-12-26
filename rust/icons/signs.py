"""The signs of the island, the lock screen and Settings: one family of solid shapes with round corners, drawn here and nowhere else. python signs.py [sheet.png]
writes ../fonts/signs.ttf ("PlayIsland Signs"). A sign has the code of the one it replaces in Segoe Fluent Icons, so every place that asks for that code gets ours; signs of our own start at E000.
Edge draws the shapes, contourpy finds their outlines, fontTools writes them."""
import math, os, subprocess, sys, tempfile
EDGE = next(p for p in (r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe") if os.path.exists(p))
def box(x, y, w, h, r): return 'M%s %sh%sa%s %s 0 0 1 %s %sv%sa%s %s 0 0 1 -%s %sh-%sa%s %s 0 0 1 -%s -%sv-%sa%s %s 0 0 1 %s -%sZ' % (x + r, y, w - 2 * r, r, r, r, r, h - 2 * r, r, r, r, r, w - 2 * r, r, r, r, r, h - 2 * r, r, r, r, r)
def ball(x, y, r): return 'M%s %sa%s %s 0 1 1 %s 0a%s %s 0 1 1 -%s 0Z' % (x - r, y, r, r, 2 * r, r, r, 2 * r)
D = os.path.dirname(os.path.abspath(__file__)); S = {}; OWN = {}
W = 24   # how thick a line is
def p(d, more=''): return '<path d="%s" %s/>' % (d, more)
def ln(d, w=W): return '<path d="%s" fill="none" stroke="#fff" stroke-width="%s" stroke-linecap="round" stroke-linejoin="round"/>' % (d, w)
def rr(x, y, w, h, r=None): return p(box(x, y, w, h, min(w, h) / 2 - .01 if r is None else r))
def dot(x, y, r): return p(ball(x, y, r))
def rnd(d, w=20): return '<path d="%s" stroke="#fff" stroke-width="%s" stroke-linejoin="round"/>' % (d, w)   # a shape with sharp corners made round
def turn(a, s, x=128, y=128): return '<g transform="rotate(%s %s %s)">%s</g>' % (a, x, y, s)
def text(s, x, y, k, w=700): return '<text x="%s" y="%s" font-family="SF Pro Rounded,SF Pro Display,Segoe UI Variable Display,Segoe UI,Microsoft YaHei UI" font-size="%s" font-weight="%s" text-anchor="middle">%s</text>' % (x, y, k, w, s)
def cut(body, hole=''):   # hole: what is taken out of the shape
    cut.n += 1; return body if not hole else '<mask id="h%d" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256"><rect width="256" height="256" fill="#fff"/><g fill="#000">%s</g></mask><g mask="url(#h%d)">%s</g>' % (cut.n, hole.replace('#fff', '#000'), cut.n, body)
cut.n = 0
def sign(code, body, hole=''): S[code] = cut(body, hole)
def own(name, body, hole=''): OWN[name] = 0xE000 + len(OWN); sign(OWN[name], body, hole)
def arc(r, a, b, x=128, y=128):   # degrees, 0 = up, clockwise
    q = lambda t: (x + r * math.sin(math.radians(t)), y - r * math.cos(math.radians(t))); (x0, y0), (x1, y1) = q(a), q(b); return 'M%.2f %.2fA%s %s 0 %d 1 %.2f %.2f' % (x0, y0, r, r, (b - a) % 360 > 180, x1, y1)
def lines(*v): return ''.join(rr(x, y, w, h) for x, y, w, h in v)

# ---- our own, by name: the order gives the code, so new ones go to the end ----
own('focus', p('M108 38a92 92 0 1 0 110 118a80 80 0 0 1 -110 -118Z'))
own('break', rr(40, 76, 136, 128, 44) + p('M40 76h136v40H40Z', 'stroke="#fff" stroke-width="8" stroke-linejoin="round"') + ln('M178 104h12a30 30 0 0 1 0 60h-14', 20) + ln('M84 50v-16M130 50v-16', 18))
own('record', ln(arc(90, 0, 359.9), 20) + dot(128, 128, 58))
own('squares', rr(34, 34, 86, 86, 28) + rr(136, 34, 86, 86, 28) + rr(34, 136, 86, 86, 28) + rr(136, 136, 86, 86, 28))
own('tray', rnd('M80 68h96l42 84v32a24 24 0 0 1 -24 24H62a24 24 0 0 1 -24 -24v-32Z', 28), rnd('M88 90h80l28 58h-30a12 12 0 0 0 -11 8a30 26 0 0 1 -54 0a12 12 0 0 0 -11 -8H60Z', 10))
own('arrow', ln('M128 30v92M94 90l34 34l34 -34', 22))
own('share1', dot(128, 128, 25)); own('share2', ln(arc(57, 217, 503), 21)); own('share3', ln(arc(95, 217, 503), 21))
GAPS = rr(93, 118, 14, 80) + rr(121, 118, 14, 80) + rr(149, 118, 14, 80); BIN = rnd('M66 94h124l-9 118a10 10 0 0 1 -10 9H85a10 10 0 0 1 -10 -9Z', 18); LID = rr(38, 52, 180, 25) + ln('M100 52v-4a14 14 0 0 1 14 -14h28a14 14 0 0 1 14 14v4', 17)
own('bin1', BIN, GAPS); own('bin2', LID)
own('tick', dot(128, 128, 98), ln('M84 132l30 30l58 -64', 24))
own('stats', rr(38, 132, 50, 88, 19) + rr(103, 84, 50, 136, 19) + rr(168, 36, 50, 184, 19))
own('breather', ''.join(turn(a, p('M128 24c32 28 33 62 0 90c-33 -28 -32 -62 0 -90Z', 'stroke="#fff" stroke-width="6" stroke-linejoin="round"')) for a in range(0, 360, 60)), ''.join(turn(a, ln('M128 128V20', 9)) for a in range(30, 390, 60)) + dot(128, 128, 15))
own('ocr', ''.join(turn(a, ln('M38 86V72A34 34 0 0 1 72 38H86', 24)) for a in (0, 90, 180, 270)) + lines((76, 82, 104, 22), (76, 117, 104, 22), (76, 152, 62, 22)))
own('eye', p('M128 58c54 0 90 38 104 62a16 16 0 0 1 0 16c-14 24 -50 62 -104 62s-90 -38 -104 -62a16 16 0 0 1 0 -16c14 -24 50 -62 104 -62Z'), ln(arc(37, 0, 359.9, 128, 128), 16))
own('flame', p('M134 22c8 40 66 58 66 118a72 72 0 0 1 -144 2c0 -34 20 -52 32 -72c4 20 10 28 20 32c-4 -34 4 -62 26 -80Z', 'stroke="#fff" stroke-width="12" stroke-linejoin="round"'), p('M130 134c4 18 30 26 30 48a31 31 0 0 1 -62 0c0 -20 24 -30 32 -48Z'))
own('pages', cut(rr(92, 28, 128, 148, 30), rr(20, 64, 148, 180, 42)) + rr(34, 78, 120, 152, 30))
own('terminal', rr(24, 40, 208, 176, 42), ln('M70 100l32 28l-32 28', 20) + ln('M126 158h48', 20))
own('bird', p('M128 38c14 14 36 12 58 6c22 -5 40 6 40 34v68a98 86 0 0 1 -196 0V78c0 -28 18 -39 40 -34c22 6 44 8 58 -6Z'), dot(84, 112, 31) + dot(172, 112, 31) + rnd('M113 146h30l-15 22Z', 12)); S[OWN['bird']] += dot(90, 114, 15) + dot(166, 114, 15)
own('spark', p('M128 18c10 70 30 90 100 110c-70 20 -90 40 -100 110c-10 -70 -30 -90 -100 -110c70 -20 90 -40 100 -110Z', 'stroke="#fff" stroke-width="10" stroke-linejoin="round"'))

own('water', p('M128 26c34 44 66 78 66 118a66 66 0 0 1 -132 0c0 -40 32 -74 66 -118Z', 'stroke="#fff" stroke-width="12" stroke-linejoin="round"'), ln('M94 146a35 35 0 0 0 26 35', 16))
own('earbuds', ''.join(dot(x, 88, 44) + rr(s, 88, 34, 136, 17) for x, s in ((74, 84), (182, 138))), ''.join(ln(arc(17, 0, 359.9, x, 82), 11) for x in (62, 194)))
own('case', rr(26, 62, 204, 136, 52), rr(26, 106, 204, 11, 1) + dot(128, 144, 10))

# ---- connections ----
sign(0xE701, ln('M34 104a136 136 0 0 1 188 0', 26) + ln('M72 146a82 82 0 0 1 112 0', 26) + dot(128, 192, 23))
sign(0xE702, ln('M82 84l92 88l-46 44V40l46 44l-92 88', 24))
sign(0xE774, dot(128, 128, 100), ln('M32 128h192', 13) + '<ellipse cx="128" cy="128" rx="44" ry="102" fill="none" stroke="#fff" stroke-width="13"/>')
sign(0xF384, cut(dot(118, 118, 90), ln('M28 118h180', 13) + '<ellipse cx="118" cy="118" rx="40" ry="92" fill="none" stroke="#fff" stroke-width="13"/>' + dot(186, 186, 58)) + ln('M160 160l52 52M212 160l-52 52', 24))
sign(0xEA18, rnd('M128 34l78 28v62c0 50 -32 80 -78 98c-46 -18 -78 -48 -78 -98V62Z', 24), ln('M92 130l26 26l48 -52', 22))
sign(0xE71B, ln('M112 146a40 40 0 0 0 58 4l32 -32a41 41 0 0 0 -58 -58l-18 18', 26) + ln('M144 110a40 40 0 0 0 -58 -4l-32 32a41 41 0 0 0 58 58l18 -18', 26))
S[0xE72D] = S[OWN['share1']] + S[OWN['share2']] + S[OWN['share3']]
sign(0xE8A7, cut(rr(34, 58, 164, 164, 42), rnd('M128 40h96v96h-96Z', 26)) + ln('M112 144L212 44M150 40h66v66', 25))
# ---- weather, light, time ----
RAYS = ''.join(turn(k * 45, ln('M128 28v16', 23)) for k in range(8))
sign(0xE706, dot(128, 128, 52) + RAYS); sign(0xE708, ''); S[0xE708] = S[OWN['focus']]
CLOUD = 'M74 196a46 46 0 0 1 -6 -91a64 64 0 0 1 122 -10a51 51 0 0 1 -4 101Z'
sign(0xE753, p(CLOUD, 'stroke="#fff" stroke-width="8"')); sign(0xEB42, '<g transform="translate(0 -32)">%s</g>' % p(CLOUD, 'stroke="#fff" stroke-width="8"') + ln('M84 198l-10 26M132 198l-10 26M180 198l-10 26', 20))
sign(0xED39, p('M72 164a56 56 0 0 1 112 0Z', 'stroke="#fff" stroke-width="10" stroke-linejoin="round"') + rr(24, 192, 208, 24) + ''.join(turn(a, ln('M128 62v16', 23), 128, 164) for a in (-72, -36, 0, 36, 72)))
sign(0xE81E, p('M36 84h120a34 34 0 1 0 -34 -34', 'fill="none" stroke="#fff" stroke-width="24" stroke-linecap="round"').replace('/>', '/>') + ln('M36 128h152a32 32 0 1 1 -32 32') + ln('M36 172h70a26 26 0 1 1 -26 26'))
sign(0xE823, dot(128, 128, 100), ln('M128 74v58l38 22', 24))
sign(0xE916, dot(128, 144, 84) + rr(98, 22, 60, 26) + rr(116, 34, 24, 40, 6) + turn(45, rr(116, 40, 24, 30, 8), 128, 144), ln('M128 104v42', 24))
sign(0xE787, rr(34, 48, 188, 172, 44) + rr(74, 28, 24, 52) + rr(158, 28, 24, 52), rr(34, 96, 188, 13, 0) + ''.join(dot(x, y, 11) for x in (84, 128, 172) for y in (142, 182)))
# ---- hands and marks ----
sign(0xE710, ln('M128 50v156M50 128h156', 28)); sign(0xE738, ln('M50 128h156', 28)); sign(0xE711, ln('M68 68l120 120M188 68l-120 120', 28)); sign(0xE73E, ln('M52 136l50 50l102 -112', 30))
sign(0xE712, dot(56, 128, 22) + dot(128, 128, 22) + dot(200, 128, 22)); sign(0xE76B, ln('M154 56l-70 72l70 72', 30)); sign(0xE76C, ln('M102 56l70 72l-70 72', 30)); sign(0xE74A, ln('M128 212V48M58 116l70 -70l70 70', 28))
sign(0xE740, ln('M150 44h62v62M208 48l-62 62M106 212H44v-62M48 208l62 -62', 26)); sign(0xE777, p(arc(78, 40, 330), 'fill="none" stroke="#fff" stroke-width="27" stroke-linecap="round"') + rnd('M76 28v62h62Z', 14))
sign(0xE783, dot(128, 128, 100), rr(114, 70, 28, 74) + dot(128, 176, 17)); sign(0xE946, dot(128, 128, 100), rr(114, 112, 28, 76) + dot(128, 78, 17)); sign(0xE7BA, rnd('M128 52L214 200H42Z', 44), rr(115, 96, 26, 62) + dot(128, 184, 15))
sign(0xE70F, '<g transform="rotate(45 128 128)">%s</g>' % cut(rr(98, 8, 60, 176, 20) + rnd('M104 176h48l-24 44Z', 14), rr(90, 48, 76, 13, 0)))
sign(0xE721, ln(arc(66, 0, 359.9, 110, 110), 28) + ln('M162 162l48 48', 30)); sign(0xE8D7, cut(dot(86, 128, 56), dot(74, 128, 17)) + ln('M130 128h94M186 130v32M220 130v24', 26))
sign(0xE713, ''.join(turn(a, rr(104, 20, 48, 216, 18)) for a in (0, 45, 90, 135)) + dot(128, 128, 80), dot(128, 128, 36)); S[0xE9F5] = S[0xE713]
sign(0xE771, p('M196 34a24 24 0 0 1 24 28c-14 40 -50 76 -84 96l-36 -36c20 -34 56 -74 96 -88Z', 'stroke="#fff" stroke-width="6" stroke-linejoin="round"') + p('M86 136l34 34c0 36 -28 56 -84 54c14 -14 12 -26 14 -48a38 38 0 0 1 36 -40Z', 'stroke="#fff" stroke-width="8" stroke-linejoin="round"'))
sign(0xE790, p('M128 28a100 100 0 1 0 0 200c22 0 26 -18 18 -32c-10 -20 4 -36 24 -36h20c24 0 38 -16 38 -38c0 -54 -46 -94 -100 -94Z'), dot(76, 132, 17) + dot(98, 82, 17) + dot(152, 72, 17) + dot(192, 108, 17))
sign(0xE718, ''); sign(0xE841, '')
PIN = rnd('M92 40h72l-8 62l34 34v14H66v-14l34 -34Z', 22) + ln('M128 160v62', 22); S[0xE718] = S[0xE841] = turn(38, PIN)
# ---- people and calls ----
sign(0xE717, p('M78 34l26 6a18 18 0 0 1 14 14l8 34a18 18 0 0 1 -6 18l-16 14a130 130 0 0 0 46 46l14 -16a18 18 0 0 1 18 -6l34 8a18 18 0 0 1 14 14l6 26c4 22 -14 38 -34 36c-94 -8 -152 -66 -160 -160c-2 -20 14 -38 36 -34Z'))
sign(0xE77B, dot(128, 82, 50) + p('M128 150c54 0 88 28 88 54a22 22 0 0 1 -22 22H62a22 22 0 0 1 -22 -22c0 -26 34 -54 88 -54Z'))
sign(0xE714, rr(20, 60, 150, 136, 40) + rnd('M186 112l38 -26v84l-38 -26Z', 18))
MIC = rr(88, 24, 80, 132, 39) + ln('M52 122a76 76 0 0 0 152 0', 23) + ln('M128 200v26', 23); sign(0xE720, MIC); sign(0xF781, MIC, ln('M46 34l170 188', 46)); S[0xF781] += ln('M46 34l170 188', 22)
sign(0xE722, rr(22, 66, 212, 150, 42) + rnd('M96 72l14 -26h36l14 26Z', 18), ln(arc(36, 0, 359.9, 128, 140), 20)); sign(0xE805, dot(136, 48, 27) + ln('M66 116l44 -26l38 4l20 34l34 10M126 100l-12 52l36 26l8 50M112 158l-20 30l-38 24', 26))
sign(0xEB68, ''.join(turn(a, ln('M38 86V72A34 34 0 0 1 72 38H86', 24)) for a in (0, 90, 180, 270)) + rr(86, 88, 22, 34) + rr(148, 88, 22, 34) + ln('M88 156a56 56 0 0 0 80 0', 22))
sign(0xE8BD, p('M128 38c58 0 102 36 102 82s-44 82 -102 82c-9 0 -18 -1 -26 -2.500l-40 24a8 8 0 0 1 -12 -8l5 -36C38 164 26 143 26 120c0 -46 44 -82 102 -82Z'), rr(78, 92, 100, 18) + rr(78, 130, 66, 18))
# ---- sound ----
SPK = rnd('M36 102h34l52 -42v136l-52 -42H36Z', 22); w1, w2 = ln('M160 98a42 42 0 0 1 0 60', 23), ln('M192 68a84 84 0 0 1 0 120', 23)
sign(0xE992, SPK); sign(0xE993, SPK + w1); S[0xE994] = S[0xE993]; sign(0xE995, SPK + w1 + w2); S[0xE767] = S[0xE995]; sign(0xE74F, SPK + ln('M164 100l56 56M220 100l-56 56', 24)); sign(0xE7F5, rr(56, 22, 144, 212, 40), dot(128, 78, 20) + ln(arc(33, 0, 359.9, 128, 156), 19))
sign(0xE7F6, ln('M42 164v-34a86 86 0 0 1 172 0v34', 24) + rr(28, 138, 52, 82, 24) + rr(176, 138, 52, 82, 24)); NOTE = ln('M96 186V62l104 -24v124', 24) + dot(70, 188, 36) + dot(174, 164, 36) + rnd('M96 62l104 -24v28L96 90Z', 10); sign(0xE8D6, NOTE)
sign(0xEC4F, rr(28, 28, 200, 200, 50), '<g transform="translate(46 46) scale(.62)">%s</g>' % NOTE); sign(0xEA8F, p('M128 32a64 64 0 0 1 64 64v36c0 22 26 32 26 50a14 14 0 0 1 -14 14H52a14 14 0 0 1 -14 -14c0 -18 26 -28 26 -50V96a64 64 0 0 1 64 -64Z') + p('M96 210h64a33 27 0 0 1 -64 0Z'))
sign(0xE7ED, S[0xEA8F], ln('M42 34l176 188', 46)); S[0xE7ED] += ln('M42 34l176 188', 22)
sign(0xF5B0, rnd('M82 60v136l116 -68Z', 40)); S[0xE768] = S[0xF5B0]; sign(0xF8AE, rr(62, 42, 48, 172, 20) + rr(146, 42, 48, 172, 20)); S[0xE769] = S[0xF8AE]
sign(0xE8B1, ln('M32 84h34c50 0 62 88 118 88h34M32 172h34c20 0 34 -14 46 -32M142 112c10 -16 24 -28 42 -28h34', 23) + ln('M198 56l28 28l-28 28M198 144l28 28l-28 28', 23))
LOOP = ln('M46 120v-14a38 38 0 0 1 38 -38h118M210 136v14a38 38 0 0 1 -38 38H54', 24) + ln('M178 38l30 30l-30 30M78 158l-30 30l30 30', 24); sign(0xE8EE, LOOP); sign(0xE8ED, LOOP + text('1', 128, 154, 74, 800))
# ---- devices ----
sign(0xE7F4, rr(22, 36, 212, 146, 34) + rr(114, 176, 28, 30, 4) + rr(76, 198, 104, 24)); sign(0xE7F8, rr(46, 48, 164, 118, 30) + rr(16, 180, 224, 30)); KEYS = ''.join(rr(x, y, 21, 19, 7) for y in (90, 121) for x in (49, 83, 117.5, 152, 186)) + rr(84, 152, 88, 17)
sign(0xE765, rr(18, 62, 220, 134, 38), KEYS); sign(0xE962, rr(66, 22, 124, 212, 60), rr(119, 58, 18, 44)); sign(0xEFA5, rr(26, 44, 204, 168, 40), rr(26, 152, 204, 13, 0) + rr(121.5, 156, 13, 60, 0))
sign(0xE950, rr(52, 52, 152, 152, 38) + ''.join(turn(a, ''.join(rr(x, 24, 20, 40, 9) for x in (80, 118, 156))) for a in (0, 90, 180, 270)), rr(90, 90, 76, 76, 20)); sign(0xE964, rr(20, 66, 216, 112, 28) + ''.join(rr(x, 164, 24, 36, 9) for x in (44, 88, 144, 188)), ''.join(rr(x, 96, 34, 46, 11) for x in (50, 111, 172)))
sign(0xEDA2, rr(26, 54, 204, 148, 40), rr(26, 128, 204, 13, 0) + dot(184, 171, 13)); BAT = lambda f: rr(16, 72, 196, 112, 38) + rr(222, 104, 20, 48, 9); HOL = rr(31, 87, 166, 82, 25)
sign(0xE83F, BAT(0), HOL); S[0xE83F] += rr(42, 98, 144, 60, 17); sign(0xE850, BAT(0), HOL); S[0xE850] += rr(42, 98, 34, 60, 14); BOLT = 'M124 66l-50 72h34l-8 52l54 -74h-36Z'; sign(0xE83E, BAT(0), rnd(BOLT, 12)); sign(0xE945, rnd('M144 30L56 146h56l-14 80l100 -122h-62Z', 22))
sign(0xED14, ''.join(cut(rr(x, y, 84, 84, 24), rr(x + 21, y + 21, 42, 42, 10)) + rr(x + 32, y + 32, 20, 20, 6) for x, y in ((34, 34), (138, 34), (34, 138))) + rr(138, 138, 36, 36, 11) + rr(186, 186, 36, 36, 11) + rr(186, 138, 36, 26, 9) + rr(138, 196, 26, 26, 9))
sign(0xE8EF, rr(48, 24, 160, 208, 40), rr(76, 52, 104, 42, 14) + ''.join(dot(x, y, 12.5) for x in (90, 128, 166) for y in (128, 164, 200))); sign(0xE7C2, ''.join(turn(a, rnd('M128 32l26 32h-52Z', 14)) for a in (0, 90, 180, 270)) + rr(100, 100, 56, 56, 20))
gauge = lambda a: cut(p('M54 208a100 100 0 1 1 148 0Z', 'stroke="#fff" stroke-width="10" stroke-linejoin="round"'), turn(a, ln('M128 146V74', 22), 128, 146) + dot(128, 146, 21)); S[0xEC48], S[0xEC49], S[0xEC4A] = gauge(-60), gauge(0), gauge(60)
# ---- papers ----
sign(0xE8A5, p('M78 24h62l66 66v110a32 32 0 0 1 -32 32H78a32 32 0 0 1 -32 -32V56a32 32 0 0 1 32 -32Z', 'stroke="#fff" stroke-width="4" stroke-linejoin="round"'), ln('M138 14v52a26 26 0 0 0 26 26h56', 13) + rr(80, 128, 92, 15) + rr(80, 164, 60, 15))
sign(0xE70B, rr(44, 28, 168, 200, 44), lines((80, 78, 96, 17), (80, 118, 96, 17), (80, 158, 56, 17))); sign(0xE77F, cut(rr(42, 42, 172, 190, 44), rr(78, 18, 100, 62, 28) + lines((80, 116, 96, 16), (80, 150, 96, 16), (80, 184, 56, 16))) + rr(91, 24, 74, 42, 20))
sign(0xE8B7, p('M56 46h42a26 26 0 0 1 18 8l12 12h72a30 30 0 0 1 30 30v84a32 32 0 0 1 -32 32H58a32 32 0 0 1 -32 -32V76a30 30 0 0 1 30 -30Z'), rr(26, 96, 206, 13, 0)); S[0xE8D5] = S[0xE8B7]
sign(0xE8C8, cut(rr(92, 24, 136, 148, 38), rr(14, 68, 160, 172, 50)) + rr(28, 82, 132, 146, 38)); sign(0xE8B9, rr(22, 38, 212, 180, 46), dot(84, 92, 21) + p('M22 190l50 -46a22 22 0 0 1 30 0l28 26l34 -36a22 22 0 0 1 32 0l40 42', 'fill="none" stroke="#fff" stroke-width="15" stroke-linecap="round" stroke-linejoin="round"'))
sign(0xE74D, BIN + LID, GAPS); sign(0xE896, ln('M128 38v110M82 106l46 46l46 -46', 28) + ln('M44 164v16a34 34 0 0 0 34 34h100a34 34 0 0 0 34 -34v-16', 28)); sign(0xE8E4, lines((66, 48, 124, 30), (30, 106, 196, 44), (66, 178, 124, 30)))
sign(0xE8FD, dot(44, 66, 17) + dot(44, 128, 17) + dot(44, 190, 17) + lines((80, 53, 148, 27), (80, 114, 148, 27), (80, 176, 148, 27))); sign(0xE9D5, ln('M28 66l14 14l28 -30M28 128l14 14l28 -30M28 190l14 14l28 -30', 20) + lines((94, 52, 134, 27), (94, 114, 134, 27), (94, 176, 134, 27)))
sign(0xE8C1, rr(26, 26, 204, 204, 52), text('T', 128, 180, 146, 700)); S[0xE8D2] = S[0xE8C1]; sign(0xE943, rr(24, 40, 208, 176, 44), ln('M96 92l-34 36l34 36M160 92l34 36l-34 36', 20)); S[0xE9D9] = S[OWN['stats']]
sign(0xF2B7, cut(rnd('M62 46h78a22 22 0 0 1 22 22v60a22 22 0 0 1 -22 22H88l-30 24v-24a22 22 0 0 1 -18 -22V68a22 22 0 0 1 22 -22Z', 14), rr(88, 90, 180, 130, 40) + text('A', 86, 122, 66))
     + cut(rnd('M132 110h66a22 22 0 0 1 22 22v50a22 22 0 0 1 -18 22v22l-28 -22h-42a22 22 0 0 1 -22 -22v-50a22 22 0 0 1 22 -22Z', 14), text('文', 165, 182, 64)))
# ---- places ----
sign(0xEA8A, rnd('M128 42l88 74v84a14 14 0 0 1 -14 14H54a14 14 0 0 1 -14 -14v-84Z', 26), p('M102 230v-48a26 26 0 0 1 52 0v48Z')); S[0xE80F] = S[0xEA8A]
LOCK = rr(48, 106, 160, 122, 42); sign(0xE72E, LOCK + ln('M84 114V84a44 44 0 0 1 88 0v30', 25), rr(118, 146, 20, 42)); sign(0xE785, LOCK + ln('M84 114V80a44 44 0 0 1 84 -18', 25), rr(118, 146, 20, 42))
sign(0xE8A1, rr(18, 40, 220, 176, 46), rr(80, 62, 96, 32)); S[0xECAA] = S[OWN['squares']]; S[0xE95E] = S[OWN['breather']]; sign(0xE99A, rr(38, 78, 180, 138, 48) + ln('M128 74V44', 20) + dot(128, 36, 19) + rr(14, 124, 18, 48) + rr(224, 124, 18, 48), dot(94, 140, 18) + dot(162, 140, 18) + rr(98, 176, 60, 14))

def font(shapes):
    import contourpy, numpy as np
    from PIL import Image
    from fontTools.fontBuilder import FontBuilder
    from fontTools.pens.ttGlyphPen import TTGlyphPen
    Z = 3; COL = 8; codes = sorted(shapes); t = tempfile.mkdtemp(); g = {'.notdef': TTGlyphPen(None).glyph()}; cmap = {}; EM = 1024; sheet = Image.new('L', (COL * 256, -(-len(codes) // COL) * 256))
    for at in range(0, len(codes), COL * 4):
        part = codes[at:at + COL * 4]; f = os.path.join(t, 'a.html'); o = os.path.join(t, 'a%d.png' % at); H = -(-len(part) // COL)
        open(f, 'w', encoding='utf-8').write('<body style="margin:0;background:#000">' + ''.join('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256" style="position:absolute;left:%dpx;top:%dpx" fill="#fff">%s</svg>' % (i % COL * 256, i // COL * 256, shapes[c]) for i, c in enumerate(part)))
        subprocess.run([EDGE, '--headless=new', '--disable-gpu', '--no-first-run', '--user-data-dir=' + os.path.join(t, 'p'), '--hide-scrollbars', '--force-device-scale-factor=%d' % Z, '--window-size=%d,%d' % (COL * 256, H * 256), '--screenshot=' + o, 'file:///' + f.replace('\\', '/')], timeout=60, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        a = Image.open(o).convert('L'); n = 256 * Z
        for i, c in enumerate(part):
            m = a.crop((i % COL * n, i // COL * n, i % COL * n + n, i // COL * n + n)); sheet.paste(m.resize((256, 256), Image.LANCZOS), ((at + i) % COL * 256, (at + i) // COL * 256)); v = np.pad(np.asarray(m, float) / 255, 1); assert v.max() > .5, 'empty: %X' % c
            pen = TTGlyphPen(None); k = EM / n
            for l in contourpy.contour_generator(z=v, line_type='Separate').lines(.5):
                q = simple(np.asarray(l)[:-1] - 1 + .5, .22); q = [(round((x * k - EM / 2) * 1.2 + EM / 2), round((EM / 2 - y * k) * 1.2 + EM / 2)) for x, y in q]   # as large in its line as the signs of Windows
                if len(q) < 3: continue
                pen.moveTo(q[0]); [pen.lineTo(x) for x in q[1:]]; pen.closePath()
            g['u%X' % c] = pen.glyph(); cmap[c] = 'u%X' % c
    b = FontBuilder(EM, isTTF=True); names = list(g); b.setupGlyphOrder(names); b.setupCharacterMap(cmap); b.setupGlyf(g); b.setupHorizontalMetrics({x: (EM, g[x].xMin if hasattr(g[x], 'xMin') else 0) for x in names})
    b.setupHorizontalHeader(ascent=EM, descent=0); b.setupNameTable(dict(familyName='PlayIsland Signs', styleName='Regular', uniqueFontIdentifier='PlayIsland Signs 1', fullName='PlayIsland Signs', psName='PlayIslandSigns', version='Version 1.0')); b.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0, fsSelection=0x40); b.setupPost(); b.setupHead(unitsPerEm=EM); b.save(os.path.join(D, '..', 'fonts', 'signs.ttf')); return codes, sheet
def simple(q, e):
    """Douglas and Peucker on a closed line: the fewest points that stay within e of it"""
    import numpy as np
    a = int(np.argmax(((q - q[0]) ** 2).sum(1))); keep = {0, a}; todo = [(0, a), (a, len(q))]; w = np.vstack([q, q[:1]])
    while todo:
        i, j = todo.pop()
        if j - i < 2: continue
        d = w[j] - w[i]; s = w[i + 1:j] - w[i]; l = np.hypot(*d); h = np.abs(d[0] * s[:, 1] - d[1] * s[:, 0]) / l if l > 1e-9 else np.hypot(s[:, 0], s[:, 1]); m = int(np.argmax(h))
        if h[m] > e: k = i + 1 + m; keep.add(k); todo += [(i, k), (k, j)]
    return q[sorted(keep)]
if __name__ == '__main__':
    codes, sheet = font(S)
    # the names and codes for the app
    open(os.path.join(D, '..', 'src', 'signs.rs'), 'w', encoding='utf-8', newline='\n').write('//! Written by icons/signs.py: do not change it here.\n/// the signs of our own font, sorted\npub const CODES: &[u32] = &[%s];\n%s' % (', '.join('0x%X' % c for c in codes), ''.join('pub const %s: u32 = 0x%X;\n' % (k.upper(), v) for k, v in OWN.items())))
    if len(sys.argv) > 1: sheet.save(sys.argv[1])
    print(len(codes), 'signs', os.path.getsize(os.path.join(D, '..', 'fonts', 'signs.ttf')), 'bytes')
