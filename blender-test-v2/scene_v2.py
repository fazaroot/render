import bpy, math, os

# Blender test v2: original straw-hat adventurer (inspired style, not an official character).
# Fixes vs v1: connected shoulder/elbow arms, correct shoe toe direction (-Y local = forward),
# knee/elbow bends, clear ears both sides, brighter colours / bright top background.
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_TEST_V2_RAW.mp4"))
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
sh.light = 'STUDIO'; sh.color_type = 'MATERIAL'
sh.show_shadows = True; sh.show_cavity = False
sh.studiolight_rotate_z = 0.6
sh.background_type = 'WORLD'
if hasattr(sh, "studiolight_intensity"):
    try: sh.studiolight_intensity = 1.35
    except Exception: pass
sc.display.render_aa = 'FXAA'

def mat(name, rgb):
    m = bpy.data.materials.new(name); m.use_nodes = True
    bs = m.node_tree.nodes["Principled BSDF"]
    bs.inputs["Base Color"].default_value = (*rgb, 1)
    m.diffuse_color = (*rgb, 1)
    return m

CREAM=mat("cream",(1.0,0.97,0.88)); WALL=mat("wall",(1.0,0.94,0.80))
CORAL=mat("coral",(1.0,0.16,0.20)); MINT=mat("mint",(0.05,0.92,0.60))
TEAL=mat("teal",(0.02,0.72,0.72)); SKY=mat("sky",(0.18,0.68,1.0))
GOLD=mat("gold",(1.0,0.78,0.16)); STRAW=mat("straw",(1.0,0.80,0.34))
STRAWD=mat("strawd",(0.92,0.64,0.20)); INK=mat("ink",(0.10,0.10,0.20))
SKIN=mat("skin",(1.0,0.76,0.55)); SKIND=mat("skind",(0.94,0.60,0.42))
HAIR=mat("hair",(0.05,0.04,0.05)); WHITE=mat("white",(1,1,1))
WOOD=mat("wood",(0.80,0.55,0.32)); GREEN=mat("green",(0.12,0.78,0.34))
PANE=mat("pane",(0.72,0.92,1.0)); FLOOR=mat("floor",(1.0,0.84,0.58))
PINK=mat("pink",(1.0,0.55,0.55)); MOUTH=mat("mouth",(0.45,0.10,0.14))
SCAR=mat("scar",(0.72,0.42,0.30))

def parent(o, p):
    if p: o.parent = p
    return o

def box(name, loc, scale, material, parent_obj=None, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cube_add(location=loc, rotation=rot)
    o=bpy.context.object; o.name=name; o.dimensions=scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if material: o.data.materials.append(material)
    return parent(o, parent_obj)

def sphere(name, loc, scale, material, parent_obj=None):
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, segments=32, ring_count=16)
    o=bpy.context.object; o.name=name; o.scale=scale
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    return parent(o, parent_obj)

