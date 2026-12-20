#!/usr/bin/env python3
"""Pixel neat-layout template test: EP34 iPhone Indo script.
Original design: light graph-paper notebook, fixed zones every scene
(title top-center / one large central pixel object / small pixel presenter
bottom-left / short caption bottom-center, one keyword marker-highlighted),
generous whitespace, flowing contextual objects, slide transitions,
mouth-envelope sync. Usage: render_pixel.py [outdir]"""
import math, os, random, sys
from multiprocessing import Pool
from PIL import Image, ImageDraw, ImageFont

W, H, FPS = 1080, 1920, 30
BASE = os.path.dirname(os.path.abspath(__file__))
INK = (43, 40, 48)
PAPER = (250, 247, 238)
GRID = (214, 222, 232)
MARGIN_LINE = (240, 170, 170)
PINK = (252, 205, 216)
YELLOW = (253, 236, 160)
FONT = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
TITLE = ["iPhone: Aplikasi Bisa", "Merekam Password Kamu"]
PLATES = ["password kamu direkam", "iOS 27.3 · 137 perbaikan", "CVE-2026-145401",
          "akses root = kendali penuh", "belum ada serangan dilaporkan",
          "rinciannya sudah publik", "Pengaturan > Umum > Pembaruan",
          "iPhone 11 ke atas"]

words, mouth, DUR = [], [], 55.0
for line in open(os.path.join(BASE, "audio/timings.txt")):
    p = line.split()
    if p[0] == "DUR": DUR = float(p[1])
    elif p[0] == "WORD": words.append((float(p[1]), float(p[2]), int(p[3]), p[4]))
    elif p[0] == "MOUTH": mouth = [float(x) for x in p[1:]]
GROUPS, i = [], 0
while i < len(words):
    n = 3
    while n > 1 and (i + n > len(words) or words[i + n - 1][2] != words[i][2]):
        n -= 1
    GROUPS.append((i, i + n - 1)); i += n
# scene spans from line word ranges (contiguous)
SCENES = []
for li in range(8):
    ws = [w for w in words if w[2] == li]
    SCENES.append((ws[0][0] if ws else li * 7, ws[-1][1] if ws else li * 7 + 6))
SCENES[0] = (0.0, SCENES[0][1])
for k in range(1, 8):
    SCENES[k] = (SCENES[k - 1][1], SCENES[k][1])
SCENES[7] = (SCENES[7][0], DUR)

def clamp(x, a=0.0, b=1.0): return max(a, min(b, x))
def lerp(a, b, p): return a + (b - a) * p
def ease(p): p = clamp(p); return p * p * (3 - 2 * p)

_fc = {}
def font(size):
    if size not in _fc: _fc[size] = ImageFont.truetype(FONT, size)
    return _fc[size]

