# Original soundtrack for the FakeLock promo, synthesised from scratch (no samples, no copyright).
# 120 BPM, A minor, future-pop: supersaw chords with sidechain pump, sub bass, ping-pong pluck arp, a lead hook,
# kick / clap / hats / snare rolls, risers into drops, impacts, a reverb bus. Sections follow the video.
# usage: python music2.py out.wav total_seconds end_card_bar "drop bars" "break bars" cut1 cut2 ...
#   e.g. python music2.py music.wav 80 37 "8-19,24-33" "20-23" 1.5 10.1 ...
import sys, wave, numpy as np
SR = 44100; BPM = 120; BEAT = 60 / BPM; BAR = 4 * BEAT
TOTAL = float(sys.argv[2]); END_BAR = int(sys.argv[3])
def bars(spec): return {b for part in spec.split(',') if part for b in range(int(part.split('-')[0]), int(part.split('-')[1]) + 1)}
DROP, BRK = bars(sys.argv[4]), bars(sys.argv[5]); CUTS = [float(x) for x in sys.argv[6:]]
N = int(SR * TOTAL) + SR * 4; NB = int(np.ceil(TOTAL / BAR))
rng = np.random.default_rng(11)
L = np.zeros(N); R = np.zeros(N); VL = np.zeros(N); VR = np.zeros(N)   # dry bus and reverb send
SC = np.ones(N)                                                       # sidechain gain (ducks on every kick)
def midi(m): return 440 * 2 ** ((m - 69) / 12)
def filt(x, lo=None, hi=None):
    f = np.fft.rfftfreq(len(x), 1 / SR); X = np.fft.rfft(x)
    if hi: X *= 1 / (1 + (f / hi) ** 4)
    if lo: X *= 1 - 1 / (1 + (f / lo) ** 4)
    return np.fft.irfft(X, len(x))
def saw(fr, n, ph=0.0): t = np.arange(n) / SR; return 2 * ((fr * t + ph) % 1) - 1
def adsr(n, a, d, s, r):
    e = np.full(n, s); ai, di, ri = max(1, int(a * SR)), max(1, int(d * SR)), max(1, int(r * SR))
    e[:ai] = np.linspace(0, 1, ai); e[ai:ai + di] = np.linspace(1, s, len(e[ai:ai + di])); e[-ri:] *= np.linspace(1, 0, ri); return e
def put(at, sig, pan=0.0, send=0.0, g=1.0, duck=False):
    i = int(at * SR); j = min(N, i + len(sig)); s = sig[:j - i] * g
    if duck: s = s * SC[i:j]
    lg, rg = np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)
    L[i:j] += s * lg * 1.41; R[i:j] += s * rg * 1.41
    if send: VL[i:j] += s * lg * send; VR[i:j] += s * rg * send
prog = [([57, 60, 64, 67], 45), ([53, 57, 60, 64], 41), ([48, 52, 55, 59], 36), ([55, 59, 62, 64], 43)]   # Am7 Fmaj7 Cmaj7 G6
hook = [(0, 76, .5), (.5, 74, .5), (1, 72, .75), (2, 69, .5), (2.5, 72, .5), (3, 74, 1),
        (4, 76, .5), (4.5, 79, .5), (5, 76, .5), (5.5, 74, .5), (6, 72, 1), (7, 71, .5), (7.5, 69, .5)]   # 2-bar phrase in beats
def section(b):
    if b >= END_BAR: return 'outro'
    if b in DROP: return 'drop'
    if b in BRK: return 'break'
    return 'intro' if b < 2 else 'verse'
# --- kicks first (they drive the sidechain)
for b in range(NB):
    sec = section(b); t0 = b * BAR
    hits = [0, 1, 2, 3] if sec == 'drop' else [0, 2.5] if sec == 'verse' else []
    for k in hits:
        n = int(0.4 * SR); t = np.arange(n) / SR
        s = np.sin(2 * np.pi * np.cumsum(45 + 140 * np.exp(-t * 35)) / SR) * np.exp(-t * 7) + 0.3 * filt(rng.standard_normal(n), 2000) * np.exp(-t * 120)
        put(t0 + k * BEAT, s, g=0.62)
        i = int((t0 + k * BEAT) * SR); d = int(0.24 * SR); SC[i:i + d] = np.minimum(SC[i:i + d], 0.25 + 0.75 * (np.arange(d) / d) ** 0.7)
