# Promo C3 notch clips from hd8.mkv (FAKELOCK_PROMOTEST3, 480x150 DIP at 4x). Each clip: the notch box (1760x600,
# notch hanging from the top) baked over a flat colour; animations at 1x, only static holds sped up.
# A part is (start s, end s, speed). Times come from times8.txt (log seconds) checked against alpha onsets.
import subprocess, sys
P = 'app/public'
ENC = ['-c:v', 'libx264', '-preset', 'slow', '-crf', '14', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-an', '-r', '30']
def clip(name, bg, parts, src='hd8.mkv'):
    fc, labels = ['[1]crop=1760:600:80:0,split=%d%s' % (len(parts), ''.join(f'[s{i}]' for i in range(len(parts))))], ''
    for i, (a, b, sp) in enumerate(parts):
        fc.append(f'[s{i}]trim=start={a}:end={b},setpts=(PTS-STARTPTS)/{sp}[p{i}]'); labels += f'[p{i}]'
    dur = sum((b - a) / sp for a, b, sp in parts)
    fc.append(f'{labels}concat=n={len(parts)}:v=1,fps=30[n]')
    fc.append('[0][n]overlay=format=auto:shortest=1,scale=out_color_matrix=bt709:out_range=tv')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'color=c=0x{bg}:s=1760x600:r=30', '-i', src,
                    '-filter_complex', ';'.join(fc), '-t', f'{dur:.3f}', *ENC, f'{P}/c3_{name}.mp4'], check=True)
    print(f'{name:10s} {dur:5.2f}s')
PINK, TEAL = 'FF2D6F', '00B39B'
# together: music keeps playing; volume, input and Fn+Q each take the centre while music steps aside as a ball
clip('t_music', PINK, [(7.1, 10.7, 1)])
clip('t_volume', PINK, [(12.0, 15.4, 1)])
clip('t_input', PINK, [(17.1, 21.8, 1)])
clip('t_power', PINK, [(23.4, 27.1, 1)])
# player: opens, plays (the hold sped up 3x: progress and waveform keep moving), closes
clip('player', '5E5CE6', [(28.6, 31.4, 1), (31.4, 37.2, 6), (37.2, 39.0, 1)])
# Quick Share: ball, centre swap, expand; the fill sped up 2.5x; bar to 100%, the big check, hold, close
clip('qs', TEAL, [(40.1, 44.6, 1), (44.6, 46.4, 3), (46.4, 48.0, 1), (48.0, 58.4, 8), (58.4, 62.0, 1), (62.0, 62.4, 2), (62.4, 64.6, 1)])   # fill sped 6x; ends after the card shrinks back
# language: Pinyin, its English mode (glyph roll), Pinyin; then English
clip('lang_zh', 'FF9F0A', [(67.1, 72.8, 1)])
clip('lang_en', '0A84FF', [(76.1, 78.9, 1)])
# power modes
clip('quiet', '2F6BFF', [(80.3, 83.4, 1)]); clip('balance', 'EDEDED', [(83.4, 86.7, 1)])
clip('perf', 'E8352B', [(86.7, 89.0, 1)]); clip('custom', '8E44FF', [(88.9, 92.1, 1)])
# recording on a calm slate field
SLATE = '3E4A5C'
clip('rec', SLATE, [(94.0, 99.2, 1)]); clip('cam', SLATE, [(100.1, 103.5, 1)]); clip('saved', SLATE, [(106.9, 109.7, 1)])
