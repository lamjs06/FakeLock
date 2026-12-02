# A capture that repeats a frame while the app keeps animating (the render could not keep up) shows a stall.
# Each repeated frame between two changed ones becomes the blend of its real neighbours (no invented content).
# usage: <rgb24 frames on stdin> | python dedupe.py <w> <h> <out.mp4>
import subprocess, sys, numpy as np
W, H, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
F = np.frombuffer(sys.stdin.buffer.read(), np.uint8).reshape(-1, H, W, 3).copy()
g = F[:, ::8, ::8].mean(axis=3)
same = [False] + [np.abs(g[i] - g[i - 1]).mean() < 0.02 for i in range(1, len(F))]
fixed, i = 0, 1
while i < len(F) - 1:
    if same[i]:
        j = i
        while j < len(F) and same[j]: j += 1          # run of repeats i..j-1, next real frame j
        moving = i >= 2 and not same[i - 1] and np.abs(g[i - 1] - g[i - 2]).mean() > 0.3   # only inside motion, not a real hold
        if moving and j < len(F) and j - i <= 2:
            a, b = F[i - 1].astype(np.float32), F[j].astype(np.float32)
            for k in range(i, j): t = (k - i + 1) / (j - i + 1); F[k] = (a * (1 - t) + b * t + 0.5).astype(np.uint8); fixed += 1
        i = j
    else: i += 1
print(f'{len(F)} frames, {fixed} repeated frames blended')
enc = ['-c:v', 'libx264', '-preset', 'slow', '-crf', '14', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-an', '-r', '30']
p = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', '30', '-i', '-', '-vf', 'scale=out_color_matrix=bt709:out_range=tv', *enc, out], stdin=subprocess.PIPE)
p.stdin.write(F.tobytes()); p.stdin.close(); p.wait()
