#!/usr/bin/env python3
"""TEST25D Presenter - 2.5D proof-of-look for Faza Clips.
Flat 2D hooded stickman cutout inside a real 3D control-room set.
Pure numpy + PIL software renderer (no Blender, no AI video).
Public-repo safe: no tokens/secrets. Output frames -> ffmpeg MP4.
"""
import math, os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from multiprocessing import Pool

W, H, FPS, DUR = 1080, 1920, 30, 7.0
NFRAMES = int(FPS * DUR)
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "frames25d")
INK = (12, 14, 24)

def smooth(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)

def rot_y(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]], float)

def box(sx=1, sy=1, sz=1):
    x, y, z = sx/2, sy/2, sz/2
    v = np.array([[-x,-y,-z],[x,-y,-z],[x,y,-z],[-x,y,-z],
                  [-x,-y,z],[x,-y,z],[x,y,z],[-x,y,z]], float)
    f = np.array([[0,1,2],[0,2,3],[5,4,7],[5,7,6],[4,0,3],[4,3,7],
                  [1,5,6],[1,6,2],[3,2,6],[3,6,7],[4,5,1],[4,1,0]])
    edges = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)]
    return v, f, edges

def shield_mesh(depth=0.18):
    pts = [(-0.62,0.72),(-0.62,0.05),(-0.45,-0.45),(0,-0.85),(0.45,-0.45),
           (0.62,0.05),(0.62,0.72),(0.3,0.88),(-0.3,0.88)]
    n = len(pts)
    verts = [[x, y, depth/2] for x, y in pts] + [[x, y, -depth/2] for x, y in pts]
    faces = []
    cf, cb = len(verts), len(verts) + 1
    verts.append([0, 0.05, depth/2]); verts.append([0, 0.05, -depth/2])
    for i in range(n):
        a, b = i, (i + 1) % n
        faces.append([cf, a, b]); faces.append([cb, b + n, a + n])
        faces.append([a, a + n, b + n]); faces.append([a, b + n, b])
    edges = [(i, (i + 1) % n) for i in range(n)] + [(i + n, (i + 1) % n + n) for i in range(n)]
    return np.array(verts, float), np.array(faces), edges

def xf(pts, R=None, t=(0, 0, 0), scale=1.0):
    p = np.asarray(pts, float) * scale
    if R is not None:
        p = p @ R.T
    return p + np.array(t, float)

