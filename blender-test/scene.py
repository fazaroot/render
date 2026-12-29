import bpy, math, os
from mathutils import Vector

ENGINE = os.environ.get("ENGINE", "EEVEE")
OUT = os.path.abspath(os.environ.get("OUT", "BLENDER_TEST_1080x1920.mp4"))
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
sc.render.ffmpeg.constant_rate_factor = 'MEDIUM'
sc.render.filepath = OUT
sc.view_settings.view_transform = 'Standard'
if ENGINE == "CYCLES":
    sc.render.engine = 'CYCLES'
    sc.cycles.samples = 12
    sc.cycles.use_denoising = True
    sc.cycles.device = 'CPU'
elif ENGINE == "WORKBENCH":
    sc.render.engine = 'BLENDER_WORKBENCH'
    sh = sc.display.shading
    sh.light = 'STUDIO'; sh.color_type = 'MATERIAL'
    sh.show_shadows = True; sh.show_cavity = True
    sh.studiolight_rotate_z = 0.6
    sh.background_type = 'WORLD'
    sc.display.render_aa = 'FXAA'
else:
    try:
        sc.render.engine = 'BLENDER_EEVEE_NEXT'
    except Exception:
        sc.render.engine = 'BLENDER_EEVEE'
    try:
        sc.eevee.taa_render_samples = 4
        sc.eevee.use_raytracing = False
        sc.eevee.use_shadow = True
    except Exception:
        pass