# --- harmony, bass, arp, lead, drums per bar
for b in range(NB):
    sec = section(b); t0 = b * BAR; ch, root = prog[b % 4]; n = int(BAR * SR)
    if sec == 'outro' and b > END_BAR: continue
    # supersaw chords: open filter in drops, sweeping up through the bar before a drop
    cut = {'intro': 700, 'verse': 1400, 'drop': 5200, 'break': 900, 'outro': 2500}[sec]
    if b + 1 in DROP and sec != 'drop': cut = 1400
    chord_l = sum(saw(midi(m) * (1 + d), n, ph) for m in ch for d, ph in ((-0.006, .1), (0, .4), (0.007, .7)))
    chord_r = sum(saw(midi(m) * (1 + d), n, ph) for m in ch for d, ph in ((-0.004, .6), (0.003, .2), (0.009, .9)))
    env = adsr(n, 0.02 if sec == 'drop' else 0.4, 0.2, 0.9, 0.3); g = 0.035 if sec == 'drop' else 0.03
    put(t0, filt(chord_l, 120, cut) * env, -0.6, 0.35, g, duck=sec == 'drop'); put(t0, filt(chord_r, 120, cut) * env, 0.6, 0.35, g, duck=sec == 'drop')
    # sub bass: 8ths, octave jump on the off-beats in drops
    if sec in ('verse', 'drop'):
        for k in range(8):
            m = root + (12 if sec == 'drop' and k % 2 else 0); fr = midi(m); d = int(BEAT / 2 * SR); t = np.arange(d) / SR
            s = (np.sin(2 * np.pi * fr * t) + 0.35 * filt(saw(fr, d), None, 900)) * adsr(d, 0.004, 0.05, 0.8, 0.05)
            put(t0 + k * BEAT / 2, s, g=0.2, duck=True)
    # pluck arp (16ths) with a ping-pong 3/16 delay
    if sec in ('verse', 'drop', 'break'):
        pat = [0, 2, 1, 3, 2, 1, 3, 2] * 2
        for k in range(16):
            m = ch[pat[k]] + 12; d = int(0.3 * SR); t = np.arange(d) / SR
            s = (np.sign(np.sin(2 * np.pi * midi(m) * t)) * 0.5 + np.sin(2 * np.pi * midi(m) * 2 * t)) * np.exp(-t * 22)
            s = filt(s, 300, 4500); at = t0 + k * BEAT / 4; gg = 0.05 if sec == 'drop' else 0.06
            put(at, s, -0.3, 0.25, gg); put(at + 0.375, s, 0.7, 0.2, gg * 0.45); put(at + 0.75, s, -0.7, 0.2, gg * 0.2)
    # lead hook in drops: saw + square, vibrato, glide-free, a little reverb
    if sec == 'drop':
        half = (b % 2) * 4
        for (bt, m, ln) in hook:
            if not (half <= bt < half + 4): continue
            if (b // 2) % 2 and bt >= 6: m += 3   # answer phrase lifts at the end
            d = int(ln * BEAT * SR); t = np.arange(d) / SR; fr = midi(m) * (1 + 0.004 * np.sin(2 * np.pi * 5.5 * t) * np.clip(t * 4, 0, 1))
            ph = np.cumsum(fr) / SR; s = (2 * (ph % 1) - 1) * 0.6 + np.sign(np.sin(2 * np.pi * ph)) * 0.4
            s = filt(s, 200, 3800) * adsr(d, 0.01, 0.1, 0.8, 0.08)
            put(t0 + (bt - half) * BEAT, s, 0.15, 0.4, 0.07); put(t0 + (bt - half) * BEAT + 0.25, s, -0.4, 0.3, 0.025)
    # drums
    if sec in ('verse', 'drop'):
        for k in (1, 3):   # clap
            d = int(0.25 * SR); t = np.arange(d) / SR
            s = filt(rng.standard_normal(d), 900, 7000) * (np.exp(-t * 28) + 0.6 * np.exp(-np.maximum(t - 0.012, 0) * 26) * (t > 0.012))
            put(t0 + k * BEAT, s, 0, 0.5, 0.11 if sec == 'drop' else 0.08)
        for k in range(16 if sec == 'drop' else 8):   # closed hats, accented off-beats
            step = BEAT / (4 if sec == 'drop' else 2); d = int(0.05 * SR)
            s = filt(rng.standard_normal(d), 8000) * np.exp(-np.arange(d) / SR * 90)
            acc = 1.0 if (k % (4 if sec == 'drop' else 2)) == (2 if sec == 'drop' else 1) else 0.45
            put(t0 + k * step, s, 0.35 if k % 2 else -0.35, 0, 0.06 * acc)
        if sec == 'drop':
            for k in range(4):   # open hat on the off-beat
                d = int(0.22 * SR); s = filt(rng.standard_normal(d), 6500) * np.exp(-np.arange(d) / SR * 16)
                put(t0 + k * BEAT + BEAT / 2, s, 0.2, 0.1, 0.05)
    # snare roll + riser in the bar before a drop
    if b + 1 in DROP and sec != 'drop':
        for k in range(16):
            frac = k / 16; d = int(0.12 * SR)
            s = filt(rng.standard_normal(d), 1200, 6000) * np.exp(-np.arange(d) / SR * 30)
            put(t0 + k * BEAT / 4, s, 0, 0.3, 0.03 + 0.09 * frac)
        t = np.arange(n) / SR; x = t / BAR
        nz = rng.standard_normal(n); rs = np.concatenate([filt(nz[i:i + 4410], 500 + 6000 * x[i]) for i in range(0, n, 4410)])[:n]
        tone = saw(1, n) * 0; ph = np.cumsum(midi(57) * (1 + 2 * x ** 2)) / SR; tone = filt(2 * (ph % 1) - 1, 200, 3000) * 0.3
        put(t0, (rs + tone) * x ** 2, 0, 0.4, 0.09)
    # impact on the first beat of a drop: low boom + bright crash
    if sec == 'drop' and b - 1 not in DROP:
        d = int(2.5 * SR); t = np.arange(d) / SR
        boom = np.sin(2 * np.pi * np.cumsum(35 + 70 * np.exp(-t * 10)) / SR) * np.exp(-t * 2.5)
        crash = filt(rng.standard_normal(d), 4000) * np.exp(-t * 2.2) * 0.35
        put(t0, boom, 0, 0.3, 0.45); put(t0, crash, -0.2, 0.5, 0.18); put(t0 + 0.01, crash, 0.2, 0.5, 0.18)
# --- end card: chord swell + bell motif + boom, long reverb tail
t0 = END_BAR * BAR; d = int(5 * SR); t = np.arange(d) / SR
boom = np.sin(2 * np.pi * np.cumsum(32 + 60 * np.exp(-t * 9)) / SR) * np.exp(-t * 1.6)
put(t0, boom, 0, 0.3, 0.5)
for i, m in enumerate([81, 84, 88, 93]):
    dd = int(3 * SR); tt = np.arange(dd) / SR
    s = (np.sin(2 * np.pi * midi(m) * tt) + 0.3 * np.sin(2 * np.pi * midi(m) * 2.76 * tt) * np.exp(-tt * 6)) * np.exp(-tt * 1.8)
    put(t0 + i * BEAT / 2, s, -0.4 + 0.27 * i, 0.7, 0.09)
pad = sum(saw(midi(m), d, k * .3) for k, m in enumerate([57, 64, 67, 72, 76]))
put(t0, filt(pad, 150, 2200) * adsr(d, 0.6, 0.5, 0.7, 2.5), 0, 0.6, 0.03)
# --- a soft whoosh into every scene cut
for c in CUTS:
    d = int(0.45 * SR); x = np.linspace(0, 1, d); nz = rng.standard_normal(d)
    s = np.concatenate([filt(nz[i:i + 2205], 400 + 3000 * x[i], 1500 + 7000 * x[i]) for i in range(0, d, 2205)])[:d] * x ** 2.5
    put(c - 0.45, s * np.linspace(1, 0.5, d), -0.5, 0.2, 0.05); put(c - 0.45, s * np.linspace(0.5, 1, d), 0.5, 0.2, 0.05)
# --- reverb bus: stereo convolution with a decaying noise tail (2.2 s)
irn = int(2.2 * SR); te = np.arange(irn) / SR
def ir(): x = rng.standard_normal(irn) * np.exp(-te * 3.2); return filt(x, 300, 7000) / np.sqrt(np.sum(x ** 2))
def conv(x, h): m = len(x) + len(h); return np.fft.irfft(np.fft.rfft(x, m) * np.fft.rfft(h, m), m)[:len(x)]
L += conv(VL, ir()) * 0.9; R += conv(VR, ir()) * 0.9
# --- master: trim, glue, fades, -1 dBFS
n = int(TOTAL * SR); mix = np.stack([L[:n], R[:n]], 1)
mix = np.tanh(mix * 1.6) / 1.6
fi, fo = int(0.3 * SR), int(2.5 * SR); mix[:fi] *= np.linspace(0, 1, fi)[:, None]; mix[-fo:] *= np.linspace(1, 0, fo)[:, None]
mix *= 0.89 / np.abs(mix).max()
assert np.isfinite(mix).all() and mix.shape == (n, 2)
with wave.open(sys.argv[1], 'wb') as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((mix * 32767).astype('<i2').tobytes())
print(f'{TOTAL:.1f}s written, {NB} bars, drops {sorted(DROP)[:1]}..')