# ---------------- flat 2D presenter sprite ----------------
def draw_presenter(t, height_px):
    """Draw EP01 hooded stickman as flat cutout. Returns RGBA image, feet at bottom center."""
    S = 3  # supersample
    cw, ch = int(height_px * 0.95), int(height_px)
    img = Image.new("RGBA", (cw * S, ch * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    u = ch * S / 100.0  # unit: character 100 tall
    cx = cw * S / 2
    bob = 1.2 * math.sin(t * 2.2)
    react = smooth(4.0, 4.4, t) * (1 - smooth(5.6, 6.2, t))
    wave = 1 - smooth(2.0, 2.5, t)
    point = smooth(2.2, 2.7, t)
    lean = -4 * react + 2 * point
    def P(x, y):  # char coords: x right, y up from feet, 0..100
        return (cx + (x + lean * y / 100.0) * u, ch * S - (y + bob) * u)
    lw = max(3, int(1.6 * u))
    SKIN = (242, 196, 160, 255); HOOD = (38, 52, 92, 255)
    BODY = (24, 120, 132, 255); PANTS = (40, 44, 66, 255)
    # legs + shoes
    for sgn in (-1, 1):
        hip = P(6 * sgn, 34); foot = P(8 * sgn + (5 * react if sgn > 0 else 0), 3)
        d.line([hip, foot], fill=PANTS, width=int(7 * u))
        d.ellipse([foot[0] - 6*u, foot[1] - 2.6*u, foot[0] + 7*u, foot[1] + 2.6*u],
                  fill=(235, 235, 240, 255), outline=INK + (255,), width=lw)
    # torso hoodie (rounded trapezoid)
    torso = [P(-15, 62), P(15, 62), P(12, 32), P(-12, 32)]
    d.polygon(torso, fill=BODY, outline=INK + (255,), width=lw)
    d.line([P(0, 62), P(0, 34)], fill=(240, 200, 60, 255), width=int(1.8 * u))
    d.rectangle([P(-8, 42)[0], P(-8, 42)[1], P(8, 34)[0], P(8, 34)[1]],
                outline=INK + (255,), width=max(2, lw - 2))
    # arms: left down, right wave -> point -> up in react
    sh_l, sh_r = P(-14, 58), P(14, 58)
    hand_l = P(-24, 36 + 2 * math.sin(t * 2.2))
    wave_hand = P(30 + 5 * math.sin(t * 9), 82)
    point_hand = P(38, 60)
    react_hand = P(30, 84)
    hx = wave_hand[0] * wave + point_hand[0] * point
    hy = wave_hand[1] * wave + point_hand[1] * point
    if wave + point < 1:
        rest = P(24, 36)
        hx += rest[0] * (1 - wave - point); hy += rest[1] * (1 - wave - point)
    hand_r = (hx * (1 - react) + react_hand[0] * react,
              hy * (1 - react) + react_hand[1] * react)
    for sh, ha in ((sh_l, hand_l), (sh_r, hand_r)):
        el = ((sh[0] + ha[0]) / 2, (sh[1] + ha[1]) / 2 + 4 * u)
        d.line([sh, el, ha], fill=BODY, width=int(6.5 * u), joint="curve")
        r = 4.2 * u
        d.ellipse([ha[0]-r, ha[1]-r, ha[0]+r, ha[1]+r], fill=SKIN,
                  outline=INK + (255,), width=lw)
    # hood + face
    head_c = P(0, 76)
    hr = 17 * u
    d.ellipse([head_c[0]-hr*1.12, head_c[1]-hr*1.22, head_c[0]+hr*1.12, head_c[1]+hr*1.05],
              fill=HOOD, outline=INK + (255,), width=lw)
    peak = [P(-9, 90), P(4, 99), P(11, 88)]
    d.polygon(peak, fill=HOOD, outline=INK + (255,), width=lw)
    d.ellipse([head_c[0]-hr*0.82, head_c[1]-hr*0.88, head_c[0]+hr*0.82, head_c[1]+hr*0.92],
              fill=SKIN, outline=INK + (255,), width=lw)
    # eyes: look right when pointing, wide when reacting
    look = 2.2 * point
    er = (1.7 + 1.3 * react) * u
    for sgn in (-1, 1):
        e = P(6 * sgn + look, 78)
        d.ellipse([e[0]-er, e[1]-er*1.25, e[0]+er, e[1]+er*1.25], fill=(18, 18, 26, 255))
    # brows
    for sgn in (-1, 1):
        b0 = P(3 * sgn + look, 83 - 2 * react); b1 = P(9 * sgn + look, 84 + 2 * react)
        d.line([b0, b1], fill=INK + (255,), width=max(2, int(1.1 * u)))
    # mouth: talking wiggle, O when reacting
    talk = 0.5 + 0.5 * math.sin(t * 11)
    mw, mh = (5.5 - 2.5 * react) * u, (1.2 + 2.2 * talk + 4.5 * react) * u
    m = P(look * 0.6, 68)
    d.ellipse([m[0]-mw, m[1]-mh, m[0]+mw, m[1]+mh], fill=(110, 45, 45, 255),
              outline=INK + (255,), width=max(2, lw - 2))
    return img.resize((cw, ch), Image.LANCZOS)

# ---------------- frame ----------------
def render_frame(idx):
    t = idx / FPS
    # camera: wide -> snap zoom (1.5-1.9s) -> slow creep orbit
    snap = smooth(1.5, 1.9, t)
    dist = 11.5 - 4.0 * snap - 0.9 * smooth(1.9, DUR, t)
    ang = math.radians(-16 + 6 * snap + 22 * smooth(1.9, DUR, t))
    cam = np.array([dist * math.sin(ang), 3.1 - 0.7 * snap, dist * math.cos(ang)])
    target = np.array([0.15, 1.7, 0])
    fwd = target - cam; fwd /= np.linalg.norm(fwd)
    right = np.cross(fwd, [0, 1, 0]); right /= np.linalg.norm(right)
    up = np.cross(right, fwd)
    F = 1150.0  # wide-ish lens
    def project(pts):
        pts = np.atleast_2d(np.asarray(pts, float))
        d = pts - cam
        x, y, z = d @ right, d @ up, np.maximum(d @ fwd, 0.1)
        return np.stack([W/2 + F * x / z, H/2 - F * y / z], 1), z

    img = Image.new("RGB", (W, H), (10, 14, 30))
    dr = ImageDraw.Draw(img, "RGBA")
    for i in range(24):
        yy = H * i // 24
        dr.rectangle([0, yy, W, yy + H // 24 + 1], fill=(10 + i // 3, 14 + i // 2, 30 + i))

    tris, edge_lines = [], []  # (depth, poly, color) / (depth, p0, p1, width)
    light = np.array([-0.45, 0.8, 0.65]); light /= np.linalg.norm(light)
    def add_mesh(verts, faces, edges, color, emissive=0.0, edge_w=7):
        p2, z = project(verts)
        tv = verts[faces]
        n = np.cross(tv[:, 1] - tv[:, 0], tv[:, 2] - tv[:, 0])
        nl = np.linalg.norm(n, axis=1); nl[nl == 0] = 1
        shade = 0.42 + 0.68 * np.clip((n / nl[:, None]) @ light, 0, 1)
        shade = shade * (1 - emissive) + emissive * 1.05
        depth = z[faces].mean(1)
        for i in range(len(faces)):
            c = tuple(int(min(255, color[k] * shade[i])) for k in range(3))
            tris.append((depth[i], [tuple(p2[j]) for j in faces[i]], c))
        for a, b in edges:
            edge_lines.append(((z[a] + z[b]) / 2, tuple(p2[a]), tuple(p2[b]), edge_w))

    def add_box(center, size, color, emissive=0.0, ry=0.0, edge_w=7):
        v, f, e = box(*size)
        add_mesh(xf(v, rot_y(ry) if ry else None, center), f, e, color, emissive, edge_w)

    # floor tiles (checker quads, real perspective)
    for gx in range(-6, 6):
        for gz in range(-5, 6):
            corners = np.array([[gx, 0, gz], [gx+1, 0, gz], [gx+1, 0, gz+1], [gx, 0, gz+1]], float)
            p2, z = project(corners)
            base = (22, 34, 58) if (gx + gz) % 2 == 0 else (16, 26, 46)
            tris.append((z.mean(), [tuple(p) for p in p2], base))
    # back + side walls
    add_box((0, 3.2, -5.2), (15, 6.4, 0.4), (18, 28, 52), edge_w=5)
    add_box((-6.4, 3.2, -1), (0.4, 6.4, 9), (15, 24, 46), edge_w=5)
    add_box((6.4, 3.2, -1), (0.4, 6.4, 9), (15, 24, 46), edge_w=5)
    # monitor boxes on back wall (depth!) + glowing screens + data bars
    monitors = [(-3.6, 3.4, 2.4, 1.5), (0.1, 3.9, 3.0, 1.8), (3.8, 3.4, 2.4, 1.5),
                (-3.6, 1.5, 2.0, 1.1), (3.8, 1.5, 2.0, 1.1)]
    for (mx, my, mw, mh) in monitors:
        add_box((mx, my, -4.75), (mw, mh, 0.35), (30, 42, 70))
        add_box((mx, my, -4.52), (mw - 0.22, mh - 0.22, 0.06), (16, 70, 105), emissive=0.55, edge_w=4)
        for k in range(3):
            bw = (mw - 0.5) * (0.35 + 0.2 * ((k * 7 + int(mx * 10)) % 3))
            add_box((mx - mw/2 + 0.3 + bw/2, my + mh/2 - 0.35 - k * (mh - 0.5) / 3, -4.46),
                    (bw, 0.13, 0.04), (50, 200, 235), emissive=0.9, edge_w=2)
    # server racks with blinking lights
    for sx in (-5.3, 5.3):
        add_box((sx, 1.7, -3.4), (1.3, 3.4, 0.9), (26, 34, 56))
        for r in range(6):
            on = 0.95 if (int(t * 2) + r) % 3 else 0.25
            add_box((sx - 0.35, 0.55 + r * 0.48, -2.92), (0.16, 0.1, 0.05),
                    (60, 230, 140), emissive=on, edge_w=2)
            add_box((sx + 0.1, 0.55 + r * 0.48, -2.92), (0.55, 0.07, 0.05),
                    (40, 120, 180), emissive=0.5, edge_w=2)
    # consoles (mid-ground, character stands between/behind front edge)
    add_box((-2.9, 0.55, 0.9), (2.6, 1.1, 1.0), (34, 48, 78), ry=0.25)
    add_box((-2.9, 1.16, 0.9), (2.3, 0.1, 0.8), (20, 90, 125), emissive=0.5, ry=0.25, edge_w=4)
    add_box((3.1, 0.55, 0.7), (2.4, 1.1, 1.0), (34, 48, 78), ry=-0.25)
    add_box((3.1, 1.16, 0.7), (2.1, 0.1, 0.8), (20, 90, 125), emissive=0.5, ry=-0.25, edge_w=4)
    # hanging lamps: rod + shade cone approximated by tapered boxes + glow bulb
    lamp_pts = []
    for lx in (-2.6, 0.2, 2.8):
        add_box((lx, 5.6, -1.6), (0.07, 1.6, 0.07), (20, 24, 40), edge_w=3)
        add_box((lx, 4.72, -1.6), (0.85, 0.28, 0.85), (240, 180, 60))
        add_box((lx, 4.5, -1.6), (0.4, 0.18, 0.4), (255, 230, 160), emissive=1.0, edge_w=3)
        lamp_pts.append((lx, 4.45, -1.6))
    # floating data cubes
    for i, (fx, fy, fz) in enumerate([(-2.2, 3.1, -0.6), (2.5, 3.6, -1.4), (-3.4, 2.2, 0.6)]):
        bob = 0.16 * math.sin(t * 1.7 + i * 2.1)
        add_box((fx, fy + bob, fz), (0.42, 0.42, 0.42), (40, 170, 210),
                emissive=0.45, ry=t * 0.7 + i, edge_w=5)
    # warning shield 3D prop
    pulse = 1 + 0.08 * math.sin(t * 5) + 0.32 * math.exp(-((t - 4.2) ** 2) / 0.08)
    sc = np.array([1.75, 2.35 + 0.13 * math.sin(t * 1.8), -0.2])
    Rs = rot_y(0.4 * math.sin(t * 1.3))
    v, f, e = shield_mesh(); add_mesh(xf(v, Rs, sc, 1.15 * pulse), f, e, (220, 38, 48), 0.7, edge_w=8)
    v, f, e = shield_mesh(0.05); add_mesh(xf(v, Rs, sc + [0, 0, 0.12], 0.9 * pulse), f, e, (255, 96, 96), 0.9, edge_w=5)
    add_box(tuple(sc + Rs @ np.array([0, 0.24, 0.26])), (0.18, 0.66, 0.08), (255, 255, 255), emissive=1.0, edge_w=3)
    add_box(tuple(sc + Rs @ np.array([0, -0.38, 0.26])), (0.2, 0.2, 0.08), (255, 255, 255), emissive=1.0, edge_w=3)

    # character placement (flat sprite at real depth)
    step_back = 0.5 * smooth(4.0, 4.4, t) - 0.35 * smooth(5.6, 6.2, t)
    char_pos = np.array([-0.75, 0, 0.1 - step_back])
    feet2d, feet_z = project(char_pos)
    head2d, _ = project(char_pos + [0, 3.1, 0])
    char_h = float(feet2d[0][1] - head2d[0][1])
    char_depth = float(feet_z[0])

    # draw far->near; insert character + shadow at its depth
    items = [(d, "tri", poly, c) for d, poly, c in tris]
    items += [(d, "edge", p0, p1, w) for d, p0, p1, w in edge_lines]
    items.append((char_depth, "char", None, None))
    items.sort(key=lambda x: -x[0])
    for item in items:
        if item[1] == "tri":
            dr.polygon(item[2], fill=item[3] + (255,))
        elif item[1] == "edge":
            dr.line([item[2], item[3]], fill=INK + (255,), width=item[4])
        else:
            # soft contact shadow
            sw = char_h * 0.34
            shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
            ImageDraw.Draw(shadow).ellipse(
                [feet2d[0][0] - sw, feet2d[0][1] - sw * 0.16,
                 feet2d[0][0] + sw, feet2d[0][1] + sw * 0.16], fill=(0, 0, 0, 150))
            img.paste(Image.alpha_composite(img.convert("RGBA"),
                      shadow.filter(ImageFilter.GaussianBlur(18))).convert("RGB"), (0, 0))
            dr = ImageDraw.Draw(img, "RGBA")
            sprite = draw_presenter(t, char_h)
            img.paste(sprite, (int(feet2d[0][0] - sprite.width / 2),
                               int(feet2d[0][1] - sprite.height)), sprite)
            dr = ImageDraw.Draw(img, "RGBA")

    # glow: shield halo + lamp pools
    glow = Image.new("RGB", (W, H), (0, 0, 0))
    gd = ImageDraw.Draw(glow)
    sp, _ = project(sc); sx, sy = sp[0]; r = 360 * pulse
    gd.ellipse([sx - r, sy - r, sx + r, sy + r], fill=(110, 14, 20))
    for lp in lamp_pts:
        pp, _ = project(np.array(lp)); lx, ly = pp[0]
        gd.ellipse([lx - 200, ly - 60, lx + 200, ly + 330], fill=(52, 38, 10))
    glow = glow.filter(ImageFilter.GaussianBlur(90))
    img = Image.fromarray(np.clip(np.asarray(img, float) + np.asarray(glow, float), 0, 255).astype(np.uint8))
    vig = Image.new("L", (W, H), 0)
    ImageDraw.Draw(vig).ellipse([-W*0.35, -H*0.25, W*1.35, H*1.25], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(180))
    img = Image.composite(img, Image.new("RGB", (W, H), (2, 4, 10)), vig)
    img.save(os.path.join(OUT, f"f{idx:04d}.png"))
    return idx

if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    with Pool(4) as pool:
        for done in pool.imap_unordered(render_frame, range(NFRAMES)):
            if done % 30 == 0:
                print(f"frame {done}/{NFRAMES}", flush=True)
    print("done", NFRAMES)
