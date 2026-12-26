"""The launch film: one thing at a time on black, short words, soft camera moves. No sound in it: the music is added later.
   python film.py          needs ffmpeg and Pillow
BEAT is the length of one beat. Every scene is a number of beats long, so with 60 / (beats a minute) of a song all cuts fall on it.
Text scene: ('t', beats, words, colour). Picture scene: ('v', beats, clip, start in it, box at the start, box at the end, look); a box is x, y, width in 1920 x 1080"""
import os,subprocess,sys; from multiprocessing import Pool; from PIL import Image,ImageDraw,ImageFont,ImageFilter,ImageChops
BEAT=0.5; W,H=1920,1080; HERE=os.path.dirname(os.path.abspath(__file__)); L=os.path.dirname(HERE); OUT=os.path.join(L,'raw','cut'); os.makedirs(OUT,exist_ok=True)
A=(0,0,1920); WH,BL,OR,GR,PU,YE,TE=(255,)*3,(64,156,255),(255,159,10),(48,209,88),(191,120,255),(255,209,25),(80,200,220)
isl=(380,0,1160)
def z(b,k,cx=.5,cy=.5): w=b[2]*k; return (b[0]+(b[2]-w)*cx,b[1]+(b[2]-w)*9/16*cy,w)
F=[('t',3,'This is Windows.',WH),('v',9,'16-player',.7,A,z(A,.93,.5,.45),'full'),('t',2,'Every word, in time.',WH),('v',9,'16-player',5.75,(300,20,1560),(760,30,1130),'full'),('t',2,"What's next.",WH),('v',4,'16-player',12.2,z(A,.9,.7,.3),z(A,.74,.78,.1),'full'),
 ('v',5,'16-player',15.7,z(A,.8,.5,.75),z(A,.56,.62,.72),'full'),('t',2,'Real liquid glass.',WH),
 ('v',2,'14-clock1',3.2,(480,10,960),(520,20,880),'full'),('v',2,'14-clock2',3.2,(480,10,960),(520,20,880),'full'),('v',2,'14-clock3',3.2,(480,10,960),(520,20,880),'full'),('v',2,'14-clock4',3.2,(480,10,960),(520,20,880),'full'),
 ('v',7,'14-lockshow',10.4,(330,250,1260),(520,400,880),'full'),('t',2,'And open.',WH),('v',5,'16-player',19.0,A,A,'full'),
 ('t',3,'Then, the island.',WH),('v',7,'02-music',1.7,isl,z(isl,.92,.5,0),'card'),('v',5,'02-music',6.2,z(isl,.8,.5,0),z(isl,.66,.5,0),'card'),
 ('t',2,'Scroll it.',WH),('v',7,'03-scroll',3.0,isl,isl,'card'),('t',2,'Copy it.',BL),('v',8,'06-clipboard',4.3,(360,0,1200),(360,0,1200),'card'),('t',2,'Translate it.',TE),('v',6,'07-translate',2.9,z(isl,.86,.5,0),z(isl,.72,.5,0),'card'),
 ('t',2,'Note it.',YE),('v',5,'08-notes',5.2,z(isl,.8,.5,0),z(isl,.68,.5,0),'card'),('t',2,'Time it.',OR),('v',5,'09-timer',2.2,z(isl,.84,.5,0),z(isl,.7,.5,0),'card'),
 ('t',2,'Drag it.',WH),('v',6,'11-uninstall',2.3,(330,0,1260),(330,0,1260),'card'),('v',6,'11-uninstall',7.4,(330,0,1260),z((330,0,1260),.8,.5,0),'card'),('t',2,'Gone.',(255,69,58)),
 ('t',2,'Your buds.',WH),('v',7,'05-buds',2.7,z(isl,.9,.5,0),z(isl,.8,.5,0),'card'),('t',3,'Your AI, at work.',(217,119,87)),('v',6,'04-agent',3.2,z(isl,.84,.5,0),z(isl,.74,.5,0),'card'),('v',5,'04-agent',10.6,(660,0,600),(680,0,560),'card'),
 ('t',3,'English. 简体中文.',WH),('v',5,'12-settings',1.2,(400,80,1120),(440,90,1040),'card'),('v',5,'12-settings',7.0,(400,80,1120),(440,90,1040),'card'),('t',3,'At home on WacOS.',WH),('v',7,'13-wacos',7.8,A,z(A,.95),'card'),('e',10)]
S_=lambda t:max(0,min(1,t)); ease=lambda t:(lambda t:t*t*(3-2*t))(S_(t)); out=lambda t:1-(1-S_(t))**4
def font(c,k): return ImageFont.truetype('C:/Windows/Fonts/'+('msyhbd.ttc' if ord(c)>0x2e80 else 'segoeuib.ttf'),k)
def words(im,text,col,t,n,k=150,y=H/2,step=.07,leave=True):
    """each word rises out of a blur, one after the other; at the end all go up together"""
    d=ImageDraw.Draw(im); ws=text.split(' '); size=lambda s:sum(font(c,k).getlength(c) for c in s); gap=font('a',k).getlength(' '); tot=sum(map(size,ws))+gap*(len(ws)-1); x=W/2-tot/2; off=ease((t-(n-.16))/.16) if leave else 0
    for i,w in enumerate(ws):
        a=out((t-i*step*1.4)/.42); s=size(w)
        if a>.01:
            pad=60; q=Image.new('L',(int(s)+2*pad,int(k*1.6)+2*pad)); qd=ImageDraw.Draw(q); xx=pad
            for c in w: qd.text((xx,pad+k*.8),c,font=font(c,k),fill=255,anchor='lm'); xx+=font(c,k).getlength(c)
            b=(1-a)*16+off*12; q=q.filter(ImageFilter.GaussianBlur(b)) if b>.3 else q; al=a*(1-off); q=q.point(lambda v:int(v*al)); im.paste(Image.new('RGB',q.size,col),(int(x-pad),int(y-k*.8-pad+(1-a)*46-off*30)),q)
        x+=s+gap
