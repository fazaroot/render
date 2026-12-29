import bpy, math, os
from mathutils import Vector, Matrix, Quaternion

# Blender test v4: anime VTuber-style CC0 character (VRoid HairSample_Male by
# pixiv, CC0, embedded licenseName=CC0; official VRoid FAQ lists
# HairSample_Male as CC0). Procedural walk cycle on the humanoid rig,
# Workbench TEXTURE render, bright room, closer camera.
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_3D_RAW.mp4"))
ANIM = os.path.abspath(os.environ["ANIM"])
MODEL = os.path.abspath(os.environ["MODEL"])
TIMINGS = os.environ.get("TIMINGS", "")
PREVIEW = os.environ.get("PREVIEW", "") == "1"
# narration timings (Ardi): DUR, WORD s e line text, MOUTH per-frame RMS
DUR, WORDS, MOUTH = 68.0, [], []
if TIMINGS and os.path.exists(TIMINGS):
    for line in open(TIMINGS):
        q = line.split()
        if not q: continue
        if q[0] == "DUR": DUR = float(q[1])
        elif q[0] == "WORD": WORDS.append((float(q[1]), float(q[2]), int(q[3]), q[4]))
        elif q[0] == "MOUTH": MOUTH = [float(x) for x in q[1:]]
FRAMES = int(DUR * 30)
WALK_END = 75
print("DUR", DUR, "FRAMES", FRAMES, "WORDS", len(WORDS), "MOUTH", len(MOUTH))

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.frame_start, sc.frame_end = 1, FRAMES
sc.render.fps = 30
sc.render.resolution_x, sc.render.resolution_y = 720, 1280  # upscale saat composite
sc.render.resolution_percentage = 100
try:
    sc.render.image_settings.media_type = 'VIDEO'
except Exception:
    pass
sc.render.image_settings.file_format = 'FFMPEG'
sc.render.ffmpeg.format = 'MPEG4'
sc.render.ffmpeg.codec = 'H264'
sc.render.ffmpeg.constant_rate_factor = 'MEDIUM'
sc.render.filepath = OUT
sc.view_settings.view_transform = 'Standard'
sc.render.engine = 'BLENDER_WORKBENCH'
sh = sc.display.shading
sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'
sh.show_shadows = True; sh.show_cavity = False
sh.cavity_type = 'BOTH'
sh.studiolight_rotate_z = 0.6
sh.background_type = 'WORLD'
if hasattr(sh, "studiolight_intensity"):
    try: sh.studiolight_intensity = 1.8
    except Exception: pass
