#!/usr/bin/env python3
"""SnackDakwah: Tabayyun di Dunia Maya. OLD stickman presenter + flowing
contextual places, white plain captions, mouth envelope sync.
Usage: render_dakwah.py [outdir] [start end]"""
import math, os, random, sys
from multiprocessing import Pool
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, FPS = 1080, 1920, 30
BASE = os.path.dirname(os.path.abspath(__file__))
INK = (35, 32, 38)
FONT = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"

words, mouth, DUR, LINES = [], [], 55.0, []
for line in open(os.path.join(BASE, "audio/timings.txt")):
    p = line.split()
    if p[0] == "DUR": DUR = float(p[1])
    elif p[0] == "WORD": words.append((float(p[1]), float(p[2]), int(p[3]), p[4]))
    elif p[0] == "LINE": LINES.append((float(p[2]), float(p[3])))
    elif p[0] == "MOUTH": mouth = [float(x) for x in p[1:]]
GROUPS = []
i = 0
while i < len(words):
    n = 3
    while n > 1 and (i + n > len(words) or words[i + n - 1][2] != words[i][2]):
        n -= 1
    GROUPS.append((i, i + n - 1)); i += n

def clamp(x, a=0.0, b=1.0): return max(a, min(b, x))
def lerp(a, b, p): return a + (b - a) * p
def ease(p): p = clamp(p); return p * p * (3 - 2 * p)
def seg(t, a, b): return ease((t - a) / (b - a))
def mix(c1, c2, p): return tuple(int(lerp(c1[i], c2[i], p)) for i in range(3))

_grad_cache = {}
def gradient(top, bottom):
    k = (top, bottom)
    if k not in _grad_cache:
        a = np.zeros((H, 1, 3), dtype=np.float32)
        for i in range(3): a[:, 0, i] = np.linspace(top[i], bottom[i], H)
        _grad_cache[k] = Image.fromarray(np.repeat(a, W, axis=1).astype(np.uint8))
    return _grad_cache[k].copy()

def rr(d, box, r, **kw): d.rounded_rectangle(box, radius=r, **kw)
def line(d, pts, w, fill):
    d.line(pts, fill=fill, width=int(w), joint="curve")
    for x, y in (pts[0], pts[-1]):
        d.ellipse([x - w/2, y - w/2, x + w/2, y + w/2], fill=fill)
def poly(d, pts, **kw): d.polygon(pts, **kw)
def ell(d, cx, cy, rx, ry, **kw): d.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], **kw)

_font_cache = {}
def font(size):
    if size not in _font_cache: _font_cache[size] = ImageFont.truetype(FONT, size)
    return _font_cache[size]