def mat(name, rgb, rough=0.85, emit=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    bs = m.node_tree.nodes["Principled BSDF"]
    bs.inputs["Base Color"].default_value = (*rgb, 1)
    bs.inputs["Roughness"].default_value = rough
    m.diffuse_color = (*rgb, 1)
    if emit:
        try:
            bs.inputs["Emission Color"].default_value = (*rgb, 1)
            bs.inputs["Emission Strength"].default_value = emit
        except Exception:
            pass
    return m

CREAM=mat("cream",(0.98,0.96,0.90)); WALL=mat("wall",(0.96,0.92,0.82))
CORAL=mat("coral",(1.0,0.32,0.38)); MINT=mat("mint",(0.30,0.95,0.72))
SKY=mat("sky",(0.45,0.75,0.95)); GOLD=mat("gold",(0.98,0.80,0.35))
INK=mat("ink",(0.16,0.15,0.22)); SKIN=mat("skin",(1.0,0.80,0.60))
HAIR=mat("hair",(0.20,0.13,0.09)); WHITE=mat("white",(1,1,1))
WOOD=mat("wood",(0.72,0.52,0.34)); GREEN=mat("green",(0.25,0.65,0.38))
PANE=mat("pane",(0.75,0.90,1.0),0.2,0.7); FLOOR=mat("floor",(0.95,0.82,0.62))

def box(name, loc, scale, material, parent=None, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cube_add(location=loc, rotation=rot)
    o=bpy.context.object; o.name=name; o.dimensions=scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if material: o.data.materials.append(material)
    if parent: o.parent=parent
    return o

def sphere(name, loc, scale, material, parent=None):
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, segments=32, ring_count=16)
    o=bpy.context.object; o.name=name; o.scale=scale
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    if parent: o.parent=parent
    return o

def cyl(name, loc, radius, depth, material, parent=None, rot=(0,0,0)):
    bpy.ops.mesh.primitive_cylinder_add(location=loc, radius=radius, depth=depth, rotation=rot, vertices=24)
    o=bpy.context.object; o.name=name
    bpy.ops.object.shade_smooth()
    if material: o.data.materials.append(material)
    if parent: o.parent=parent
    return o

def limb(name, loc, radius, length, material, parent):
    # origin at pivot (top), geometry hangs down -Z
    bpy.ops.mesh.primitive_cylinder_add(location=(0,0,0), radius=radius, depth=length, vertices=20)
    o=bpy.context.object; o.name=name
    for v in o.data.vertices: v.co.z -= length/2
    bpy.ops.object.shade_smooth()
    o.data.materials.append(material)
    o.location=loc; o.parent=parent
    # rounded end
    s=sphere(name+"_end",(0,0,-length),(radius,radius,radius),material,parent=o)
    return o

# ---- Room ----
box("floor",(0,0.6,-0.05),(11,7,0.1),FLOOR)
for i in range(-5,6):
    box(f"plank{i}",(i*1.0,0.6,0.005),(0.03,7,0.01),WOOD)
box("backwall",(0,3.2,3.0),(11,0.2,6.2),WALL)
box("ceiling",(0,0.6,4.6),(11,7,0.15),CREAM)
box("leftwall",(-5.2,0.6,3.0),(0.2,7,6.2),mat("wall2",(0.92,0.88,0.78)))
box("skirt",(0,3.05,0.12),(11,0.08,0.24),WHITE)
# window on back wall
box("winframe",(-2.6,3.05,2.35),(2.2,0.12,1.9),WHITE)
box("winpane",(-2.6,3.0,2.35),(1.95,0.06,1.65),PANE)
box("winbarV",(-2.6,2.96,2.35),(0.07,0.08,1.65),WHITE)
box("winbarH",(-2.6,2.96,2.35),(1.95,0.08,0.07),WHITE)
sphere("sun_disc",(-3.15,2.9,2.8),(0.28,0.05,0.28),mat("sun",(1,0.85,0.3),0.5,1.2))
# picture
box("picframe",(2.7,3.05,2.5),(1.5,0.1,1.1),WOOD)
box("pic",(2.7,2.98,2.5),(1.3,0.06,0.9),SKY)
sphere("pic_sun",(2.35,2.93,2.72),(0.16,0.04,0.16),GOLD)
sphere("pic_hill",(2.95,2.93,2.22),(0.45,0.04,0.22),MINT)
# rug
cyl("rug",(0,0.2,0.02),1.9,0.04,CORAL)
cyl("rug2",(0,0.2,0.045),1.45,0.02,CREAM)
# sofa right
box("sofa_base",(3.6,2.2,0.45),(2.4,1.0,0.55),MINT)
box("sofa_back",(3.6,2.65,0.95),(2.4,0.3,0.8),MINT)
box("sofa_armL",(2.5,2.2,0.75),(0.3,1.0,0.7),MINT)
box("sofa_armR",(4.7,2.2,0.75),(0.3,1.0,0.7),MINT)
box("cushion",(3.2,2.35,0.85),(0.55,0.18,0.55),CORAL,rot=(0.2,0,0.15))
box("cushion2",(4.05,2.35,0.85),(0.55,0.18,0.55),GOLD,rot=(0.2,0,-0.1))
# table left + books + mug
box("table",(-3.4,1.6,0.78),(1.9,0.9,0.09),WOOD)
for dx,dy in [(-0.85,-0.35),(0.85,-0.35),(-0.85,0.35),(0.85,0.35)]:
    cyl("tleg",(-3.4+dx,1.6+dy,0.38),0.045,0.76,INK)
for i,(c,h) in enumerate([(CORAL,0.34),(SKY,0.40),(GOLD,0.30)]):
    box(f"book{i}",(-3.95+i*0.16,1.55,0.83+h/2),(0.12,0.28,h),c)
cyl("mug",(-2.85,1.5,0.93),0.09,0.2,CORAL)
# plant
cyl("pot",(4.55,0.7,0.3),0.34,0.6,CORAL)
cyl("stem",(4.55,0.7,0.95),0.05,0.8,GREEN)
for loc,s in [((4.55,0.7,1.55),0.5),((4.2,0.6,1.3),0.36),((4.9,0.8,1.32),0.38),((4.55,0.45,1.75),0.34)]:
    sphere("leaf",loc,(s,s*0.85,s),GREEN)
# floor lamp left
cyl("lampstand",(-4.6,2.4,0.85),0.04,1.7,INK)
bpy.ops.mesh.primitive_cone_add(location=(-4.6,2.4,1.85), radius1=0.42, radius2=0.28, depth=0.55, vertices=24)
lamp=bpy.context.object; lamp.data.materials.append(mat("shade",(1,0.9,0.65),0.8,0.5))
# shelf + boxes on wall
box("shelf",(0.4,2.95,2.9),(2.0,0.35,0.08),WOOD)
for i,c in enumerate([CORAL,MINT,GOLD,SKY]):
    box(f"shelfbook{i}",(-0.25+i*0.34,2.95,3.12),(0.24,0.24,0.36),c)

# ---- Character ----
root=bpy.data.objects.new("Presenter",None); sc.collection.objects.link(root)
root.empty_display_size=0.2
# legs (hips at z .92), pants ink, shoes coral
legL=limb("legL",(-0.17,0,0.95),0.13,0.82,INK,root)
legR=limb("legR",(0.17,0,0.95),0.13,0.82,INK,root)
for leg in (legL,legR):
    box("shoe",(0,0.10,-0.86),(0.20,0.38,0.12),CORAL,parent=leg)
# torso coral hoodie: scaled sphere + belly
sphere("torso",(0,0,1.38),(0.42,0.30,0.50),CORAL,parent=root)
sphere("belly",(0,-0.10,1.22),(0.36,0.26,0.34),CORAL,parent=root)
box("pocket",(0,-0.32,1.18),(0.36,0.08,0.24),mat("coralD",(0.82,0.28,0.34)),parent=root)
cyl("collar",(0,0,1.84),0.20,0.14,WHITE,parent=root)
# arms shoulders
armL=limb("armL",(-0.44,0,1.72),0.105,0.68,CORAL,root)
armR=limb("armR",(0.44,0,1.72),0.105,0.68,CORAL,root)
for arm in (armL,armR):
    sphere("hand",(0,0,-0.72),(0.11,0.11,0.12),SKIN,parent=arm)
armL.rotation_euler.y=0.14; armR.rotation_euler.y=-0.14
# head group
head=bpy.data.objects.new("Head",None); sc.collection.objects.link(head)
head.location=(0,0,2.02); head.parent=root
sphere("headball",(0,0,0.22),(0.34,0.32,0.36),SKIN,parent=head)
sphere("hair",(0,0.06,0.42),(0.36,0.34,0.28),HAIR,parent=head)
sphere("hairfront",(0,-0.16,0.50),(0.32,0.20,0.16),HAIR,parent=head)
for dx in (-0.13,0.13):
    sphere("eye",(dx,-0.30,0.26),(0.045,0.03,0.06),INK,parent=head)
    sphere("glint",(dx+0.015,-0.325,0.29),(0.015,0.01,0.02),WHITE,parent=head)
    sphere("cheek",(dx*1.7,-0.27,0.10),(0.07,0.03,0.05),mat("cheek",(0.98,0.62,0.58)),parent=head)
sphere("nose",(0,-0.33,0.16),(0.05,0.04,0.05),mat("nose",(0.95,0.66,0.48)),parent=head)
# smile: torus arc approximated by thin rotated torus segment (full small torus half-buried)
bpy.ops.mesh.primitive_torus_add(location=(0,-0.30,0.08), major_radius=0.10, minor_radius=0.018,
                                 major_segments=24, minor_segments=8, rotation=(0,0,0))
smile=bpy.context.object; smile.name="smile"; smile.scale=(1,0.35,0.7)
smile.data.materials.append(INK); smile.parent=head
for dx in (-0.34,0.34):
    sphere("ear",(dx,0,0.20),(0.07,0.06,0.09),SKIN,parent=head)

# ---- Lights / world ----
world=bpy.data.worlds.new("W"); sc.world=world; world.use_nodes=True
world.node_tree.nodes["Background"].inputs[0].default_value=(0.98,0.95,0.88,1)
world.node_tree.nodes["Background"].inputs[1].default_value=0.55
def light(name,typ,loc,energy,color=(1,0.96,0.9),size=3):
    d=bpy.data.lights.new(name,typ); d.energy=energy; d.color=color
    if typ=='AREA': d.shape='RECTANGLE'; d.size=size; d.size_y=size*1.4
    if typ=='SUN': d.angle=0.6
    o=bpy.data.objects.new(name,d); sc.collection.objects.link(o); o.location=loc
    return o
sun=light("sun",'SUN',(-3,-2,6),2.2); sun.rotation_euler=(math.radians(50),0,math.radians(-30))
key=light("key",'AREA',(0,-4.5,4.2),650); key.rotation_euler=(math.radians(65),0,0)
fill=light("fill",'AREA',(4,-3,2.5),220,(0.85,0.95,1)); fill.rotation_euler=(math.radians(75),0,math.radians(25))

# ---- Camera + target ----
target=bpy.data.objects.new("Target",None); sc.collection.objects.link(target)
cam_data=bpy.data.cameras.new("Cam"); cam_data.lens=34
cam=bpy.data.objects.new("Camera",cam_data); sc.collection.objects.link(cam); sc.camera=cam
con=cam.constraints.new('TRACK_TO'); con.target=target
con.track_axis='TRACK_NEGATIVE_Z'; con.up_axis='UP_Y'

# ---- Animation: walk left->right, turn & wave at end ----
def key(obj, frame):
    obj.keyframe_insert("location", frame=frame)
    obj.keyframe_insert("rotation_euler", frame=frame)

for f in range(1, FRAMES+1):
    t=(f-1)/(FRAMES-1)              # 0..1
    # ease walk from x=-2.6 to 1.6 during first 78%, then stop & face camera
    wt=min(t/0.78,1.0); we=wt*wt*(3-2*wt)
    x=-2.6+4.2*we
    walking = 1.0 if t<0.78 else max(0.0,1-(t-0.78)/0.06)
    phase=(f-1)/30*2*math.pi*1.55   # steps
    bob=abs(math.sin(phase))*0.055*walking
    root.location=(x,0.15,bob)
    # face walking direction (+X => rot z -90deg?) model faces -Y; rotate to face +X
    face_walk=math.radians(68)     # mostly profile, slight toward camera
    face_cam=math.radians(8)
    blend=0.0 if t<0.80 else min(1.0,(t-0.80)/0.10)
    blend=blend*blend*(3-2*blend)
    root.rotation_euler=(0,0,face_walk+(face_cam-face_walk)*blend)
    swing=math.sin(phase)*0.62*walking
    legL.rotation_euler=(swing,0,0); legR.rotation_euler=(-swing,0,0)
    armL.rotation_euler=(-swing*0.75,0.14,0)
    if t<0.86:
        armR.rotation_euler=(swing*0.75,-0.14,0)
    else:  # wave
        w=(t-0.86)/0.14
        armR.rotation_euler=(0,-2.65+math.sin(w*math.pi*5)*0.45,0)
    head.rotation_euler=(math.sin(phase*2)*0.03*walking,0,math.sin(phase)*0.05*walking)
    if f%3==1 or f==FRAMES:
        key(root,f)
        for o in (legL,legR,armL,armR,head):
            o.keyframe_insert("rotation_euler", frame=f)
    # camera follows smoothly, slight dolly-in
    cx=x*0.82
    cam.location=(cx,-6.4+0.9*t,2.35-0.25*t)
    target.location=(x*0.95,0.3,1.35)
    if f%6==1 or f==FRAMES:
        cam.keyframe_insert("location", frame=f)
        target.keyframe_insert("location", frame=f)

print("ENGINE", sc.render.engine, "OUT", OUT)
if os.environ.get("STILL"):
    sc.frame_set(int(os.environ["STILL"]))
    sc.render.image_settings.media_type = 'IMAGE'
    sc.render.image_settings.file_format = 'PNG'
    sc.render.filepath = os.path.abspath("still.png")
    bpy.ops.render.render(write_still=True)
    print("STILL_DONE")
else:
    bpy.ops.render.render(animation=True)
print("RENDER_DONE", OUT, os.path.getsize(OUT) if os.path.exists(OUT) else -1)