sc.display.render_aa = 'FXAA'
world = bpy.data.worlds.new("W"); sc.world = world
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (1.0, 0.97, 0.88, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 1.0

def mat(name, rgb):
    img = bpy.data.images.new(name + "_tex", 4, 4)
    img.pixels = (list(rgb) + [1.0]) * 16
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree
    bs = nt.nodes["Principled BSDF"]
    bs.inputs["Base Color"].default_value = (*rgb, 1)
    tex = nt.nodes.new("ShaderNodeTexImage"); tex.image = img
    nt.links.new(tex.outputs["Color"], bs.inputs["Base Color"])
    nt.nodes.active = tex
    m.diffuse_color = (*rgb, 1)
    return m

CREAM=mat("cream",(1.0,0.97,0.88)); WALL=mat("wall",(1.0,0.94,0.80))
CORAL=mat("coral",(1.0,0.30,0.34)); MINT=mat("mint",(0.25,0.92,0.65))
SKY=mat("sky",(0.35,0.75,1.0)); GOLD=mat("gold",(1.0,0.80,0.25))
WHITE=mat("white",(1,1,1)); WOOD=mat("wood",(0.85,0.60,0.38))
GREEN=mat("green",(0.25,0.80,0.40)); PANE=mat("pane",(0.75,0.93,1.0))
FLOOR=mat("floor",(1.0,0.86,0.62))

def box(name, loc, scale, material, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cube_add(location=loc, rotation=rot)
    o=bpy.context.object; o.name=name; o.dimensions=scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if material: o.data.materials.append(material)
    return o

def sphere(name, loc, scale, material):
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, segments=20, ring_count=12)
    o=bpy.context.object; o.name=name; o.scale=scale
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    return o

def cyl(name, loc, radius, depth, material, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cylinder_add(location=loc, radius=radius, depth=depth, rotation=rot, vertices=28)
    o=bpy.context.object; o.name=name
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    return o

# ---- Room: toko teknologi / ruang pamer kacamata (sesuai judul edukasi) ----
BLACK=mat("black",(0.16,0.16,0.20)); TEAL=mat("teal",(0.10,0.65,0.62))
PINKM=mat("pinkm",(1.0,0.55,0.70)); LAVM=mat("lavm",(0.72,0.66,0.98))
box("floor",(0,0.6,-0.05),(12,7.5,0.1),FLOOR)
for i in range(-5,6):
    box(f"plank{i}",(i*1.05,0.6,0.005),(0.03,7.5,0.01),WOOD)
box("backwall",(0,3.3,3.4),(12,0.2,7.2),WALL)
box("leftwall",(-5.4,0.6,3.4),(0.2,7.5,7.2),mat("wall2",(0.98,0.90,0.76)))
box("rightwall",(5.4,0.6,3.4),(0.2,7.5,7.2),mat("wall3",(0.96,0.92,0.82)))
box("skirt",(0,3.15,0.12),(12,0.08,0.24),WHITE)
cyl("rug",(0,0.1,0.02),1.5,0.04,TEAL)
cyl("rug2",(0,0.1,0.045),1.15,0.02,CREAM)

def glasses(name, cx, cy, cz, gsc, material, yaw=0.0):
    """Sepasang kacamata: dua frame torus + lensa + jembatan + gagang."""
    grp = bpy.data.objects.new(name, None)
    sc.collection.objects.link(grp)
    grp.location = (cx, cy, cz); grp.rotation_euler = (0, 0, yaw)
    parts = []
    for sx in (-1, 1):
        bpy.ops.mesh.primitive_torus_add(location=(sx*0.11*gsc, 0, 0),
            rotation=(math.radians(90), 0, 0),
            major_radius=0.095*gsc, minor_radius=0.016*gsc,
            major_segments=20, minor_segments=8)
        t = bpy.context.object; t.scale = (1.0, 0.82, 1.0)
        t.data.materials.append(material); parts.append(t)
        bpy.ops.mesh.primitive_circle_add(location=(sx*0.11*gsc, 0.004, 0),
            rotation=(math.radians(90), 0, 0),
            radius=0.088*gsc, vertices=20, fill_type='NGON')
        lens = bpy.context.object; lens.scale = (1.0, 0.82, 1.0)
        lens.data.materials.append(PANE); parts.append(lens)
        # gagang ke belakang
        g = box(name+"_temple", (sx*0.205*gsc, 0.13*gsc, 0.02*gsc),
                (0.02*gsc, 0.26*gsc, 0.02*gsc), material)
        parts.append(g)
    b = box(name+"_bridge", (0, 0, 0.03*gsc), (0.07*gsc, 0.02*gsc, 0.02*gsc), material)
    parts.append(b)
    for o in parts:
        o.parent = grp
    return grp

FRAME_COLS = [CORAL, TEAL, GOLD, SKY, PINKM, BLACK, MINT, LAVM]
# rak etalase kiri-kanan di dinding belakang, deretan kacamata warna-warni
for side, sx in (("L", -1.95), ("R", 1.95)):
    box(f"shelf_back{side}", (sx, 3.05, 1.62), (2.1, 0.14, 2.5), WHITE)
    for lvl, z in enumerate((0.78, 1.38, 1.98, 2.58)):
        box(f"shelf{side}{lvl}", (sx, 2.82, z), (2.0, 0.5, 0.07), WOOD)
        for i in range(4):
            gx = sx - 0.72 + i * 0.48
            glasses(f"spec{side}{lvl}_{i}", gx, 2.78, z + 0.17, 0.92,
                    FRAME_COLS[(lvl * 4 + i + (0 if side == "L" else 3)) % 8])
            box(f"stand{side}{lvl}_{i}", (gx, 2.86, z + 0.07), (0.05, 0.05, 0.14), GOLD)
# poster kiri-kanan atas dengan ikon kacamata besar
for side, sx, bgc in (("L", -3.55, SKY), ("R", 3.55, PINKM)):
    box(f"poster_frame{side}", (sx, 3.14, 2.45), (1.35, 0.1, 1.7), WOOD)
    box(f"poster{side}", (sx, 3.07, 2.45), (1.18, 0.05, 1.53), bgc)
    glasses(f"poster_spec{side}", sx, 3.0, 2.62, 1.9, WHITE)
    box(f"poster_bar{side}", (sx, 3.02, 1.95), (0.85, 0.04, 0.13), WHITE)
    box(f"poster_bar2{side}", (sx, 3.02, 1.76), (0.62, 0.04, 0.09), CREAM)
# meja display / etalase kaca kiri-kanan depan.
# FIX 2026-12-30 (user: karakter nembus meja): meja digeser keluar + ke
# belakang. Sisi dalam meja sekarang x=+-0.75, sisi depan y=0.575, jadi
# lorong tengah selebar 1.5 m bebas untuk jalur jalan karakter.
COUNTERS = []  # (x_min, x_max, y_min, y_max) untuk cek tabrakan jalur
for side, sx in (("L", -1.85), ("R", 1.85)):
    box(f"counter{side}", (sx, 1.05, 0.42), (2.2, 0.95, 0.84), WHITE)
    box(f"counter_top{side}", (sx, 1.05, 0.88), (2.3, 1.05, 0.07), PANE)
    box(f"counter_trim{side}", (sx, 0.59, 0.62), (2.2, 0.05, 0.16), CORAL if side == "L" else TEAL)
    COUNTERS.append((sx - 1.15, sx + 1.15, 1.05 - 0.525, 1.05 + 0.525))
    for i in range(3):
        gx = sx - 0.66 + i * 0.66
        glasses(f"counter_spec{side}{i}", gx, 0.93, 1.06, 1.05,
                FRAME_COLS[(i * 3 + (1 if side == "L" else 5)) % 8])
        cyl(f"counter_stand{side}{i}", (gx, 1.05, 0.97), 0.035, 0.12, GOLD)
# kacamata AI hero di stand kiri karakter, di depan sudut meja, berputar pelan
HERO_X, HERO_Y = -0.78, 0.02
cyl("hero_pole", (HERO_X, HERO_Y, 0.55), 0.035, 1.1, GOLD)
cyl("hero_base", (HERO_X, HERO_Y, 0.04), 0.22, 0.08, TEAL)
hero = glasses("hero_ai_glasses", HERO_X, HERO_Y, 1.18, 1.25, BLACK)
sphere("hero_cam", (HERO_X + 0.24, HERO_Y - 0.07, 1.23), (0.045, 0.045, 0.045), CORAL)
# lampu gantung + tanaman sudut
for sx in (-1.7, 1.7):
    cyl(f"pend_cord{sx}", (sx, 1.6, 3.6), 0.015, 1.0, BLACK)
    bpy.ops.mesh.primitive_cone_add(location=(sx, 1.6, 3.02), radius1=0.34, radius2=0.15, depth=0.36, vertices=24)
    shade = bpy.context.object; shade.name = f"pend_shade{sx}"
    shade.data.materials.append(GOLD)
    sphere(f"pend_bulb{sx}", (sx, 1.6, 2.86), (0.09, 0.09, 0.09), mat(f"bulb{sx}", (1.0, 0.92, 0.62)))
cyl("pot", (-4.5, 0.4, 0.28), 0.3, 0.56, CORAL)
sphere("plant", (-4.5, 0.4, 1.05), (0.45, 0.45, 0.55), GREEN)
cyl("pot2", (4.5, 0.4, 0.28), 0.3, 0.56, TEAL)
sphere("plant2", (4.5, 0.4, 1.05), (0.45, 0.45, 0.55), GREEN)

# ---- Import CC0 anime character (VRM = glTF binary, imported as .glb) ----
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=MODEL)
imported = [o for o in bpy.data.objects if o not in before]
print("IMPORTED:", [(o.name, o.type) for o in imported])
arm = next((o for o in imported if o.type == 'ARMATURE'), None)
assert arm, "no armature in model"
print("ARM matrix_world:\n", arm.matrix_world)
print("BONES:", [b.name for b in arm.data.bones][:80])

# Alpha-friendly materials for hair/eyelash textures in Workbench
for m in bpy.data.materials:
    try:
        m.surface_render_method = 'BLENDED'
    except Exception:
        pass
    try:
        m.use_backface_culling = False
    except Exception:
        pass

for o in imported:
    if o.name.startswith("Icosphere"):
        o.hide_render = True; o.hide_viewport = True
        print("HIDDEN non-character mesh:", o.name)
root = bpy.data.objects.new("RigRoot", None)
sc.collection.objects.link(root)
for o in [o for o in imported if o.parent is None]:
    o.parent = root
bpy.context.view_layer.update()
mins = Vector((1e9,)*3); maxs = Vector((-1e9,)*3)
for o in imported:
    if o.type == 'MESH' and not o.hide_render:
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            mins = Vector(map(min, mins, w)); maxs = Vector(map(max, maxs, w))
height = maxs.z - mins.z
print("BBOX min", tuple(mins), "max", tuple(maxs), "height", height)
s = 1.72 / height if height > 0 else 1.0
root.scale = (s, s, s)
root.location = (0, 0, -mins.z * s)
bpy.context.view_layer.update()

# ---- Import Quaternius UAL1 (CC0) animation rig ----
before2 = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=ANIM)
src_objs = [o for o in bpy.data.objects if o not in before2]
src = next((o for o in src_objs if o.type == 'ARMATURE'), None)
assert src, "no source armature"
for o in src_objs:
    o.hide_render = True; o.hide_viewport = True
