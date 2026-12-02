# Even out the pacing of a captured FakeLock transition without inventing content.
# The capture samples the screen at 30 fps but WPF occasionally presents a frame late, so per-frame progress is
# uneven (a dip then a double step). Each captured frame's real progress through the motion is measured as the
# cumulative image change; output frames are placed on the ideal curve (the same critically damped spring the
# app animates with), blending the two neighbouring real frames where the capture skipped one.
# usage: python retime.py <take.mkv> <clip start s> <frames out> <out.mp4>
import subprocess, sys, numpy as np
src, start, nout, out = sys.argv[1], float(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
W, H = 1920, 1080
raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{start:.3f}', '-i', src, '-frames:v', str(nout), '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True).stdout
F = np.frombuffer(raw, np.uint8).reshape(-1, H, W, 3)
assert len(F) == nout, (len(F), nout)
g = F[:, ::10, ::10].mean(axis=3)
d = np.array([0.0] + [np.abs(g[i] - g[i - 1]).mean() for i in range(1, len(g))])
# the main motion: from the first clear change to where it has settled (3 calm frames after the peak)
s = int(np.argmax(d > 1.0)) - 1
pk = int(np.argmax(d)); e = pk
while e < len(d) - 3 and not all(d[e + k] < 0.35 for k in range(1, 4)): e += 1
e += 1
C = np.cumsum(d[s:e + 1]); C = (C - C[0]) / (C[-1] - C[0])           # progress of each real frame, 0..1
L = e - s
spring = lambda t: (1 - (1 + 8 * t) * np.exp(-8 * t)) / (1 - 9 * np.exp(-8))
outF = F.copy()
for k in range(1, L):
    p = spring(k / L)
    j = int(np.searchsorted(C, p)) ; j = min(max(j, 1), L)
    a = (p - C[j - 1]) / max(1e-9, C[j] - C[j - 1])
    outF[s + k] = (F[s + j - 1] * (1 - a) + F[s + j] * a + 0.5).astype(np.uint8)
dd = [np.abs(outF[i, ::10, ::10].mean(axis=2) - outF[i - 1, ::10, ::10].mean(axis=2)).mean() for i in range(max(1, s - 1), min(len(F), e + 2))]
print(f'{src} motion frames {s}-{e}; before: ' + ' '.join(f'{x:.1f}' for x in d[s:e + 1]))
print('   after:  ' + ' '.join(f'{x:.1f}' for x in dd))
enc = ['-c:v', 'libx264', '-preset', 'slow', '-crf', '14', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-an', '-r', '30']
p = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', '30', '-i', '-', '-vf', 'scale=out_color_matrix=bt709:out_range=tv', *enc, out], stdin=subprocess.PIPE)
p.stdin.write(outF.tobytes()); p.stdin.close(); p.wait()
