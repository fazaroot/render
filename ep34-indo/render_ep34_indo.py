#!/usr/bin/env python3
"""EP34 iPhone: OLD stickman presenter (EP01-EP32 look: white round head,
dark hood, charcoal bean torso, thin ink limbs) + flowing contextual places.
Captions 1-3 words highlighted, mouth envelope sync. Generic icons, no logos.
Usage: render_ep34.py [outdir] [start end]"""
import math, os, random, sys
from multiprocessing import Pool
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, FPS = 1080, 1920, 30
BASE = os.path.dirname(os.path.abspath(__file__))
INK = (35, 32, 38)
FONT = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"

words, mouth, DUR = [], [], 46.3
for line in open(os.path.join(BASE, "audio/timings.txt")):
    p = line.split()
    if p[0] == "DUR": DUR = float(p[1])
    elif p[0] == "WORD": words.append((float(p[1]), float(p[2]), int(p[3]), p[4]))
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

# ---------- scenes ----------
def s0_keyboard(img, t, ox, drift):
    rec = seg(t, 2.1, 2.6)
    img.paste(gradient(mix((36, 44, 78), (74, 36, 56), rec), mix((22, 28, 54), (48, 24, 42), rec)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(5):  # far key silhouettes
        x = ox + drift*0.3 - 40 + i*260
        rr(d, [x, 240+(i % 2)*170, x+190, 360+(i % 2)*170], 26, fill=mix((30, 38, 68), (62, 32, 50), rec))
        text(d, x+95, 302+(i % 2)*170, "QWERTY"[i], 62, fill=(150, 170, 220, 160))
    px, py, pw, ph = ox + drift*0.6 + 590, 320, 400, 1040
    sx0, sy0, sx1, sy1 = phone(d, px, py, pw, ph, screen=(238, 242, 248))
    # password field with dots typing
    rr(d, [sx0+26, sy0+120, sx1-26, sy0+216], 20, fill=(255, 255, 255), outline=INK, width=6)
    ndots = 3 + int((t*2.2) % 6)
    for i in range(ndots):
        ell(d, sx0+72+i*42, sy0+168, 13, 13, fill=INK)
    padlock(d, sx1-66, sy0+172, 30)
    # keyboard grid, keys flash
    rng = random.Random(4)
    for r in range(4):
        for c in range(7):
            kx = sx0+30+c*50; ky = sy0+470+r*92
            flash = 1 if rng.random() < 0.5 and math.sin(t*7+r*3+c*5) > 0.86 else 0
            rr(d, [kx, ky, kx+42, ky+76], 10,
               fill=(255, 205, 90) if flash else (214, 222, 236), outline=INK, width=4)
    # shadow app silhouette top-right of phone, keystroke letters fly to it
    ax, ay = px+pw-60, py+96
    rr(d, [ax-78, ay-78, ax+78, ay+78], 34, fill=(24, 20, 34), outline=(255, 110, 130), width=7)
    ell(d, ax-28, ay-14, 13, 18, fill=(255, 110, 130))
    ell(d, ax+28, ay-14, 13, 18, fill=(255, 110, 130))
    d.arc([ax-34, ay+6, ax+34, ay+52], start=15, end=165, fill=(255, 110, 130), width=8)
    if rec > 0:
        ell(d, ax+96, ay-96, 20+6*math.sin(t*8), 20+6*math.sin(t*8), fill=(255, 60, 60), outline=INK, width=5)
        for i, ch in enumerate("p@ssw0rd!"):
            p = ((t*0.5 + i/9) % 1.0)
            x = lerp(px+120, ax-40, ease(p)) + math.sin(p*9+i)*40
            y = lerp(py+760, ay+30, ease(p)) - math.sin(p*math.pi)*180
            text(d, x, y, ch, 58, fill=(255, 190, 120))
    floor(d, ox+drift*0.6, mix((26, 32, 60), (54, 28, 46), rec), mix((44, 54, 96), (84, 44, 66), rec))
    particles(d, ox+drift*0.5, t, 22, 3, mix((150, 180, 255), (255, 160, 150), rec))

def s1_patchrain(img, t, ox, drift):
    img.paste(gradient((30, 92, 110), (18, 60, 78)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(5):
        x = ox + drift*0.3 - 40 + i*260
        ell(d, x+110, 300+(i % 2)*150, 140, 64, fill=(26, 80, 98))
    # falling patch shields
    rng = random.Random(11)
    for i in range(14):
        x = ox + drift*0.7 + rng.uniform(430, 1040)
        y = 120 + ((t*rng.uniform(180, 300) + rng.uniform(0, 1200)) % 1250)
        s = rng.uniform(30, 58)
        shield(d, x, y, s, (240, 250, 244))
    px, py, pw, ph = ox + drift*0.6 + 620, 430, 370, 940
    sx0, sy0, sx1, sy1 = phone(d, px, py, pw, ph, screen=(234, 248, 244))
    shield(d, px+pw/2, py+330, 130, (240, 252, 246))
    plate(d, px+pw/2, py+560, "iOS 27.3", 62)
    # fix counter climbs to 137
    cnt = int(137 * seg(t, 5.2, 9.6))
    plate(d, px+pw/2, py+700, f"{cnt} perbaikan", 58, fill=(255, 240, 200), fg=(120, 80, 20))
    floor(d, ox+drift*0.6, (20, 66, 82), (36, 104, 122))
    particles(d, ox+drift*0.5, t, 24, 7, (170, 240, 230), rise=18)

def s2_vault(img, t, ox, drift):
    crack = seg(t, 14.3, 15.0)
    img.paste(gradient((64, 52, 96), (40, 32, 66)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(4):
        x = ox + drift*0.3 + 20 + i*300
        d.rounded_rectangle([x, 280, x+220, 1400], radius=100, fill=(54, 44, 84))
    # giant vault door right
    vx, vy, vr = ox + drift*0.6 + 790, 760, 330
    glow(img, vx, vy, 400, (255, 190, 90), int(40+50*crack))
    d = ImageDraw.Draw(img, "RGBA")
    ell(d, vx, vy, vr, vr, fill=(92, 100, 122), outline=INK, width=12)
    ell(d, vx, vy, vr-56, vr-56, fill=(116, 126, 150), outline=INK, width=8)
    for i in range(8):
        a = i*math.pi/4 + t*0.05
        ell(d, vx+math.cos(a)*(vr-28), vy+math.sin(a)*(vr-28), 17, 17, fill=(70, 78, 98), outline=INK, width=5)
    # wheel handle
    ell(d, vx, vy, 96, 96, outline=INK, width=16)
    for i in range(4):
        a = i*math.pi/2 + 0.4
        line(d, [(vx, vy), (vx+math.cos(a)*96, vy+math.sin(a)*96)], 15, INK)
    # password dots inside, leaking through crack
    for i in range(5):
        ell(d, vx-96+i*48, vy-196, 14, 14, fill=(255, 240, 200))
    if crack > 0:
        pts = [(vx-40, vy-vr+30), (vx+30, vy-190), (vx-26, vy-40), (vx+44, vy+130), (vx-10, vy+vr-40)]
        line(d, pts, 10*crack+3, (255, 214, 120))
        for i, ch in enumerate("rahasia"):
            p = ((t*0.45 + i/6) % 1.0)
            x = lerp(vx, vx-330, ease(p)); y = lerp(vy-60, vy+240, ease(p)) + math.sin(p*8+i)*30
            text(d, x, y, ch, 54, fill=(255, 200, 130))
    plate(d, vx, vy+vr+96, "CVE-2026-145401", 46)
    floor(d, ox+drift*0.6, (44, 36, 72), (68, 56, 104))
    particles(d, ox+drift*0.5, t, 20, 13, (200, 180, 255))

def s3_root(img, t, ox, drift):
    root = seg(t, 23.1, 23.8)
    img.paste(gradient(mix((52, 40, 84), (86, 34, 52), root), mix((34, 26, 60), (58, 22, 40), root)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(5):
        x = ox + drift*0.3 - 40 + i*260
        poly(d, [(x, 1400), (x+110, 420+(i % 2)*160), (x+220, 1400)], fill=mix((44, 34, 72), (72, 30, 48), root))
    # phone core on pedestal
    px, py, pw, ph = ox + drift*0.6 + 640, 400, 350, 820
    sx0, sy0, sx1, sy1 = phone(d, px, py, pw, ph, screen=mix((238, 236, 250), (250, 228, 220), root))
    # crown of root
    cx, cy = px+pw/2, py+250
    glow(img, cx, cy, 300, (255, 200, 80), int(50+70*root))
    d = ImageDraw.Draw(img, "RGBA")
    poly(d, [(cx-120, cy+70), (cx-120, cy-60), (cx-58, cy+6), (cx, cy-104),
             (cx+58, cy+6), (cx+120, cy-60), (cx+120, cy+70)],
         fill=(250, 200, 70), outline=INK, width=8)
    for dx in (-120, 0, 120):
        ell(d, cx+dx, cy-84 if dx == 0 else cy-78, 21, 21, fill=(255, 224, 130), outline=INK, width=5)
    plate(d, cx, py+520, "ROOT", 72, fill=mix((240, 244, 250), (255, 226, 200), root), fg=(140, 60, 30))
    # root tendrils spreading over phone
    if root > 0:
        for i in range(5):
            x0 = cx + (i-2)*56; y0 = py+620
            pts = [(x0 + math.sin(k*1.6+i*2+t*2)*36*(k/6), y0 + k*92*root) for k in range(7)]
            line(d, pts, 15, (120, 84, 52))
    # pedestal
    poly(d, [(px-30, 1400), (px+70, 1240), (px+pw-70, 1240), (px+pw+30, 1400)],
         fill=(70, 60, 96), outline=INK, width=8)
    floor(d, ox+drift*0.6, mix((38, 30, 66), (62, 26, 44), root), mix((60, 48, 96), (96, 42, 62), root))
    particles(d, ox+drift*0.5, t, 22, 17, mix((190, 170, 255), (255, 180, 140), root))

def s4_calm(img, t, ox, drift):
    img.paste(gradient((96, 168, 158), (58, 122, 118)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    # soft sun + clouds
    sx, sy = ox + drift*0.35 + 850, 380
    glow(img, sx, sy, 300, (255, 240, 190), 90)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d, sx, sy, 104, 104, fill=(255, 240, 190), outline=INK, width=7)
    for i in range(4):
        x = ox + drift*0.4 + 60 + i*280 + math.sin(t*0.5+i*2)*24
        y = 330 + (i % 2)*170
        for dx, dy, r in [(-70, 16, 62), (0, -22, 82), (76, 14, 66)]:
            ell(d, x+dx, y+dy, r, r*0.66, fill=(244, 250, 248), outline=INK, width=6)
    px, py, pw, ph = ox + drift*0.6 + 620, 520, 360, 840
    sx0, sy0, sx1, sy1 = phone(d, px, py, pw, ph, screen=(238, 250, 246))
    shield(d, px+pw/2, py+320, 138, (242, 252, 246))
    plate(d, px+pw/2, py+600, "Belum ada serangan", 46)
    plate(d, px+pw/2, py+716, "Ditambal lebih awal", 46, fill=(255, 244, 210), fg=(120, 88, 24))
    floor(d, ox+drift*0.6, (50, 112, 108), (78, 150, 144))
    particles(d, ox+drift*0.5, t, 20, 21, (210, 250, 238), rise=24)

def s5_blueprint(img, t, ox, drift):
    img.paste(gradient((28, 62, 110), (18, 42, 80)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    # blueprint grid + panels with holes
    for gx in range(0, W+1, 90):
        d.line([(ox+gx, 0), (ox+gx, 1400)], fill=(40, 84, 138), width=3)
    for gy in range(0, 1401, 90):
        d.line([(ox, gy), (ox+W, gy)], fill=(40, 84, 138), width=3)
    for i in range(3):
        bx = ox + drift*0.55 + 500 + (i % 2)*300
        by = 300 + i*330
        rr(d, [bx, by, bx+270, by+280], 14, fill=(34, 76, 128), outline=(170, 215, 255), width=6)
        # phone outline sketch + hole
        rr(d, [bx+78, by+34, bx+192, by+246], 22, outline=(220, 240, 255), width=6)
        hx, hy = bx+135, by+140
        ell(d, hx, hy, 34+8*math.sin(t*4+i), 34+8*math.sin(t*4+i), fill=(16, 34, 66), outline=(255, 150, 130), width=6)
        for j in range(3):
            d.line([(bx+24, by+52+j*34), (bx+66, by+52+j*34)], fill=(150, 200, 245), width=6)
    plate(d, ox + drift*0.6 + 790, 250, "Rinciannya sudah publik", 50)
    # one exploit door ajar, glowing at "exploit" 35.44
    ex = seg(t, 35.3, 36.0)
    dx, dy = ox + drift*0.8 + 880, 1080
    glow(img, dx, dy+140, 260, (255, 170, 90), int(30+80*ex))
    d = ImageDraw.Draw(img, "RGBA")
    rr(d, [dx-110, dy-40, dx+110, dy+320], 12, fill=(24, 48, 88), outline=INK, width=9)
    open_w = lerp(18, 96, ease(ex))
    poly(d, [(dx-110, dy-40), (dx-110+open_w, dy+6), (dx-110+open_w, dy+300), (dx-110, dy+320)],
         fill=(255, 196, 110), outline=INK, width=7)
    ell(d, dx-84+open_w, dy+150, 13, 13, fill=INK)
    if ex > 0.4:
        warn_tri(d, dx+150, dy+40, 52)
    floor(d, ox+drift*0.6, (22, 50, 92), (38, 80, 128))
    particles(d, ox+drift*0.5, t, 18, 25, (170, 215, 255), rise=16)

def s6_update(img, t, ox, drift):
    img.paste(gradient((70, 160, 120), (40, 116, 88)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    for i in range(5):
        x = ox + drift*0.3 - 40 + i*260
        ell(d, x+110, 320+(i % 2)*140, 140, 66, fill=(60, 144, 106))
    bx, by, bw = ox + drift*0.6 + 500, 300, 530
    rr(d, [bx, by, bx+bw, by+470], 30, fill=(250, 250, 248), outline=INK, width=9)
    rows = [("Pengaturan", (140, 150, 165), 37.76), ("Umum", (110, 170, 220), 38.24),
            ("Pembaruan Perangkat Lunak", (70, 190, 120), 38.80)]
    for i, (label, c, when) in enumerate(rows):
        y = by+36+i*140
        hi = seg(t, when, when+0.3)
        rr(d, [bx+30, y, bx+bw-30, y+112], 22,
           fill=mix((240, 242, 244), (214, 246, 226), hi), outline=INK, width=6)
        gear(d, bx+92, y+56, 34, 8, t*0.8+i, c, (250, 250, 248))
        text(d, bx+150, y+57, label, 54 if len(label) < 12 else (40 if len(label) < 18 else 31), fill=(40, 48, 56), anchor="lm")
        if i < 2: text(d, bx+bw-66, y+57, ">", 58, fill=(150, 158, 168))
    prog = seg(t, 39.6, 41.6)
    bx2, by2, bw2 = ox + drift*0.7 + 540, 860, 450
    rr(d, [bx2, by2, bx2+bw2, by2+64], 30, fill=(240, 248, 244), outline=INK, width=7)
    if prog > 0.12:
        rr(d, [bx2+8, by2+8, bx2+8+(bw2-16)*prog, by2+56], 20, fill=(70, 200, 130))
    plate(d, bx2+bw2/2, by2+170, "iPhone 11 ke atas", 50)
    if prog > 0.98:
        shield(d, bx2+bw2/2, by2+330, 86, (240, 250, 244))
    floor(d, ox+drift*0.6, (36, 104, 78), (58, 142, 104))
    particles(d, ox+drift*0.5, t, 22, 29, (190, 250, 215), rise=30)

def s7_family(img, t, ox, drift):
    img.paste(gradient((250, 196, 140), (240, 150, 120)), (int(ox), 0))
    d = ImageDraw.Draw(img, "RGBA")
    # rising sun
    sx, sy = ox + drift*0.35 + 800, lerp(760, 420, seg(t, 42.6, 45.4))
    glow(img, sx, sy, 340, (255, 230, 170), 100)
    d = ImageDraw.Draw(img, "RGBA")
    ell(d, sx, sy, 118, 118, fill=(255, 238, 190), outline=INK, width=7)
    # houses silhouette row
    for i in range(3):
        hx = ox + drift*0.5 + 470 + i*210
        hy = 1080
        d.rectangle([hx, hy, hx+180, 1400], fill=(196, 110, 96), outline=INK, width=7)
        poly(d, [(hx-16, hy), (hx+90, hy-104), (hx+196, hy)], fill=(150, 74, 70), outline=INK, width=7)
        rr(d, [hx+58, hy+96, hx+122, hy+210], 10, fill=(255, 232, 180), outline=INK, width=6)
    # family phones with hearts + shields
    for i, (fx, fy, c) in enumerate([(620, 820, (120, 190, 230)), (830, 760, (240, 170, 190))]):
        x = ox + drift*0.8 + fx
        y = fy + math.sin(t*2.2+i*1.8)*10
        phone(d, x, y, 170, 320, screen=(242, 250, 244))
        shield(d, x+85, y+150, 62, (242, 252, 246))
        hx, hy, s = x+196, y+40+math.sin(t*3+i)*8, 40*(1+0.1*math.sin(t*5+i))
        ell(d, hx-s*0.45, hy-s*0.3, s*0.52, s*0.52, fill=(240, 96, 120), outline=INK, width=5)
        ell(d, hx+s*0.45, hy-s*0.3, s*0.52, s*0.52, fill=(240, 96, 120), outline=INK, width=5)
        poly(d, [(hx-s*0.92, hy), (hx+s*0.92, hy), (hx, hy+s*1.15)], fill=(240, 96, 120), outline=INK, width=5)
    floor(d, ox+drift*0.6, (214, 140, 110), (196, 118, 94))
    particles(d, ox+drift*0.5, t, 20, 33, (255, 240, 210), rise=26)

SCENES = [s0_keyboard, s1_patchrain, s2_vault, s3_root, s4_calm, s5_blueprint, s6_update, s7_family]
LINE_START = [0.6, 4.335, 11.207, 21.769, 25.483, 30.669, 37.817, 42.619]
TRANS = [(LINE_START[i+1]-0.55, LINE_START[i+1]+0.12, i, i+1) for i in range(7)]

def draw_background(img, t):
    drift = math.sin(t*0.55)*26 - 10
    for a, b, i, j in TRANS:
        if a <= t <= b:
            p = ease((t-a)/(b-a))
            SCENES[i](img, t, -p*W, drift)
            ov = Image.new("RGB", (W, H), (0, 0, 0))
            SCENES[j](ov, t, (1-p)*W, drift)
            boundary = int(W*(1-p))
            if boundary < W:
                img.paste(ov.crop((boundary, 0, W, H)), (boundary, 0))
            d = ImageDraw.Draw(img, "RGBA")
            d.rectangle([boundary-16, 0, boundary+16, H], fill=(30, 24, 26))
            d.rectangle([boundary-16, 0, boundary-8, H], fill=(255, 240, 210, 90))
            return
    idx = 0
    for a, b, i, j in TRANS:
        if t > b: idx = j
    SCENES[idx](img, t, 0, drift)

# ---------- OLD stickman presenter (EP01-EP32) ----------
def presenter(img, t, frame):
    d = ImageDraw.Draw(img, "RGBA")
    cx = 330 + math.sin(t*0.8)*8
    feet = 1512
    wave = clamp(seg(t, 42.7, 43.1) + (1-seg(t, 3.4, 3.8))*0.0)
    point = clamp(seg(t, 0.8, 1.2)*(1-seg(t, 3.9, 4.3)) +
                  seg(t, 11.5, 11.9)*(1-seg(t, 21.1, 21.5)) +
                  seg(t, 37.9, 38.3)*(1-seg(t, 42.0, 42.4)))
    serious = clamp(seg(t, 21.9, 22.3)*(1-seg(t, 24.9, 25.3)) +
                    seg(t, 30.8, 31.2)*(1-seg(t, 37.2, 37.6)))
    open_arms = clamp(seg(t, 25.6, 26.0)*(1-seg(t, 30.0, 30.4)) +
                      seg(t, 4.5, 4.9)*(1-seg(t, 10.6, 11.0)))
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
    rr(d, [70, y, W-70, y+252], 34, fill=(20, 26, 34, 225), outline=(250, 205, 64), width=6)
    text(d, W/2, y+70, "iPhone: Aplikasi Bisa", 72)
    text(d, W/2, y+162, "Merekam Password Kamu", 66, fill=(255, 220, 130))


# ID narration is longer; warp real time onto the EN scene timeline so all
# hardcoded scene/gesture beats stay synced to their lines.
EN_START = [0.6, 4.335, 11.207, 21.769, 25.483, 30.669, 37.817, 42.619, 46.3]
ID_START = [0.6, 5.414, 12.796, 23.514, 28.832, 36.598, 45.54, 53.138, 58.98]
def warp(t):
    if t <= ID_START[0]: return EN_START[0] * t / ID_START[0]
    for i in range(len(ID_START)-1):
        if t <= ID_START[i+1]:
            k = (t-ID_START[i])/(ID_START[i+1]-ID_START[i])
            return EN_START[i] + k*(EN_START[i+1]-EN_START[i])
    return EN_START[-1]

def render_frame(frame):
    t = frame / FPS
    vt = warp(t)
    img = Image.new("RGB", (W, H), (20, 20, 30))
    draw_background(img, vt)
    presenter(img, vt, frame)
    vig = Image.new("L", (W//4, H//4), 0); vd = ImageDraw.Draw(vig)
    vd.ellipse([-W//8, -H//10, W//4+W//8, H//4+H//10], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(60)).resize((W, H))
    dark = Image.new("RGB", (W, H), (10, 8, 14))
    img = Image.composite(img, dark, vig.point(lambda v: 120 + int(v*0.53)))
    title_card(img, vt)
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