def cyl(name, loc, radius, depth, material, parent_obj=None, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cylinder_add(location=loc, radius=radius, depth=depth, rotation=rot, vertices=28)
    o=bpy.context.object; o.name=name
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    return parent(o, parent_obj)

def cone(name, loc, r1, r2, depth, material, parent_obj=None, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cone_add(location=loc, radius1=r1, radius2=r2, depth=depth, rotation=rot, vertices=20)
    o=bpy.context.object; o.name=name
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    return parent(o, parent_obj)

def limb(name, loc, radius, length, material, parent_obj):
    """Cylinder whose origin is the joint pivot; geometry hangs down -Z, ball at far joint."""
    bpy.ops.mesh.primitive_cylinder_add(location=(0,0,0), radius=radius, depth=length, vertices=22)
    o=bpy.context.object; o.name=name
    for v in o.data.vertices: v.co.z -= length/2
    bpy.ops.object.shade_smooth()
    o.data.materials.append(material)
    o.location=loc; o.parent=parent_obj
    sphere(name+"_joint",(0,0,-length),(radius,radius,radius),material,parent_obj=o)
    sphere(name+"_pivot",(0,0,0),(radius*1.02,)*3,material,parent_obj=o)
    return o

# ---- Room (no ceiling: bright top) ----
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
box("cushion",(3.3,2.45,0.88),(0.58,0.18,0.58),CORAL,rot=(0.2,0,0.15))
box("cushion2",(4.15,2.45,0.88),(0.58,0.18,0.58),GOLD,rot=(0.2,0,-0.1))
box("table",(-3.5,1.6,0.78),(2.0,0.9,0.09),WOOD)
for dx,dy in [(-0.88,-0.35),(0.88,-0.35),(-0.88,0.35),(0.88,0.35)]:
    cyl("tleg",(-3.5+dx,1.6+dy,0.38),0.045,0.76,INK)
for i,(c,h) in enumerate([(CORAL,0.36),(SKY,0.42),(GOLD,0.32)]):
    box(f"book{i}",(-4.05+i*0.17,1.55,0.83+h/2),(0.13,0.28,h),c)
cyl("mug",(-2.9,1.5,0.93),0.09,0.2,CORAL)
cyl("pot",(4.7,0.65,0.3),0.35,0.6,CORAL)
cyl("stem",(4.7,0.65,0.95),0.05,0.8,GREEN)
for loc,s in [((4.7,0.65,1.6),0.52),((4.35,0.55,1.35),0.38),((5.05,0.75,1.38),0.40),((4.7,0.4,1.82),0.36)]:
    sphere("leaf",loc,(s,s*0.85,s),GREEN)
cyl("lampstand",(-4.75,2.4,0.85),0.04,1.7,INK)
cone("lampshade",(-4.75,2.4,1.88),0.44,0.29,0.56,mat("shade",(1,0.88,0.55)))
box("shelf",(0.3,3.05,3.15),(2.1,0.35,0.08),WOOD)
for i,c in enumerate([CORAL,MINT,GOLD,SKY]):
    box(f"shelfbook{i}",(-0.38+i*0.36,3.05,3.38),(0.26,0.24,0.38),c)

# ---- Character: original straw-hat adventurer, faces -Y local ----
root=bpy.data.objects.new("Presenter",None); sc.collection.objects.link(root)

# Legs: hip -> thigh -> knee -> shin -> shoe (toe toward -Y = forward)
def make_leg(side):  # side -1 left(+? ) use x sign
    x=0.18*side
    sphere("hip",(x,0,0.94),(0.17,0.16,0.17),INK,parent_obj=root)
    thigh=limb("thigh",(x,0,0.94),0.145,0.40,INK,root)
    shin=limb("shin",(0,0,-0.40),0.115,0.38,INK,thigh)
    # shoe group at ankle: toe forward -Y
    box("shoe",(0,-0.08,-0.42),(0.21,0.40,0.13),CORAL,parent_obj=shin)
    sphere("toe",(0,-0.27,-0.42),(0.105,0.11,0.065),CORAL,parent_obj=shin)
    box("sole",(0,-0.09,-0.485),(0.23,0.44,0.05),WHITE,parent_obj=shin)
    box("heel",(0,0.10,-0.42),(0.20,0.10,0.14),CORAL,parent_obj=shin)
    return thigh, shin
thighL, shinL = make_leg(-1)
thighR, shinR = make_leg(1)

# Torso: teal jacket over cream tee, gold belt (distinct from any official outfit)
sphere("torso",(0,0,1.40),(0.45,0.32,0.52),TEAL,parent_obj=root)
sphere("tee",(0,-0.19,1.40),(0.27,0.17,0.40),CREAM,parent_obj=root)
cyl("belt",(0,0,1.02),0.40,0.13,GOLD,parent_obj=root)
sphere("bellylow",(0,0,1.08),(0.40,0.30,0.24),TEAL,parent_obj=root)
cyl("neck",(0,0,1.90),0.135,0.26,SKIN,parent_obj=root)
cyl("collar",(0,0,1.82),0.22,0.12,CREAM,parent_obj=root)

# Arms: shoulder ball -> upper arm (sleeve) -> elbow -> forearm (skin) -> hand+thumb
def make_arm(side):
    x=0.43*side
    sphere("shoulder",(x,0,1.72),(0.175,0.17,0.175),TEAL,parent_obj=root)
    upper=limb("upperarm",(x,0,1.72),0.12,0.34,TEAL,root)
    fore=limb("forearm",(0,0,-0.34),0.098,0.32,SKIN,upper)
    sphere("hand",(0,0,-0.37),(0.115,0.105,0.135),SKIN,parent_obj=fore)
    sphere("thumb",(-0.09*side,-0.05,-0.34),(0.045,0.045,0.07),SKIN,parent_obj=fore)
    return upper, fore
upperL, foreL = make_arm(-1)
upperR, foreR = make_arm(1)

# Head
head=bpy.data.objects.new("Head",None); sc.collection.objects.link(head)
head.location=(0,0,1.98); head.parent=root
sphere("headball",(0,0,0.26),(0.385,0.355,0.405),SKIN,parent_obj=head)
sphere("jaw",(0,-0.06,0.02),(0.30,0.28,0.24),SKIN,parent_obj=head)
# Ears: clear both sides + inner ear
for side in (-1,1):
    sphere("ear",(0.39*side,0.01,0.24),(0.095,0.075,0.14),SKIN,parent_obj=head)
    sphere("innerear",(0.455*side,-0.01,0.24),(0.04,0.045,0.08),PINK,parent_obj=head)
# Messy black hair: cap + fringe spikes (below hat brim, ears left uncovered)
sphere("haircap",(0,0.07,0.50),(0.40,0.37,0.30),HAIR,parent_obj=head)
for i,dx in enumerate([-0.30,-0.18,-0.06,0.06,0.18,0.30]):
    cone("fringe",(dx,-0.30,0.48),0.085,0.01,0.26,HAIR,parent_obj=head,
         rot=(math.radians(168),0,math.radians(dx*55)))
for side in (-1,1):
    cone("sidehair",(0.34*side,-0.10,0.50),0.09,0.01,0.30,HAIR,parent_obj=head,
         rot=(math.radians(175),0,math.radians(-18*side)))
    sphere("backhair",(0.22*side,0.28,0.34),(0.20,0.16,0.28),HAIR,parent_obj=head)
# Straw hat: wide brim + dome + coral band, slight tilt
hat=bpy.data.objects.new("Hat",None); sc.collection.objects.link(hat)
hat.location=(0,0.01,0.66); hat.rotation_euler=(math.radians(-5),math.radians(3),0); hat.parent=head
cyl("brim",(0,0,0),0.60,0.045,STRAW,parent_obj=hat)
cyl("brimedge",(0,0,-0.012),0.605,0.02,STRAWD,parent_obj=hat)
sphere("dome",(0,0,0.07),(0.37,0.35,0.24),STRAW,parent_obj=hat)
cyl("hatband",(0,0,0.035),0.375,0.10,CORAL,parent_obj=hat)
# Face: big eyes, brows, nose, wide open grin, small crossed scar under character's left eye (+X)
for side in (-1,1):
    sphere("eyewhite",(0.145*side,-0.325,0.30),(0.078,0.038,0.11),WHITE,parent_obj=head)
    sphere("pupil",(0.145*side,-0.358,0.30),(0.042,0.022,0.068),INK,parent_obj=head)
    sphere("glint",(0.16*side,-0.378,0.345),(0.016,0.01,0.022),WHITE,parent_obj=head)
    box("brow",(0.15*side,-0.345,0.465),(0.15,0.03,0.035),HAIR,parent_obj=head,
        rot=(0,0,math.radians(-10*side)))
    sphere("cheek",(0.26*side,-0.28,0.13),(0.075,0.03,0.055),PINK,parent_obj=head)
sphere("nose",(0,-0.365,0.18),(0.05,0.045,0.055),SKIND,parent_obj=head)
sphere("mouth",(0,-0.315,0.045),(0.175,0.05,0.115),MOUTH,parent_obj=head)
sphere("teeth",(0,-0.35,0.115),(0.145,0.032,0.045),WHITE,parent_obj=head)
sphere("tongue",(0,-0.345,-0.005),(0.095,0.03,0.042),PINK,parent_obj=head)
for ang in (38,-38):
    box("scar",(0.215,-0.345,0.155),(0.095,0.016,0.02),SCAR,parent_obj=head,
        rot=(0,0,math.radians(ang)))

# World bright
world=bpy.data.worlds.new("W"); sc.world=world; world.use_nodes=True
world.node_tree.nodes["Background"].inputs[0].default_value=(0.82,0.92,1.0,1)
world.node_tree.nodes["Background"].inputs[1].default_value=1.0

# Camera
target=bpy.data.objects.new("Target",None); sc.collection.objects.link(target)
cam_data=bpy.data.cameras.new("Cam"); cam_data.lens=36
cam=bpy.data.objects.new("Camera",cam_data); sc.collection.objects.link(cam); sc.camera=cam
con=cam.constraints.new('TRACK_TO'); con.target=target
con.track_axis='TRACK_NEGATIVE_Z'; con.up_axis='UP_Y'

# Animation: walk left->right (toe forward), stop, face camera, wave with connected arm
for f in range(1, FRAMES+1):
    t=(f-1)/(FRAMES-1)
    wt=min(t/0.78,1.0); we=wt*wt*(3-2*wt)
    x=-2.3+3.7*we
    walking = 1.0 if t<0.78 else max(0.0,1-(t-0.78)/0.06)
    phase=(f-1)/30*2*math.pi*1.55
    bob=abs(math.sin(phase))*0.05*walking
    root.location=(x,0.1,bob)
    face_walk=math.radians(66); face_cam=math.radians(6)
    blend=0.0 if t<0.80 else min(1.0,(t-0.80)/0.10)
    blend=blend*blend*(3-2*blend)
    root.rotation_euler=(0,0,face_walk+(face_cam-face_walk)*blend)
    swing=math.sin(phase)*0.55*walking
    # thigh rotX>0 = leg back; knee bends shin backward (rotX>0) while leg lifts/swings through
    thighL.rotation_euler=(swing,0,0); thighR.rotation_euler=(-swing,0,0)
    kneeL=(0.12+0.65*max(0.0,math.sin(phase-0.9)))*walking + 0.04
    kneeR=(0.12+0.65*max(0.0,math.sin(phase+math.pi-0.9)))*walking + 0.04
    shinL.rotation_euler=(kneeL,0,0); shinR.rotation_euler=(kneeR,0,0)
    # arms swing opposite legs, slight outward tilt, elbows bent forward (rotX<0)
    upperL.rotation_euler=(-swing*0.8,0.16,0)
    foreL.rotation_euler=(-0.38-0.22*max(0.0,math.sin(phase))*walking,0,0)
    if t<0.86:
        upperR.rotation_euler=(swing*0.8,-0.16,0)
        foreR.rotation_euler=(-0.38-0.22*max(0.0,-math.sin(phase))*walking,0,0)
    else:
        w=(t-0.86)/0.14
        upperR.rotation_euler=(0,-2.55,0)   # raise connected arm up-out
        foreR.rotation_euler=(0,math.sin(w*math.pi*5)*0.5,0)  # wave from elbow
    head.rotation_euler=(math.sin(phase*2)*0.03*walking,0,math.sin(phase)*0.04*walking)
    if f%3==1 or f==FRAMES:
        root.keyframe_insert("location", frame=f)
        root.keyframe_insert("rotation_euler", frame=f)
        for o in (thighL,thighR,shinL,shinR,upperL,upperR,foreL,foreR,head):
            o.keyframe_insert("rotation_euler", frame=f)
    cam.location=(x*0.84,-5.9+0.8*t,2.45-0.2*t)
    target.location=(x*0.96,0.25,1.42)
    if f%6==1 or f==FRAMES:
        cam.keyframe_insert("location", frame=f)
        target.keyframe_insert("location", frame=f)

print("ENGINE", sc.render.engine, "OUT", OUT)
bpy.ops.render.render(animation=True)
print("RENDER_DONE", OUT, os.path.getsize(OUT) if os.path.exists(OUT) else -1)
