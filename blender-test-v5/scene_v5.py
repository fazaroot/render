import bpy, math, os
from mathutils import Vector, Matrix, Quaternion

# Blender test v4: anime VTuber-style CC0 character (VRoid HairSample_Male by
# pixiv, CC0, embedded licenseName=CC0; official VRoid FAQ lists
# HairSample_Male as CC0). Procedural walk cycle on the humanoid rig,
# Workbench TEXTURE render, bright room, closer camera.
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_TEST_V5_RAW.mp4"))
ANIM = os.path.abspath(os.environ["ANIM"])
MODEL = os.path.abspath(os.environ["MODEL"])
FRAMES = 240
WALK_END = 80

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

# ---- Root motion: walk left->centre, turn to camera ----
fw_world = (arm.matrix_world.to_3x3() @ t_fwd)
fw_world.z = 0
fw_world.normalize()
def yaw_to(target):
    return math.atan2(target.y, target.x) - math.atan2(fw_world.y, fw_world.x)
walk_dir = Vector((1.8, -1.9, 0)).normalized()
yaw_walk = yaw_to(walk_dir)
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
key_root(1, (-1.70, 1.90, z0), yaw_walk)
key_root(WALK_END, (0.10, 0.0, z0), yaw_walk)
key_root(WALK_END + 25, (0.10, 0.0, z0), yaw_cam)
key_root(FRAMES, (0.10, 0.0, z0), yaw_cam)

# ---- Camera (closer than v3) + light ----
cam_data = bpy.data.cameras.new("Cam"); cam_data.lens = 40
cam = bpy.data.objects.new("Cam", cam_data)
sc.collection.objects.link(cam); sc.camera = cam
target = bpy.data.objects.new("Target", None)
sc.collection.objects.link(target)
target.location = (-1.0, 1.2, 0.95)
con = cam.constraints.new('TRACK_TO')
con.target = target; con.track_axis = 'TRACK_NEGATIVE_Z'; con.up_axis = 'UP_Y'
cam.location = (0.6, -3.1, 1.65); cam.keyframe_insert("location", frame=1)
target.keyframe_insert("location", frame=1)
cam.location = (0.35, -2.45, 1.5); cam.keyframe_insert("location", frame=FRAMES)
target.location = (0.10, 0.0, 0.98); target.keyframe_insert("location", frame=FRAMES)

sun_data = bpy.data.lights.new("Sun", 'SUN'); sun_data.energy = 3
sun = bpy.data.objects.new("Sun", sun_data)
sc.collection.objects.link(sun)
sun.rotation_euler = (math.radians(50), 0, math.radians(30))

bpy.ops.render.render(animation=True)
print("RENDER DONE", OUT)
