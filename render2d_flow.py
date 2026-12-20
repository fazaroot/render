#!/usr/bin/env python3
"""TEST2D_FLOW: flowing contextual 2D backgrounds, same audio/timings as v5.
Flat 2D presenter (navy hood, teal hoodie) in front of backgrounds that flow
with narration beats: server room -> log archive -> core chamber -> patch+scan.
Parallax layers, slide/morph transitions, no hard cuts. PIL + numpy.
Usage: render2d_flow.py [outdir] [start_frame end_frame]
"""
import math, os, random, sys
from multiprocessing import Pool
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, FPS = 1080, 1920, 30
BASE = os.path.dirname(os.path.abspath(__file__))
INK = (43, 32, 28)
FONT = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"

# ---------- timings ----------
words, mouth, DUR = [], [], 10.659
for line in open(os.path.join(BASE, "v5-audio/timings.txt")):
    p = line.split()
    if p[0] == "DUR": DUR = float(p[1])
    elif p[0] == "WORD": words.append((float(p[1]), float(p[2]), p[4]))
    elif p[0] == "MOUTH": mouth = [float(x) for x in p[1:]]
GROUPS = [(0,2),(3,4),(5,7),(8,9),(10,12),(13,15),(16,16),(17,19),(20,22),(23,24)]

def clamp(x,a=0.0,b=1.0): return max(a,min(b,x))
def lerp(a,b,p): return a+(b-a)*p
def ease(p): p=clamp(p); return p*p*(3-2*p)
def seg(t,a,b): return ease((t-a)/(b-a))
def mix(c1,c2,p): return tuple(int(lerp(c1[i],c2[i],p)) for i in range(3))

_grad_cache={}
def gradient(top,bottom):
    k=(top,bottom)
    if k not in _grad_cache:
        a=np.zeros((H,1,3),dtype=np.float32)
        for i in range(3): a[:,0,i]=np.linspace(top[i],bottom[i],H)
        _grad_cache[k]=Image.fromarray(np.repeat(a,W,axis=1).astype(np.uint8))
    return _grad_cache[k].copy()

def rr(d,box,r,**kw): d.rounded_rectangle(box,radius=r,**kw)
def line(d,pts,w,fill):
    d.line(pts,fill=fill,width=int(w),joint="curve")
    for x,y in (pts[0],pts[-1]):
        d.ellipse([x-w/2,y-w/2,x+w/2,y+w/2],fill=fill)
def poly(d,pts,**kw): d.polygon(pts,**kw)
def ell(d,cx,cy,rx,ry,**kw): d.ellipse([cx-rx,cy-ry,cx+rx,cy+ry],**kw)

