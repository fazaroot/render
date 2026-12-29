import bpy, math, os
from mathutils import Vector, Matrix, Quaternion

# Blender test v4: anime VTuber-style CC0 character (VRoid HairSample_Male by
# pixiv, CC0, embedded licenseName=CC0; official VRoid FAQ lists
# HairSample_Male as CC0). Procedural walk cycle on the humanoid rig,
# Workbench TEXTURE render, bright room, closer camera.
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_TEST_V4_RAW.mp4"))
MODEL = os.path.abspath(os.environ["MODEL"])
FRAMES = 240
WALK_END = 168

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.frame_start, sc.frame_end = 1, FRAMES
sc.render.fps = 30
sc.render.resolution_x, sc.render.resolution_y = 1080, 1920
sc.render.resolution_percentage = 100
try:
    sc.render.image_settings.media_type = 'VIDEO'
except Exception:
    pass
sc.render.image_settings.file_format = 'FFMPEG'
sc.render.ffmpeg.format = 'MPEG4'
sc.render.ffmpeg.codec = 'H264'
sc.render.ffmpeg.constant_rate_factor = 'HIGH'
sc.render.filepath = OUT
sc.view_settings.view_transform = 'Standard'
sc.render.engine = 'BLENDER_WORKBENCH'
sh = sc.display.shading
sh.light = 'STUDIO'; sh.color_type = 'TEXTURE'
sh.show_shadows = True; sh.show_cavity = True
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
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, segments=32, ring_count=16)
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

# ---- Room (same bright room as v3) ----
box("floor",(0,0.6,-0.05),(12,7.5,0.1),FLOOR)
for i in range(-5,6):
    box(f"plank{i}",(i*1.05,0.6,0.005),(0.03,7.5,0.01),WOOD)
box("backwall",(0,3.3,3.4),(12,0.2,7.2),WALL)
box("leftwall",(-5.4,0.6,3.4),(0.2,7.5,7.2),mat("wall2",(0.98,0.90,0.76)))
box("skirt",(0,3.15,0.12),(12,0.08,0.24),WHITE)
box("winframe",(-2.7,3.15,2.5),(2.3,0.12,2.0),WHITE)
box("winpane",(-2.7,3.10,2.5),(2.05,0.06,1.75),PANE)
box("winbarV",(-2.7,3.06,2.5),(0.07,0.08,1.75),WHITE)
box("winbarH",(-2.7,3.06,2.5),(2.05,0.08,0.07),WHITE)
sphere("sun_disc",(-3.25,3.0,2.95),(0.30,0.05,0.30),GOLD)
box("picframe",(2.8,3.15,2.65),(1.6,0.1,1.2),WOOD)
box("pic",(2.8,3.08,2.65),(1.4,0.06,1.0),SKY)
sphere("pic_sun",(2.45,3.03,2.88),(0.17,0.04,0.17),GOLD)
sphere("pic_hill",(3.05,3.03,2.35),(0.48,0.04,0.24),MINT)
cyl("rug",(0,0.35,0.02),1.45,0.04,CORAL)
cyl("rug2",(0,0.35,0.045),1.1,0.02,CREAM)
box("sofa_base",(3.7,2.3,0.45),(2.5,1.0,0.55),MINT)
box("sofa_back",(3.7,2.75,0.98),(2.5,0.3,0.85),MINT)
box("sofa_armL",(2.55,2.3,0.75),(0.32,1.0,0.72),MINT)
box("sofa_armR",(4.85,2.3,0.75),(0.32,1.0,0.72),MINT)
box("table",(-3.6,1.6,0.45),(1.6,0.9,0.08),WOOD)
for dx,dy in [(-0.7,-0.35),(0.7,-0.35),(-0.7,0.35),(0.7,0.35)]:
    box("tableleg",(-3.6+dx,1.6+dy,0.22),(0.08,0.08,0.44),WOOD)
box("book1",(-3.8,1.5,0.55),(0.45,0.32,0.07),CORAL)
box("book2",(-3.75,1.52,0.62),(0.4,0.28,0.06),SKY)
cyl("pot",(4.6,0.6,0.25),0.28,0.5,CORAL)
sphere("plant",(4.6,0.6,0.95),(0.42,0.42,0.5),GREEN)
cyl("lamp_pole",(-4.7,2.4,0.9),0.04,1.8,GOLD)
bpy.ops.mesh.primitive_cone_add(location=(-4.7,2.4,1.95), radius1=0.42, radius2=0.22, depth=0.5, vertices=24)
lamp=bpy.context.object; lamp.name="lamp_shade"; lamp.data.materials.append(GOLD)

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

# ---- Rig axes in armature-local space ----
def bone(name):
    b = arm.data.bones.get(name)
    assert b, f"missing bone {name}"
    return b

def head(name):
    return bone(name).head_local.copy()

