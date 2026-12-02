#!/bin/bash
# Clips for promo C v2 (app/public): wall tiles (every notch animation, starting at its flash) and the lock-screen chapter.
cd "$(dirname "$0")"; P=app/public
enc="-c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -an -r 30"
# tile <name> <hd file> <start> <bg hex>: 3 s of the 1440x320 notch box on a flat colour
tile() { ffmpeg -v error -y -f lavfi -i "color=c=0x$4:s=1440x320:r=30" -ss $3 -t 3 -i $2 -filter_complex \
  "[1]crop=1440:320:240:0[n];[0][n]overlay=format=auto:shortest=1,scale=out_color_matrix=bt709:out_range=tv" -t 3 $enc $P/t_$1.mp4; }
tile quiet hd.mov 8.4 2F6BFF;    tile perf hd.mov 16.3 E8352B;   tile custom hd.mov 20.2 8E44FF
tile silent hd.mov 25.0 1C1C1E;  tile ring hd.mov 28.0 3A3A3C;   tile charge hd.mov 31.6 30D158
tile wifi hd.mov 35.7 0A84FF;    tile vpn hd.mov 40.2 00B39B;    tile copied hd.mov 44.0 F2F2F2
tile caps hd.mov 47.0 FFD60A;    tile buds hd.mov 49.3 5E5CE6;   tile volume hd3.mkv 7.6 FF9F0A
tile bright hd3.mkv 10.6 FFCC00; tile shot hd3.mkv 16.6 64D2FF;  tile phone hd3.mkv 20.2 34C759
tile agent hd3.mkv 31.0 D97757;  tile approve hd3.mkv 36.6 FF6B3D; tile usage hd3.mkv 50.6 BF5AF2
tile download hd3.mkv 57.0 2F6BFF; tile low hd.mov 98.7 FF2D55
# lock chapter. lockhd.mkv = island at 3x in a 480x400 DIP box = screen px (660,0) 600x500 = 4K wallpaper (1320,0) 1200x1000
OFFL=4.33   # lockraw time = lockhd time + OFFL
island() { ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -ss $2 -t $3 -i lockhd.mkv -filter_complex \
  "[0]crop=1200:1000:1320:0,scale=1440:1200:flags=lanczos[bg];[bg][1]overlay=format=auto:shortest=1,crop=${4:-1440:1200:0:0},scale=out_color_matrix=bt709:out_range=tv" -t $3 $enc $P/l_$1.mp4; }   # $4: crop w:h:x:y (scan card lives in the top 330 rows)
island fail 2.0 7.0 1000:330:220:0       # scanning, the face, "not you" shake
island match 9.8 7.0 1000:330:220:0      # scan again, match, tick, lock springs open
island setup 27.6 11.5    # Face ID setup: ticks fill all round, spinner, "Face ID is set up"
# full screen (name + photo blurred)
# full <name> <lockhd start> <seconds> <blur from> <blur to>: blur only while the lock screen (photo + name) is up
full() { ffmpeg -v error -y -ss $(awk "BEGIN{print $2+$OFFL}") -t $3 -i lockraw.mkv -vf "split[a][b];[b]crop=230:110:870:805,boxblur=24:4[bl];[a][bl]overlay=870:805:enable='between(t,$4,$5)',scale=out_color_matrix=bt709:out_range=tv" $enc $P/l_$1.mp4; }
full winl 22.3 4 0.9 9          # desktop, Win+L, the lock dissolves in
full swipe 15.6 3.5 0 1.5       # Face ID tick, the lock slides up to the desktop
full pw 64.6 4.5 0 2.9          # typing the password, dissolve to the desktop
ls $P | grep -c "^[tl]_"
