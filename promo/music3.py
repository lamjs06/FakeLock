# Music of the PlayIsland film, synthesised from scratch (no samples, no copyright): soft piano, warm strings, round bass, a light pulse.
# 120 bpm, D major. usage: python music3.py out.wav seconds pulse land pulse2 calm fold "tick tick ..."
#   pulse: the beat starts. land: the camera has reached the cover (chord). pulse2: the beat is back. calm: it rests. fold: the lock is the island again (last chord). ticks: every change of the island
import sys, wave, numpy as np
SR = 48000; out, T, pulse, land, pulse2, calm, fold = sys.argv[1], *map(float, sys.argv[2:8]); ticks = [float(x) for x in sys.argv[8].split()]
N = int(SR * (T + 4)); rng = np.random.default_rng(5); dry = np.zeros((N, 2)); wet = np.zeros((N, 2)); duck = np.ones(N); hz = lambda m: 440 * 2 ** ((m - 69) / 12); sec = lambda s: np.arange(int(s * SR)) / SR
def low(x, f, p=4): X = np.fft.rfft(x); return np.fft.irfft(X / (1 + (np.fft.rfftfreq(len(x), 1 / SR) / f) ** p), len(x))
def put(at, x, g, pan=0.0, send=0.0, d=False):
    i = max(0, int(at * SR)); j = min(N, i + len(x)); y = x[:j - i] * g * (duck[i:j] if d else 1); lr = np.stack([y * np.sqrt((1 - pan) / 2), y * np.sqrt((1 + pan) / 2)], 1); dry[i:j] += lr; wet[i:j] += lr * send
def piano(m, s=2.6, v=1.0):   # felt: few overtones, each a little sharp, a soft hammer
    t = sec(s); f = hz(m); x = sum(a * np.sin(2 * np.pi * f * n * (1 + .0004 * n * n) * t) * np.exp(-t * (1.1 + .75 * n) * (f / 300) ** .35) for n, a in enumerate([1, .42 * v, .2 * v, .09 * v, .04 * v], 1)); return (x + low(rng.standard_normal(len(t)), 700) * np.exp(-t * 70) * .5) * np.minimum(1, t / .004) * np.clip((s - t) / .3, 0, 1)
def strings(ch, s, bright): t = sec(s); return low(sum(2 * ((hz(m) * (1 + e) * t + k * .37 + e * 90) % 1) - 1 for k, m in enumerate(ch) for e in (-.0035, 0, .004)), bright) * np.minimum(1, t / 1.1) * np.clip((s - t) / 1.2, 0, 1)
on = lambda t: pulse <= t < land - 2 or pulse2 <= t < calm
for b in np.arange(0, T, .5):   # the pulse, and the breath it gives the strings
    if on(b): t = sec(.4); put(b, np.sin(2 * np.pi * np.cumsum(44 + 62 * np.exp(-t * 42)) / SR) * np.exp(-t * 10), .42); i = int(b * SR); d = int(.32 * SR); duck[i:i + d] = np.minimum(duck[i:i + d], .55 + .45 * (np.arange(d) / d) ** .8)
