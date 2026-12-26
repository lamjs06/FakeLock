"""Cuts the two launch films from assets/launch/raw. Real speed everywhere, nothing is sped up or slowed down.
   python edit.py [wide] [tall]     needs ffmpeg, Pillow and edit/music-*.wav (made by promo/music3.py, no samples)
One line per shot: clip, start in the clip, length, crop (x, y, width; the height follows), caption(s). Change a line and run it again."""
import os,subprocess,sys; from concurrent.futures import ThreadPoolExecutor; from PIL import Image,ImageDraw,ImageFont,ImageFilter
H=os.path.dirname(os.path.abspath(__file__)); L=os.path.dirname(H); T=os.path.join(L,'raw','cut'); os.makedirs(T,exist_ok=True); R=lambda n:os.path.join(L,'raw',f'clip-{n}.mp4'); F='C:/Windows/Fonts/'
full=(0,0,1920); near=(320,0,1280); clock=(480,20,960); cards=(420,330,1080)
WIDE=[('01-hook-lock',4.3,5,full,'Liquid-glass lock screen, on Windows'),('02-music',1.6,12,near,'Music with synced lyrics'),('03-scroll',2.6,5,near,'Scroll to switch pages'),
 ('04-agent',3.2,3,near,'Claude Code / Copilot status, at a glance'),('04-agent',9.6,4,near,'Claude Code / Copilot status, at a glance'),
 ('05-buds',2.7,3,near,'Buds sound mode and battery'),('06-clipboard',4.2,4,near,'Clipboard history'),('07-translate',2,4,near,'Instant translate'),('08-notes',5,3,near,'Notes'),('09-timer',2.2,3,near,'Timer'),('10-reminder',2,3,near,'Reminders'),
 ('11-uninstall',2.2,3.2,near,'Drag to uninstall, safely'),('11-uninstall',7.2,3.8,near,'Drag to uninstall, safely'),('12-settings',1.2,2.5,(400,90,1120),'EN / 简体中文'),('12-settings',6.6,2.5,(400,90,1120),'Make it yours'),
 ('13-wacos',6.2,5,full,'Pairs beautifully with WacOS'),('14-clock1',2.9,4,full,'Video wallpaper'),('14-clock2',3.2,4/3,clock,'Liquid-glass clock, six styles'),('14-clock3',3.2,4/3,clock,'Liquid-glass clock, six styles'),('14-clock4',3.2,4/3,clock,'Liquid-glass clock, six styles'),
 ('14-lockshow',10.2,6,cards,'Live activities on real glass'),('14-lockshow',18,4,full,'Password unlock'),('END',0,6,full,'')]
tall=(480,0,960)
TALL=[('01-hook-lock',4.7,4,tall,'Windows 也有灵动岛风格了\nInspired by Dynamic Island'),('02-music',3.9,6,tall,'歌词跟着唱\nSynced lyrics'),('03-scroll',3.4,2.2,tall,'滑一下换页面\nScroll to switch'),('05-buds',4.6,1.8,tall,'耳机电量一眼看\nBuds battery'),
 ('04-agent',3.4,2,tall,'AI 干活它盯着\nAI agent status'),('04-agent',11.3,2,tall,'AI 干活它盯着\nAI agent status'),('11-uninstall',3.2,2,tall,'拖上去就卸载\nDrag to uninstall'),('11-uninstall',8.8,2,tall,'拖上去就卸载\nDrag to uninstall'),
 ('14-clock2',3.4,1.1,tall,'液态玻璃锁屏\nLiquid-glass lock screen'),('14-clock3',3.4,1.1,tall,'液态玻璃锁屏\nLiquid-glass lock screen'),('14-lockshow',18.9,2.8,tall,'液态玻璃锁屏\nLiquid-glass lock screen'),('END',0,3,tall,'')]
def font(s,k,b=1): return ImageFont.truetype(F+('msyhbd.ttc' if any(ord(c)>0x2e80 for c in s) else 'seguisb.ttf'),k)
def label(text,W,Hh,y,k,out):
    im=Image.new('RGBA',(W,Hh)); d=ImageDraw.Draw(im); ls=text.split('\n'); f=[font(l,k if i==0 else int(k*.66)) for i,l in enumerate(ls)]; w=max(d.textlength(l,font=g) for l,g in zip(ls,f)); hs=[int(g.size*1.36) for g in f]; h=sum(hs)
    px,py=int(k*.95),int(k*.42); d.rounded_rectangle((W/2-w/2-px,y-h/2-py,W/2+w/2+px,y+h/2+py),radius=min((h+2*py)/2,k*1.25),fill=(12,12,14,214)); t=y-h/2
    for l,g,n in zip(ls,f,hs): d.text((W/2,t+n/2),l,font=g,fill=(255,255,255,255),anchor='mm'); t+=n
    im.save(out)
