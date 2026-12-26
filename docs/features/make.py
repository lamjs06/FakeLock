"""The feature pictures of the README. The app draws them itself, off screen, with made-up things in them:
    PROMO_DIR=<folder> cargo test --release readme_pictures -- --ignored      (in rust; the folder holds cover.png, q0..q4.png, bg_page.png, bg_pill.png, wallL.png)
    python make.py <folder> [folder with the pages of Settings]"""
import glob,os,sys; from PIL import Image
D=os.path.dirname(os.path.abspath(__file__)); src=sys.argv[1]+'/out/'; ui=sys.argv[2]+'/' if len(sys.argv)>2 else None
def put(im,n,w=None,q=88):
    im=im.convert('RGB'); im=im.resize((w,round(im.height*w/im.width)),3) if w and w<im.width else im; im.save(f'{D}/{n}.webp',quality=q,method=6)
get=lambda n:Image.open(src+n+'.png').convert('RGB')
for f in glob.glob(src+'*.png'):
    n=os.path.basename(f)[:-4]
    if not n.startswith('lock-'): put(Image.open(f),n,1000 if Image.open(f).width>1000 else 640)
for n in 'main player lyrics queue'.split(): put(get('lock-'+n),'lock-'+n,1280)
for n,b in dict(cards=(560,520,1360,970),stack=(560,520,1360,970),buds=(560,520,1360,970),duo=(560,520,1360,970),ask=(560,440,1360,890),menu=(560,480,1360,930),face=(560,0,1360,450)).items(): put(get('lock-'+n).crop(b),'lock-'+n)
def grid(n,names,box,cols):
    I=[get('lock-'+x).crop(box) for x in names]; w,h=I[0].size; G=Image.new('RGB',(w*cols+8*(cols-1),(h+8)*-(-len(I)//cols)-8),'white')
    for k,i in enumerate(I): G.paste(i,(k%cols*(w+8),k//cols*(h+8)))
    put(G,n,1280)
grid('lock-clocks',['clock-'+x for x in 'classic rounded stencil serif slab rail pink green'.split()],(640,60,1280,300),4); grid('lock-boxes',['box-'+x for x in 'glass frosted clear dark'.split()],(780,890,1140,1060),4)
if ui:
    put(Image.open(ui+'editor.png'),'home-editor',1400)
    for a,b in dict(island='page1',activities='page2',clock='subs-clock',wallpaper='subs-wall').items(): put(Image.open(ui+b+'.png'),'settings-'+a,1000)
print(len(glob.glob(D+'/*.webp')),'pictures',sum(map(os.path.getsize,glob.glob(D+'/*.webp')))//1024,'KB')
