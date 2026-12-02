#!/bin/bash
# Lock chapter clips for promo C v2 (new wallpaper, demo name "Jamie Lee" with JL monogram: no blur needed).
# Full-screen shots are the cleanest take of each transition (score.py: 0 skipped / repeated frames), real speed.
cd "$(dirname "$0")"; P=app/public
enc="-c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -an -r 30"
# full <name> <take> <start> <seconds>
full() { ffmpeg -v error -y -ss $3 -t $4 -i $2 -vf "scale=out_color_matrix=bt709:out_range=tv" $enc $P/l_$1.mp4; }
full winl  take4.mkv 48.10 3.0    # home screen, Win+L, the lock fades in (motion at 48.90)
full swipe take1.mkv 42.47 2.5    # Face ID tick, the lock lifts and fades, the home screen settles (motion at 43.47)
full pw    take2.mkv 51.53 2.5    # typing the password, same unlock motion (motion at 52.73)
# Face ID close-ups: island at 3x (lockhd.mkv, 480x400 DIP box = screen (660,0) 600x500 = 4K wallpaper (1320,0) 1200x1000)
island() { ffmpeg -v error -y -loop 1 -framerate 30 -i $P/wall.png -i lockhd.mkv -filter_complex \
  "[1]trim=start=$2:duration=$3,setpts=PTS-STARTPTS[h];[0]crop=1200:1000:1320:0,scale=1440:1200:flags=lanczos[bg];[bg][h]overlay=format=auto:shortest=1,crop=${4:-1440:1200:0:0},scale=out_color_matrix=bt709:out_range=tv" -t $3 $enc $P/l_$1.mp4; }
island fail  5.80 3.0 1000:330:220:0    # the face, "not you" head shake, card closes (real speed: the old 1.8x window cut the shake off)
island match 10.55 7.0 1000:330:220:0   # scan again, match, tick, lock springs open
island setup 29.35 11.5                 # Face ID setup: ticks fill all round, spinner, "Face ID is set up"
for f in winl swipe pw fail match setup; do printf "%s %s\n" $f "$(ffprobe -v error -count_frames -select_streams v -show_entries stream=nb_read_frames -of csv=p=0 $P/l_$f.mp4)"; done
