# makes rust/fonts: digits and letters of two free fonts, six weights each, under names of our own
import sys,os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset
out=sys.argv[1]; os.makedirs(out,exist_ok=True)
N={300:'Light',400:'Regular',500:'Medium',600:'SemiBold',700:'Bold',800:'Heavy'}
for fam,src,ax in (('PlayIsland Serif','C:/Windows/Fonts/NotoSerifSC-VF.ttf',{300:300,400:420,500:540,600:660,700:790,800:900}),('PlayIsland Slab',sys.argv[2],{300:300,400:400,500:500,600:600,700:720,800:900})):
    for w,a in ax.items():
        f=TTFont(src); o=subset.Options(); o.layout_features=['kern','lnum']; o.name_IDs=['*']; o.hinting=False; o.notdef_outline=True; o.drop_tables+=['GSUB','vhea','vmtx','VORG','BASE','STAT']
        s=subset.Subsetter(o); s.populate(text='0123456789:, .ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'); s.subset(f)
        f=instancer.instantiateVariableFont(f,{'wght':a},inplace=False); f['OS/2'].usWeightClass=w; f['OS/2'].fsSelection=(f['OS/2'].fsSelection&~0x21)|(0x40 if w==400 else 0); f['head'].macStyle=0
        n=f['name']; keep={i:n.getDebugName(i) for i in (0,13,14)}; n.names=[]
        full=f'{fam} {N[w]}'; 
        for i,v in {**keep,1:full if w!=400 else fam,2:'Regular',3:full+' 1',4:full,5:'Version 1.0',6:full.replace(' ',''),16:fam,17:N[w]}.items():
            if v: n.setName(v,i,3,1,0x409)
        f.save(f'{out}/{fam.split()[1].lower()}-{w}.ttf')