CH = [([62, 66, 69, 76], 38), ([57, 61, 66, 69], 42), ([59, 62, 66, 69], 35), ([55, 59, 62, 69], 31)]   # D(add9) F#m B m7 G(add9)
RIFF = [(0, 3), (1, 1), (1.5, 2), (2.5, 3), (3, 0), (3.5, 2)]
for n, b in enumerate(np.arange(0, T - 1, 2)):
    ch, root = CH[n % 4]; last = b >= fold - .1; grow = min(1, b / 24)
    if last: continue
    put(b, strings(ch, 3.1, 520 + 700 * grow + (500 if land <= b else 0)), .020 + .012 * grow, -.5, .5, True); put(b, strings([m + 12 for m in ch[1:3]], 3.1, 900 + 900 * grow), .008 + .008 * grow, .5, .6, True)
    if not land - 2 <= b < land:
        for q, i in RIFF: put(b + q * .5, piano(ch[i] + 12, v=.7 + .5 * grow), (.085 if on(b) else .10) * (1 if q in (0, 2.5) else .75), -.25 + .12 * i, .5)
        put(b, piano(ch[0] - 12, 3), .10, -.1, .35)
    if on(b):
        for q in (0, 1.5, 3): t = sec(.6); put(b + q * .5, (np.sin(2 * np.pi * hz(root) * t) + .3 * np.sin(4 * np.pi * hz(root) * t)) * np.minimum(1, t / .012) * np.exp(-t * 3), .24, d=True)
        for q in range(8): t = sec(.06); x = rng.standard_normal(len(t)); put(b + q * .25, (x - low(x, 7000)) * np.exp(-t * 75), .035 if q % 2 else .014, .3 if q % 2 else -.3, .1)
        for q in (1, 3): t = sec(.14); x = rng.standard_normal(len(t)); put(b + q * .5, low(x - low(x, 1100), 5000) * np.exp(-t * 38), .065, .05, .5)
# the flight into the cover: air and a rising tone, then silence for a blink, then the chord
t = sec(2.0); x = t / 2.0; air = rng.standard_normal(len(t)); air = low(air, 900) * (1 - x) + (low(air, 5000) - low(air, 700)) * x; put(land - 2.05, air * x ** 2.4, .30, 0, .5); put(land - 2.05, np.sin(2 * np.pi * np.cumsum(hz(50) * 2 ** (2 * x ** 2)) / SR) * x ** 2, .10, 0, .6)
def chord(at, g):
    t = sec(3.5); put(at, np.sin(2 * np.pi * np.cumsum(36 + 46 * np.exp(-t * 9)) / SR) * np.exp(-t * 1.5), .55 * g, 0, .2)
    for k, m in enumerate([38, 50, 57, 62, 66, 69, 76, 81]): put(at + .012 * k, piano(m, 5, 1.2), .13 * g, -.5 + .14 * k, .6)
    put(at, strings([50, 57, 62, 66, 69, 76], 5.5, 2600), .022 * g, 0, .7)
chord(land, 1.0); chord(fold, .9)
for k, m in enumerate([81, 86, 90]): put(fold + 1 + .25 * k, piano(m, 3), .06, .2, .8)
for k, a in enumerate(ticks):   # a soft drop of sound for every change
    t = sec(.35); f = 520 * 2 ** ([0, 2, 4, 7][k % 4] / 12); put(a + .05, np.sin(2 * np.pi * np.cumsum(f * (1 + .9 * np.exp(-t * 60))) / SR) * np.exp(-t * 24) * np.minimum(1, t / .002), .075, -.2 + .4 * (k % 2), .5)
    t = sec(.5); x = rng.standard_normal(len(t)); put(a - .1, (low(x, 2600) - low(x, 500)) * np.sin(np.pi * t / .5) ** 2, .035, .3 - .6 * (k % 2), .4)
h = rng.standard_normal((int(3 * SR), 2)) * np.exp(-sec(3) * 2.4)[:, None]; m = N + len(h)
for s in (0, 1): r = low(h[:, s], 4200, 2); r -= low(r, 180); dry[:, s] += .85 * np.fft.irfft(np.fft.rfft(wet[:, s], m) * np.fft.rfft(r / np.sqrt((r ** 2).sum()), m), m)[:N]
x = dry[:int(T * SR)]; x = np.tanh(x * 1.7 / np.abs(x).max()); e = int(1.8 * SR); x[-e:] *= (np.linspace(1, 0, e) ** 1.4)[:, None]; x[:960] *= np.linspace(0, 1, 960)[:, None]; x *= .84 / np.abs(x).max(); assert np.isfinite(x).all()
with wave.open(out, "wb") as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((x * 32767).astype("<i2").tobytes())
