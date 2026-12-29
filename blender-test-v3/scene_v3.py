import bpy, math, os
from mathutils import Vector

# Blender test v3: free CC0 library character (KayKit Adventurers - Rogue.glb,
# CC0 1.0, https://github.com/KayKit-Game-Assets/KayKit-Character-Pack-Adventures-1.0)
# imported headless, walk + wave in a simple bright room, Workbench render.
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_TEST_V3_RAW.mp4"))
MODEL = os.path.abspath(os.environ["MODEL"])
FRAMES = 240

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
    try: sh.studiolight_intensity = 1.7
    except Exception: pass
sc.display.render_aa = 'FXAA'
world = bpy.data.worlds.new("W"); sc.world = world
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (1.0, 0.97, 0.88, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 1.0

def mat(name, rgb):
    """Solid-colour material with a tiny image texture so Workbench TEXTURE mode shows it."""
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
    # simple box UVs exist by default; texture is solid colour anyway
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

# ---- Room ----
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
cyl("rug",(0,0.15,0.02),2.0,0.04,CORAL)
cyl("rug2",(0,0.15,0.045),1.55,0.02,CREAM)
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

# ---- Import CC0 character ----
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=MODEL)
imported = [o for o in bpy.data.objects if o not in before]
print("IMPORTED:", [(o.name, o.type) for o in imported])
print("ACTIONS:", [a.name for a in bpy.data.actions])
arm = next((o for o in imported if o.type == 'ARMATURE'), None)
assert arm, "no armature in model"

HIDE = ("sword","shield","axe","bow","staff","wand","dagger","crossbow",
        "quiver","mug","spellbook","arrow","knife","weapon")
for o in imported:
    if o.type == 'MESH' and (any(k in o.name.lower() for k in HIDE)
                             or not o.name.startswith("Rogue_")):
        o.hide_render = True; o.hide_viewport = True
        print("HIDDEN accessory:", o.name)

# Normalise size: parent everything imported under a root empty, scale to ~1.75m tall
root = bpy.data.objects.new("RigRoot", None)
sc.collection.objects.link(root)
tops = [o for o in imported if o.parent is None]
for o in tops:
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
s = 1.75 / height if height > 0 else 1.0
root.scale = (s, s, s)
root.location = (0, 0, -mins.z * s)
bpy.context.view_layer.update()

# ---- Animation: walk then wave via NLA ----
def pick(*keys):
    acts = list(bpy.data.actions)
    for k in keys:
        for a in acts:
            if k in a.name.lower():
                return a
    return None

walk = pick("walking_a", "walk_a", "walking", "walk")
wave = pick("waving", "wave", "cheer", "greet", "hello")
idle = pick("idle")
print("PICKED walk:", walk.name if walk else None,
      "wave:", wave.name if wave else None,
      "idle:", idle.name if idle else None)
assert walk, "no walk action found"

if not arm.animation_data:
    arm.animation_data_create()
arm.animation_data.action = None
for t in list(arm.animation_data.nla_tracks):
    arm.animation_data.nla_tracks.remove(t)

def add_strip(action, start, end, blend=8):
    track = arm.animation_data.nla_tracks.new()
    a0, a1 = action.frame_range
    length = max(1.0, a1 - a0)
    strip = track.strips.new(action.name, int(start), action)
    strip.frame_start = start
    strip.frame_end = end
    strip.action_frame_start = a0
    strip.action_frame_end = a1
    strip.repeat = max(1.0, (end - start) / length)
    strip.blend_in = blend
    strip.blend_out = blend
    strip.extrapolation = 'HOLD'
    return strip

WALK_END = 168
add_strip(walk, 1, WALK_END, blend=1)
if wave:
    add_strip(wave, WALK_END - 6, FRAMES, blend=10)
elif idle:
    add_strip(idle, WALK_END - 6, FRAMES, blend=10)

# Root motion: walk left -> centre (character faces -Y by default after glTF
# import, so +90deg Z turns it to face +X), then turn to camera and wave.
def key(frame, loc, rotz_deg):
    root.location = loc
    root.rotation_euler = (0, 0, math.radians(rotz_deg))
    root.keyframe_insert("location", frame=frame)
    root.keyframe_insert("rotation_euler", frame=frame)

z0 = root.location.z
key(1,   (-2.1, 0.15, z0), 90)
key(WALK_END, (0.15, 0.15, z0), 90)
key(WALK_END + 18, (0.15, 0.15, z0), 0)
key(FRAMES, (0.15, 0.15, z0), 0)

# ---- Camera + light ----
cam_data = bpy.data.cameras.new("Cam"); cam_data.lens = 42
cam = bpy.data.objects.new("Cam", cam_data)
sc.collection.objects.link(cam); sc.camera = cam
target = bpy.data.objects.new("Target", None)
sc.collection.objects.link(target)
target.location = (-0.4, 0.3, 1.0)
con = cam.constraints.new('TRACK_TO')
con.target = target; con.track_axis = 'TRACK_NEGATIVE_Z'; con.up_axis = 'UP_Y'
cam.location = (0.7, -4.7, 1.9); cam.keyframe_insert("location", frame=1)
target.keyframe_insert("location", frame=1)
cam.location = (0.45, -4.0, 1.75); cam.keyframe_insert("location", frame=FRAMES)
target.location = (0.1, 0.25, 1.05); target.keyframe_insert("location", frame=FRAMES)

sun_data = bpy.data.lights.new("Sun", 'SUN'); sun_data.energy = 3
sun = bpy.data.objects.new("Sun", sun_data)
sc.collection.objects.link(sun)
sun.rotation_euler = (math.radians(50), 0, math.radians(30))

bpy.ops.render.render(animation=True)
print("RENDER DONE", OUT)
