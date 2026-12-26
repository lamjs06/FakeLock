"""The photo posts, 1080 x 1440: a headline, a laptop with the real picture, and a close-up of it. python posts.py"""
import os,subprocess,io; from PIL import Image,ImageDraw,ImageFont,ImageFilter
HERE=os.path.dirname(os.path.abspath(__file__)); L=os.path.dirname(HERE); W,H=1080,1440; F='C:/Windows/Fonts/'; K=2
def fr(c,t): b=subprocess.run(['ffmpeg','-loglevel','error','-ss',str(t),'-i',os.path.join(L,'raw',f'clip-{c}.mp4'),'-frames:v','1','-f','image2pipe','-c:v','png','-'],capture_output=True,check=True).stdout; return Image.open(io.BytesIO(b)).convert('RGB')
f=lambda s,k,b=1:ImageFont.truetype(F+(('msyhbd.ttc' if b else 'msyh.ttc') if any(ord(c)>0x2e80 for c in s) else ('segoeuib.ttf' if b else 'segoeui.ttf')),k*K)
def rnd(im,r): m=Image.new('L',im.size); ImageDraw.Draw(m).rounded_rectangle((0,0,im.width-1,im.height-1),r,fill=255); return m
def laptop(shot,w):
    """our own drawing of a laptop, `w` wide at its base"""
    sw=int(w*.84); b=int(w*.013); sh=sw*9//16; h=sh+2*b+int(w*.05); im=Image.new('RGBA',(w,h)); d=ImageDraw.Draw(im); x=(w-sw)//2-b; r=int(w*.026)
    d.rounded_rectangle((x,0,x+sw+2*b,sh+2*b+r),r,fill=(92,92,96)); d.rounded_rectangle((x+3,3,x+sw+2*b-3,sh+2*b+r),r-3,fill=(9,9,10)); s=shot.resize((sw,sh),3); im.paste(s,(x+b,b),rnd(s,r-b)); y=sh+2*b
    base=Image.new('RGBA',(w,h-y)); bd=ImageDraw.Draw(base)
    for j in range(h-y): v=int(150-95*(j/(h-y))**.6); bd.line((0,j,w,j),fill=(v,v,v+4))
    m=Image.new('L',base.size); md=ImageDraw.Draw(m); md.rounded_rectangle((0,-40,w-1,h-y-1),int((h-y)*.62),fill=255); im.paste(base,(0,y),m); n=int(w*.15); d.rounded_rectangle((w//2-n//2,y-12,w//2+n//2,y+int(w*.011)),int(w*.01),fill=(70,70,74)); return im
def post(out,shot,box,head,sub,glow,cn):
    im=Image.new('RGB',(W*K,H*K)); g=Image.new('RGB',(W//4,H//4)); ImageDraw.Draw(g).ellipse((W//8-95,H//8+5,W//8+95,H//8+150),fill=glow); im.paste(g.filter(ImageFilter.GaussianBlur(46)).resize(im.size,3).point(lambda v:int(v*.62))); d=ImageDraw.Draw(im); lo=Image.open(os.path.join(HERE,'logo.png')).convert('RGBA').resize((84*K,84*K),3); im.paste(lo,(76*K,72*K),lo); d.text((180*K,114*K),'PlayIsland',font=f('P',34),fill=(235,)*3,anchor='lm')
    y=182
    for l in head.split('\n'): k=92 if cn else 84; 
    for l in head.split('\n'):
        k=92 if cn else 84
        while f(l,k).getlength(l)>930*K: k-=2
        d.text((74*K,y*K),l,font=f(l,k),fill=(250,)*3); y+=int(k*1.2)
    for l in sub.split('\n'): d.text((78*K,(y+24)*K),l,font=f(l,32,0),fill=(172,172,180)); y+=46
    lap=laptop(shot,850*K); y0=548*K; im.paste(lap,(W*K//2-lap.width//2,y0),lap)
    x,yy,w=box; k=shot.width/1920; cw,ch=928*K,304*K; c=shot.resize((cw,ch),Image.LANCZOS,box=(x*k,yy*k,(x+w)*k,(yy+w*ch/cw)*k)); sh=Image.new('L',im.size); ImageDraw.Draw(sh).rounded_rectangle((76*K,1076*K,1004*K,1384*K),40*K,fill=150); im.paste((0,0,0),(0,0),sh.filter(ImageFilter.GaussianBlur(36*K//2)))
    im.paste(c,(76*K,1070*K),rnd(c,38*K)); d.rounded_rectangle((76*K,1070*K,1004*K-1,1374*K-1),38*K,outline=(70,70,76),width=2); im.resize((W,H),Image.LANCZOS).save(out,optimize=True)
P=[('player',('16-player',4.8),(560,630,800),'锁屏，就是\n你的唱片封面。','全屏专辑封面，液态玻璃控制按钮。\n免费开源的 Windows 软件。','Your lock screen\nplays along.','Full-screen cover art with glass controls.\nFree and open source, for Windows 11.',(170,60,110)),
('lyrics',('16-player',9.6),(1040,20,840),'每一句，\n都跟着唱。','逐字同步歌词，不用解锁就能看。','Every word,\nin time.','Lyrics that follow the song word by word,\nright on the lock screen.',(190,80,90)),
('clock',('14-clock1',4),(560,30,800),'真正的\n液态玻璃。','时钟会折射你的壁纸，视频壁纸也可以。\n六种时钟样式。','Real\nliquid glass.','A clock that bends your wallpaper, even a video.\nSix styles.',(50,100,180)),
('live',('14-lockshow',10.6),(620,565,680),'正在发生的，\n一眼看完。','音乐、专注计时、AI 进度，叠在玻璃卡片上。','What is going on,\nat a glance.','Music, focus timer and your AI agent\non cards of glass.',(150,90,40)),
('island',('03-scroll',4.0),(520,0,880),'给 Windows\n一座岛。','十个小工具，点一下就到。\n灵感来自 Dynamic Island。','An island\nfor Windows.','Ten small tools, one click away.\nInspired by Dynamic Island.',(200,120,40)),
('clipboard',('06-clipboard',5.2),(560,0,800),'复制过的，\n都还在。','最近 24 次复制，图片、链接、颜色自动分类。','Copied once,\nstill there.','Your last 24 copies, sorted into\ntext, links, colours and pictures.',(40,100,200)),
('uninstall',('11-uninstall',6.9),(560,0,800),'拖上去，\n就卸载。','先询问，再运行应用自带的卸载程序。','Drag it.\nGone.','It asks first, then runs the\napp\'s own uninstaller.',(130,60,200)),
('battery',('05-buds',6.4),(520,0,880),'耳机、鼠标、\n电脑，一页看完。','电量圆环，加上 Galaxy Buds 的降噪切换。','Every battery,\none page.','Rings for your PC, buds and mouse,\nand the sound mode of Galaxy Buds.',(30,150,70))]
if __name__=='__main__':
    o=os.path.join(L,'PlayIsland-launch')
    for a in ('photos-chinese','photos-english'): os.makedirs(os.path.join(o,a),exist_ok=True)
    for i,(n,c,b,hc,sc,he,se,g) in enumerate(P,1):
        s=fr(*c)
        for a,h,u,cn in (('photos-chinese',hc,sc,1),('photos-english',he,se,0)): post(os.path.join(o,a,f'{i}-{n}.png'),s,b,h,u,g,cn)