print("SRC BONES:", [b.name for b in src.data.bones])
print("ACTIONS:", [a.name for a in bpy.data.actions])
if not src.animation_data:
    src.animation_data_create()

def axes(armature, hips, neck, ua_l, ua_r, foot, toe):
    def h(n): return armature.data.bones[n].head_local.copy()
    up = (h(neck) - h(hips)).normalized()
    left = (h(ua_l) - h(ua_r)).normalized()
    left = (left - up * left.dot(up)).normalized()
    fwd = left.cross(up).normalized()
    if (h(toe) - h(foot)).normalized().dot(fwd) < 0:
        fwd = -fwd; left = up.cross(fwd).normalized()
    return left, up, fwd

t_left, t_up, t_fwd = axes(arm, "J_Bip_C_Hips", "J_Bip_C_Neck",
    "J_Bip_L_UpperArm", "J_Bip_R_UpperArm", "J_Bip_L_Foot", "J_Bip_L_ToeBase")
s_left, s_up, s_fwd = axes(src, "pelvis", "neck_01",
    "upperarm_l", "upperarm_r", "foot_l", "ball_l")
print("T AXES", tuple(t_left), tuple(t_up), tuple(t_fwd))
print("S AXES", tuple(s_left), tuple(s_up), tuple(s_fwd))
# Matrix mapping source armature-space vectors to target armature-space
Bt = Matrix((t_left, t_up, t_fwd)).transposed()
Bs = Matrix((s_left, s_up, s_fwd)).transposed()
M = Bt @ Bs.inverted()
Mq = M.to_quaternion()
print("M det", M.determinant())

