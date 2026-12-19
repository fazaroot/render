#!/usr/bin/env python3
"""TEST3D Presenter - code-rendered 3D proof-of-look for Faza Clips.
Pure numpy + PIL software 3D renderer (no Blender, no AI video).
Public-repo safe: no tokens/secrets. Output frames -> ffmpeg MP4.
"""
import math, os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from multiprocessing import Pool

W, H, FPS, DUR = 1080, 1920, 30, 6.0
NFRAMES = int(FPS * DUR)
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "frames")

# ---------- math helpers ----------
def rot_x(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[1,0,0],[0,c,-s],[0,s,c]], float)
def rot_y(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c,0,s],[0,1,0],[-s,0,c]], float)
def rot_z(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c,-s,0],[s,c,0],[0,0,1]], float)
def xf(pts, R=None, t=(0,0,0), scale=1.0):
    p = np.asarray(pts, float) * scale
    if R is not None:
        p = p @ R.T
    return p + np.array(t, float)

# ---------- mesh builders: return (verts Nx3, faces Mx3) ----------
def sphere(r=1.0, nu=20, nv=14):
    verts, faces = [], []
    for j in range(nv + 1):
        phi = math.pi * j / nv
        for i in range(nu):
            th = 2 * math.pi * i / nu
            verts.append([r*math.sin(phi)*math.cos(th), r*math.cos(phi), r*math.sin(phi)*math.sin(th)])
    for j in range(nv):
        for i in range(nu):
            a = j*nu + i; b = j*nu + (i+1) % nu; c = (j+1)*nu + i; d = (j+1)*nu + (i+1) % nu
            faces.append([a, c, b]); faces.append([b, c, d])
    return np.array(verts), np.array(faces)

def cylinder(r=0.2, h=1.0, n=14, cap=True):
    verts, faces = [], []
    for y in (-h/2, h/2):
        for i in range(n):
            th = 2*math.pi*i/n
            verts.append([r*math.cos(th), y, r*math.sin(th)])
    for i in range(n):
        a, b = i, (i+1) % n
        faces.append([a, b, a+n]); faces.append([b, b+n, a+n])
    if cap:
        ct, cb = len(verts), len(verts)+1
        verts.append([0, h/2, 0]); verts.append([0, -h/2, 0])
        for i in range(n):
            a, b = i, (i+1) % n
            faces.append([ct, a+n, b+n]); faces.append([cb, b, a])
    return np.array(verts), np.array(faces)

def cone(r=0.5, h=1.0, n=18):
    verts = [[r*math.cos(2*math.pi*i/n), -h/2, r*math.sin(2*math.pi*i/n)] for i in range(n)]
    verts.append([0, h/2, 0]); verts.append([0, -h/2, 0])
    faces = []
    for i in range(n):
        a, b = i, (i+1) % n
        faces.append([a, b, n]); faces.append([n+1, b, a])
    return np.array(verts, float), np.array(faces)

def box(sx=1, sy=1, sz=1):
    x, y, z = sx/2, sy/2, sz/2
    v = np.array([[-x,-y,-z],[x,-y,-z],[x,y,-z],[-x,y,-z],[-x,-y,z],[x,-y,z],[x,y,z],[-x,y,z]], float)
    f = np.array([[0,1,2],[0,2,3],[5,4,7],[5,7,6],[4,0,3],[4,3,7],[1,5,6],[1,6,2],[3,2,6],[3,6,7],[4,5,1],[4,1,0]])
    return v, f

def shield_mesh(depth=0.16):
    # shield outline in XY, extruded in Z
    pts = [(-0.62,0.72),(-0.62,0.05),(-0.45,-0.45),(0,-0.85),(0.45,-0.45),(0.62,0.05),(0.62,0.72),(0.3,0.88),(-0.3,0.88)]
    n = len(pts)
    verts = [[x, y, depth/2] for x, y in pts] + [[x, y, -depth/2] for x, y in pts]
    faces = []
    # front/back fan around centroid
    cf, cb = len(verts), len(verts)+1
    verts.append([0, 0.05, depth/2]); verts.append([0, 0.05, -depth/2])
    for i in range(n):
        a, b = i, (i+1) % n
        faces.append([cf, a, b]); faces.append([cb, b+n, a+n])
        faces.append([a, a+n, b+n]); faces.append([a, b+n, b])
    return np.array(verts, float), np.array(faces)