def glow(img, cx, cy, r, color, alpha):
    s=4; ov=Image.new("RGBA",(W//s,H//s),(0,0,0,0)); d=ImageDraw.Draw(ov)
    d.ellipse([(cx-r)/s,(cy-r)/s,(cx+r)/s,(cy+r)/s],fill=color+(alpha,))
    ov=ov.filter(ImageFilter.GaussianBlur(18)).resize((W,H))
    img.paste(Image.alpha_composite(img.convert("RGBA"),ov).convert("RGB"),(0,0))

def envelope(d,x,y,s,fill,angle=0):
    pts=[(-s,-s*0.62),(s,-s*0.62),(s,s*0.62),(-s,s*0.62)]
    ca,sa=math.cos(angle),math.sin(angle)
    pts=[(x+px*ca-py*sa,y+px*sa+py*ca) for px,py in pts]
    poly(d,pts,fill=fill,outline=INK,width=5)
    flap=[pts[0],(x,y+s*0.1),pts[1]]
    d.line(flap,fill=INK,width=5,joint="curve")

def file_icon(d,x,y,s,fill,flag=False):
    pts=[(x-s*0.7,y-s),(x+s*0.35,y-s),(x+s*0.7,y-s*0.62),(x+s*0.7,y+s),(x-s*0.7,y+s)]
    poly(d,pts,fill=fill,outline=INK,width=5)
    poly(d,[(x+s*0.35,y-s),(x+s*0.35,y-s*0.62),(x+s*0.7,y-s*0.62)],fill=mix(fill,(0,0,0),0.18),outline=INK,width=4)
    for i in range(3):
        yy=y-s*0.25+i*s*0.38
        d.line([(x-s*0.42,yy),(x+s*0.42,yy)],fill=mix(fill,INK,0.45),width=5)
    if flag:
        d.line([(x+s*0.7,y-s),(x+s*0.7,y-s*1.9)],fill=INK,width=6)
        poly(d,[(x+s*0.7,y-s*1.9),(x+s*1.7,y-s*1.62),(x+s*0.7,y-s*1.34)],fill=(222,64,54),outline=INK,width=4)

def floor(d,ox,base,line_c,horizon=1400):
    d.rectangle([ox-200,horizon,ox+W+200,H],fill=base)
    for i in range(9):
        y=horizon+ (i*i)*7 + i*18
        if y>H: break
        d.line([(ox-200,y),(ox+W+200,y)],fill=line_c,width=4)
    for i in range(-4,9):
        x=ox+i*190
        d.line([(x,horizon),(x+(i-2)*70,H)],fill=line_c,width=4)
    d.line([(ox-200,horizon),(ox+W+200,horizon)],fill=INK,width=7)

def hanging_cables(d,ox,t,color):
    for i,(x,ln) in enumerate([(90,300),(300,190),(820,260),(1010,360)]):
        sway=math.sin(t*0.9+i*1.7)*14
        pts=[(ox+x,-10),(ox+x+sway*0.4,ln*0.55),(ox+x+sway,ln)]
        line(d,pts,9,color)
        ell(d,ox+x+sway,ln+16,17,26,fill=(240,190,90),outline=INK,width=5)

def particles(d,ox,t,n,seed,color,ymax=1350,rise=46):
    rng=random.Random(seed)
    for i in range(n):
        x0,y0=rng.uniform(0,W),rng.uniform(120,ymax)
        sp=rng.uniform(0.5,1.4); ph=rng.uniform(0,6.28)
        y=(y0 - t*rise*sp) % ymax + 60
        x=ox+x0+math.sin(t*sp+ph)*26
        r=rng.uniform(3,8)
        ell(d,x,y,r,r,fill=color)

# ---------- scenes: draw(img, t, ox, drift) ; ox=slide offset, drift=camera pan ----------
def scene_server(img,t,ox,drift):
    alert=seg(t,1.76,2.05)
    img.paste(gradient(mix((24,52,84),(74,26,44),alert),mix((13,34,58),(40,18,36),alert)),(int(ox),0))
    d=ImageDraw.Draw(img,"RGBA")
    # far racks silhouette
    for i in range(6):
        x=ox+drift*0.3-120+i*230
        rr(d,[x,300,x+170,1400],14,fill=mix((20,44,70),(52,26,48),alert))
    # mid racks
    for ri,rx in enumerate([40,400,760]):
        x=ox+drift*0.6+rx; y0,y1=430,1400
        rr(d,[x,y0,x+290,y1],18,fill=(38,74,104),outline=INK,width=8)
        for u in range(7):
            uy=y0+34+u*132
            rr(d,[x+22,uy,x+268,uy+104],10,fill=(52,96,128),outline=INK,width=5)
            for s_ in range(4):
                d.line([(x+44,uy+26+s_*18),(x+150,uy+26+s_*18)],fill=(28,58,84),width=7)
            for li in range(3):
                on=math.sin(t*4+ri*7+u*3+li*2.1)>-0.2
                c=(255,84,70) if (alert>0.5 and li==0) else ((110,240,170) if on else (40,90,80))
                ell(d,x+196+li*28,uy+52,9,9,fill=c)
        if ri==1:  # envelope badge
            envelope(d,x+145,y0-64,58,(245,238,214),math.sin(t*1.4)*0.06)
    # cracked/open door on right rack
    if alert>0:
        x=ox+drift*0.6+760; open_p=alert
        hinge=x+290; wdt=250*(1-open_p*0.55); skew=open_p*90
        poly(d,[(hinge,470),(hinge-wdt,470+skew),(hinge-wdt,1360-skew*0.4),(hinge,1360)],
             fill=(66,112,142),outline=INK,width=8)
        # crack lines on middle rack
        cx,cy=ox+drift*0.6+545,760
        pts=[(cx,cy-190),(cx-40,cy-80),(cx+26,cy+10),(cx-30,cy+120),(cx+14,cy+210)]
        line(d,pts[:2+int(alert*3)],7,(255,120,90))
    # floating envelopes
    rng=random.Random(7)
    for i in range(9):
        x0=rng.uniform(60,W-60); y0=rng.uniform(180,1150); sp=rng.uniform(28,60)
        y=(y0-t*sp)%1250+90
        shake=alert*math.sin(t*30+i)*5
        envelope(d,ox+drift*0.85+x0+shake+math.sin(t+i)*16,y,rng.uniform(26,44),
                 mix((245,238,214),(255,196,170),alert),math.sin(t*1.3+i*2)*0.22)
    floor(d,ox+drift*0.6,mix((18,40,62),(44,24,44),alert),(30,62,88))
    hanging_cables(d,ox+drift*1.15,t,(16,34,54))
    particles(d,ox+drift*0.5,t,26,11,mix((120,190,220),(255,150,120),alert))
    if alert>0:
        pulse=0.65+0.35*math.sin(t*7)
        # red wash sweep
        wash=Image.new("RGBA",(W,H),(0,0,0,0)); wd=ImageDraw.Draw(wash)
        wd.rectangle([0,0,W,H],fill=(230,50,45,int(46*alert*pulse)))
        img.paste(Image.alpha_composite(img.convert("RGBA"),wash).convert("RGB"),(0,0))
        d=ImageDraw.Draw(img,"RGBA")
        # warning triangle
        cx,cy=ox+drift*0.85+880,300+math.sin(t*3)*10; s=92*(1+0.06*math.sin(t*7))
        poly(d,[(cx,cy-s),(cx-s*0.95,cy+s*0.75),(cx+s*0.95,cy+s*0.75)],fill=(250,196,64),outline=INK,width=9)
        d.rectangle([cx-11,cy-s*0.32,cx+11,cy+s*0.28],fill=INK)
        ell(d,cx,cy+s*0.48,12,12,fill=INK)

def scene_logs(img,t,ox,drift):
    img.paste(gradient((96,64,44),(58,40,34)),(int(ox),0))
    d=ImageDraw.Draw(img,"RGBA")
    delete=seg(t,3.12,4.1)
    # far shelves
    for i in range(4):
        x=ox+drift*0.3-80+i*330
        d.rectangle([x,260,x+280,1400],fill=(74,50,38))
    # mid shelving units with binders
    rng=random.Random(21)
    binder_cols=[(178,92,70),(96,140,120),(210,170,96),(120,110,170),(190,120,140),(90,150,180)]
    for si,sx in enumerate([-30,370,770]):
        x=ox+drift*0.6+sx
        rr(d,[x,360,x+340,1400],12,fill=(112,76,50),outline=INK,width=8)
        for shelf in range(4):
            sy=430+shelf*245
            d.rectangle([x+14,sy+168,x+326,sy+192],fill=(84,56,38),outline=INK,width=5)
            bx=x+30
            while bx<x+290:
                bw=rng.uniform(34,54); bh=rng.uniform(120,160)
                gone = rng.random() < delete*0.75
                if not gone:
                    c=binder_cols[rng.randrange(len(binder_cols))]
                    rr(d,[bx,sy+168-bh,bx+bw,sy+168],6,fill=c,outline=INK,width=5)
                    d.rectangle([bx+7,sy+168-bh+18,bx+bw-7,sy+168-bh+52],fill=(240,232,205))
                bx+=bw+9
    # stacked papers mid-left/right
    for px,py in [(120,1300),(880,1310)]:
        for i in range(6):
            off=math.sin(t*2+i)*3*(1+delete*3)
            rr(d,[ox+drift*0.8+px-95+off,py-i*17,ox+drift*0.8+px+95+off,py+16-i*17],5,
               fill=(246,240,220),outline=INK,width=4)
    # fluttering log papers; dissolve to particles on deleted
    rng=random.Random(33)
    for i in range(10):
        x0=rng.uniform(90,W-90); y0=rng.uniform(300,1150)
        fx=ox+drift*0.9+x0+math.sin(t*1.6+i*2.2)*38 + delete*(260+i*36)
        fy=y0+math.cos(t*2.1+i)*30 - delete*(190+i*22)
        if delete<0.92:
            file_icon(d,fx,fy,rng.uniform(38,56),(250,244,224))
    if delete>0:
        rng=random.Random(44)
        for i in range(90):
            p=clamp(delete*1.25-rng.random()*0.35)
            x0=rng.uniform(60,W-60); y0=rng.uniform(280,1250)
            x=ox+drift*0.9+x0+p*rng.uniform(240,620)
            y=y0-p*rng.uniform(160,520)+math.sin(t*6+i)*14
            r=rng.uniform(3,10)*(1-p*0.5)
            if 0<x<W and 0<y<H:
                poly(d,[(x-r,y),(x+r,y-r*0.6),(x+r*0.6,y+r),(x-r*0.7,y+r*0.7)],
                     fill=(250,244,224) if i%3 else (232,190,130))
    # shredder
    x=ox+drift*1.0+800
    rr(d,[x,1240,x+210,1430],16,fill=(70,86,96),outline=INK,width=8)
    d.rectangle([x+26,1278,x+184,1296],fill=(30,38,44))
    for i in range(7):
        sx=x+38+i*22; ln=54+((i*37+int(t*90))%46) if delete>0.1 else 30
        d.line([(sx,1430),(sx+math.sin(t*8+i)*6,1430+ln)],fill=(246,240,220),width=9)
    floor(d,ox+drift*0.6,(66,46,36),(92,64,46))
    hanging_cables(d,ox+drift*1.15,t,(52,36,28))
    particles(d,ox+drift*0.5,t,20,13,(232,196,150))

def core_chamber(img,t,ox,drift,patched):
    img.paste(gradient((34,36,78) if not patched else (26,62,74),
                       (18,20,48) if not patched else (16,44,56)),(int(ox),0))
    d=ImageDraw.Draw(img,"RGBA")
    # far arches
    for i in range(3):
        x=ox+drift*0.3+40+i*400
        d.rounded_rectangle([x,240,x+300,1400],radius=150,fill=(28,30,64) if not patched else (22,52,64))
    # big door center-right
    dx=ox+drift*0.6+470
    rr(d,[dx,330,dx+520,1400],26,fill=(52,56,110) if not patched else (40,92,104),outline=INK,width=10)
    rr(d,[dx+36,380,dx+484,1360],20,outline=mix((96,104,170),(90,160,160),patched),width=7)
    for i in range(5):
        ell(d,dx+70+i*96,430,13,13,fill=(150,160,220) if not patched else (140,220,200))
    # crack of light
    crack_w = 6+seg(t,6.16,7.0)*30 if not patched else 26
    cx=dx+270
    pts=[(cx,430),(cx-56,640),(cx+44,830),(cx-40,1040),(cx+26,1280)]
    if not patched:
        glow(img,cx,850,330,(255,190,80),int(70+seg(t,6.16,7.0)*80))
        d=ImageDraw.Draw(img,"RGBA")
        line(d,pts,crack_w+16,(255,214,120))
        line(d,pts,max(4,crack_w*0.45),(255,250,220))
        # light rays
        for i,ang in enumerate([-0.7,-0.3,0.15,0.55]):
            ex=cx+math.sin(ang)*620; ey=850-math.cos(ang)*560
            d.line([(cx,850),(ex,ey)],fill=(255,214,120,70),width=16)
    # pedestal + golden key
    px=ox+drift*0.8+735
    poly(d,[(px-130,1400),(px-88,1130),(px+88,1130),(px+130,1400)],fill=(70,66,120) if not patched else (52,104,112),outline=INK,width=8)
    rr(d,[px-118,1096,px+118,1146],12,fill=(92,88,150) if not patched else (72,132,138),outline=INK,width=7)
    bob=math.sin(t*2.2)*12
    glow(img,px,950+bob,190,(255,205,90),90)
    d=ImageDraw.Draw(img,"RGBA")
    ell(d,px-58,950+bob,58,58,outline=(250,196,64),width=26)
    line(d,[(px-8,950+bob),(px+150,950+bob)],26,(250,196,64))
    line(d,[(px+104,950+bob),(px+104,1016+bob)],24,(250,196,64))
    line(d,[(px+150,950+bob),(px+150,1032+bob)],24,(250,196,64))
    # floating cubes / abstract bars
    rng=random.Random(55)
    for i in range(12):
        x=ox+drift*0.85+rng.uniform(40,W-40); y=rng.uniform(200,1100)+math.sin(t*1.5+i*2)*22
        s=rng.uniform(16,34)
        poly(d,[(x,y-s),(x+s,y),(x,y+s),(x-s,y)],fill=(110,130,220,150) if not patched else (110,210,190,150),outline=INK,width=4)
    floor(d,ox+drift*0.6,(24,26,58) if not patched else (20,50,60),(46,50,104) if not patched else (36,88,96))
    hanging_cables(d,ox+drift*1.15,t,(20,22,50))
    particles(d,ox+drift*0.5,t,30,17,(170,190,255) if not patched else (160,240,220))
    return dx, cx

def scene_core(img,t,ox,drift):
    core_chamber(img,t,ox,drift,0.0)

def scene_patch(img,t,ox,drift):
    dx,cx=core_chamber(img,t,ox,drift,1.0)
    d=ImageDraw.Draw(img,"RGBA")
    # patch plate slams over crack at 7.35
    p=seg(t,7.18,7.42)
    scale=lerp(1.7,1.0,ease(p)); yoff=lerp(-260,0,ease(p))
    pw,ph=300*scale,760*scale; px,py=cx,860+yoff
    if p>0:
        rr(d,[px-pw/2,py-ph/2,px+pw/2,py+ph/2],30,fill=(96,168,150),outline=INK,width=10)
        rr(d,[px-pw/2+26,py-ph/2+26,px+pw/2-26,py+ph/2-26],22,outline=(52,110,96),width=7)
        for rx,ry in [(-0.38,-0.42),(0.38,-0.42),(-0.38,0.42),(0.38,0.42),(-0.38,0),(0.38,0)]:
            ell(d,px+rx*pw,py+ry*ph,15,15,fill=(210,226,214),outline=INK,width=5)
        # shield emblem
        s=88*scale
        poly(d,[(px,py-s),(px+s*0.85,py-s*0.62),(px+s*0.85,py+s*0.25),(px,py+s),(px-s*0.85,py+s*0.25),(px-s*0.85,py-s*0.62)],
             fill=(240,248,240),outline=INK,width=8)
        line(d,[(px-s*0.42,py),(px-s*0.1,py+s*0.36),(px+s*0.48,py-s*0.34)],20,(52,150,110))
        # impact rings just after slam
        ip=clamp((t-7.42)/0.55)
        if 0<ip<1:
            for i in range(3):
                r=120+ip*330+i*70
                d.ellipse([px-r,py-r*0.72,px+r,py+r*0.72],outline=(255,240,200,int(200*(1-ip))),width=9)
    # scan sweep + planted files revealed
    scan=seg(t,8.16,9.55)
    planted=[(150,1180),(930,560),(120,430),(960,1260)]
    for i,(fx,fy) in enumerate(planted):
        x=ox+drift*0.95+fx; revealed = scan > (fx/W)*0.92
        dim = 0.35 if not revealed else 1.0
        c=mix((70,90,90),(255,214,150),dim)
        file_icon(d,x,fy+math.sin(t*2+i)*6,44,c,flag=revealed and t>8.3)
        if revealed:
            pulse=1+0.12*math.sin(t*6+i)
            d.ellipse([x-72*pulse,fy-92*pulse,x+72*pulse,fy+92*pulse],outline=(255,90,70),width=7)
    if 0<scan<1:
        sx=ox+drift*0.95+lerp(30,W-30,scan)
        beam=Image.new("RGBA",(W,H),(0,0,0,0)); bd=ImageDraw.Draw(beam)
        bd.rectangle([sx-46,120,sx+46,1460],fill=(120,255,220,64))
        bd.rectangle([sx-5,120,sx+5,1460],fill=(190,255,240,220))
        img.paste(Image.alpha_composite(img.convert("RGBA"),beam).convert("RGB"),(0,0))
        d=ImageDraw.Draw(img,"RGBA")
        # magnifier
        mx,my=sx,520+math.sin(t*2.4)*190
        ell(d,mx,my,104,104,fill=(200,245,255,70),outline=INK,width=13)
        line(d,[(mx+74,my+74),(mx+168,my+168)],30,INK)
        line(d,[(mx+74,my+74),(mx+168,my+168)],18,(150,96,60))
        d.arc([mx-76,my-76,mx+30,my+30],start=110,end=210,fill=(255,255,255),width=12)

SCENES=[scene_server,scene_logs,scene_core,scene_patch]
# transitions (start,end,from,to)
TRANS=[(2.35,3.0,0,1),(4.15,4.85,1,2),(7.05,7.55,2,3)]

def draw_background(img,t):
    drift=math.sin(t*0.55)*26 - 10
    for a,b,i,j in TRANS:
        if a<=t<=b:
            p=ease((t-a)/(b-a))
            SCENES[i](img,t,-p*W,drift)
            ov=Image.new("RGB",(W,H),(0,0,0))
            SCENES[j](ov,t,(1-p)*W,drift)
            boundary=int(W*(1-p))
            if boundary<W:
                img.paste(ov.crop((boundary,0,W,H)),(boundary,0))
            d=ImageDraw.Draw(img,"RGBA")
            d.rectangle([boundary-16,0,boundary+16,H],fill=(30,24,26))
            d.rectangle([boundary-16,0,boundary-8,H],fill=(255,240,210,90))
            return
    idx=0
    for a,b,i,j in TRANS:
        if t>b: idx=j
    SCENES[idx](img,t,0,drift)

# ---------- presenter ----------
def presenter(img,t,frame):
    d=ImageDraw.Draw(img,"RGBA")
    cx=360+math.sin(t*0.8)*8
    feet=1512
    serious=seg(t,7.2,7.5); point=seg(t,4.15,4.5)*(1-seg(t,7.05,7.35))
    wave=(1-seg(t,2.2,2.55))
    crouch=serious*16
    breathe=math.sin(t*2.0)*5
    hip_y=feet-252+crouch*0.4
    shoulder_y=hip_y-268+crouch+breathe
    head_cy=shoulder_y-168+crouch*0.6+breathe*0.7
    head_r=148
    tilt=math.sin(t*1.7)*4 + point*7 - serious*3
    # contact shadow
    ell(d,cx,feet+16,190,34,fill=(20,16,20,120))
    ell(d,cx-72,feet+8,86,20,fill=(15,12,16,150))
    ell(d,cx+78,feet+8,86,20,fill=(15,12,16,150))
    # legs (feet planted; stance widens when serious)
    spread=lerp(72,104,serious)
    for sgn in (-1,1):
        fx=cx+sgn*spread
        line(d,[(cx+sgn*52,hip_y),(fx,feet-26)],54,(30,42,84))
        # shoe flat sole
        rr(d,[fx-62,feet-34,fx+66,feet+2],16,fill=(238,238,240),outline=INK,width=7)
        d.rectangle([fx-62,feet-12,fx+66,feet+2],fill=(52,52,60))
    # arms behind torso for left, right arm gesture
    # left arm
    lh=(cx-196,shoulder_y+236+math.sin(t*2.0)*8)
    line(d,[(cx-118,shoulder_y+34),(cx-178,shoulder_y+150),lh],52,(14,128,140))
    ell(d,lh[0],lh[1],34,34,fill=(250,220,192),outline=INK,width=7)
    # torso hoodie
    torso=[(cx-138,shoulder_y),(cx+138,shoulder_y),(cx+122,hip_y+26),(cx-122,hip_y+26)]
    poly(d,torso,fill=(18,150,162),outline=INK,width=9)
    d.line([(cx,shoulder_y+6),(cx,hip_y+20)],fill=(250,205,64),width=13)
    rr(d,[cx-74,hip_y-74,cx+74,hip_y+8],12,outline=INK,width=7)
    # right arm: wave / point / serious
    if wave>0.5:
        ang=-2.25+math.sin(t*9)*0.38
        elbow=(cx+214,shoulder_y-30); hand=(elbow[0]+62+math.sin(t*9)*34,elbow[1]-196)
    elif point>0.5:
        elbow=(cx+208,shoulder_y+96); hand=(cx+392,shoulder_y+58+math.sin(t*3)*8)
    elif serious>0.5:
        elbow=(cx+196,shoulder_y+158); hand=(cx+238,shoulder_y+262)
    else:
        elbow=(cx+190,shoulder_y+150); hand=(cx+252,shoulder_y+238+math.sin(t*2.4)*10)
    line(d,[(cx+118,shoulder_y+34),elbow,hand],52,(14,128,140))
    ell(d,hand[0],hand[1],34,34,fill=(250,220,192),outline=INK,width=7)
    if point>0.5:  # pointing finger
        line(d,[hand,(hand[0]+52,hand[1]-8)],20,(250,220,192))
    # head: hood + face
    hx=cx+tilt
    ell(d,hx,head_cy,head_r,head_r+10,fill=(24,48,110),outline=INK,width=10)
    # hood point
    poly(d,[(hx-40,head_cy-head_r+18),(hx+66,head_cy-head_r-34),(hx+96,head_cy-head_r+52)],
         fill=(24,48,110),outline=INK,width=8)
    ell(d,hx,head_cy+14,head_r-34,head_r-26,fill=(250,220,192),outline=INK,width=7)
    # eyes + blink
    blink=1 if (t%3.1)<0.11 else 0
    eye_y=head_cy-6; look=point*16
    for sgn in (-1,1):
        ex=hx+sgn*52+look
        if blink: d.line([(ex-20,eye_y),(ex+20,eye_y)],fill=INK,width=9)
        else: ell(d,ex,eye_y,15,20+serious*3,fill=INK)
        # brows
        by=eye_y-46
        if serious>0.5:
            d.line([(ex-30,by-8),(ex+30,by+14)],fill=INK,width=11) if sgn<0 else \
            d.line([(ex-30,by+14),(ex+30,by-8)],fill=INK,width=11)
        else:
            d.line([(ex-30,by+math.sin(t*2+sgn)*3),(ex+30,by+math.sin(t*2+sgn)*3)],fill=INK,width=10)
    # mouth from envelope
    m=mouth[min(frame,len(mouth)-1)] if mouth else 0
    my=head_cy+72
    if m<0.06:
        d.arc([hx-34,my-16,hx+34,my+26],start=15,end=165,fill=INK,width=9)
    else:
        ell(d,hx+look*0.4,my,30+m*16,9+m*30,fill=(122,52,48),outline=INK,width=6)
    # cheeks
    ell(d,hx-84,my-8,24,14,fill=(248,178,150,140))
    ell(d,hx+84,my-8,24,14,fill=(248,178,150,140))

# ---------- captions ----------
_font_cache={}
def font(size):
    if size not in _font_cache: _font_cache[size]=ImageFont.truetype(FONT,size)
    return _font_cache[size]

def captions(img,t):
    # active group: last group whose first word started; hide after last word +0.9
    gi=None
    for k,(a,b) in enumerate(GROUPS):
        if t>=words[a][0]-0.05: gi=k
    if gi is None or t>words[-1][1]+0.95: return
    a,b=GROUPS[gi]
    toks=[words[i][2] for i in range(a,b+1)]
    size=86
    while size>40:
        f=font(size); d0=ImageDraw.Draw(img)
        widths=[d0.textlength(w,font=f) for w in toks]
        if sum(widths)+34*(len(toks)-1)<W-150: break
        size-=6
    f=font(size); total=sum(widths)+34*(len(toks)-1)
    x=(W-total)/2; y=1586
    d=ImageDraw.Draw(img,"RGBA")
    rr(d,[x-42,y-24,x+total+42,y+size+38],26,fill=(24,20,18,205))
    for i,w in enumerate(toks):
        ws,we,_=words[a+i]
        active=ws-0.03<=t<we+0.06
        col=(255,205,64) if active else (255,255,255)
        d.text((x,y),w,font=f,fill=col,stroke_width=3,stroke_fill=(24,20,18))
        x+=widths[i]+34

def render_frame(frame):
    t=frame/FPS
    img=Image.new("RGB",(W,H),(20,20,30))
    draw_background(img,t)
    presenter(img,t,frame)
    # vignette
    vig=Image.new("L",(W//4,H//4),0); vd=ImageDraw.Draw(vig)
    vd.ellipse([-W//8,-H//10,W//4+W//8,H//4+H//10],fill=255)
    vig=vig.filter(ImageFilter.GaussianBlur(60)).resize((W,H))
    dark=Image.new("RGB",(W,H),(10,8,14))
    img=Image.composite(img,dark,vig.point(lambda v:120+int(v*0.53)))
    captions(img,t)
    return img

def job(args):
    frame,outdir=args
    render_frame(frame).save(os.path.join(outdir,f"f_{frame:04d}.jpg"),quality=92)
    return frame

if __name__=="__main__":
    outdir=sys.argv[1] if len(sys.argv)>1 else os.path.join(BASE,"flow-frames")
    os.makedirs(outdir,exist_ok=True)
    n=int(round(DUR*FPS))
    a=int(sys.argv[2]) if len(sys.argv)>2 else 0
    b=int(sys.argv[3]) if len(sys.argv)>3 else n
    with Pool(4) as pool:
        for _ in pool.imap_unordered(job,[(f,outdir) for f in range(a,b)],chunksize=4):
            pass
    print(f"rendered {b-a} frames -> {outdir}")