def end(W,Hh,out,cn):
    im=Image.new('RGBA',(W,Hh),(0,0,0,120)); d=ImageDraw.Draw(im); lo=Image.open(os.path.join(H,'logo.png')).convert('RGBA').resize((190,190),3); y=Hh*.30; im.alpha_composite(lo,(W//2-95,int(y)-95)); c=lambda s,yy,k,a=255:d.text((W/2,yy),s,font=font(s,k),fill=(255,255,255,a),anchor='mm')
    c('PlayIsland',y+175,96 if W>1200 else 104); c('免费开源 · Free & open source' if cn else 'Free & open source',y+275,42); c('GitHub 搜 PlayIsland' if cn else 'github.com/lamjs06/PlayIsland',y+345,42)
    if cn: c('灵感来自 Dynamic Island，与 Apple 无关',Hh*.74,28,220); c('* 锁屏只为好看，不是安全功能。Windows 密码仍保护你的账户',Hh*.74+48,28,220)
    else: c('Inspired by Dynamic Island. Not affiliated with Apple.',Hh*.86,26,220); c('* The lock screen is for looks. Face unlock is cosmetic (2D). Your Windows password still protects your account.',Hh*.86+42,26,220)
    im.save(out)
E_='-c:v h264_nvenc -preset p6 -cq 17 -b:v 0 -r 60 -g 60 -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -an'.split()
def one(a):
    k,i,(n,at,ln,(x,y,w),text)=a; W,Hh=(1920,1080) if k=='wide' else (1080,1920); png=os.path.join(T,f'{k}{i}.png'); out=os.path.join(T,f'{k}{i:02}.mp4'); fr=round(ln*60)
    if n=='END': end(W,Hh,png,k=='tall'); src,at,fx=R('14-clock1'),2.9,(f"[0:v]crop={'iw:ih' if k=='wide' else '607:1080:656:0'},scale={W}:{Hh}:flags=lanczos,gblur=sigma=14,trim=end=1.5,tpad=stop_mode=clone:stop_duration=6[v]")
    else:
        src=R(n)
        if k=='wide': label(text,W,Hh,Hh-62 if n[:2] in('01','14') and (x,y,w)==full else Hh-150 if (x,y,w)!=full else Hh-190,46,png); fx=f'[0:v]crop={w}:{w*9//16//2*2}:{x}:{y},scale={W}:{Hh}:flags=lanczos,setsar=1[v]'
        else: label(text,W,Hh,1545,62,png); fx=f'[0:v]split[a][b];[a]crop=607:1080:656:0,scale=270:480,gblur=sigma=22,scale={W}:{Hh},eq=brightness=-0.12[bg];[b]crop={w}:1080:{x}:{y},scale=1080:1216:flags=lanczos[f];[bg][f]overlay=0:150,setsar=1[v]'
    same=lambda j:0<=j<len(S) and S[j][4]==text; S=WIDE if k=='wide' else TALL; o='' if n=='END' else ','.join(p for p in ('' if same(i-1) else 'fade=in:st=0:d=0.22:alpha=1','' if same(i+1) else f'fade=out:st={ln-.2:.3f}:d=0.2:alpha=1') if p)
    if n=='END': o='fade=in:st=0:d=0.5:alpha=1'
    fx+=f";[1:v]format=rgba{','+o if o else ''}[c];[v][c]overlay=0:0:shortest=0"
    subprocess.run(['ffmpeg','-loglevel','error','-y','-ss',str(at),'-i',src,'-loop','1','-framerate','60','-t',str(ln),'-i',png,'-filter_complex',fx,'-frames:v',str(fr),*E_,out],check=True); return out
def film(k,S,name):
    with ThreadPoolExecutor(3) as p: v=list(p.map(one,[(k,i,s) for i,s in enumerate(S)]))
    l=os.path.join(T,k+'.txt'); open(l,'w').write(''.join(f"file '{x}'\n".replace('\\','/') for x in v)); n=sum(s[2] for s in S); out=os.path.join(L,'video',name)
    subprocess.run(['ffmpeg','-loglevel','error','-y','-f','concat','-safe','0','-i',l,'-i',os.path.join(H,f'music-{k}.wav'),'-map','0:v','-map','1:a','-c:v','copy','-af',f'afade=in:d=0.3,afade=out:st={n-2}:d=2,loudnorm=I=-14:TP=-1.5:LRA=11','-ar','48000','-c:a','aac','-b:a','192k','-t',str(n),'-movflags','+faststart',out],check=True); print(name,n)
if __name__=='__main__':
    a=sys.argv[1:] or ['wide','tall']
    if 'wide' in a: film('wide',WIDE,'playisland-demo-90s.mp4')
    if 'tall' in a: film('tall',TALL,'playisland-demo-30s-vertical.mp4')