MAP = {
 "pelvis": "J_Bip_C_Hips",
 "spine_01": "J_Bip_C_Spine",
 "spine_02": "J_Bip_C_Chest",
 "neck_01": "J_Bip_C_Neck",
 "Head": "J_Bip_C_Head",
}
if "J_Bip_C_UpperChest" in arm.data.bones:
    MAP["spine_03"] = "J_Bip_C_UpperChest"
for sl, tl in (("l", "L"), ("r", "R")):
    MAP[f"clavicle_{sl}"] = f"J_Bip_{tl}_Shoulder"
    MAP[f"upperarm_{sl}"] = f"J_Bip_{tl}_UpperArm"
    MAP[f"lowerarm_{sl}"] = f"J_Bip_{tl}_LowerArm"
    MAP[f"hand_{sl}"] = f"J_Bip_{tl}_Hand"
    MAP[f"thigh_{sl}"] = f"J_Bip_{tl}_UpperLeg"
    MAP[f"calf_{sl}"] = f"J_Bip_{tl}_LowerLeg"
    MAP[f"foot_{sl}"] = f"J_Bip_{tl}_Foot"
    MAP[f"ball_{sl}"] = f"J_Bip_{tl}_ToeBase"
MAP = {k: v for k, v in MAP.items() if k in src.data.bones and v in arm.data.bones}
print("MAP:", MAP)

