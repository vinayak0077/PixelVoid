set -eu
D=$(mktemp -d)
trap 'rm -r "$D"' EXIT
ffmpeg -loglevel error -f lavfi -i color=gray:s=320x180 -vf 'format=rgb24,drawbox=x=80:y=45:w=160:h=90:color=white@0.25:t=fill' -frames:v 1 "$D/test.png"
ffmpeg -loglevel error -f lavfi -i testsrc2=s=320x180:r=24 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 1 -c:v libx264 -c:a aac "$D/test clip.mp4"
sha256sum "$D/test.png" "$D/test clip.mp4" >"$D/sums"
rustc --edition 2021 -A dead_code src/check.rs -o "$D/check"
"$D/check" "$D/test.png" "$D/test clip.mp4"
sha256sum -c "$D/sums"
for f in "$D"/*PixelVoid*.mp4; do test "$(ffprobe -v error -select_streams a -show_entries stream=codec_name -of csv=p=0 "$f")" = aac; done
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=12:d=2,geq=lum='30+7*N':cb=128:cr=128,format=rgb24,drawbox=x=140:y=55:w=40:h=70:color=white@0.25:t=fill" -c:v libx264 -pix_fmt yuv420p -crf 10 "$D/shape.mp4"
"$D/check" "$D/shape.mp4"
ffmpeg -loglevel error -f lavfi -i 'color=white:s=120x240:r=25:d=0.24' -c:v libx264 "$D/portrait.MP4"
"$D/check" "$D/portrait.MP4"
rustc --edition 2021 --test src/selection.rs -o "$D/masks" && "$D/masks"
rustc --edition 2021 --test src/browser.rs -o "$D/browser" && "$D/browser"
ffmpeg -loglevel error -f lavfi -i 'testsrc2=s=320x180:r=25:d=1' -vf "select='eq(n,0)+eq(n,1)+eq(n,4)+eq(n,5)+eq(n,10)+eq(n,15)+eq(n,20)'" -fps_mode vfr -c:v libx264 "$D/vfr.mp4"
"$D/check" "$D/vfr.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=12:d=3,geq=lum='28+5*N':cb=128:cr=128,format=rgb24,drawbox=x=88:y=52:w=60:h=76:color=0xD24182@0.35:t=fill,drawbox=x=172:y=52:w=60:h=76:color=0xD24182@0.18:t=fill" -c:v libx264 -pix_fmt yuv420p -crf 20 "$D/eco.mp4"
"$D/check" "$D/eco.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180,format=gbrp,geq=r='20+0.6*X':g='20+Y':b='95',format=rgb24,drawbox=x=80:y=50:w=160:h=80:color=0x28C850@0.30:t=fill" -frames:v 1 "$D/gradient.png"
"$D/check" "$D/gradient.png"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=2,geq=lum='if(gte(N,30),190,if(between(X,40+2*N,67+2*N)*between(Y,50+N,67+N),104,60))':cb=128:cr=128" -c:v libx264 -crf 10 -pix_fmt yuv420p "$D/motion.mp4"
"$D/check" "$D/motion.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=15:d=2,geq=lum='if(between(X,80,239)*between(Y,40,139),120+4*mod(N,2),83)':cb=128:cr=128" -c:v libx264 -crf 8 -pix_fmt yuv420p "$D/pulse.mp4"
"$D/check" "$D/pulse.mp4"
# Export options
ffmpeg -loglevel error -f lavfi -i testsrc2=s=320x180:r=24 -f lavfi -i sine=frequency=600 -t 2 -c:v libx264 -c:a aac -metadata title=PixelVoidTest "$D/settings.mp4"
"$D/check" "$D/settings.mp4"
S="$D/saved clips"
test "$(ffprobe -v error -select_streams v -show_entries stream=codec_name,width,height,r_frame_rate -of csv=p=0 "$S/manual.mp4")" = h264,160,90,30/1
test "$(ffprobe -v error -select_streams v -show_entries stream=codec_name -of csv=p=0 "$S/mode1.mp4")" = hevc
test "$(ffprobe -v error -select_streams v -show_entries stream=codec_name -of csv=p=0 "$S/mode2.mp4")" = av1
test -z "$(ffprobe -v error -select_streams a -show_entries stream=codec_name -of csv=p=0 "$S/mode2.mp4")"
test -z "$(ffprobe -v error -show_entries format_tags=title -of csv=p=0 "$S/manual.mp4")"
test "$(ffprobe -v error -show_entries format_tags=title -of csv=p=0 "$S/mode1.mp4")" = PixelVoidTest
for f in "$D/settings.mp4" "$S/manual.mp4"; do ffmpeg -v error -i "$f" -map 0:a -c copy -f hash -hash sha256 "$f.hash"; done
cmp "$D/settings.mp4.hash" "$S/manual.mp4.hash"
echo "FFprobe codec, audio, metadata, frame rate, resolution and stream copy checks passed"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=2,geq=lum='if(gte(N,30),180,if(gte(N,4)*between(X,40+2*N,67+2*N)*between(Y,50+N,67+N),220,40+90*mod(floor(X/8),2)))':cb=128:cr=128" -c:v libx264 -crf 8 -pix_fmt yuv420p "$D/plate.mp4"
"$D/check" "$D/plate.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=10:d=2,geq=lum='if(gte(N,15),220,if(gte(N,2)*between(X,94+2*N,125+2*N)*between(Y,69+N,90+N),235,105+34*sin((X+2*N)*0.24)+28*cos((Y-N)*0.34)+19*sin((X+2*N)*(Y-N)*0.006)))':cb=128:cr=128" -c:v libx264 -crf 6 -pix_fmt yuv420p "$D/pan.mp4"
"$D/check" "$D/pan.mp4"
# Known rotation, zoom, opaque moving foreground, then a cut.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=10:d=2,geq=lum='st(0,(1-0.008*N)*(X-110)-0.009*N*(Y-80)+110);st(1,(1-0.008*N)*(Y-80)+0.009*N*(X-110)+80);if(gte(N,15),220,105+34*sin(ld(0)*0.24)+28*cos(ld(1)*0.34)+19*sin(ld(0)*ld(1)*0.006))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/truth.mp4"
ffmpeg -loglevel error -i "$D/truth.mp4" -vf "geq=lum='if(between(N,2,14)*between(X,94+2*N,125+2*N)*between(Y,69+N,90+N),235,lum(X,Y))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/zoom.mp4"
"$D/check" "$D/zoom.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=10:d=2,geq=lum='st(0,(1+0.008*N)*(X-110)+0.009*N*(Y-80)+110);st(1,(1+0.008*N)*(Y-80)-0.009*N*(X-110)+80);if(gte(N,15),220,105+34*sin(ld(0)*0.24)+28*cos(ld(1)*0.34)+19*sin(ld(0)*ld(1)*0.006))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/reverse.mp4"
ffmpeg -loglevel error -i "$D/reverse.mp4" -vf "geq=lum='if(between(N,2,14)*between(X,94+2*N,125+2*N)*between(Y,69+N,90+N),235,lum(X,Y))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/out.mp4"
"$D/check" "$D/out.mp4"
# A textured plane under projective distortion and a moving foreground.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=10:d=2,geq=lum='st(2,X-109.5-2*N);st(3,Y-79.5-N);st(4,1+0.0002*N*ld(2)-0.00015*N*ld(3));st(0,109.5+2*N+((1-0.005*N)*ld(2)+0.006*N*ld(3))/ld(4));st(1,79.5+N+(0.002*N*ld(2)+(1+0.003*N)*ld(3))/ld(4));if(gte(N,15),220,105+34*sin(ld(0)*0.24)+28*cos(ld(1)*0.34)+19*sin(ld(0)*ld(1)*0.006))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/planar.mp4"
ffmpeg -loglevel error -i "$D/planar.mp4" -vf "geq=lum='if(between(N,2,14)*between(X,94+2*N,125+2*N)*between(Y,69+N,90+N),235,lum(X,Y))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/tilt.mp4"
"$D/check" "$D/tilt.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=10:d=2,geq=lum='st(2,X-109.5-2*N);st(3,Y-79.5-N);st(4,1-0.0002*N*ld(2)+0.00015*N*ld(3));st(0,109.5+2*N+((1+0.005*N)*ld(2)-0.006*N*ld(3))/ld(4));st(1,79.5+N+(0.002*N*ld(2)+(1+0.003*N)*ld(3))/ld(4));if(gte(N,15),220,105+34*sin(ld(0)*0.24)+28*cos(ld(1)*0.34)+19*sin(ld(0)*ld(1)*0.006))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/opposite.mp4"
ffmpeg -loglevel error -i "$D/opposite.mp4" -vf "geq=lum='if(between(N,2,14)*between(X,94+2*N,125+2*N)*between(Y,69+N,90+N),235,lum(X,Y))':cb=128:cr=128" -c:v libx264 -crf 4 -pix_fmt yuv420p "$D/slant.mp4"
"$D/check" "$D/slant.mp4"

# Absolute 20 fps timeline. The foreground crosses the target from 600 to 900 ms.
mark='between(X,40+2*N,67+2*N)*between(Y,50+N,67+N)'
for case in extended decoy; do
  visible='gte(N,38)'
  if [ "$case" = decoy ]; then visible='between(N,38,41)'; fi
  ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=3,geq=lum='if(gte(N,52),190,if((lt(N,12)+$visible)*$mark,104,60))':cb=128:cr=128" -c:v libx264 -crf 0 -pix_fmt yuv420p "$D/$case-motion.mp4"
  "$D/check" "$D/$case-motion.mp4"
done
for case in crossing missing doubles; do
  case "$case" in
    crossing) scene="if(between(N,12,17)*between(X,5*N-24,5*N+53)*between(Y,25,119),155,if($mark,104,60))";;
    missing) scene="if(lt(N,12)*$mark,104,60)";;
    doubles) scene="if($mark+gte(N,12)*between(X,40+2*N,67+2*N)*between(Y,28+N,45+N),104,60)";;
  esac
  ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=2,geq=lum='if(gte(N,30),190,$scene)':cb=128:cr=128" -c:v libx264 -crf 0 -pix_fmt yuv420p "$D/$case-motion.mp4"
  "$D/check" "$D/$case-motion.mp4"
done
# Sparse timestamps, including a gap beyond the former 15 second scan.
for delta in 21 36000; do
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=64x48:r=25:d=1,geq=lum='40+6*N':cb=128:cr=128,setpts='PTS+if(gte(N,10),$delta/TB,0)'" -fps_mode vfr -c:v libx264 -crf 0 "$D/gap-$delta.mp4"
"$D/check" "$D/gap-$delta.mp4"
done
# Two fixed translucent inks over a changing background.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=12:d=3,geq=lum='28+5*N':cb=128:cr=128,format=rgb24,drawbox=x=88:y=52:w=60:h=76:color=0xD24182@0.35:t=fill,drawbox=x=172:y=52:w=60:h=76:color=0x18C8A0@0.25:t=fill" -c:v libx264 -pix_fmt yuv420p -crf 18 "$D/duo.mp4"
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=12:d=3,geq=lum='28+5*N':cb=128:cr=128,format=rgb24,drawbox=x=88:y=52:w=144:h=76:color=black@0.30:t=10,drawbox=x=98:y=62:w=124:h=56:color=white@0.40:t=fill" -c:v libx264 -pix_fmt yuv420p -crf 18 "$D/outline.mp4"
"$D/check" "$D/duo.mp4" "$D/outline.mp4"
# Moving 40% white overlay with two ramps, a half-strength band and a protected hole.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=2,geq=lum='60+round(70*clip(min((N-4)/10,(34-N)/10),0,1)*between(X,40+2*N,99+2*N)*between(Y,50,109)*if(between(Y,70,79),0,if(gte(Y,90),0.5,1)))':cb=128:cr=128" -c:v libx264 -crf 0 -pix_fmt yuv420p "$D/fade.mp4"
"$D/check" "$D/fade.mp4"
# A compressed dark mark at 25 fps over a changing background.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=25:d=3,geq=lum='95+N-round((79+N)*0.30*clip(min((N-10)/20,(65-N)/20),0,1)*between(X,80,159)*between(Y,40,119))':cb=128:cr=128" -c:v libx264 -crf 20 -pix_fmt yuv420p "$D/ink-ramp.mp4"
"$D/check" "$D/ink-ramp.mp4"
# Abrupt appearance, a two-frame dropout, variable timestamps and a moving crop.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=25:d=2,geq=lum='60+70*between(X,40+2*N,99+2*N)*between(Y,50,109)*(between(N,7,18)+between(N,21,38))':cb=128:cr=128" -vf "select='not(eq(n,5)+eq(n,14)+eq(n,24)+eq(n,36))'" -fps_mode vfr -c:v libx264 -bf 0 -crf 0 -pix_fmt yuv420p "$D/switch.mp4"
"$D/check" "$D/switch.mp4"
# Fades and hard switches in the same moving VFR mark.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=25:d=2,geq=lum='60+round(70*between(X,40+2*N,99+2*N)*between(Y,50,109)*(between(N,7,18)*min(1,(N-6)/6)+between(N,21,38)*min(1,(39-N)/8)))':cb=128:cr=128" -vf "select='not(eq(n,5)+eq(n,14)+eq(n,24)+eq(n,36))'" -fps_mode vfr -c:v libx264 -bf 0 -crf 0 -pix_fmt yuv420p "$D/mixed.mp4"
"$D/check" "$D/mixed.mp4"
# Alternate a white 40% overlay on successive source frames.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=30:d=1,geq=lum='60+70*mod(N,2)*between(X,40,99)*between(Y,50,109)':cb=128:cr=128" -c:v libx264 -crf 0 -pix_fmt yuv420p "$D/review-boundary.mp4"
"$D/check" "$D/review-boundary.mp4"
# Translation accelerates from 16 to 28 review pixels per 100 ms.
shiftx='8*min(N,8)+14*max(N-8,0)'
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=640x180:r=20:d=2,geq=lum='if(gte(N,30),190,if(between(X,40+$shiftx,67+$shiftx)*between(Y,50+N,67+N),104,60))':cb=128:cr=128" -c:v libx264 -crf 0 -pix_fmt yuv420p "$D/sprint-motion.mp4"
"$D/check" "$D/sprint-motion.mp4"
# One millisecond frames after a 25 hour discontinuity, with a lossless Matroska stream.
ffmpeg -loglevel error -f lavfi -i "nullsrc=s=64x48:r=1000:d=0.150,geq=lum='40+6*mod(N,25)':cb=128:cr=128,setpts='PTS+if(gte(N,10),90000/TB,0)'" -fps_mode passthrough -enc_time_base 1:1000 -c:v ffv1 "$D/dense.mkv"
"$D/check" "$D/dense.mkv"
# Asymmetric textured mark moving across a low-contrast changing background.
python3 - "$D/spin.gray" <<'PY'
import math,sys
with open(sys.argv[1],'wb') as f:
 for n in range(21):
  a=math.radians(5*min(n,14));k=1+min(n,5)*.05
  for y in range(120):
   row=bytearray()
   for x in range(192):
    u=x-59.5-3*n; v=y-55.5-n
    i=(u*math.cos(a)+v*math.sin(a))/k
    j=(v*math.cos(a)-u*math.sin(a))/k
    val=51+(x//12+y//15+n)%7
    if abs(i)<17 and abs(j)<12 and (i<0 or j>0 or i>10):
     val=170+int(32*math.cos(i*.42)+20*math.sin(j*.62))
    row.append(val if n<19 else 224)
   f.write(row)
PY
ffmpeg -loglevel error -f rawvideo -pix_fmt gray -s 192x120 -r 10 -i "$D/spin.gray" -c:v ffv1 "$D/spin.mkv"
"$D/check" "$D/spin.mkv"
# Playback can reduce the decoded image without affecting paused resolution.
ffmpeg -loglevel error -f lavfi -i 'testsrc2=s=1600x900:r=24:d=0.25' -c:v libx264 -preset ultrafast "$D/review-size.mp4"
"$D/check" "$D/review-size.mp4"
# Extended loss on compressed footage with weak texture and a transient decoy.
mark='between(X,40+2*N,67+2*N)*between(Y,50+N,67+N)'
for case in long brief-decoy; do
 visible='gte(N,64)'
 if [ "$case" = brief-decoy ]; then visible='between(N,64,69)'; fi
 ffmpeg -loglevel error -f lavfi -i "nullsrc=s=320x180:r=20:d=4.4,geq=lum='if(gte(N,82),190,if((lt(N,12)+$visible)*$mark,104,60+3*sin(X/7)*cos(Y/5)))':cb=128:cr=128" -c:v libx264 -crf 18 -pix_fmt yuv420p "$D/$case-motion.mp4"
 "$D/check" "$D/$case-motion.mp4"
done
if ffmpeg -hide_banner -encoders 2>/dev/null | grep -q 'libx264rgb '; then
  ffmpeg -loglevel error -f lavfi -i 'testsrc2=s=320x180:r=24:d=1' -c:v libx264 "$D/rgb-test.mp4"
  "$D/check" "$D/rgb-test.mp4"
fi
ffmpeg -loglevel error -f lavfi -i 'testsrc2=s=320x180:r=24:d=1' -c:v libx264 "$D/clock-test.mp4"
"$D/check" "$D/clock-test.mp4"
