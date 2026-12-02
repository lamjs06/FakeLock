# Score every Win+L / unlock transition in take*.mkv for pacing: per-frame mean change should rise and fall
# smoothly; a dip followed by a jump (a skipped frame) or a repeated frame mid-motion counts as a hitch.
import subprocess, sys, re, numpy as np
from datetime import datetime
def t(s): return datetime.strptime(s, '%H:%M:%S.%f' if '.' in s else '%H:%M:%S')
def deltas(f, s, dur=1.8):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{s:.2f}', '-t', str(dur), '-i', f, '-vf', 'scale=192:108,format=gray', '-f', 'rawvideo', '-'], capture_output=True).stdout
    d = np.frombuffer(raw, np.uint8).reshape(-1, 108, 192).astype(int)
    return [float(np.abs(d[i] - d[i - 1]).mean()) for i in range(1, len(d))], [float(x.mean()) for x in d]
def hitches(v):
    a = [i for i, x in enumerate(v) if x > 0.6]
    if not a: return 0, []
    m = v[a[0]:a[-1] + 1]; h = 0
    for i in range(1, len(m) - 1):
        if m[i] < 0.55 * m[i - 1] and m[i + 1] > 1.6 * m[i] and m[i - 1] > 1.2: h += 1   # dip then jump
        if m[i] < 0.05 and m[i - 1] > 1.0: h += 1                                          # repeated frame mid-motion
    return h, m
for n in (9, 10):
    lines = open(f'take{n}.txt').read().splitlines(); t0 = t(lines[0].split()[1])
    ev = {}
    for l in lines[1:]:
        m = re.match(r'\S+ (\d\d:\d\d:\d\d) lockdemo: (\S+)$', l)
        if m: ev.setdefault(m.group(2), (t(m.group(1)) - t0).total_seconds())
    for k in ('unlock', 'winl', 'unlock2', 'winl2', 'pw-unlock'):
        if k not in ev: continue
        v, lum = deltas(f'take{n}.mkv', ev[k] - 0.6, 2.4)
        h, m = hitches(v)
        print(f'take{n} {k:9s} at {ev[k]:5.1f}s hitches {h} dark {sum(1 for x in lum if x < 15)}  ' + ' '.join(f'{x:.1f}' for x in m[:18]))