# ---------- pixel layer helpers (draw small, upscale NEAREST) ----------
PX = 4  # pixel size
def px_layer(w, h):
    img = Image.new("RGBA", (w // PX, h // PX), (0, 0, 0, 0))
    return img, ImageDraw.Draw(img)
def paste_px(base, layer, x, y):
    base.paste(layer.resize((layer.width * PX, layer.height * PX), Image.NEAREST),
               (int(x), int(y)), layer.resize((layer.width * PX, layer.height * PX), Image.NEAREST))

def R(d, box, fill, outline=None):
    d.rectangle(box, fill=fill, outline=outline)
def C(d, cx, cy, r, fill, outline=None):
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=fill, outline=outline)

# ---------- central pixel objects (canvas 200x200 units) ----------
def obj_phone_keys(d, t, lt):
    # phone body
    R(d, [70, 18, 130, 182], (43, 46, 58))
    R(d, [76, 30, 124, 170], (222, 238, 250))
    R(d, [92, 22, 108, 27], (43, 46, 58))
    # password dots
    for k in range(4):
        C(d, 86 + k * 10, 58, 3, INK)
    R(d, [80, 70, 120, 74], (170, 190, 210))
    # keyboard grid
    for r in range(4):
        for c in range(5):
            hot = (r * 5 + c) == int(t * 3) % 20
            R(d, [80 + c * 9, 96 + r * 13, 86 + c * 9, 105 + r * 13],
              (244, 114, 140) if hot else (255, 255, 255), (170, 190, 210))
    # flying letters to shadow app (right)
    rng = random.Random(7)
    for k in range(7):
        p = (t * 0.45 + k / 7) % 1
        x = lerp(126, 168, p); y = 60 + math.sin(p * 6 + k) * 16 - p * 18
        R(d, [x, y, x + 6, y + 6], (244, 114, 140) if k % 2 else (250, 196, 64))
    # shadow app with record dot
    R(d, [162, 26, 194, 58], (70, 64, 84))
    if int(t * 2) % 2 == 0:
        C(d, 178, 42, 6, (230, 57, 70))
    # eye left
    C(d, 34, 52, 13, (255, 255, 255), INK); C(d, 34, 52, 6, INK)

def obj_shield_counter(d, t, lt):
    # big shield
    d.polygon([(100, 22), (152, 44), (152, 104), (100, 176), (48, 104), (48, 44)],
              fill=(96, 186, 140), outline=INK)
    d.polygon([(100, 36), (140, 54), (140, 100), (100, 158), (60, 100), (60, 54)],
              fill=(140, 214, 176))
    # check
    for k in range(9):
        x = 76 + k * 4; y = 102 - abs(k - 3) * 0 + (10 - k * 2 if k < 4 else -(k - 3) * 5)
        R(d, [x, y, x + 6, y + 6], (255, 255, 255))
    # patch rain
    rng = random.Random(3)
    for k in range(14):
        x = rng.uniform(14, 186); y = (rng.uniform(0, 200) + t * 55) % 200
        R(d, [x, y, x + 5, y + 5], (250, 196, 64))
    # counter plate drawn in crisp layer; small stars
    for (x, y) in [(26, 150), (168, 140), (160, 34)]:
        R(d, [x, y, x + 8, y + 3], (250, 196, 64)); R(d, [x + 2, y - 3, x + 5, y + 6], (250, 196, 64))

def obj_vault(d, t, lt):
    R(d, [38, 30, 162, 176], (110, 118, 138))
    R(d, [48, 40, 152, 166], (148, 156, 176))
    C(d, 100, 103, 42, (196, 202, 216), INK)
    C(d, 100, 103, 30, (222, 226, 236), INK)
    for k in range(6):
        a = k * math.pi / 3 + t * 0.15
        R(d, [100 + math.cos(a) * 34 - 3, 103 + math.sin(a) * 34 - 3,
              100 + math.cos(a) * 34 + 3, 103 + math.sin(a) * 34 + 3], INK)
    C(d, 100, 103, 9, (250, 196, 64), INK)
    # crack
    pts = [(128, 44), (118, 74), (132, 98), (120, 128), (134, 158)]
    for (x1, y1), (x2, y2) in zip(pts, pts[1:]):
        steps = 8
        for s in range(steps):
            x = lerp(x1, x2, s / steps); y = lerp(y1, y2, s / steps)
            R(d, [x, y, x + 4, y + 4], (230, 57, 70))
    # leaking letters
    for k in range(5):
        p = (t * 0.5 + k / 5) % 1
        R(d, [134 + p * 44, 92 + math.sin(p * 7 + k) * 14, 140 + p * 44,
              98 + math.sin(p * 7 + k) * 14], (244, 114, 140))

def obj_crown(d, t, lt):
    bob = math.sin(t * 2.2) * 4
    # phone small below
    R(d, [78, 128, 122, 188], (43, 46, 58)); R(d, [83, 136, 117, 180], (222, 238, 250))
    # crown
    y = 78 + bob
    d.polygon([(48, y + 44), (48, y), (74, y + 26), (100, y - 14), (126, y + 26),
               (152, y), (152, y + 44)], fill=(250, 196, 64), outline=INK)
    R(d, [48, y + 44, 152, y + 56], (240, 170, 40), INK)
    for (x, c) in [(66, (230, 57, 70)), (100, (70, 160, 220)), (134, (96, 186, 140))]:
        C(d, x, y + 34, 6, c)
    for x in (48, 100, 152):
        C(d, x, y - 6 if x == 100 else y - 2, 6, (250, 196, 64), INK)
    # root tendrils
    for k, x0 in enumerate((64, 86, 114, 136)):
        for s in range(9):
            x = x0 + math.sin(s * 0.9 + k * 2 + t * 2) * 5
            R(d, [x, y + 58 + s * 6, x + 5, y + 63 + s * 6], (120, 84, 50))

def obj_calm(d, t, lt):
    # sun + cloud, calm shield
    C(d, 158, 40, 17, (253, 224, 110), INK)
    for (x, y, r) in [(44, 46, 15), (64, 40, 19), (84, 47, 14)]:
        C(d, x, y, r, (255, 255, 255))
    R(d, [30, 46, 98, 58], (255, 255, 255))
    d.polygon([(100, 78), (140, 94), (140, 138), (100, 178), (60, 138), (60, 94)],
              fill=(140, 200, 230), outline=INK)
    for k in range(8):
        x = 82 + k * 4; y = 130 + (8 - k * 2 if k < 3 else -(k - 2) * 4)
        R(d, [x, y, x + 6, y + 6], (255, 255, 255))
    # grass
    R(d, [16, 182, 184, 190], (150, 205, 150))
    for k in range(12):
        x = 22 + k * 14
        R(d, [x, 176 - (k % 3) * 3, x + 3, 184], (110, 180, 110))

def obj_blueprint(d, t, lt):
    R(d, [30, 26, 170, 178], (70, 110, 170))
    R(d, [38, 34, 162, 170], (96, 140, 200))
    # blueprint phone outline
    d.rectangle([78, 48, 122, 150], outline=(255, 255, 255), width=3)
    d.rectangle([86, 62, 114, 128], outline=(255, 255, 255), width=2)
    for k in range(4):
        C(d, 92 + k * 7, 92, 2, (255, 255, 255))
    for r in range(3):
        d.line([(46, 52 + r * 34), (70, 52 + r * 34)], fill=(210, 228, 250), width=2)
        d.line([(130, 52 + r * 34), (154, 52 + r * 34)], fill=(210, 228, 250), width=2)
    # holes with glow
    for (x, y) in [(56, 128), (142, 66), (136, 142)]:
        C(d, x, y, 10, (253, 224, 110)); C(d, x, y, 6, (43, 40, 48))
    # magnifier
    mx = 138 + math.sin(t * 1.4) * 8; my = 118 + math.cos(t * 1.4) * 8
    C(d, mx, my, 17, None, INK)
    d.line([(mx + 12, my + 12), (mx + 28, my + 30)], fill=INK, width=6)

def obj_settings(d, t, lt):
    R(d, [62, 14, 138, 186], (43, 46, 58))
    R(d, [68, 26, 132, 174], (250, 250, 248))
    # gear
    cx, cy = 100, 58
    for k in range(8):
        a = k * math.pi / 4 + t * 0.8
        R(d, [cx + math.cos(a) * 20 - 5, cy + math.sin(a) * 20 - 5,
              cx + math.cos(a) * 20 + 5, cy + math.sin(a) * 20 + 5], (120, 128, 148))
    C(d, cx, cy, 19, (148, 156, 176), INK); C(d, cx, cy, 8, (250, 250, 248), INK)
    # menu rows, active row cycles
    labels = 3
    active = min(labels - 1, int(lt * labels))
    for r in range(labels):
        y = 94 + r * 22
        R(d, [76, y, 124, y + 15], (253, 236, 160) if r == active else (232, 236, 244))
        R(d, [80, y + 5, 80 + 26 - r * 4, y + 9], INK)
    # progress bar
    p = clamp(lt * 1.15)
    R(d, [76, 162, 124, 170], (220, 226, 236))
    R(d, [76, 162, 76 + 48 * p, 170], (96, 186, 140))

def obj_family(d, t, lt):
    # sunrise
    C(d, 100, 150, 34, (253, 196, 90))
    R(d, [10, 150, 190, 192], (168, 212, 160))
    # house
    R(d, [56, 96, 144, 152], (255, 244, 224), INK)
    d.polygon([(48, 98), (100, 58), (152, 98)], fill=(214, 110, 90), outline=INK)
    R(d, [90, 120, 110, 152], (150, 104, 70), INK)
    R(d, [64, 108, 80, 124], (190, 226, 250), INK)
    R(d, [120, 108, 136, 124], (190, 226, 250), INK)
    # shield heart above
    bob = math.sin(t * 2) * 3
    d.polygon([(100, 18 + bob), (122, 28 + bob), (122, 48 + bob), (100, 66 + bob),
               (78, 48 + bob), (78, 28 + bob)], fill=(96, 186, 140), outline=INK)
    C(d, 93, 38 + bob, 6, (244, 114, 140)); C(d, 107, 38 + bob, 6, (244, 114, 140))
    d.polygon([(87, 42 + bob), (113, 42 + bob), (100, 56 + bob)], fill=(244, 114, 140))
    # two phones front
    for x in (34, 150):
        R(d, [x, 140, x + 18, 176], (43, 46, 58))
        R(d, [x + 3, 146, x + 15, 170], (222, 238, 250))

OBJECTS = [obj_phone_keys, obj_shield_counter, obj_vault, obj_crown,
           obj_calm, obj_blueprint, obj_settings, obj_family]

# ---------- pixel presenter (canvas 76x96 units) ----------
def presenter_layer(t, frame, scene):
    img, d = px_layer(304, 384)
    m = mouth[frame] if frame < len(mouth) else 0
    bob = int(math.sin(t * 3.2) * 1.5)
    # legs + shoes
    step = int(math.sin(t * 6) * 2) if scene in (0, 6) else 0
    R(d, [30, 74, 35, 90], (52, 56, 72)); R(d, [42, 74, 47, 90], (52, 56, 72))
    R(d, [27 + step, 89, 37 + step, 93], (214, 110, 90))
    R(d, [40 - step, 89, 50 - step, 93], (214, 110, 90))
    # body (dark hoodie bean)
    R(d, [24, 46 + bob, 53, 76 + bob], (43, 47, 58))
    R(d, [24, 46 + bob, 53, 52 + bob], (58, 63, 76))
    # left arm down, right arm pointing (animated)
    R(d, [18, 50 + bob, 24, 68 + bob], (43, 47, 58))
    C(d, 21, 70 + bob, 4, (255, 255, 255))
    point = scene in (0, 1, 2, 3, 5, 6)
    if point:
        ay = 50 + bob + int(math.sin(t * 4) * 2)
        R(d, [53, ay, 70, ay + 6], (43, 47, 58))
        C(d, 72, ay + 3, 4, (255, 255, 255))
    else:  # wave / open hands
        wy = 34 + bob + int(math.sin(t * 7) * 3)
        R(d, [53, wy + 8, 59, 52 + bob], (43, 47, 58))
        C(d, 57, wy + 4, 5, (255, 255, 255))
    # hood + white round head
    C(d, 38, 28 + bob, 21, (43, 47, 58))
    d.polygon([(38, 2 + bob), (52, 16 + bob), (24, 16 + bob)], fill=(43, 47, 58))
    C(d, 38, 30 + bob, 16, (255, 255, 255))
    # eyes (blink)
    blink = (frame % 105) in (0, 1, 2)
    if blink:
        R(d, [28, 28 + bob, 34, 30 + bob], INK); R(d, [43, 28 + bob, 49, 30 + bob], INK)
    else:
        C(d, 31, 28 + bob, 3, INK); C(d, 46, 28 + bob, 3, INK)
        C(d, 32, 27 + bob, 1, (255, 255, 255)); C(d, 47, 27 + bob, 1, (255, 255, 255))
    # brows by scene mood
    if scene in (0, 2, 3, 5):
        d.line([(27, 22 + bob), (35, 25 + bob)], fill=INK, width=2)
        d.line([(50, 22 + bob), (42, 25 + bob)], fill=INK, width=2)
    # mouth from envelope
    mh = 2 + int(m * 7)
    if m > 0.08:
        R(d, [34, 38 + bob, 43, 38 + bob + mh], (150, 60, 70))
    else:
        R(d, [34, 39 + bob, 43, 41 + bob], INK)
    # cheeks
    C(d, 26, 36 + bob, 3, PINK); C(d, 51, 36 + bob, 3, PINK)
    return img

# ---------- frame ----------
def paper(t):
    img = Image.new("RGB", (W, H), PAPER)
    d = ImageDraw.Draw(img)
    off = int((t * 6) % 54)
    for x in range(-54 + off, W, 54):
        d.line([(x, 0), (x, H)], fill=GRID, width=2)
    for y in range(0, H, 54):
        d.line([(0, y), (W, y)], fill=GRID, width=2)
    d.line([(86, 0), (86, H)], fill=MARGIN_LINE, width=3)
    return img

def scene_at(t):
    for k, (a, b) in enumerate(SCENES):
        if a <= t < b:
            return k, (t - a) / max(0.01, b - a)
    return 7, 1.0

def render_frame(frame):
    t = frame / FPS
    scene, lt = scene_at(t)
    img = paper(t)
    d = ImageDraw.Draw(img)
    # title zone (fixed)
    for i, s in enumerate(TITLE):
        d.text((W // 2, 118 + i * 86), s, font=font(72), fill=INK, anchor="mm")
    d.rectangle([W // 2 - 210, 268, W // 2 + 210, 282], fill=YELLOW)
    # central object zone (fixed center, slide-in + gentle float, parallax)
    slide = (1 - ease(lt / 0.07)) * 420 if lt < 0.07 else 0
    floaty = math.sin(t * 1.8) * 10
    layer, ld = px_layer(800, 800)
    OBJECTS[scene](ld, t, lt)
    paste_px(img, layer, W // 2 - 400 + slide, 430 + floaty)
    # counter for scene 1 (crisp text on paper)
    if scene == 1:
        n = int(lerp(0, 137, ease(clamp(lt * 1.6))))
        d.text((W // 2, 1278), f"{n} perbaikan", font=font(58), fill=INK, anchor="mm")
    # plate label under object
    plate = PLATES[scene]
    tw = d.textlength(plate, font=font(46))
    pw = tw + 64
    d.rounded_rectangle([W // 2 - pw / 2, 1318, W // 2 + pw / 2, 1394], 20,
                        fill=(255, 255, 255), outline=INK, width=4)
    d.text((W // 2, 1356), plate, font=font(46), fill=INK, anchor="mm")
    # presenter zone (fixed bottom-left)
    pl = presenter_layer(t, frame, scene)
    pl = pl.resize((pl.width * PX * 13 // 16, pl.height * PX * 13 // 16), Image.NEAREST)
    img.paste(pl, (48, 1396), pl)
    # caption zone (fixed bottom-center, one keyword marker-highlighted)
    grp = None
    for (a, b) in GROUPS:
        if words[a][0] - 0.05 <= t <= words[b][1] + 0.25:
            grp = (a, b); break
    if grp:
        a, b = grp
        toks = [words[k][3] for k in range(a, b + 1)]
        active = a
        for k in range(a, b + 1):
            if words[k][0] <= t:
                active = k
        f = font(64)
        widths = [d.textlength(x, font=f) for x in toks]
        total = sum(widths) + 22 * (len(toks) - 1)
        x = W // 2 - total / 2
        for k, tok in enumerate(toks):
            if a + k == active:
                d.rectangle([x - 10, 1692, x + widths[k] + 10, 1778],
                            fill=PINK if scene % 2 == 0 else YELLOW)
            d.text((x, 1735), tok, font=f, fill=INK, anchor="lm")
            x += widths[k] + 22
    return img

def job(frame):
    out = sys.argv[1] if len(sys.argv) > 1 else "frames"
    render_frame(frame).save(os.path.join(BASE, out, f"f_{frame:04d}.jpg"), quality=88)
    return frame

if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "frames"
    os.makedirs(os.path.join(BASE, out), exist_ok=True)
    total = int(DUR * FPS)
    print("frames", total, "dur", DUR)
    with Pool(4) as p:
        for done, _ in enumerate(p.imap_unordered(job, range(total), chunksize=16)):
            if done % 300 == 0:
                print(done, "/", total, flush=True)
    print("done")