rest_rot = {b.name: b.matrix_local.to_quaternion() for b in arm.data.bones}
parent_name = {b.name: (b.parent.name if b.parent else None) for b in arm.data.bones}
src_rest_rot = {b.name: b.matrix_local.to_quaternion() for b in src.data.bones}
src_rest_head = {b.name: b.head_local.copy() for b in src.data.bones}
for pb in arm.pose.bones:
    pb.rotation_mode = 'QUATERNION'

# height ratio for hips translation
def leg_len(armature, hips, foot):
    return (armature.data.bones[hips].head_local - armature.data.bones[foot].head_local).length
hscale = leg_len(arm, "J_Bip_C_Hips", "J_Bip_L_Foot") / leg_len(src, "pelvis", "foot_l")
print("HSCALE", hscale)

def action_fcurves(act):
    out = []
    print("ACT", act.name, "slots", [getattr(x, "name", str(x)) for x in getattr(act, "slots", [])])
    for layer in getattr(act, "layers", []):
        for strip in layer.strips:
            print(" STRIP", type(strip).__name__, [a for a in dir(strip) if "channel" in a.lower() or "fcurve" in a.lower()])
            bags = []
            if hasattr(strip, "channelbags"):
                try: bags = list(strip.channelbags)
                except Exception as e: print("  channelbags err", e)
            if hasattr(strip, "channelbag"):
                try:
                    cb = strip.channelbag
                    print("  channelbag", cb, type(cb).__name__ if cb else None)
                    if cb: bags.append(cb)
                except Exception as e: print("  channelbag err", e)
            for bag in bags:
                print("  BAG", type(bag).__name__, [a for a in dir(bag) if not a.startswith("_")][:20])
                try:
                    fcs = list(bag.fcurves)
                    print("   fcurves", len(fcs))
                    out += fcs
                except Exception as e:
                    print("   bag fcurves err", e)
    if not out:
        out = list(getattr(act, "fcurves", []))
    return out

FCACHE = {}
def sample(action_name, frame_float):
    act = bpy.data.actions.get(action_name)
    assert act, f"missing action {action_name}"
    if action_name not in FCACHE:
        fc = {}
        for f in action_fcurves(act):
            fc[(f.data_path, f.array_index)] = f
        FCACHE[action_name] = fc
        print("FCURVES", action_name, len(fc), "range", tuple(act.frame_range))
    fc = FCACHE[action_name]
    f0, f1 = act.frame_range
    dur = max(1.0, f1 - f0)
    ff = f0 + ((frame_float - 1) % dur)
    def basis_quat(bname):
        vals = []
        for i in range(4):
            f = fc.get((f'pose.bones["{bname}"].rotation_quaternion', i))
            vals.append(f.evaluate(ff) if f else (1.0 if i == 0 else 0.0))
        q = Quaternion(vals)
        return q.normalized() if q.magnitude > 1e-6 else Quaternion()
    def basis_loc(bname):
        vals = []
        for i in range(3):
            f = fc.get((f'pose.bones["{bname}"].location', i))
            vals.append(f.evaluate(ff) if f else 0.0)
        return Vector(vals)
    # compose source pose orientations in armature space
    pose_rot = {}
    pose_pos = {}
    def compose(bname):
        if bname in pose_rot:
            return pose_rot[bname], pose_pos[bname]
        bone = src.data.bones[bname]
        rest = bone.matrix_local
        if bone.parent:
            pr, pp = compose(bone.parent.name)
            rel = bone.parent.matrix_local.inverted() @ rest
            rot = pr @ rel.to_quaternion() @ basis_quat(bname)
            pos = pp + pr @ (rel.translation + basis_loc(bname))
        else:
            rot = rest.to_quaternion() @ basis_quat(bname)
            pos = rest.translation + basis_loc(bname)
        pose_rot[bname], pose_pos[bname] = rot, pos
        return rot, pos
    A = {}
    for sname, tname in MAP.items():
        rot, _ = compose(sname)
        delta = rot @ src_rest_rot[sname].inverted()
        A[tname] = Mq @ delta @ Mq.inverted()
    if frame_float in (1, 20):
        print("SAMPLE", action_name, frame_float,
              "upperarm_l delta deg", math.degrees((compose("upperarm_l")[0] @ src_rest_rot["upperarm_l"].inverted()).angle),
              "thigh_l delta deg", math.degrees((compose("thigh_l")[0] @ src_rest_rot["thigh_l"].inverted()).angle))
    _, pelvis_pos = compose("pelvis")
    off = M @ ((pelvis_pos - src_rest_head["pelvis"]) * hscale)
    return A, off