SPHERE = sphere(1.0, 22, 16)
SPHERE_SM = sphere(1.0, 14, 10)

def limb(p0, p1, r):
    """cylinder between two points"""
    p0, p1 = np.array(p0, float), np.array(p1, float)
    d = p1 - p0; L = np.linalg.norm(d); d = d / L
    # rotation from +Y to d
    y = np.array([0,1,0], float)
    axis = np.cross(y, d); s = np.linalg.norm(axis); c = float(np.dot(y, d))
    if s < 1e-6:
        R = np.eye(3) if c > 0 else rot_x(math.pi)
    else:
        axis = axis / s
        K = np.array([[0,-axis[2],axis[1]],[axis[2],0,-axis[0]],[-axis[1],axis[0],0]])
        R = np.eye(3) + s*K + (1-c)*(K @ K)
    v, f = cylinder(r, L, 12)
    return xf(v, R, (p0+p1)/2), f

def smooth(a, b, x):
    t = min(1.0, max(0.0, (x-a)/(b-a)))
    return t*t*(3-2*t)

# ---------- scene ----------
def build_scene(t):
    """returns list of (verts, faces, base_color, emissive)"""
    objs = []
    # animation params
    bob = 0.05*math.sin(t*2.2)
    step_back = 0.45*smooth(3.6, 4.1, t) - 0.3*smooth(5.0, 5.6, t)  # react then return
    px, pz = -0.55, -step_back           # presenter position
    py = bob
    head_tilt = 0.28*smooth(3.6, 4.0, t) - 0.18*smooth(5.0, 5.6, t)
    # right arm: wave 0-2s, point 2.2-5.5s
    wave = 1 - smooth(1.8, 2.3, t)
    point = smooth(2.0, 2.5, t)
    shoulder_r = np.array([px+0.52, 1.78+py, pz])
    wave_hand = shoulder_r + np.array([0.35+0.28*math.sin(t*9), 0.85, 0.1])
    point_hand = shoulder_r + np.array([1.05, 0.28, 0.25])
    hand_r = wave_hand*wave + point_hand*point + shoulder_r*(1-wave-point)*0 + (wave_hand if wave+point < 1 else 0)
    if wave + point < 1:
        hand_r = wave_hand*wave + point_hand*point + (shoulder_r+np.array([0.3,-0.75,0.05]))*(1-wave-point)
    elbow_r = (shoulder_r + hand_r)/2 + np.array([0.08, -0.12, 0.12])
    shoulder_l = np.array([px-0.52, 1.78+py, pz])
    hand_l = shoulder_l + np.array([-0.32, -0.8+0.06*math.sin(t*2.2), 0.08])
    elbow_l = (shoulder_l + hand_l)/2 + np.array([-0.1, -0.05, 0.1])

    HOOD = (38, 52, 92); HOOD_D = (26, 36, 68); SKIN = (242, 196, 160)
    BODY = (24, 110, 120); BODY_D = (16, 78, 88); PANTS = (40, 44, 66)
    # legs + shoes
    for sgn in (-1, 1):
        hip = np.array([px+0.22*sgn, 0.95+py*0.4, pz])
        foot = np.array([px+0.26*sgn, 0.10, pz+0.06+ (0.22*step_back if sgn > 0 else 0)])
        v, f = limb(hip, foot, 0.16); objs.append((v, f, PANTS, 0))
        v, f = box(0.26, 0.14, 0.46); objs.append((xf(v, None, foot+np.array([0,-0.02,0.1])), f, (230,230,235), 0))
    # torso (capsule-ish: cylinder + spheres)
    v, f = cylinder(0.5, 0.85, 18); objs.append((xf(v, None, (px, 1.42+py, pz)), f, BODY, 0))
    v, f = SPHERE; objs.append((xf(v, None, (px, 1.85+py, pz), 0.5), f, BODY, 0))
    v, f = SPHERE; objs.append((xf(v, None, (px, 1.0+py, pz), 0.48), f, BODY_D, 0))
    # zipper stripe
    v, f = box(0.07, 0.8, 0.06); objs.append((xf(v, None, (px, 1.45+py, pz+0.5)), f, (240, 200, 60), 0))
    # arms
    for sh, el, ha in ((shoulder_r, elbow_r, hand_r), (shoulder_l, elbow_l, hand_l)):
        v, f = limb(sh, el, 0.15); objs.append((v, f, BODY, 0))
        v, f = limb(el, ha, 0.12); objs.append((v, f, BODY_D, 0))
        v, f = SPHERE_SM; objs.append((xf(v, None, ha, 0.16), f, SKIN, 0))
    # head + hood
    head_c = np.array([px, 2.42+py, pz+0.05])
    Rh = rot_z(head_tilt) @ rot_y(0.35*point - 0.1)
    v, f = SPHERE; objs.append((xf(v, Rh, head_c, 0.42), f, SKIN, 0))
    # hood shell: bigger sphere offset back/up + cone peak
    v, f = SPHERE; objs.append((xf(v, Rh, head_c+np.array([0,0.14,-0.30]), 0.56), f, HOOD, 0))
    v, f = cone(0.42, 0.62, 18); objs.append((xf(v, Rh @ rot_x(-0.5), head_c+np.array([0,0.52,-0.3])), f, HOOD_D, 0))
    # eyes (look toward shield when pointing, wide when reacting)
    eye_y = 0.06; eye_r = 0.055 + 0.03*smooth(3.6, 4.0, t)
    for sgn in (-1, 1):
        e = head_c + (Rh @ np.array([0.16*sgn, eye_y, 0.40]))
        v, f = SPHERE_SM; objs.append((xf(v, None, e, eye_r), f, (20,20,28), 0))
    # mouth: small dark box, opens on react
    mo = 0.05 + 0.11*smooth(3.6, 4.0, t)*(1-smooth(5.0, 5.6, t))
    m = head_c + (Rh @ np.array([0, -0.20, 0.40]))
    v, f = box(0.16, mo, 0.04); objs.append((xf(v, Rh, m), f, (90, 40, 40), 0))

    # ---- warning shield hologram ----
    pulse = 1 + 0.10*math.sin(t*5) + 0.35*math.exp(-((t-3.8)**2)/0.08)
    sc = np.array([1.35, 2.05+0.14*math.sin(t*1.8), 0.15])
    Rs = rot_y(0.35*math.sin(t*1.3))
    v, f = shield_mesh(); objs.append((xf(v, Rs, sc, 1.05*pulse), f, (220, 38, 48), 0.75))
    # inner shield lighter
    v, f = shield_mesh(0.05); objs.append((xf(v, Rs, sc+np.array([0,0,0.10]), 0.82*pulse), f, (255, 92, 92), 0.9))
    # exclamation
    v, f = box(0.17, 0.62, 0.08); objs.append((xf(v, Rs, sc+ (Rs @ np.array([0,0.22,0.22]))), f, (255,255,255), 1.0))
    v, f = SPHERE_SM; objs.append((xf(v, None, sc+(Rs @ np.array([0,-0.34,0.22])), 0.11), f, (255,255,255), 1.0))
    return objs, sc, pulse

