# Promo D clips. Notch takes (hd10i/hd11i island, hd11n notch shape: 480x190 DIP at 4x = 1920x760) are cropped to the
# 1760x600 notch box (same as Promo C3) over a flat colour; lock10 / set11 are full-screen ddagrab takes (1920x1080);
# face12 is the lock island at 3x (1440x810). A part is (start s, end s, speed): animations at 1x, static holds sped up.
# Cut points read off 0.5 s contact sheets; take timings in times10-main.txt / times11.txt.
import subprocess, sys
P = 'app/public'
ENC = ['-c:v', 'libx264', '-preset', 'slow', '-crf', '14', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-an', '-r', '30']
def parts_fc(parts, head):
    fc, labels = [f'{head},split={len(parts)}' + ''.join(f'[s{i}]' for i in range(len(parts)))], ''
    for i, (a, b, sp) in enumerate(parts):
        fc.append(f'[s{i}]trim=start={a}:end={b},setpts=(PTS-STARTPTS)/{sp}[p{i}]'); labels += f'[p{i}]'
    fc.append(f'{labels}concat=n={len(parts)}:v=1,fps=30[n]')
    return fc, sum((b - a) / sp for a, b, sp in parts)
def notch(name, src, bg, parts):
    fc, dur = parts_fc(parts, '[1]crop=1760:600:80:0')
    fc.append('[0][n]overlay=format=auto:shortest=1,scale=out_color_matrix=bt709:out_range=tv')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'color=c=0x{bg}:s=1760x600:r=30', '-i', src,
                    '-filter_complex', ';'.join(fc), '-t', f'{dur:.3f}', *ENC, f'{P}/d_{name}.mp4'], check=True)
    print(f'{name:10s} {dur:5.2f}s {round(dur * 30)}f')
def full(name, src, crop, parts, size='1920:1080', bg=None):
    fc, dur = parts_fc(parts, f'[0]crop={crop},scale={size}:flags=lanczos')
    if bg:   # alpha take (face12): onto a flat colour
        fc[-1] = fc[-1].replace('[n]', '[m]'); fc.append(f'color=c=0x{bg}:s={size.replace(":", "x")}:r=30[bg];[bg][m]overlay=format=auto:shortest=1[n]')
    fc.append('[n]scale=out_color_matrix=bt709:out_range=tv')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', src, '-filter_complex', ';'.join(fc), '-t', f'{dur:.3f}', *ENC, f'{P}/d_{name}.mp4'], check=True)
    print(f'{name:10s} {dur:5.2f}s {round(dur * 30)}f')
only = sys.argv[1:]
def want(n): return not only or n in only
PINK, PURPLE, ORANGE, BLUE, INK, LIGHT, SLATE = 'FF2D6F', '5E5CE6', 'FF9F0A', '0A84FF', '1C1C1E', 'EDEDED', '3E4A5C'
if want('lyrics'): notch('lyrics', 'hd10i.mkv', PINK, [(8.6, 11.8, 3), (11.8, 17.4, 1)])
if want('tset'): notch('tset', 'hd10i.mkv', PURPLE, [(31.6, 33.0, 1), (33.0, 33.9, 2), (33.9, 34.4, 1), (34.4, 35.9, 2), (35.9, 37.6, 1)])
if want('tgo'): notch('tgo', 'hd10i.mkv', PURPLE, [(37.6, 40.0, 1), (40.0, 43.6, 4), (43.6, 45.2, 1)])
if want('alert'): notch('alert', 'hd10i.mkv', ORANGE, [(51.2, 54.6, 2), (54.6, 58.6, 1)])
if want('fn'): notch('fn', 'hd10i.mkv', BLUE, [(64.2, 66.2, 1), (66.2, 67.4, 3), (67.4, 69.2, 1)])
if want('lights'): notch('lights', 'hd10i.mkv', INK, [(71.8, 74.6, 1), (78.3, 80.0, 1)])
if want('done'): notch('done', 'hd12i.mkv', LIGHT, [(8.6, 10.0, 1), (10.0, 11.8, 3), (11.8, 16.4, 1)])
if want('priv'): notch('priv', 'hd11n.mkv', SLATE, [(28.6, 31.4, 1), (32.2, 34.4, 1), (35.4, 37.4, 1)])
if want('rec'): notch('rec', 'hd11n.mkv', SLATE, [(39.8, 41.4, 1), (41.4, 47.4, 4), (47.4, 49.4, 1)])
# lock screen cards: the middle of the screen, zoomed (clock bottom to the password field)
if want('lock'): full('lock', 'lock10.mkv', '1120:630:400:330', [(15.8, 19.5, 1), (19.5, 25.3, 3), (25.3, 28.6, 1)])
# Settings window only (the desktop around it is cropped away): dark, live switch to light, back to dark
if want('theme'): full('theme', 'set11.mkv', '1088:784:416:166', [(3.6, 6.2, 1), (6.2, 12.8, 4), (12.8, 15.2, 1)], size='1088:784')
# Face ID: scan fails, then matches (face12, island at 3x, its top 1440x475 = the 1000x330 FaceField frame);
# the setup card from the full-screen take (the HD box clipped its bottom): 368x452 card, rounded in the composition
if want('fail'): full('fail', 'face12.mkv', '840:278:300:0', [(2.6, 4.0, 1), (4.0, 6.6, 2), (6.6, 8.4, 1)], size='1440:476', bg='0B0B0D')
if want('match'): full('match', 'face12.mkv', '840:278:300:0', [(10.8, 12.6, 1), (12.6, 14.6, 2), (14.6, 17.6, 1)], size='1440:476', bg='0B0B0D')
if want('setup'): full('setup', 'face10.mkv', '368:452:776:3', [(26.9, 31.8, 1)], size='600:736')