def text(d, x, y, s, size, fill=(255,255,255), anchor="mm"):
    d.text((x, y), s, font=font(size), fill=fill, anchor=anchor,
           stroke_width=max(2, size//16), stroke_fill=INK)

def glow(img, cx, cy, r, color, alpha):
    s = 4; ov = Image.new("RGBA", (W//s, H//s), (0, 0, 0, 0)); d = ImageDraw.Draw(ov)
    d.ellipse([(cx-r)/s, (cy-r)/s, (cx+r)/s, (cy+r)/s], fill=color+(alpha,))
    ov = ov.filter(ImageFilter.GaussianBlur(18)).resize((W, H))
    img.paste(Image.alpha_composite(img.convert("RGBA"), ov).convert("RGB"), (0, 0))

def floor(d, ox, base, line_c, horizon=1400):
    d.rectangle([ox-200, horizon, ox+W+200, H], fill=base)
    for i in range(9):
        y = horizon + (i*i)*7 + i*18
        if y > H: break
        d.line([(ox-200, y), (ox+W+200, y)], fill=line_c, width=4)
    for i in range(-4, 9):
        x = ox + i*190
        d.line([(x, horizon), (x + (i-2)*70, H)], fill=line_c, width=4)
    d.line([(ox-200, horizon), (ox+W+200, horizon)], fill=INK, width=7)

def particles(d, ox, t, n, seed, color, ymax=1350, rise=40):
    rng = random.Random(seed)
    for i in range(n):
        x0, y0 = rng.uniform(0, W), rng.uniform(120, ymax)
        sp = rng.uniform(0.5, 1.4); ph = rng.uniform(0, 6.28)
        y = (y0 - t*rise*sp) % ymax + 60
        x = ox + x0 + math.sin(t*sp + ph)*26
        r = rng.uniform(3, 8)
        ell(d, x, y, r, r, fill=color)

def phone(d, x, y, w, h, screen=(240, 246, 240), body=(38, 42, 52)):
    rr(d, [x, y, x+w, y+h], min(44, int(w*0.22)), fill=body, outline=INK, width=9)
    rr(d, [x+16, y+16, x+w-16, y+h-16], 32, fill=screen)
    rr(d, [x+w/2-52, y+26, x+w/2+52, y+52], 13, fill=body)
    return (x+16, y+16, x+w-16, y+h-16)

def padlock(d, cx, cy, s, body=(250, 196, 64)):
    d.arc([cx-s*0.55, cy-s*1.25, cx+s*0.55, cy-s*0.1], start=180, end=360, fill=INK, width=int(s*0.34))
    rr(d, [cx-s, cy-s*0.45, cx+s, cy+s*0.95], int(s*0.28), fill=body, outline=INK, width=8)
    ell(d, cx, cy+s*0.12, s*0.2, s*0.2, fill=INK)
    d.rectangle([cx-s*0.09, cy+s*0.12, cx+s*0.09, cy+s*0.55], fill=INK)

def gear(d, cx, cy, r, teeth, ang, fill, hole):
    pts = []
    for i in range(teeth*4):
        a = ang + i * math.pi/(teeth*2)
        rad = r if i % 4 in (1, 2) else r*0.8
        pts.append((cx + math.cos(a)*rad, cy + math.sin(a)*rad))
    poly(d, pts, fill=fill, outline=INK, width=7)
    ell(d, cx, cy, r*0.42, r*0.42, fill=hole, outline=INK, width=6)
    ell(d, cx, cy, r*0.16, r*0.16, fill=fill, outline=INK, width=5)

def shield(d, cx, cy, s, fill, check=True):
    poly(d, [(cx, cy-s), (cx+s*0.85, cy-s*0.62), (cx+s*0.85, cy+s*0.25),
             (cx, cy+s), (cx-s*0.85, cy+s*0.25), (cx-s*0.85, cy-s*0.62)],
         fill=fill, outline=INK, width=9)
    if check:
        line(d, [(cx-s*0.42, cy), (cx-s*0.1, cy+s*0.36), (cx+s*0.48, cy-s*0.34)], int(s*0.22), (52, 150, 110))

def warn_tri(d, cx, cy, s):
    poly(d, [(cx, cy-s), (cx-s*0.95, cy+s*0.75), (cx+s*0.95, cy+s*0.75)],
         fill=(250, 196, 64), outline=INK, width=9)
    d.rectangle([cx-11, cy-s*0.32, cx+11, cy+s*0.28], fill=INK)
    ell(d, cx, cy+s*0.48, 12, 12, fill=INK)

def plate(d, cx, cy, s, size=54, fill=(240, 244, 250), fg=(38, 48, 84)):
    f = font(size); w = d.textlength(s, font=f) + 64
    rr(d, [cx-w/2, cy-46, cx+w/2, cy+46], 22, fill=fill, outline=INK, width=7)
    text(d, cx, cy+2, s, size, fill=fg)

# ---------- scenes (t = global, lt = local scene time) ----------
def mosque(d, ox, base_y, scale, color):
    # generic mosque silhouette: dome, minarets, crescent finial (no text)
    cx = ox + 790
    w = 460*scale
    d.rectangle([cx-w/2, base_y-300*scale, cx+w/2, base_y], fill=color)
    d.pieslice([cx-170*scale, base_y-560*scale, cx+170*scale, base_y-220*scale], start=180, end=360, fill=color)
    d.rectangle([cx-8*scale, base_y-640*scale, cx+8*scale, base_y-540*scale], fill=color)
    ell(d, cx, base_y-665*scale, 26*scale, 26*scale, fill=color)
    ell(d, cx+13*scale, base_y-672*scale, 21*scale, 21*scale, fill=(0,0,0,0))
    for sgn in (-1, 1):
        mx = cx + sgn*(w/2+70*scale)
        d.rectangle([mx-26*scale, base_y-520*scale, mx+26*scale, base_y], fill=color)
        poly(d, [(mx-40*scale, base_y-520*scale), (mx, base_y-640*scale), (mx+40*scale, base_y-520*scale)], fill=color)
        d.rectangle([mx-38*scale, base_y-430*scale, mx+38*scale, base_y-398*scale], fill=color)
    for i in range(3):  # arched windows lit
        wx = cx + (i-1)*130*scale
        d.pieslice([wx-34*scale, base_y-240*scale, wx+34*scale, base_y-140*scale], start=180, end=360, fill=(255,232,170))
        d.rectangle([wx-34*scale, base_y-190*scale, wx+34*scale, base_y-60*scale], fill=(255,232,170))

def s0_click(img, t, lt, ox, drift):
    img.paste(gradient((44,52,96),(28,34,68)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    mosque(d, ox+drift*0.3, 1400, 1.15, (34,42,78))
    px, py, pw, ph = ox+drift*0.6+600, 380, 390, 900
    sx0,sy0,sx1,sy1 = phone(d, px, py, pw, ph, screen=(240,244,250))
    for i in range(4):
        y = sy0+110+i*150
        rr(d,[sx0+34,y,sx1-90,y+104],26,fill=(255,255,255),outline=INK,width=5)
        for j in range(2):
            d.line([(sx0+62,y+34+j*36),(sx0+62+150-j*46,y+34+j*36)],fill=(170,180,198),width=9)
    # share button pulsing + finger tap ripple
    bx, by = px+pw-96, py+ph-150
    pulse = 1+0.12*math.sin(t*6)
    ell(d,bx,by,62*pulse,62*pulse,fill=(240,96,90),outline=INK,width=7)
    text(d,bx,by-4,"Bagikan",30)
    for k in range(3):
        r = ((t*90+k*46)%140)+30
        d.ellipse([bx-r,by-r,bx+r,by+r],outline=(255,150,140,160),width=6)
    # message bubbles flying out multiplying
    for i in range(9):
        p = ((t*0.34+i/9)%1.0)
        x = lerp(bx, ox+1080, ease(p)) + math.sin(p*7+i)*50
        y = lerp(by, 240+i*90, ease(p))
        s = 26+30*p
        rr(d,[x-s,y-s*0.7,x+s,y+s*0.7],18,fill=(255,214,170),outline=INK,width=5)
        ell(d,x,y,7,7,fill=INK)
    plate(d, ox+drift*0.6+790, 250, "Satu klik...", 56, fill=(255,240,210), fg=(130,70,30))
    floor(d, ox+drift*0.6, (30,38,74),(50,60,106))
    particles(d, ox+drift*0.5, t, 20, 41, (180,200,255))

def s1_storm(img, t, lt, ox, drift):
    img.paste(gradient((70,44,74),(44,28,54)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(5):
        x = ox+drift*0.3-40+i*260
        ell(d,x+110,300+(i%2)*150,150,66,fill=(58,38,64))
    rng = random.Random(7)
    for i in range(16):  # share arrows / bubbles storm
        x = ox+drift*0.7+rng.uniform(420,1060)+math.sin(t*2.4+i)*36
        y = 160+((t*rng.uniform(240,420)+rng.uniform(0,1200))%1180)
        s = rng.uniform(30,58)
        rr(d,[x-s,y-s*0.72,x+s,y+s*0.72],18,fill=(255,206,170),outline=INK,width=5)
        text(d,x,y-2,"!",int(s*0.9),fill=(190,60,50))
    warn_tri(d, ox+drift*0.6+790, 560, 110)
    plate(d, ox+drift*0.6+790, 760, "Berita bohong", 60, fill=(255,230,220), fg=(150,50,44))
    plate(d, ox+drift*0.6+790, 880, "menyebar cepat", 54)
    floor(d, ox+drift*0.6, (48,32,58),(76,52,84))
    particles(d, ox+drift*0.5, t, 22, 43, (255,190,170), rise=60)

def s2_tabayyun(img, t, lt, ox, drift):
    img.paste(gradient((250,206,150),(238,164,124)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    sx, sy = ox+drift*0.35+820, lerp(700,400,seg(lt,0.2,3.2))
    glow(img, sx, sy, 340, (255,236,180), 100)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d,sx,sy,112,112,fill=(255,242,196),outline=INK,width=7)
    mosque(d, ox+drift*0.45, 1400, 1.0, (170,104,92))
    # open book
    bx, by = ox+drift*0.7+790, 980
    poly(d,[(bx,by),(bx-230,by-70),(bx-230,by+150),(bx,by+220)],fill=(255,250,238),outline=INK,width=8)
    poly(d,[(bx,by),(bx+230,by-70),(bx+230,by+150),(bx,by+220)],fill=(250,242,224),outline=INK,width=8)
    for i in range(4):
        d.line([(bx-196,by-18+i*44),(bx-36,by+22+i*44)],fill=(190,170,140),width=7)
        d.line([(bx+36,by+22+i*44),(bx+196,by-18+i*44)],fill=(190,170,140),width=7)
    plate(d, bx, by+330, "QS. Al-Hujurat: 6", 58, fill=(255,246,220), fg=(110,76,28))
    plate(d, ox+drift*0.6+790, 250, "Tabayyun", 72, fill=(240,250,244), fg=(36,110,84))
    floor(d, ox+drift*0.6, (220,150,116),(200,126,98))
    particles(d, ox+drift*0.5, t, 20, 47, (255,244,214), rise=26)

def s3_amanah(img, t, lt, ox, drift):
    img.paste(gradient((52,120,110),(34,88,84)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    # house
    hx, hy = ox+drift*0.55+560, 760
    d.rectangle([hx,hy,hx+460,1400],fill=(244,236,220),outline=INK,width=8)
    poly(d,[(hx-40,hy),(hx+230,hy-220),(hx+500,hy)],fill=(150,84,74),outline=INK,width=8)
    rr(d,[hx+170,hy+280,hx+290,1400],14,fill=(140,96,70),outline=INK,width=7)
    for wx in (hx+60,hx+330):
        rr(d,[wx,hy+110,wx+80,hy+230],10,fill=(255,234,180),outline=INK,width=6)
    shield(d, hx+230, hy+170, 120, (240,252,246))
    padlock(d, hx+400, hy-90, 56)
    plate(d, ox+drift*0.6+790, 300, "Amanah keluarga", 58)
    floor(d, ox+drift*0.6, (38,96,90),(60,134,124))
    particles(d, ox+drift*0.5, t, 20, 53, (200,250,232), rise=24)

def s4_otp(img, t, lt, ox, drift):
    img.paste(gradient((58,44,86),(38,28,62)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    px, py, pw, ph = ox+drift*0.6+600, 420, 380, 880
    sx0,sy0,sx1,sy1 = phone(d, px, py, pw, ph, screen=(242,244,250))
    plate(d, px+pw/2, py+210, "Kode OTP", 58, fill=(255,240,210), fg=(130,80,20))
    for i in range(6):
        x = sx0+52+i*48
        rr(d,[x,sy0+300,x+40,sy0+380],10,fill=(255,255,255),outline=INK,width=5)
        text(d,x+20,sy0+342,"*",52,fill=INK)
    # scammer shadow reaching, blocked by shield barrier
    ax, ay = px+pw+150, py+300
    rr(d,[ax-84,ay-84,ax+84,ay+84],36,fill=(22,18,32),outline=(255,110,130),width=7)
    ell(d,ax-30,ay-16,13,18,fill=(255,110,130)); ell(d,ax+30,ay-16,13,18,fill=(255,110,130))
    d.arc([ax-36,ay+8,ax+36,ay+54],start=15,end=165,fill=(255,110,130),width=8)
    reach = 0.5+0.5*math.sin(t*3)
    line(d,[(ax-70,ay+70),(px+pw+30+reach*40,py+520)],30,(22,18,32))
    shield(d, px+pw+66, py+560, 104, (240,252,246))
    # big red X over "berikan"
    plate(d, px+pw/2, py+760, "Jangan berikan!", 54, fill=(255,226,220), fg=(160,44,40))
    floor(d, ox+drift*0.6, (42,32,68),(66,52,98))
    particles(d, ox+drift*0.5, t, 20, 59, (210,190,255))

def s5_family(img, t, lt, ox, drift):
    img.paste(gradient((110,176,170),(70,134,130)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    sx, sy = ox+drift*0.35+850, 360
    glow(img, sx, sy, 300, (255,242,196), 90)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d,sx,sy,100,100,fill=(255,242,196),outline=INK,width=7)
    for i in range(3):
        hx = ox+drift*0.5+470+i*215; hy = 1090
        d.rectangle([hx,hy,hx+185,1400],fill=(238,226,204),outline=INK,width=7)
        poly(d,[(hx-16,hy),(hx+92,hy-104),(hx+201,hy)],fill=(150,84,74),outline=INK,width=7)
        rr(d,[hx+58,hy+100,hx+126,hy+215],10,fill=(255,234,180),outline=INK,width=6)
    # big protective shield over family phones, fake link bouncing off
    cx, cy = ox+drift*0.7+800, 760
    shield(d, cx, cy, 210, (240,252,246,235))
    for i,(fx,c) in enumerate([(660,(120,190,230)),(860,(240,170,190))]):
        x = ox+drift*0.8+fx; y = 900+math.sin(t*2.2+i*1.8)*10
        phone(d,x,y,150,290,screen=(242,250,244))
        shield(d,x+75,y+140,54,(242,252,246))
    bounce = abs(math.sin(t*2.6))
    lx, ly = cx+300+bounce*90, cy-260-bounce*70
    rr(d,[lx-110,ly-46,lx+110,ly+46],22,fill=(255,226,220),outline=INK,width=6)
    text(d,lx,ly,"tautan palsu",36,fill=(160,44,40))
    line(d,[(lx-70,ly-30),(lx+70,ly+30)],10,(220,60,54))
    plate(d, ox+drift*0.6+790, 270, "Lindungi keluarga", 58)
    floor(d, ox+drift*0.6, (62,122,118),(88,156,150))
    particles(d, ox+drift*0.5, t, 20, 61, (216,252,240), rise=24)

def s6_ilmu(img, t, lt, ox, drift):
    img.paste(gradient((46,96,140),(30,66,104)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    mosque(d, ox+drift*0.3, 1400, 1.1, (36,74,112))
    # rising light orbs of knowledge
    rng = random.Random(13)
    for i in range(14):
        x = ox+drift*0.7+rng.uniform(460,1040)
        y = 1250-((t*rng.uniform(90,170)+rng.uniform(0,1100))%1050)
        r = rng.uniform(16,40)
        glow(img,x,y,r*2.6,(255,226,150),70)
        d = ImageDraw.Draw(img, "RGBA")
        ell(d,x,y,r,r,fill=(255,238,190),outline=INK,width=5)
    bx, by = ox+drift*0.7+790, 900
    poly(d,[(bx,by),(bx-220,by-64),(bx-220,by+140),(bx,by+204)],fill=(255,250,238),outline=INK,width=8)
    poly(d,[(bx,by),(bx+220,by-64),(bx+220,by+140),(bx,by+204)],fill=(250,242,224),outline=INK,width=8)
    for i in range(4):
        d.line([(bx-188,by-14+i*42),(bx-36,by+22+i*42)],fill=(170,190,215),width=7)
        d.line([(bx+36,by+22+i*42),(bx+188,by-14+i*42)],fill=(170,190,215),width=7)
    plate(d, ox+drift*0.6+790, 300, "Ilmu dan kebaikan", 58, fill=(255,246,220), fg=(110,76,28))
    floor(d, ox+drift*0.6, (34,74,112),(52,104,146))
    particles(d, ox+drift*0.5, t, 22, 67, (190,226,255), rise=34)

def s7_verdict(img, t, lt, ox, drift):
    img.paste(gradient((252,202,146),(242,156,122)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    sx, sy = ox+drift*0.35+800, lerp(720,400,seg(lt,0.1,3.0))
    glow(img, sx, sy, 350, (255,234,176), 105)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d,sx,sy,116,116,fill=(255,240,192),outline=INK,width=7)
    mosque(d, ox+drift*0.45, 1400, 1.05, (176,108,94))
    shield(d, ox+drift*0.75+790, 880, 130, (240,252,246))
    plate(d, ox+drift*0.6+790, 300, "Periksa dulu,", 64, fill=(240,250,244), fg=(36,110,84))
    plate(d, ox+drift*0.6+790, 432, "baru sebarkan", 64, fill=(255,246,220), fg=(110,76,28))
    floor(d, ox+drift*0.6, (222,152,118),(202,128,100))
    particles(d, ox+drift*0.5, t, 22, 71, (255,244,214), rise=26)

SCENES = [s0_click, s1_storm, s2_tabayyun, s3_amanah, s4_otp, s5_family, s6_ilmu, s7_verdict]
STARTS = [s for s, _ in LINES] or [i*7 for i in range(8)]

def scene_at(t):
    idx = 0
    for i, s in enumerate(STARTS):
        if t >= s - 0.55: idx = i
    return idx

def draw_background(img, t):
    drift = math.sin(t*0.55)*26 - 10
    for i in range(7):
        a, b = STARTS[i+1]-0.55, STARTS[i+1]+0.12
        if a <= t <= b:
            p = ease((t-a)/(b-a))
            SCENES[i](img, t, t-STARTS[i], -p*W, drift)
            ov = Image.new("RGB", (W, H), (0,0,0))
            SCENES[i+1](ov, t, t-STARTS[i+1], (1-p)*W, drift)
            boundary = int(W*(1-p))
            if boundary < W:
                img.paste(ov.crop((boundary,0,W,H)), (boundary,0))
            d = ImageDraw.Draw(img, "RGBA")
            d.rectangle([boundary-16,0,boundary+16,H], fill=(30,24,26))
            d.rectangle([boundary-16,0,boundary-8,H], fill=(255,240,210,90))
            return
    idx = scene_at(t)
    SCENES[idx](img, t, t-STARTS[idx], 0, drift)


# ---------- OLD stickman presenter (EP01-EP32) ----------

def presenter(img, t, frame, scene=0, lt=0.0):
    d = ImageDraw.Draw(img, "RGBA")
    cx = 330 + math.sin(t*0.8)*8
    feet = 1512
    wave = 1.0 if scene == 7 and lt > 0.4 else 0.0
    point = 1.0 if scene in (0, 4, 5) else 0.0
    serious = 1.0 if scene in (1, 4) else 0.0
    open_arms = 1.0 if scene in (2, 3, 6) else 0.0
    crouch = serious*14
    breathe = math.sin(t*2.0)*4
    hip_y = feet - 238 + crouch*0.4
    shoulder_y = hip_y - 252 + crouch + breathe
    head_r = 152
    head_cy = shoulder_y - 158 + crouch*0.6 + breathe*0.7
    tilt = math.sin(t*1.7)*4 + point*7 - serious*3
    # contact shadow
    ell(d, cx, feet+14, 176, 30, fill=(20, 16, 20, 110))
    # thin stick legs + ink feet
    spread = lerp(64, 96, serious)
    for sgn in (-1, 1):
        fx = cx + sgn*spread
        knee = (cx + sgn*(spread*0.62), (hip_y+feet)/2)
        line(d, [(cx+sgn*44, hip_y), knee, (fx, feet-8)], 27, INK)
        ell(d, fx+sgn*20, feet-4, 44, 19, fill=INK)
    # charcoal bean torso
    torso = [(cx-104, shoulder_y-30), (cx+104, shoulder_y-30), (cx+96, hip_y+34), (cx-96, hip_y+34)]
    # rounded bean via ellipse-ish polygon
    pts = []
    for k in range(25):
        a = k/24*math.pi*2
        rx = 104 - 8*max(0, math.sin(a))
        pts.append((cx+math.cos(a)*rx, (shoulder_y+hip_y)/2 + math.sin(a)*((hip_y-shoulder_y)/2+34)))
    poly(d, pts, fill=(43, 47, 58), outline=INK, width=8)
    # left arm (thin stick)
    if open_arms > 0.5:
        lh = (cx-268, shoulder_y+40+math.sin(t*2.6)*14)
        line(d, [(cx-88, shoulder_y+16), (cx-196, shoulder_y+92), lh], 27, INK)
    else:
        lh = (cx-208, shoulder_y+226+math.sin(t*2.0)*8)
        line(d, [(cx-88, shoulder_y+16), (cx-172, shoulder_y+132), lh], 27, INK)
    ell(d, lh[0], lh[1], 27, 27, fill=INK)
    # right arm by gesture
    if wave > 0.5:
        elbow = (cx+196, shoulder_y-36); hand = (elbow[0]+58+math.sin(t*9)*32, elbow[1]-188)
    elif point > 0.5:
        elbow = (cx+198, shoulder_y+82); hand = (cx+386, shoulder_y+44+math.sin(t*3)*8)
    elif serious > 0.5:
        elbow = (cx+186, shoulder_y+140); hand = (cx+228, shoulder_y+248)
    elif open_arms > 0.5:
        elbow = (cx+196, shoulder_y+92); hand = (cx+272, shoulder_y+36+math.sin(t*2.6+1)*14)
    else:
        elbow = (cx+182, shoulder_y+132); hand = (cx+240, shoulder_y+224+math.sin(t*2.4)*10)
    line(d, [(cx+88, shoulder_y+16), elbow, hand], 27, INK)
    ell(d, hand[0], hand[1], 27, 27, fill=INK)
    if point > 0.5:
        line(d, [hand, (hand[0]+50, hand[1]-8)], 18, INK)
    # big white round head
    hx = cx + tilt
    ell(d, hx, head_cy, head_r, head_r, fill=(246, 242, 234), outline=INK, width=9)
    # head shading crescent
    d.arc([hx-head_r+16, head_cy-head_r+10, hx+head_r-6, head_cy+head_r-4],
          start=300, end=80, fill=(220, 213, 202), width=22)
    # dark hood: band over top + point at back
    d.pieslice([hx-head_r-4, head_cy-head_r-8, hx+head_r+4, head_cy+head_r-46],
               start=180, end=360, fill=(35, 38, 46), outline=INK, width=8)
    poly(d, [(hx-118, head_cy-head_r+66), (hx-196, head_cy-head_r-6), (hx-66, head_cy-head_r+6)],
         fill=(35, 38, 46), outline=INK, width=8)
    # re-draw face area below hood band
    d.pieslice([hx-head_r+8, head_cy-head_r+52, hx+head_r-8, head_cy+head_r-2],
               start=0, end=180, fill=(246, 242, 234))
    d.arc([hx-head_r, head_cy-head_r, hx+head_r, head_cy+head_r], start=0, end=180, fill=INK, width=9)
    # big white eyes with pupils (old stickman)
    blink = 1 if (t % 3.1) < 0.11 else 0
    eye_y = head_cy + 6; look = point*15
    for sgn in (-1, 1):
        ex = hx + sgn*54 + look
        if blink:
            d.line([(ex-30, eye_y), (ex+30, eye_y)], fill=INK, width=10)
        else:
            ell(d, ex, eye_y, 36, 42+serious*4, fill=(255, 255, 255), outline=INK, width=7)
            ell(d, ex+look*0.5, eye_y+4, 15, 18, fill=INK)
            ell(d, ex+look*0.5-5, eye_y-4, 5, 6, fill=(255, 255, 255))
        by = eye_y - 62
        if serious > 0.5:
            if sgn < 0: d.line([(ex-34, by-10), (ex+34, by+16)], fill=INK, width=12)
            else: d.line([(ex-34, by+16), (ex+34, by-10)], fill=INK, width=12)
        else:
            d.arc([ex-34, by-16, ex+34, by+22], start=200, end=340, fill=INK, width=10)
    # mouth envelope sync
    m = mouth[min(frame, len(mouth)-1)] if mouth else 0
    my = head_cy + 82
    if m < 0.06:
        if serious > 0.5:
            d.line([(hx-30, my+8), (hx+30, my+8)], fill=INK, width=10)
        else:
            d.arc([hx-38, my-18, hx+38, my+30], start=15, end=165, fill=INK, width=10)
    else:
        ell(d, hx+look*0.4, my, 32+m*18, 10+m*34, fill=(90, 30, 36), outline=INK, width=6)
        if m > 0.35:
            d.rectangle([hx-26, my-8-m*20, hx+26, my-2], fill=(255, 255, 255))
    ell(d, hx-96, my-16, 26, 15, fill=(240, 150, 140, 110))
    ell(d, hx+96, my-16, 26, 15, fill=(240, 150, 140, 110))


# ---------- captions ----------

def captions(img, t):
    gi = None
    for k, (a, b) in enumerate(GROUPS):
        if t >= words[a][0] - 0.05: gi = k
    if gi is None or t > words[-1][1] + 0.95: return
    a, b = GROUPS[gi]
    toks = [words[i][3] for i in range(a, b+1)]
    size = 86
    while size > 40:
        f = font(size); d0 = ImageDraw.Draw(img)
        widths = [d0.textlength(w, font=f) for w in toks]
        if sum(widths) + 34*(len(toks)-1) < W - 150: break
        size -= 6
    f = font(size); total = sum(widths) + 34*(len(toks)-1)
    x = (W-total)/2; y = 1586
    d = ImageDraw.Draw(img, "RGBA")
    for i, w in enumerate(toks):
        d.text((x, y), w, font=f, fill=(255, 255, 255), stroke_width=4, stroke_fill=(30, 26, 22))
        x += widths[i] + 34


def title_card(img, t):
    p = seg(t, 0.15, 0.55) * (1 - seg(t, 2.4, 2.9))
    if p <= 0: return
    d = ImageDraw.Draw(img, "RGBA")
    y = lerp(-260, 96, ease(p))
    rr(d, [70, y, W-70, y+252], 34, fill=(18, 34, 30, 228), outline=(250, 205, 64), width=6)
    text(d, W/2, y+70, "Tabayyun", 80)
    text(d, W/2, y+172, "di Dunia Maya", 68, fill=(255, 220, 130))

def render_frame(frame):
    t = frame / FPS
    img = Image.new("RGB", (W, H), (20, 20, 30))
    draw_background(img, t)
    idx = scene_at(t)
    presenter(img, t, frame, idx, t-STARTS[idx])
    vig = Image.new("L", (W//4, H//4), 0); vd = ImageDraw.Draw(vig)
    vd.ellipse([-W//8, -H//10, W//4+W//8, H//4+H//10], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(60)).resize((W, H))
    dark = Image.new("RGB", (W, H), (10, 8, 14))
    img = Image.composite(img, dark, vig.point(lambda v: 120 + int(v*0.53)))
    title_card(img, t)
    captions(img, t)
    return img

def job(args):
    frame, outdir = args
    render_frame(frame).save(os.path.join(outdir, f"f_{frame:04d}.jpg"), quality=92)
    return frame

if __name__ == "__main__":
    outdir = sys.argv[1] if len(sys.argv) > 1 else os.path.join(BASE, "frames")
    os.makedirs(outdir, exist_ok=True)
    n = int(round(DUR * FPS))
    a = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    b = int(sys.argv[3]) if len(sys.argv) > 3 else n
    with Pool(4) as pool:
        for _ in pool.imap_unordered(job, [(f, outdir) for f in range(a, b)], chunksize=4):
            pass
    print(f"rendered {b-a} frames -> {outdir}")
