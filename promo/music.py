# Original backing track for the promo (synthesised here, no samples, no copyright):
# 120 BPM, A minor (Am F C G), 31 bars = 62 s. Pad + bass + arp + drums, whoosh into every cut, hit on the end card.
# usage: python music.py out.wav cut1 cut2 ...   (cut times in seconds get a whoosh)
# env MUSIC_BARS (31), MUSIC_SECT = bars where intro / build / full / break end (2,4,27,29), MUSIC_HIT = end-card bar (29)
import os, sys, wave, numpy as np
BARS = int(os.environ.get('MUSIC_BARS', 31)); SECT = [int(x) for x in os.environ.get('MUSIC_SECT', '2,4,27,29').split(',')]
HIT = int(os.environ.get('MUSIC_HIT', 29))
SR = 44100; BPM = 120; BEAT = 60 / BPM; BAR = 4 * BEAT; N = int(SR * BAR * BARS)
rng = np.random.default_rng(7)
L = np.zeros(N); R = np.zeros(N)
def midi(m): return 440 * 2 ** ((m - 69) / 12)
def lp(x, fc):  # brick-ish low-pass in the frequency domain, soft knee
    f = np.fft.rfftfreq(len(x), 1 / SR); X = np.fft.rfft(x); X *= 1 / (1 + (f / fc) ** 4); return np.fft.irfft(X, len(x))
def hp(x, fc):
    f = np.fft.rfftfreq(len(x), 1 / SR); X = np.fft.rfft(x); X *= 1 - 1 / (1 + (f / fc) ** 4); return np.fft.irfft(X, len(x))
def saw(fr, n, ph=0.0): t = np.arange(n) / SR; return 2 * ((fr * t + ph) % 1) - 1
def add(buf, at, sig):
    i = int(at * SR); j = min(N, i + len(sig)); buf[i:j] += sig[:j - i]
def env(n, a, r):  # attack / release in seconds
    e = np.ones(n); ai = max(1, int(a * SR)); ri = max(1, int(r * SR))
    e[:ai] = np.linspace(0, 1, ai); e[-ri:] *= np.linspace(1, 0, ri); return e
chords = [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]]   # Am F C G
roots = [45, 41, 36, 43]
def section(b):  # 0 intro, 1 build, 2 full, 3 break, 4 outro
    return 0 if b < SECT[0] else 1 if b < SECT[1] else 2 if b < SECT[2] else 3 if b < SECT[3] else 4
for b in range(BARS):
    t0 = b * BAR; ch = chords[b % 4]; sec = section(b); n = int(BAR * SR)
    # pad: detuned saws per ear, low-passed, slow swell
    pl = sum(saw(midi(m + 12) * 1.003, n) + saw(midi(m) * 0.998, n, 0.3) for m in ch)
    pr = sum(saw(midi(m + 12) * 0.997, n, 0.5) + saw(midi(m) * 1.002, n, 0.8) for m in ch)
    pe = env(n, 0.25, 0.3) * (0.05 if sec != 3 else 0.07)
    add(L, t0, lp(pl, 1400 if sec >= 2 else 900) * pe); add(R, t0, lp(pr, 1400 if sec >= 2 else 900) * pe)
    if sec in (1, 2, 4) and not (sec == 4 and b == BARS - 1):
        # arp: 16th plucks over the chord, alternating ears
        pat = [0, 1, 2, 1, 2, 0, 1, 2] * 2
        for k in range(16):
            m = ch[pat[k]] + 24; d = int(0.22 * SR); tt = np.arange(d) / SR
            s = (np.sin(2 * np.pi * midi(m) * tt) + 0.3 * np.sin(4 * np.pi * midi(m) * tt)) * np.exp(-tt * 18) * (0.06 if sec == 2 else 0.04)
            add(L if k % 2 else R, t0 + k * BEAT / 4, s * 1.0); add(R if k % 2 else L, t0 + k * BEAT / 4 + 0.012, s * 0.5)
    if sec == 2:
        for k in range(8):  # bass: 8ths on the root, sine + soft saw
            d = int(BEAT / 2 * SR); tt = np.arange(d) / SR; fr = midi(roots[b % 4])
            s = (np.sin(2 * np.pi * fr * tt) + 0.25 * lp(saw(fr, d), 600)) * env(d, 0.005, 0.08) * 0.16
            add(L, t0 + k * BEAT / 2, s); add(R, t0 + k * BEAT / 2, s)
        for k in range(4):  # kick on every beat
            d = int(0.35 * SR); tt = np.arange(d) / SR; ph = 2 * np.pi * np.cumsum(50 + 110 * np.exp(-tt * 30)) / SR
            s = np.sin(ph) * np.exp(-tt * 9) * 0.5; add(L, t0 + k * BEAT, s); add(R, t0 + k * BEAT, s)
        for k in range(4):  # hat on the off-beats, clap on 2 and 4
            d = int(0.06 * SR); s = hp(rng.standard_normal(d), 7000) * np.exp(-np.arange(d) / SR * 60) * 0.08
            add(L, t0 + k * BEAT + BEAT / 2, s); add(R, t0 + k * BEAT + BEAT / 2 + 0.004, s)
            if k in (1, 3):
                d = int(0.18 * SR); s = lp(hp(rng.standard_normal(d), 900), 5000) * np.exp(-np.arange(d) / SR * 22) * 0.12
                add(L, t0 + k * BEAT, s); add(R, t0 + k * BEAT + 0.006, s)
    if sec == 1:  # build: soft kicks on 1 and 3
        for k in (0, 2):
            d = int(0.3 * SR); tt = np.arange(d) / SR; ph = 2 * np.pi * np.cumsum(50 + 90 * np.exp(-tt * 30)) / SR
            s = np.sin(ph) * np.exp(-tt * 10) * 0.3; add(L, t0 + k * BEAT, s); add(R, t0 + k * BEAT, s)
# whoosh into each cut: noise swell, rising filter, panned across
for c in [float(x) for x in sys.argv[2:]]:
    d = int(0.5 * SR); tt = np.linspace(0, 1, d); nz = rng.standard_normal(d)
    s = np.concatenate([lp(hp(nz[i:i + 2205], 300 + 3000 * tt[i]), 1200 + 7000 * tt[i]) for i in range(0, d, 2205)])[:d] * tt ** 2 * 0.09
    add(L, c - 0.5, s * np.linspace(1, 0.4, d)); add(R, c - 0.5, s * np.linspace(0.4, 1, d))
# end card hit: low boom + bell on bar 29 (end card)
t0 = HIT * BAR; d = int(3.5 * SR); tt = np.arange(d) / SR
boom = np.sin(2 * np.pi * np.cumsum(40 + 60 * np.exp(-tt * 12)) / SR) * np.exp(-tt * 2.2) * 0.45
bell = sum(np.sin(2 * np.pi * midi(m) * tt) for m in (81, 88, 93)) * np.exp(-tt * 1.6) * 0.04
add(L, t0, boom + bell); add(R, t0, boom + bell)
# master: gentle tanh glue, fade in / out, normalise to -1 dBFS
mix = np.stack([L, R], 1); mix = np.tanh(mix * 1.4) / 1.4
fi = int(0.5 * SR); fo = int(3 * SR); mix[:fi] *= np.linspace(0, 1, fi)[:, None]; mix[-fo:] *= np.linspace(1, 0, fo)[:, None]
mix *= 0.89 / np.abs(mix).max()
assert np.isfinite(mix).all() and mix.shape[0] == N
with wave.open(sys.argv[1], 'wb') as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((mix * 32767).astype('<i2').tobytes())
print(f'{N / SR:.1f}s written')
