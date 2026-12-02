#!/bin/bash
# Notch-only clips (1440x320 box around the notch, real speed) on flat backgrounds for promo A (light) and C (colour fields)
cd "$(dirname "$0")"; P=app/public; mkdir -p $P
enc="-c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -an -r 30"   # tagged 709: Chrome decodes 709, else flat fields shift colour
# clip <out name> <hd file> <start> <seconds> <bg hex>
clip() { ffmpeg -v error -y -f lavfi -i "color=c=0x$5:s=1440x320:r=30" -ss $3 -t $4 -i $2 -filter_complex \
  "[1]crop=1440:320:240:0[n];[0][n]overlay=format=auto:shortest=1,scale=out_color_matrix=bt709:out_range=tv" -t $4 $enc $P/$1.mp4; }
both() { clip "$1_a" $2 $3 $4 F5F5F7; clip "$1_c" $2 $3 $4 $5; }
both pw1 hd.mov 8.35 2.45 2F6BFF     # Quiet
both pw2 hd.mov 12.45 2.4 EDEDED     # Balance
both pw3 hd.mov 16.25 2.5 E8352B     # Performance
both pw4 hd.mov 20.15 2.5 8E44FF     # Custom
both player hd.mov 57.5 8 FF2D6F
both qs hd.mov 66.5 12 00B39B
both rec hd2.mov 82.6 14 FFB020
both silent hd.mov 24.5 6 1C1C1E
both charge hd.mov 31.5 3 30D158
both wifi hd.mov 35.5 8 0A84FF
both caps hd.mov 46.6 3 F2F2F2
ls $P | wc -l