def apply_pose(A):
    for name, a in A.items():
        pb = arm.pose.bones[name]
        a_parent = A.get(parent_name[name], Quaternion())
        pb.rotation_quaternion = rest_rot[name].inverted() @ a_parent.inverted() @ a @ rest_rot[name]

def smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)


# ---- Lip sync: shape key viseme VRM mengikuti narasi Ardi ----
# Peta blendshape VRM (metadata HairSample_Male, mesh Face target index):
# a=23 i=24 u=25 e=26 o=27 blink=10 joy=3 fun=0 -> key_blocks[index+1]
face = None
for o in imported:
    if o.type == 'MESH' and o.data.shape_keys and len(o.data.shape_keys.key_blocks) > 30:
        face = o; break
print("FACE MESH:", face.name if face else None,
      "keys", len(face.data.shape_keys.key_blocks) if face else 0)
SK = {}
if face:
    kb = face.data.shape_keys.key_blocks
    print("KEY BLOCKS:", [k.name for k in kb])
    for nm, idx in (("a",23),("i",24),("u",25),("e",26),("o",27),
                    ("blink",10),("joy",3),("fun",0)):
        if idx + 1 < len(kb):
            SK[nm] = kb[idx + 1]
print("SHAPE KEYS MAPPED:", list(SK.keys()))

