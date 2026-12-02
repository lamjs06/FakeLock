#!/bin/bash
# Promo edit: HD notch render (hd.mov, alpha) over the wallpaper strip from the screen recording (raw.mkv),
# lock-screen shots from raw.mkv (photo + name blurred), title cards, original music (music.py). 120 BPM: every
# segment is a whole number of 2 s bars so cuts land on the beat. Output promo.mp4, 1920x1080 30 fps, 62 s.
cd "$(dirname "$0")"; rm -rf seg; mkdir seg; n=0; T=0; CUTS=""
OFF=5.479   # raw.mkv time = hd.mov time + OFF (times.txt: hd start - recStart)
BLUR="split[a][b];[b]crop=230:110:870:805,boxblur=24:4[bl];[a][bl]overlay=870:805"
calc() { awk "BEGIN{printf \"%.3f\", $1}"; }
next_out() { n=$((n+1)); o=$(printf "seg/%02d.mp4" $n); echo "file '${o#seg/}'" >> seg/list.txt; [ "$T" != 0 ] && CUTS="$CUTS $T"; }
fades() { echo "fade=in:d=$2,fade=out:st=$(calc "$1-$2"):d=$2,format=yuv420p"; }
enc="-c:v libx264 -preset slow -crf 15 -r 30 -an"
# title <png> <out seconds>
title() { next_out; ffmpeg -v error -y -loop 1 -framerate 30 -i "$1" -vf "$(fades $2 0.3)" -t $2 $enc "$o"; T=$(calc "$T+$2"); }
# notch <hd start> <src seconds> <out seconds> [take]: sharp notch over the strip (cropped clear of the weather widget
# and windows below), letterboxed, no zoom (a per-frame push-in jitters). take 2 = hd2.mov over a clean
# wallpaper still (bg.png): that take's screen had a window under the notch
notch() { next_out; local sp hd=hd.mov bgf="crop=600:150:660:0,"; sp=$(calc "$2/$3")
  local bgin=(-ss $(calc "$1+$OFF") -t $2 -i raw.mkv)
  [ "$4" = 2 ] && { hd=hd2.mov; bgin=(-loop 1 -t $2 -framerate 30 -i bg.png); bgf=""; }
  ffmpeg -v error -y -ss $1 -t $2 -i $hd "${bgin[@]}" -filter_complex \
    "[1]${bgf}scale=1920:480:flags=lanczos[bg];[bg][0]overlay=format=auto,crop=1600:336:160:0,setpts=PTS/$sp,fps=30,scale=1920:404:flags=lanczos,pad=1920:1080:0:338:black,$(fades $3 0.2)" \
    -t $3 $enc "$o"; T=$(calc "$T+$3"); }
# full <raw start> <src seconds> <out seconds>: lock screen
full() { next_out; local sp; sp=$(calc "$2/$3")
  ffmpeg -v error -y -ss $1 -t $2 -i raw.mkv -vf "$BLUR,setpts=PTS/$sp,fps=30,$(fades $3 0.25)" -t $3 $enc "$o"; T=$(calc "$T+$3"); }
title t-intro.png 4
full 5.2 4.6 4            # lock screen fades in, unlock
title t-power.png 2
notch 8.5 13.6 8          # Fn+Q: Quiet, Balance, Performance, Custom
title t-status.png 2
notch 24.5 6 4            # Silent / Ring
notch 31.5 3 2            # charging
notch 35.5 8 4            # Wi-Fi, VPN
notch 43.5 5 4            # Copied, Caps Lock
notch 49.5 4 2            # earbuds
title t-media.png 2
notch 57.5 8 4            # player, back to compact
notch 66.5 12 6           # Quick Share ring, detail, done
title t-privacy.png 2
notch 82.6 14 4 2         # recording + mic / camera dots (take 2)
notch 98.5 3.6 2          # low battery
full 111.5 2 2            # back to the lock screen
title t-outro.png 4
echo "total $T s, cuts:$CUTS"
python music.py music.wav $CUTS
ffmpeg -v error -y -f concat -safe 0 -i seg/list.txt -i music.wav -map 0:v -map 1:a -c:v copy -c:a aac -b:a 192k -shortest -movflags +faststart promo.mp4
ffprobe -v error -show_entries stream=codec_type,duration -of csv=p=0 promo.mp4