def rounded(w,h,r): m=Image.new('L',(w*2,h*2)); ImageDraw.Draw(m).rounded_rectangle((0,0,w*2-1,h*2-1),r*2,fill=255); return m.resize((w,h),3)
def scene(a):
    i,s=a; n=s[1]*BEAT; N=round(n*60); f=os.path.join(OUT,f'f{i:02}.mp4')
    p=subprocess.Popen(f'ffmpeg -loglevel error -y -f rawvideo -pix_fmt rgb24 -s {W}x{H} -r 60 -i - -vf scale=out_color_matrix=bt709:out_range=tv,format=yuv420p -c:v h264_nvenc -preset p6 -cq 18 -b:v 0 -g 60 -colorspace bt709 -color_primaries bt709 -color_trc bt709'.split()+[f],stdin=subprocess.PIPE)
    if s[0]=='v':
        _,_,clip,at,b0,b1,look=s; big=clip=='16-player'; k=2 if big else 1; sw,sh=1920*k,1080*k; c=subprocess.Popen(['ffmpeg','-loglevel','error','-ss',str(at),'-i',os.path.join(L,'raw',f'clip-{clip}.mp4'),'-vf','scale=in_color_matrix=bt709,fps=60,format=rgb24','-frames:v',str(N),'-f','rawvideo','-'],stdout=subprocess.PIPE); last=None; CW,CH=1680,945; mask=rounded(CW,CH,44)
    if s[0]=='e': logo=Image.open(os.path.join(HERE,'logo.png')).convert('RGBA')
    for j in range(N):
        t=j/60; im=Image.new('RGB',(W,H))
        if s[0]=='t': words(im,s[2],s[3],t,n)
        elif s[0]=='v':
            b=c.stdout.read(sw*sh*3); last=Image.frombuffer('RGB',(sw,sh),b,'raw','RGB',0,1) if len(b)==sw*sh*3 else last
            e=ease(t/n); x,y,w=(p0+(p1-p0)*e for p0,p1 in zip(b0,b1)); box=(x*k,y*k,(x+w)*k,min((y+w*9/16)*k,sh))
            if look=='full': im=last.resize((W,H),Image.BICUBIC,box=box,reducing_gap=2)
            else:
                g=out(t/.5); v=last.resize((CW,CH),Image.BICUBIC,box=box); zz=.93+.07*g
                if zz<.9995: q=(round(CW*zz/2)*2,round(CH*zz/2)*2); v=v.resize(q,Image.BILINEAR); m=mask.resize(q,Image.BILINEAR)
                else: m=mask
                im.paste(v,((W-v.width)//2,(H-v.height)//2),m)
            prev=F[i-1][0]!='v' if i else True; nxt=F[i+1][0]!='v' if i+1<len(F) else True; al=min(ease(t/.2) if prev else 1,ease((n-t)/.16) if nxt else 1)
            if al<1: im=im.point(lambda v:int(v*al))
        else:
            g=out(t/.6); q=int(210*(.8+.2*g)); lo=logo.resize((q,q),3); lo.putalpha(lo.getchannel('A').point(lambda v:int(v*g))); im.paste(lo,(W//2-q//2,330-q//2),lo); words(im,'PlayIsland',WH,t-.25,n,130,560,leave=False); words(im,'Free and open source.',(200,)*3,t-.7,n,52,690,.05,False); words(im,'github.com/lamjs06/PlayIsland',BL,t-1.2,n,44,775,.05,False)
            words(im,'Inspired by Dynamic Island. Not affiliated with Apple.',(130,)*3,t-1.8,n,24,980,.01,False); words(im,'A lock screen for looks. Your Windows password still protects your account.',(130,)*3,t-1.8,n,24,1016,.01,False)
        p.stdin.write(im.tobytes())
    p.stdin.close(); p.wait()
    if s[0]=='v': c.stdout.close(); c.wait()
    return f
if __name__=='__main__':
    only=[int(x) for x in sys.argv[1:]]; todo=[(i,s) for i,s in enumerate(F) if not only or i in only]
    with Pool(6) as pool: pool.map(scene,todo,chunksize=1)
    l=os.path.join(OUT,'film.txt'); open(l,'w').write(''.join(f"file 'f{i:02}.mp4'\n" for i in range(len(F)))); o=os.path.join(L,'PlayIsland-launch','PlayIsland-film-no-music.mp4'); os.makedirs(os.path.dirname(o),exist_ok=True)
    subprocess.run(['ffmpeg','-loglevel','error','-y','-f','concat','-safe','0','-i',l,'-c','copy','-movflags','+faststart',o],check=True); print(sum(s[1] for s in F)*BEAT,'s')