def render_frame(idx):
    t = idx / FPS
    # camera: orbit + push-in
    ang = math.radians(-20 + 34*smooth(0, DUR, t))
    dist = 8.4 - 1.9*smooth(0, DUR, t)
    cam = np.array([dist*math.sin(ang), 2.6-0.5*smooth(0, DUR, t), dist*math.cos(ang)])
    target = np.array([0.1, 1.55, 0])
    fwd = target - cam; fwd /= np.linalg.norm(fwd)
    right = np.cross(fwd, [0,1,0]); right /= np.linalg.norm(right)
    up = np.cross(right, fwd)
    F = 1500.0
    def project(pts):
        d = pts - cam
        x = d @ right; y = d @ up; z = d @ fwd
        z = np.maximum(z, 0.1)
        return np.stack([W/2 + F*x/z, H/2 - F*y/z], 1), z

    img = Image.new("RGB", (W, H), (8, 12, 26))
    dr = ImageDraw.Draw(img, "RGBA")
    # backdrop gradient bands + glowing wall panels
    for i in range(24):
        yy = H*i//24
        dr.rectangle([0, yy, W, yy+H//24+1], fill=(8+ i//3, 12+i//2, 26+i))
    panels = [(-3.4,2.6,-3.5,1.6,1.0),(3.6,2.9,-3.5,1.8,1.1),(0.2,3.6,-4.0,2.2,0.8),(-3.8,1.0,-3.0,1.2,0.7),(3.9,1.1,-3.0,1.2,0.7)]
    for (x,y,z,w,h) in panels:
        corners = np.array([[x-w/2,y-h/2,z],[x+w/2,y-h/2,z],[x+w/2,y+h/2,z],[x-w/2,y+h/2,z]])
        p2, _ = project(corners)
        dr.polygon([tuple(p) for p in p2], fill=(14, 34, 58, 255), outline=(40, 140, 190, 255), width=3)
        for k in range(1, 4):  # fake data bars (abstract, no text)
            bw = w*(0.25+0.18*((k*7+int(x*10)) % 3))
            bar = np.array([[x-w/2+0.12, y+h/2-k*h/4-0.09, z+0.01],[x-w/2+0.12+bw, y+h/2-k*h/4-0.09, z+0.01],
                            [x-w/2+0.12+bw, y+h/2-k*h/4+0.09, z+0.01],[x-w/2+0.12, y+h/2-k*h/4+0.09, z+0.01]])
            p2, _ = project(bar)
            dr.polygon([tuple(p) for p in p2], fill=(30, 170, 210, 200))
    # floor grid
    for gx in range(-6, 7):
        pts = np.array([[gx, 0, -4],[gx, 0, 5]], float); p2, _ = project(pts)
        dr.line([tuple(p2[0]), tuple(p2[1])], fill=(26, 90, 130, 255), width=2)
    for gz in range(-4, 6):
        pts = np.array([[-6, 0, gz],[6, 0, gz]], float); p2, _ = project(pts)
        dr.line([tuple(p2[0]), tuple(p2[1])], fill=(26, 90, 130, 255), width=2)

    objs, sc, pulse = build_scene(t)
    # collect triangles
    tris = []  # (depth, poly2d, color)
    light = np.array([-0.45, 0.8, 0.65]); light /= np.linalg.norm(light)
    for verts, faces, color, emissive in objs:
        p2, z = project(verts)
        tri_v = verts[faces]
        n = np.cross(tri_v[:,1]-tri_v[:,0], tri_v[:,2]-tri_v[:,0])
        nl = np.linalg.norm(n, axis=1); nl[nl == 0] = 1
        n = n / nl[:, None]
        shade = 0.38 + 0.72*np.clip(n @ light, 0, 1)
        shade = shade*(1-emissive) + emissive*1.05
        depth = z[faces].mean(1)
        for i in range(len(faces)):
            c = tuple(int(min(255, color[k]*shade[i])) for k in range(3))
            tris.append((depth[i], [tuple(p2[j]) for j in faces[i]], c))
    tris.sort(key=lambda x: -x[0])
    for _, poly, c in tris:
        dr.polygon(poly, fill=c+(255,))

    # glow pass: shield halo + floor reflection blob
    glow = Image.new("RGB", (W, H), (0,0,0))
    gd = ImageDraw.Draw(glow)
    sp, _ = project(sc[None, :]); sx, sy = sp[0]
    r = 340*pulse
    gd.ellipse([sx-r, sy-r, sx+r, sy+r], fill=(120, 16, 22))
    pp, _ = project(np.array([[-0.55, 0.02, 0]])); 
    gd.ellipse([pp[0][0]-260, pp[0][1]-60, pp[0][0]+260, pp[0][1]+60], fill=(10, 40, 60))
    glow = glow.filter(ImageFilter.GaussianBlur(90))
    img = Image.fromarray(np.clip(np.asarray(img, float) + np.asarray(glow, float), 0, 255).astype(np.uint8))
    # vignette
    vig = Image.new("L", (W, H), 0)
    ImageDraw.Draw(vig).ellipse([-W*0.35, -H*0.25, W*1.35, H*1.25], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(180))
    black = Image.new("RGB", (W, H), (2, 4, 10))
    img = Image.composite(img, black, vig)
    img.save(os.path.join(OUT, f"f{idx:04d}.png"))
    return idx

if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    with Pool(4) as pool:
        for done in pool.imap_unordered(render_frame, range(NFRAMES)):
            if done % 30 == 0:
                print(f"frame {done}/{NFRAMES}", flush=True)
    print("done", NFRAMES)