HIPS="J_Bip_C_Hips"; SPINE="J_Bip_C_Spine"; CHEST="J_Bip_C_Chest"
NECK="J_Bip_C_Neck"; HEAD="J_Bip_C_Head"
up = (head(NECK) - head(HIPS)).normalized()
left = (head("J_Bip_L_UpperArm") - head("J_Bip_R_UpperArm")).normalized()
left = (left - up * left.dot(up)).normalized()
fwd = left.cross(up).normalized()
# sanity: toes should point along fwd
toe_dir = (head("J_Bip_L_ToeBase") - head("J_Bip_L_Foot")).normalized()
if toe_dir.dot(fwd) < 0:
    fwd = -fwd
    left = up.cross(fwd).normalized()
print("AXES up", tuple(up), "left", tuple(left), "fwd", tuple(fwd))

def R(axis, deg):
    return Quaternion(axis, math.radians(deg))

def find_rot(axis, dir_rest, dir_target):
    """Rotation about axis taking dir_rest closest to dir_target."""
    best, best_dot = 0.0, -2.0
    for a in range(-180, 181, 2):
        d = R(axis, a) @ dir_rest
        dot = d.dot(dir_target)
        if dot > best_dot:
            best, best_dot = a, dot
    return R(axis, best)

# Arm base poses from T-pose
arm_base = {}
for side, sgn in (("L", 1), ("R", -1)):
    ua, la = f"J_Bip_{side}_UpperArm", f"J_Bip_{side}_LowerArm"
    d = (head(la) - head(ua)).normalized()
    outward = left * sgn
    arm_base[side] = find_rot(fwd, d, (-up * 0.92 + outward * 0.39).normalized())
    arm_up = find_rot(fwd, d, (up * 0.85 + outward * 0.53).normalized())
    arm_base[side + "_up"] = arm_up
    print("ARM", side, "rest dir", tuple(d))

# Pose application: A = armature-space rotation applied to rest orientation.
# basis = rest^-1 * A_parent^-1 * A * rest  (derived from pose matrix chain)
rest_rot = {b.name: b.matrix_local.to_quaternion() for b in arm.data.bones}
parent_name = {b.name: (b.parent.name if b.parent else None) for b in arm.data.bones}
for pb in arm.pose.bones:
    pb.rotation_mode = 'QUATERNION'

def apply_pose(A):
    for name, a in A.items():
        pb = arm.pose.bones[name]
        a_parent = A.get(parent_name[name], Quaternion())
        basis = rest_rot[name].inverted() @ a_parent.inverted() @ a @ rest_rot[name]
        pb.rotation_quaternion = basis

def smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)

def walk_pose(f):
    p = 2 * math.pi * (f - 1) / 24.0
    sw = math.sin(p)
    A = {}
    A[HIPS] = R(up, -8 * sw) @ R(fwd, 4 * math.sin(p + 0.5))
    A[SPINE] = R(left, 5) @ R(up, 5 * sw)
    A[CHEST] = R(left, 3) @ R(up, -6 * sw)
    A[NECK] = R(up, 3 * sw)
    A[HEAD] = R(left, -4) @ R(up, 4 * sw)
    for side, phase in (("L", p), ("R", p + math.pi)):
        s = math.sin(phase)
        leg = -30 * s                      # thigh swing
        knee = 10 + 38 * max(0.0, math.sin(phase - 1.1)) ** 1.5
        A[f"J_Bip_{side}_UpperLeg"] = R(left, leg)
        A[f"J_Bip_{side}_LowerLeg"] = R(left, leg + knee)
        A[f"J_Bip_{side}_Foot"] = R(left, leg * 0.35 + knee * 0.25 - 6)
        arm_sw = 26 * s if side == "R" else -26 * s  # opposite to same-side leg
        # left arm swings with right leg
        arm_sw = -26 * math.sin(p) if side == "L" else 26 * math.sin(p)
        A[f"J_Bip_{side}_UpperArm"] = R(left, arm_sw) @ arm_base[side]
        A[f"J_Bip_{side}_LowerArm"] = R(left, arm_sw - 22) @ arm_base[side]
        A[f"J_Bip_{side}_Hand"] = R(left, arm_sw - 22) @ arm_base[side]
    bob = 0.035 * abs(math.cos(p)) - 0.015
    sway = 0.025 * math.sin(p)
    return A, up * bob + left * sway

def wave_pose(f):
    A = {}
    A[HIPS] = Quaternion()
    A[SPINE] = R(left, 2)
    A[CHEST] = R(left, 1)
    A[NECK] = R(fwd, 4)
    A[HEAD] = R(fwd, 6) @ R(left, -2)
    for side, sgn in (("L", 1), ("R", -1)):
        A[f"J_Bip_{side}_UpperLeg"] = R(fwd, 4 * sgn)
        A[f"J_Bip_{side}_LowerLeg"] = R(fwd, 4 * sgn)
        A[f"J_Bip_{side}_Foot"] = Quaternion()
    # left arm relaxed down
    A["J_Bip_L_UpperArm"] = arm_base["L"]
    A["J_Bip_L_LowerArm"] = R(left, -14) @ arm_base["L"]
    A["J_Bip_L_Hand"] = R(left, -14) @ arm_base["L"]
    # right arm raised, forearm waving side to side
    wave = 28 * math.sin(2 * math.pi * max(0, f - 190) / 16.0)
    A["J_Bip_R_UpperArm"] = arm_base["R_up"]
    A["J_Bip_R_LowerArm"] = R(fwd, wave) @ arm_base["R_up"]
    A["J_Bip_R_Hand"] = R(fwd, wave * 1.2) @ arm_base["R_up"]
    return A, Vector((0, 0, 0))

