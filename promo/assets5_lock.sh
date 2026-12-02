#!/bin/bash
# Lock clips for promo C3 over the 4K wallpaper. lockhd2.mkv: 480x130 DIP box at 3x (smooth card); lockhd3.mkv: 480x400 at 2x (setup).
cd "$(dirname "$0")"; P=app/public
enc="-c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -an -r 30"
# match: scan again, the face, green tick, lock springs open (lockhd2: card opens at 9.70)
ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -i lockhd2.mkv -filter_complex \
  "[1]trim=start=9.45:duration=4.5,setpts=PTS-STARTPTS[h];[0]crop=1200:325:1320:0,scale=1440:390:flags=lanczos[bg];[bg][h]overlay=format=auto:shortest=1,crop=1000:330:220:0,scale=out_color_matrix=bt709:out_range=tv" \
  -frames:v 135 $enc $P/c3_match.mp4
# setup: card opens, four sides fill, spinner, circle, check, card closes (lockhd3: card 24.30-33.73)
ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -i lockhd3.mkv -filter_complex \
  "[1]trim=start=24.0:duration=10.3,setpts=PTS-STARTPTS[h];[0]crop=1200:1000:1320:0,scale=960:800:flags=lanczos[bg];[bg][h]overlay=format=auto:shortest=1,crop=720:800:120:0" \
  -frames:v 309 -f rawvideo -pix_fmt rgb24 - | python dedupe.py 720 800 $P/c3_setup.mp4
