#!/bin/bash
# Clips for the Remotion promo (film/public): HD notch (hd*.mov, alpha) over the real 4K wallpaper.
# The notch box is screen px (660,0) 600x150 = wallpaper (1320,0) 1200x300 at 4K.
cd "$(dirname "$0")"; P=film/public; W="$APPDATA/Microsoft/Windows/Themes/TranscodedWallpaper"
ffmpeg -v error -y -i "$W" $P/wall.png
enc="-c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -an -r 30"
# notch <name> <hd file> <start> <src s> <out s>
notch() { ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -ss $3 -t $4 -i $2 -filter_complex \
  "[0]crop=1200:300:1320:0,scale=1920:480:flags=lanczos[bg];[1]setpts=PTS/($4/$5)[n];[bg][n]overlay=format=auto:shortest=1,fps=30" -t $5 $enc $P/$1.mp4; }
notch power  hd.mov  8.5 13.6 6
notch player hd.mov 57.5 8 4
notch qs     hd.mov 66.5 12 5
notch rec    hd2.mov 82.6 14 4
notch silent hd.mov 24.5 6 4
notch charge hd.mov 31.5 3 4
notch wifi   hd.mov 35.5 8 4
notch caps   hd.mov 45.5 3 4
# lock screen (photo + name blurred), until just before the unlock
ffmpeg -v error -y -ss 5.2 -t 4.0 -i raw.mkv -vf "split[a][b];[b]crop=230:110:870:805,boxblur=24:4[bl];[a][bl]overlay=870:805,fps=30" $enc $P/lock.mp4
# desktop: wallpaper + the notch at screen size (player)
ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -ss 56.5 -t 6 -i hd.mov -filter_complex \
  "[0]scale=1920:1080:flags=lanczos[bg];[1]scale=600:150:flags=lanczos[n];[bg][n]overlay=660:0:format=auto:shortest=1,fps=30" -t 6 $enc $P/desk.mp4
ls -la $P