# Shape keys: smile + blink if present
smile_keys, blink_keys = [], []
for o in imported:
    if o.type == 'MESH' and o.data.shape_keys:
        for kb in o.data.shape_keys.key_blocks:
            ln = kb.name.lower()
            if any(k in ln for k in ("joy", "happy", "fun", "smile")) and "blink" not in ln:
                smile_keys.append(kb)
            if "blink" in ln and "half" not in ln:
                blink_keys.append(kb)
print("SHAPE smile:", [k.name for k in smile_keys], "blink:", [k.name for k in blink_keys])
for o in imported:
    if o.type == 'MESH' and o.data.shape_keys:
        print("KEYS", o.name, [k.name for k in o.data.shape_keys.key_blocks])

hips_pb = arm.pose.bones[HIPS]
for f in range(1, FRAMES + 1):
    sc.frame_set(f)
    if f <= WALK_END:
        A, off = walk_pose(f)
    else:
        Aw, offw = walk_pose(WALK_END)
        Av, offv = wave_pose(f)
        t = smooth((f - WALK_END) / 22.0)
        A = {k: Aw[k].slerp(Av[k], t) for k in Av}
        off = offw.lerp(offv, t)
    apply_pose(A)
    # hips offset: convert armature-space offset to bone-local basis translation
    hips_pb.location = rest_rot[HIPS].inverted() @ off
    for name in A:
        arm.pose.bones[name].keyframe_insert("rotation_quaternion", frame=f)
    hips_pb.keyframe_insert("location", frame=f)
    # smile during wave, blink twice
    smile = smooth((f - WALK_END) / 22.0) * 0.85
    blink = 1.0 if f in (96, 97, 98, 205, 206, 207) else 0.0
    for kb in smile_keys:
        kb.value = smile
        kb.keyframe_insert("value", frame=f)
    for kb in blink_keys:
        kb.value = blink
        kb.keyframe_insert("value", frame=f)

# ---- Root motion: walk left->centre, turn to camera ----
fw_world = (arm.matrix_world.to_3x3() @ fwd)
fw_world.z = 0
fw_world.normalize()
def yaw_to(target):
    return math.atan2(target.y, target.x) - math.atan2(fw_world.y, fw_world.x)
yaw_walk = yaw_to(Vector((1, 0, 0)))
yaw_cam = yaw_to(Vector((0, -1, 0)))
# shortest turn from walk yaw to cam yaw
while yaw_cam - yaw_walk > math.pi: yaw_cam -= 2 * math.pi
while yaw_cam - yaw_walk < -math.pi: yaw_cam += 2 * math.pi
print("FW world", tuple(fw_world), "yaw_walk", math.degrees(yaw_walk), "yaw_cam", math.degrees(yaw_cam))
z0 = root.location.z
def key_root(frame, loc, yaw):
    root.location = loc
    root.rotation_euler = (0, 0, yaw)
    root.keyframe_insert("location", frame=frame)
    root.keyframe_insert("rotation_euler", frame=frame)
key_root(1, (-1.25, 0.15, z0), yaw_walk)
key_root(WALK_END, (0.05, 0.15, z0), yaw_walk)
key_root(WALK_END + 22, (0.05, 0.15, z0), yaw_cam)
key_root(FRAMES, (0.05, 0.15, z0), yaw_cam)

# ---- Camera (closer than v3) + light ----
cam_data = bpy.data.cameras.new("Cam"); cam_data.lens = 40
cam = bpy.data.objects.new("Cam", cam_data)
sc.collection.objects.link(cam); sc.camera = cam
target = bpy.data.objects.new("Target", None)
sc.collection.objects.link(target)
target.location = (-0.4, 0.25, 0.92)
con = cam.constraints.new('TRACK_TO')
con.target = target; con.track_axis = 'TRACK_NEGATIVE_Z'; con.up_axis = 'UP_Y'
cam.location = (0.5, -2.95, 1.6); cam.keyframe_insert("location", frame=1)
target.keyframe_insert("location", frame=1)
cam.location = (0.3, -2.6, 1.5); cam.keyframe_insert("location", frame=FRAMES)
target.location = (0.05, 0.15, 0.98); target.keyframe_insert("location", frame=FRAMES)

sun_data = bpy.data.lights.new("Sun", 'SUN'); sun_data.energy = 3
sun = bpy.data.objects.new("Sun", sun_data)
sc.collection.objects.link(sun)
sun.rotation_euler = (math.radians(50), 0, math.radians(30))

bpy.ops.render.render(animation=True)
print("RENDER DONE", OUT)