VOWELS = "aiueo"
def frame_face(f):
    """Bobot viseme/kedip/ekspresi untuk frame f (1-based, 30fps)."""
    t = (f - 1) / 30.0
    env = MOUTH[f - 1] if f - 1 < len(MOUTH) else 0.0
    if PREVIEW and not MOUTH:
        env = 0.85 if (f // 9) % 2 == 0 else 0.05
    # kata aktif -> vokal dominan mengikuti progres kata
    vis = None; line = -1
    for (ws, we, li, w) in WORDS:
        if ws - 0.05 <= t <= we + 0.08:
            line = li
            vs = [c for c in w.lower() if c in VOWELS]
            if vs:
                prog = max(0.0, min(0.999, (t - ws) / max(0.05, we - ws)))
                vis = vs[int(prog * len(vs))]
            break
        if ws > t:
            line = li; break
    w = {"a":0.0,"i":0.0,"u":0.0,"e":0.0,"o":0.0}
    if env > 0.03:
        amp = min(1.0, env * 1.25)
        if vis in w:
            w[vis] = amp
            # campuran kecil ke 'a' biar mulut tidak kaku satu bentuk
            if vis != "a": w["a"] = amp * 0.25
        else:
            w["a"] = amp * 0.8
    # kedip berkala tiap ~2.8-4.2 dtk, durasi 7 frame
    blink = 0.0
    bt = 1.4
    k = 0
    while bt < t + 0.3:
        if abs(t - bt) < 0.12:
            blink = max(blink, 1.0 - abs(t - bt) / 0.12)
        bt += 2.8 + ((k * 37) % 10) / 10.0 * 1.4
        k += 1
    # ekspresi: senyum dasar, naik saat follow/closing, turun saat hati-hati
    joy = 0.22
    if line in (7, 11): joy = 0.55
    elif line in (8, 9): joy = 0.05
    elif line in (1, 3, 4, 5): joy = 0.32
    w["blink"] = blink
    w["joy"] = joy
    w["fun"] = 0.35 if line == 11 else 0.0
    return w

# haluskan bobot antar-frame (crossfade viseme)
FACE_W = []
prev = None
for f in range(1, FRAMES + 1):
    cur = frame_face(f)
    if prev is not None:
        for k in ("a","i","u","e","o"):
            cur[k] = prev[k] * 0.45 + cur[k] * 0.55
    FACE_W.append(cur); prev = cur
loud = sorted(range(FRAMES), key=lambda i: -(MOUTH[i] if i < len(MOUTH) else 0))[:5]
print("FACE loud frames:", loud, "sample w:", FACE_W[loud[0]] if loud else None)

hips_pb = arm.pose.bones["J_Bip_C_Hips"]
for f in range(1, FRAMES + 1):
    if f <= WALK_END:
        A, off = sample("Walk_Loop", f)
    else:
        Aw, offw = sample("Walk_Loop", WALK_END)
        Ai, offi = sample("Idle_Talking_Loop", f - WALK_END)
        t = smooth((f - WALK_END) / 25.0)
        A = {k: Aw[k].slerp(Ai[k], t) for k in Ai}
        off = offw.lerp(offi, t)
    sc.frame_set(f)
    apply_pose(A)
    hips_pb.location = rest_rot["J_Bip_C_Hips"].inverted() @ off
    for name in A:
        arm.pose.bones[name].keyframe_insert("rotation_quaternion", frame=f)
    hips_pb.keyframe_insert("location", frame=f)
    if SK:
        fw = FACE_W[f - 1]
        for nm, block in SK.items():
            block.value = fw.get(nm, 0.0)
            block.keyframe_insert("value", frame=f)

# ---- Root motion: jalan lewat LORONG TENGAH antar-meja, lalu hadap kamera ----
# FIX 2026-12-30: jalur lama (-1.55,1.75)->(0.05,-0.15) memotong meja kiri.
# Jalur baru melengkung halus di lorong tengah: x selalu di [-0.12, 0.14],
# meja di |x|>=0.75, jadi badan/tangan/kaki tidak menyentuh meja/etalase.
fw_world = (arm.matrix_world.to_3x3() @ t_fwd)
fw_world.z = 0
fw_world.normalize()
def yaw_to(target):
    return math.atan2(target.y, target.x) - math.atan2(fw_world.y, fw_world.x)
yaw_cam = yaw_to(Vector((0, -1, 0)))
print("FW world", tuple(fw_world), "yaw_cam", math.degrees(yaw_cam))
z0 = root.location.z
START = Vector((-0.12, 2.05, 0))
END = Vector((0.08, -0.25, 0))
def walk_pos(t):
    # y linear (kecepatan konstan cocok gait), x melengkung lembut
    x = START.x + (END.x - START.x) * t + 0.16 * math.sin(math.pi * t)
    y = START.y + (END.y - START.y) * t
    return Vector((x, y, 0))
# cek tabrakan: titik jalur + radius badan 0.38 tidak boleh masuk AABB meja,
# dan harus jauh dari stand hero
for i in range(101):
    p = walk_pos(i / 100.0)
    for (x0, x1, y0, y1) in COUNTERS:
        assert not (x0 - 0.38 < p.x < x1 + 0.38 and y0 - 0.38 < p.y < y1 + 0.38), \
            f"jalur menembus meja di {tuple(p)}"
    assert (p - Vector((HERO_X, HERO_Y, 0))).length > 0.55, f"jalur kena stand hero {tuple(p)}"
print("PATH OK: lorong tengah bebas meja, x range",
      min(walk_pos(i/100).x for i in range(101)),
      max(walk_pos(i/100).x for i in range(101)))
def key_root(frame, loc, yaw):
    root.location = loc
    root.rotation_euler = (0, 0, yaw)
    root.keyframe_insert("location", frame=frame)
    root.keyframe_insert("rotation_euler", frame=frame)
prev_yaw = None
for f in range(1, WALK_END + 1, 3):
    t = (f - 1) / max(1, WALK_END - 1)
    p = walk_pos(t)
    tangent = walk_pos(min(1.0, t + 0.02)) - walk_pos(max(0.0, t - 0.02))
    yaw = yaw_to(tangent.normalized())
    if prev_yaw is not None:
        while yaw - prev_yaw > math.pi: yaw -= 2 * math.pi
        while yaw - prev_yaw < -math.pi: yaw += 2 * math.pi
    prev_yaw = yaw
    key_root(f, (p.x, p.y, z0), yaw)
# kunci posisi akhir persis + putar hadap kamera
yaw_end = prev_yaw
while yaw_cam - yaw_end > math.pi: yaw_cam -= 2 * math.pi
while yaw_cam - yaw_end < -math.pi: yaw_cam += 2 * math.pi
key_root(WALK_END, (END.x, END.y, z0), yaw_end)
key_root(WALK_END + 25, (END.x, END.y, z0), yaw_cam)
key_root(FRAMES, (END.x, END.y, z0), yaw_cam)
# interpolasi linear antar-key jalur: tidak ada overshoot bezier ke meja
if root.animation_data and root.animation_data.action:
    act = root.animation_data.action
    fcs = []
    for layer in getattr(act, "layers", []):
        for strip in layer.strips:
            for bag in getattr(strip, "channelbags", []):
                fcs += list(bag.fcurves)
    if not fcs:
        fcs = list(getattr(act, "fcurves", []))
    for fc in fcs:
        for kp in fc.keyframe_points:
            kp.interpolation = 'LINEAR'
    print("ROOT FCURVES linear:", len(fcs))


# hero AI glasses: putar pelan bolak-balik + naik-turun halus
for f in range(1, FRAMES + 1, 15):
    tt = f / 30.0
    hero.rotation_euler = (0, 0, math.sin(tt * 0.9) * 0.45)
    hero.location = (HERO_X, HERO_Y, 1.18 + math.sin(tt * 1.7) * 0.035)
    hero.keyframe_insert("rotation_euler", frame=f)
    hero.keyframe_insert("location", frame=f)

# ---- Camera: waist-up, mulut terlihat jelas, panel di bawah ----
cam_data = bpy.data.cameras.new("Cam"); cam_data.lens = 44
cam = bpy.data.objects.new("Cam", cam_data)
sc.collection.objects.link(cam); sc.camera = cam
target = bpy.data.objects.new("Target", None)
sc.collection.objects.link(target)
con = cam.constraints.new('TRACK_TO')
con.target = target; con.track_axis = 'TRACK_NEGATIVE_Z'; con.up_axis = 'UP_Y'
def key_cam(frame, cloc, tloc):
    cam.location = cloc; cam.keyframe_insert("location", frame=frame)
    target.location = tloc; target.keyframe_insert("location", frame=frame)
key_cam(1, (0.15, -3.6, 1.62), (-0.08, 1.35, 1.10))
key_cam(WALK_END, (0.30, -2.28, 1.46), (0.08, -0.18, 1.18))
key_cam(WALK_END + 120, (0.22, -2.15, 1.43), (0.08, -0.18, 1.18))
key_cam(FRAMES, (0.32, -2.22, 1.45), (0.08, -0.18, 1.18))

sun_data = bpy.data.lights.new("Sun", 'SUN'); sun_data.energy = 3
sun = bpy.data.objects.new("Sun", sun_data)
sc.collection.objects.link(sun)
sun.rotation_euler = (math.radians(50), 0, math.radians(30))

if PREVIEW:
    try: sc.render.image_settings.media_type = 'IMAGE'
    except Exception: pass
    sc.render.image_settings.file_format = 'PNG'
    base_dir = os.path.dirname(OUT)
    for pf in (15, 40, 65, 90, 150, 320):
        sc.frame_set(min(pf, FRAMES))
        sc.render.filepath = os.path.join(base_dir, f"preview_{pf}.png")
        bpy.ops.render.render(write_still=True)
        print("PREVIEW STILL", pf, FACE_W[min(pf, FRAMES) - 1])
else:
    bpy.ops.render.render(animation=True)
print("RENDER DONE", OUT)
