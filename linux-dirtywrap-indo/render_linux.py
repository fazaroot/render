#!/usr/bin/env python3
"""Linux Dirty Wrap Indo: Server Bisa Diambil Alih. OLD stickman presenter + flowing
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
    while size > 34 and d.textlength(s, font=font(size)) + 64 > 640:
        size -= 4
    f = font(size); w = d.textlength(s, font=f) + 64
    cx = min(max(cx, w/2 + 16), W - w/2 - 16)
    rr(d, [cx-w/2, cy-46, cx+w/2, cy+46], 22, fill=fill, outline=INK, width=7)
    text(d, cx, cy+2, s, size, fill=fg)

# ---------- scenes (t = global, lt = local scene time) ----------
def server_rack(d, x, y, w, h, body=(40,48,66), lights=True, t=0):
    rr(d, [x, y, x+w, y+h], 18, fill=body, outline=INK, width=8)
    rows = max(3, int(h//120))
    for i in range(rows):
        ry = y+24+i*((h-48)//rows)
        rh = (h-48)//rows-16
        rr(d, [x+20, ry, x+w-20, ry+rh], 10, fill=(28,34,48), outline=(90,104,132), width=4)
        for j in range(4):
            on = lights and ((int(t*2)+i+j) % 3 != 0)
            ell(d, x+52+j*34, ry+rh/2, 9, 9, fill=(90,230,160) if on else (70,84,104))
        d.line([(x+w-120, ry+rh/2), (x+w-44, ry+rh/2)], fill=(120,136,164), width=8)

def crown(d, cx, cy, s, bob=0):
    cy += bob
    poly(d, [(cx-s, cy+s*0.55), (cx-s, cy-s*0.35), (cx-s*0.45, cy+s*0.05),
             (cx, cy-s*0.75), (cx+s*0.45, cy+s*0.05), (cx+s, cy-s*0.35),
             (cx+s, cy+s*0.55)], fill=(250,196,64), outline=INK, width=9)
    d.rectangle([cx-s, cy+s*0.55, cx+s, cy+s*0.88], fill=(240,176,52), outline=INK, width=8)
    for dx, c in [(-0.55,(230,80,90)), (0,(90,180,240)), (0.55,(90,220,160))]:
        ell(d, cx+dx*s, cy+s*0.38, s*0.14, s*0.14, fill=c, outline=INK, width=5)
    for dx in (-1, 0, 1):
        ell(d, cx+dx*s, cy-s*(0.75 if dx == 0 else 0.35)-16, 17, 17,
            fill=(255,226,130), outline=INK, width=6)

def s0_server(img, t, lt, ox, drift):
    img.paste(gradient((34,44,78),(22,28,54)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    server_rack(d, ox+drift*0.3+470, 560, 230, 840, body=(32,40,58), t=t)
    server_rack(d, ox+drift*0.55+800, 380, 260, 1020, t=t)
    # red takeover glow + warning
    glow(img, ox+drift*0.55+930, 620, 330, (255,90,90), 80)
    d = ImageDraw.Draw(img, "RGBA")
    warn_tri(d, ox+drift*0.6+790, 300, 96)
    plate(d, ox+drift*0.6+790, 1252, "Server Linux", 62, fill=(255,230,220), fg=(150,50,44))
    floor(d, ox+drift*0.6, (26,34,62),(46,58,96))
    particles(d, ox+drift*0.5, t, 20, 41, (160,200,255))

def s1_kernel(img, t, lt, ox, drift):
    img.paste(gradient((26,64,84),(18,42,62)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    server_rack(d, ox+drift*0.3+430, 700, 210, 700, body=(30,44,58), t=t)
    cx, cy = ox+drift*0.65+800, 720
    glow(img, cx, cy, 360, (110,220,255), 85)
    d = ImageDraw.Draw(img, "RGBA")
    gear(d, cx, cy, 240, 10, t*0.35, (70,150,190), (24,54,78))
    gear(d, cx+215, cy-215, 110, 8, -t*0.6, (240,176,52), (24,54,78))
    crack = seg(lt, 0.8, 2.4)
    if crack > 0:
        pts = [(cx-40, cy-210), (cx+30, cy-90), (cx-24, cy+10), (cx+44, cy+120), (cx-6, cy+215)]
        n = max(2, int(len(pts)*crack))
        line(d, pts[:n], 13, (255,120,110))
    plate(d, ox+drift*0.6+790, 300, "Dirty Wrap", 72, fill=(255,240,210), fg=(130,70,30))
    plate(d, ox+drift*0.6+790, 1150, "CVE-2026-145930", 52)
    plate(d, ox+drift*0.6+790, 1272, "kernel sejak 4.20", 48)
    floor(d, ox+drift*0.6, (22,50,70),(40,84,110))
    particles(d, ox+drift*0.5, t, 20, 43, (170,230,255))

def s2_layers(img, t, lt, ox, drift):
    img.paste(gradient((74,52,96),(48,34,72)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    cx = ox+drift*0.65+790
    # wrapped memory layers peeling open
    cols = [(120,200,240),(90,170,220),(250,196,64),(240,120,110)]
    for i, c in enumerate(cols):
        peel = seg(lt, 0.5+i*0.45, 1.7+i*0.45)
        y = 520+i*150
        lift = peel*120
        rr(d, [cx-260, y-lift, cx+260, y+104-lift*0.4], 26, fill=c, outline=INK, width=8)
        for j in range(5):
            d.line([(cx-210+j*92, y+52-lift*0.7), (cx-160+j*92, y+52-lift*0.7)],
                   fill=(255,255,255,170), width=10)
        # peeling corner
        poly(d, [(cx+260, y-lift), (cx+260-90*peel, y-lift-70*peel),
                 (cx+260, y+70-lift)], fill=(255,246,224), outline=INK, width=6)
    glow(img, cx, 1080, 300, (255,110,100), 75)
    d = ImageDraw.Draw(img, "RGBA")
    plate(d, cx, 320, "Memori ditimpa", 62, fill=(255,230,220), fg=(150,50,44))
    plate(d, cx, 1252, "kTLS page-cache", 52)
    floor(d, ox+drift*0.6, (54,40,80),(84,64,116))
    particles(d, ox+drift*0.5, t, 20, 47, (230,200,255), rise=30)

def s3_root(img, t, lt, ox, drift):
    img.paste(gradient((96,64,36),(64,42,26)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    cx = ox+drift*0.65+790
    glow(img, cx, 640, 380, (255,210,110), 95)
    d = ImageDraw.Draw(img, "RGBA")
    # throne steps
    for i in range(3):
        w = 560-i*110; y = 1180-i*110
        rr(d, [cx-w/2, y, cx+w/2, y+104], 16, fill=(120,84,54), outline=INK, width=7)
    crown(d, cx, 660, 230, bob=math.sin(t*2.2)*14)
    # rising user figure silhouette on steps
    rise = seg(lt, 0.4, 2.6)
    uy = lerp(1150, 880, rise)
    ell(d, cx, uy-120, 52, 52, fill=(30,26,34), outline=(255,120,110), width=6)
    line(d, [(cx, uy-66), (cx, uy+70)], 34, (30,26,34))
    line(d, [(cx, uy-20), (cx-96, uy-96)], 26, (30,26,34))
    line(d, [(cx, uy-20), (cx+96, uy-96)], 26, (30,26,34))
    plate(d, cx, 300, "ROOT", 84, fill=(255,240,210), fg=(130,70,30))
    plate(d, cx, 1332, "CVSS 7.8", 52)
    floor(d, ox+drift*0.6, (72,50,32),(104,76,48))
    particles(d, ox+drift*0.5, t, 20, 53, (255,226,160), rise=30)

def s4_container(img, t, lt, ox, drift):
    img.paste(gradient((30,72,92),(20,48,68)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    cx = ox+drift*0.6+790
    # host server behind
    server_rack(d, cx+90, 430, 300, 970, t=t)
    # container box cracking open, figure escaping
    bx, by, bw, bh = cx-330, 700, 430, 430
    rr(d, [bx, by, bx+bw, by+bh], 24, fill=(64,150,190), outline=INK, width=9)
    for i in range(4):
        d.line([(bx+40+i*96, by+26), (bx+40+i*96, by+bh-26)], fill=(40,110,150), width=12)
    crack = seg(lt, 0.7, 2.2)
    pts = [(bx+bw, by+60), (bx+bw-90, by+160), (bx+bw-30, by+250), (bx+bw-120, by+360)]
    line(d, pts[:max(2, int(len(pts)*crack))], 14, (255,240,210))
    esc = seg(lt, 1.2, 3.0)
    ex = lerp(bx+bw-60, cx+240, esc); ey = lerp(by+200, 560, esc) - math.sin(esc*math.pi)*120
    ell(d, ex, ey-70, 44, 44, fill=(30,26,34), outline=(255,120,110), width=6)
    line(d, [(ex, ey-24), (ex, ey+80)], 30, (30,26,34))
    line(d, [(ex, ey+6), (ex-80, ey-52)], 24, (30,26,34))
    line(d, [(ex, ey+6), (ex+84, ey-40)], 24, (30,26,34))
    plate(d, cx, 300, "Kabur dari kontainer", 58, fill=(255,230,220), fg=(150,50,44))
    plate(d, cx, 1280, "eksploitasi sudah publik", 50)
    floor(d, ox+drift*0.6, (24,56,76),(42,92,120))
    particles(d, ox+drift*0.5, t, 20, 59, (170,230,255))

def s5_calm(img, t, lt, ox, drift):
    img.paste(gradient((52,120,110),(34,88,84)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    cx = ox+drift*0.65+790
    glow(img, cx, 700, 340, (190,255,226), 80)
    d = ImageDraw.Draw(img, "RGBA")
    server_rack(d, cx-150, 560, 300, 840, body=(36,64,66), t=t)
    shield(d, cx, 760, 190, (240,252,246,238))
    # local-access key inside, remote arrow blocked outside
    padlock(d, cx+300, 520, 58)
    ax, ay = cx+330, 900
    line(d, [(ax+150, ay), (ax+30, ay)], 26, (255,150,140))
    poly(d, [(ax+30, ay), (ax+86, ay-38), (ax+86, ay+38)], fill=(255,150,140), outline=INK, width=6)
    line(d, [(ax-30, ay-70), (ax+70, ay+70)], 16, (220,60,54))
    line(d, [(ax+70, ay-70), (ax-30, ay+70)], 16, (220,60,54))
    plate(d, cx, 300, "Akses lokal saja", 62, fill=(240,250,244), fg=(36,110,84))
    plate(d, cx, 1252, "belum ada serangan", 56, fill=(240,250,244), fg=(36,110,84))
    floor(d, ox+drift*0.6, (38,96,90),(60,134,124))
    particles(d, ox+drift*0.5, t, 20, 61, (200,250,232), rise=24)

def s6_update(img, t, lt, ox, drift):
    img.paste(gradient((46,96,140),(30,66,104)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    cx = ox+drift*0.65+790
    server_rack(d, cx-160, 620, 320, 780, t=t)
    # circular reboot arrow
    ang = t*1.6
    d.arc([cx-250, 330, cx+250, 830], start=math.degrees(ang)%360,
          end=(math.degrees(ang)+280)%360, fill=(120,230,170), width=34)
    ea = ang + math.radians(280)
    ex, ey = cx+250*math.cos(ea), 580+250*math.sin(ea)
    poly(d, [(ex, ey), (ex-64, ey-14), (ex-18, ey+58)], fill=(120,230,170), outline=INK, width=6)
    shield(d, cx, 580, 120, (240,252,246))
    plate(d, cx, 270, "Perbarui kernel", 64, fill=(240,250,244), fg=(36,110,84))
    plate(d, cx, 1200, "6.18.68 / 7.3.9", 54)
    plate(d, cx, 1320, "lalu mulai ulang", 54, fill=(255,246,220), fg=(110,76,28))
    floor(d, ox+drift*0.6, (34,74,112),(52,104,146))
    particles(d, ox+drift*0.5, t, 20, 67, (190,226,255), rise=30)

def s7_verdict(img, t, lt, ox, drift):
    img.paste(gradient((252,202,146),(242,156,122)), (int(ox),0))
    d = ImageDraw.Draw(img, "RGBA")
    sx, sy = ox+drift*0.35+800, lerp(720,400,seg(lt,0.1,3.0))
    glow(img, sx, sy, 350, (255,234,176), 105)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d,sx,sy,116,116,fill=(255,240,192),outline=INK,width=7)
    server_rack(d, ox+drift*0.5+620, 760, 240, 640, body=(96,74,70), t=t)
    server_rack(d, ox+drift*0.55+880, 660, 220, 740, body=(110,84,76), t=t)
    shield(d, ox+drift*0.75+790, 900, 130, (240,252,246))
    plate(d, ox+drift*0.6+790, 300, "Perbarui. Mulai ulang.", 60, fill=(240,250,244), fg=(36,110,84))
    plate(d, ox+drift*0.6+790, 432, "Amankan server kita", 60, fill=(255,246,220), fg=(110,76,28))
    floor(d, ox+drift*0.6, (222,152,118),(202,128,100))
    particles(d, ox+drift*0.5, t, 22, 71, (255,244,214), rise=26)

SCENES = [s0_server, s1_kernel, s2_layers, s3_root, s4_container, s5_calm, s6_update, s7_verdict]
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
    point = 1.0 if scene in (0, 3, 4) else 0.0
    serious = 1.0 if scene in (0, 3, 4) else 0.0
    open_arms = 1.0 if scene in (1, 5, 6) else 0.0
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
    text(d, W/2, y+70, "Linux:", 80)
    text(d, W/2, y+172, "Server Bisa Diambil Alih", 58, fill=(255, 220, 130))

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
