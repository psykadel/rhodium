"""Rebuild the B-3 / Leslie scene and articulated mesh from the repository root.

blender -b -t 4 -P art/organ.py
Append -- draft to skip the ambient occlusion pass during modeling.
Dimensions in millimetres, Z up, player at negative Y. The scene origins
and travel exported here are also used for touch rays and camera framing.
"""
import bpy
from collections import defaultdict
from math import sin, cos, tau, pi, sqrt, atan2, acos, exp
from mathutils import Euler, Vector
from mathutils.bvhtree import BVHTree
from pathlib import Path
from struct import pack
import sys

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'
scene.unit_settings.scale_length = .001
draft = 'draft' in sys.argv
out = Path('target/b3' if draft else 'assets')
out.mkdir(parents=True, exist_ok=True)
parts = defaultdict(list)
joints = {}
PRESETS = 12
LOW, HIGH = 21, 108
MANUAL = PRESETS + HIGH - LOW + 1
PEDALS = 1 + 2 * MANUAL
STOPS = PEDALS + 25
TABS = STOPS + 38
COVER = TABS + 12
SHAFT = COVER + 4
PICKUPS = SHAFT + 1
GENERATOR = PICKUPS + 91
HUB = GENERATOR + 8
COIL = HUB + 1
SCAN = COIL + 1
current = 0
materials = []
# Colour, reflectance, highlight width and the surface families in studio.frag.
# 1–3 are the three cuts of walnut, 4 is grille cloth, 5 matched veneer,
# 6 pedal oak, 7–8 manual keys, 9 satin nickel and 10 rotating cloth.
def material(name, rgb, spec=.22, gloss=32, grain=0):
    m = bpy.data.materials.new(name)
    c = bytes.fromhex(rgb)
    m.diffuse_color = (*[(v / 255) ** 2.2 for v in c], 1)
    m.roughness = (2 / gloss) ** .25
    m.metallic = max(0, min(1, spec - .3))
    materials.append((m, c, spec, gloss, grain))
    return len(materials)-1

wood = material("Black walnut · long", "783f26", .32, 65, 1)
post = material("Black walnut · upright", "6a3922", .38, 65, 2)
trim = material("Hand rubbed edge", "582915", .44, 76, 1)
panel = material("Matched leaf", "8d4b2c", .35, 59, 5)
cheek = material("Walnut · return", "71391c", .35, 62, 3)
oak = material("Pedal oak", "c79655", .17, 43, 6)
ebony = material("Ebonised toe cap", "211b1a", .29, 75, 6)
dark = material("Black phenolic", "121113", .23, 89)
rubber = material("Rubber", "29282a", .09, 18)
void = material("Shadow", "070609", .02, 12)
ivory = material("Ivory lettering", "fff7e7", .19, 46)
cream = material("Bakelite", "ecdab6", .36, 67)
white_key = material("Waterfall ivory", "fff8eb", .27, 90, 7)
black_key = material("Polished phenolic", "141316", .32, 108, 8)
preset_key = material("Reverse ivory", "f3e4c6", .31, 84, 7)
brown = material("Subharmonic", "864422", .25, 49)
patina = material("Antique brass", "b58145", .86, 44)
gold = material("Satin brass", "d99e4f", .98, 65)
bright = material("Inlay", "ffdc94", .87, 61)
chrome = material("Nickel", "a4a29f", .86, 76, 9)
bar = material("Anodised shank", "39393c", .36, 66, 9)
faceplate = material("Satin stop rail", "171617", .135, 34)
letter = material("Screened legends", "f5deb3", .17, 32)
alloy = material("Pole wheel", "999b9e", .84, 69)
steel = material("Blued steel", "4d5056", .56, 40)
felt = material("Burgundy felt", "ac2220", .06, 14)
graphite = material("Rotor enamel", "424248", .29, 33)
copper = material("Enamel winding", "d06531", .69, 33)
winding = material("Pickup bobbin", "783a1b", .43, 54)
belt = material("V-belt", "3a2920", .16, 26)
diffuser = material("Moulded diffuser", "383438", .30, 69)
paper = material("Cone paper", "4c4849", .06, 11)
basket = material("Cast frame", "72787a", .51, 46)
rotor = material("Rotor cloth", "292831", .09, 21, 10)
tweed = material("Speaker weave", "755641", .038, 12, 4)
cloth = material("Grille cloth", "4a3428", .035, 8, 4)

def group(name):
    global layer
    layer = bpy.data.collections.new(name)
    scene.collection.children.link(layer)

def joint(index=0, origin=(0,0,0), axis=(1,0,0), angle=0, travel=(0,0,0)):
    global current
    current = index
    joints[index] = (*origin, *axis, angle, *travel)

def obj(data, mat, loc, bevel=0, rot=(0,0,0), segments=2):
    ob = bpy.data.objects.new(materials[mat][0].name, data)
    layer.objects.link(ob)
    ob.location = loc
    ob.rotation_euler = rot
    ob.data.materials.append(materials[mat][0])
    ob["part"] = current
    if bevel:
        b = ob.modifiers.new('Edge radius', 'BEVEL')
        b.width, b.segments, b.harden_normals = bevel, segments, True
        ob.modifiers.new('Surface normals', 'WEIGHTED_NORMAL')
    parts[current].append((ob,mat))
    return ob

def mesh(loc, verts, faces, mat, bevel=0, rot=(0,0,0), segments=2, smooth=False):
    me = bpy.data.meshes.new('B-3')
    me.from_pydata(verts, [], faces)
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
    return obj(me, mat, loc, bevel, rot, segments)

def box(x,y,z,w,d,h,mat=wood,r=1.5,tilt=0,spin=0,segments=2):
    v = [(a*w*.5,b*d*.5,c*h*.5) for c in (-1,1) for a,b in ((-1,-1),(1,-1),(1,1),(-1,1))]
    f = [(3,2,1,0),(4,5,6,7)]+[(i,(i+1)%4,(i+1)%4+4,i+4) for i in range(4)]
    return mesh((x,y,z),v,f,mat,r,(tilt,0,spin),segments)

def moulding(loc, width, profile, mat, radius, angle=0, segments=2):
    # Extrude a side profile across the local X axis.
    n=len(profile)
    v=[(x,y,z) for x in (-width/2,width/2) for y,z in profile]
    faces=[tuple(reversed(range(n))),tuple(range(n,2*n))]
    faces.extend((i,(i+1)%n,(i+1)%n+n,i+n) for i in range(n))
    return mesh(loc,v,faces,mat,radius,(angle,0,0),segments)

def lathe(pos, profile, mat, count=32, rot=(0,0,0), arc=tau):
    # Consecutive rings allow turned spindles, bell interiors and a real
    # opening in the lower rotor rather than a black stripe on a cylinder.
    n = count if arc == tau else count+1
    v = [(r*cos(i*arc/count), r*sin(i*arc/count),z) for z,r in profile for i in range(n)]
    f = []
    for j in range(len(profile)-1):
        for i in range(count):
            a, b = j*n+i, j*n+(i+1)%n
            f.append((a,b,b+n,a+n))
    return mesh(pos,v,f,mat,rot=rot,smooth=True)

def rod(pos, r, h, mat, rot=(0,0,0), n=20):
    b = min(h*.18,r*.14,1.2)
    return lathe(pos,[(-h/2,.01),(-h/2,r-b),(-h/2+b,r),(h/2-b,r),(h/2,r-b),(h/2,.01)],mat,n,rot)

def label(pos, body, size, mat=bright, angle=pi/2, spacing=1.14):
    f = bpy.data.curves.new(body, 'FONT')
    f.body, f.size, f.space_character = body, size, spacing
    f.align_x = f.align_y = 'CENTER'
    f.resolution_u = 3
    return obj(f,mat,pos,rot=(angle,0,0))

def wire(points, r, mat, resolution=3):
    c = bpy.data.curves.new('Bent wire', 'CURVE')
    c.dimensions, c.bevel_depth = '3D', r
    c.bevel_resolution, c.resolution_u = 1, resolution
    c.use_fill_caps = True
    path = c.splines.new('BEZIER')
    path.bezier_points.add(len(points)-1)
    for point, pos in zip(path.bezier_points,points):
        point.co=pos
        point.handle_left_type = point.handle_right_type = 'AUTO'
    return obj(c,mat,(0,0,0))

def fastener(x,y,z,r=2.6,mat=chrome,angle=.45):
    rod((x,y,z),r,1.5,mat,n=14)
    box(x,y,z+.8,1.46*r,.27*r,.2,void,0,spin=angle)

def screw(x,y,z,r=3):
    rod((x,y,z),r,2,chrome,(pi/2,0,0),12)
    box(x,y-1.15,z,1.4*r,.6,.72,void,0,.0)

# Cabinet and four turned legs.
group('01   Console  /  walnut case')
joint()
for x in (-545,545):
    for y in (-156,312):
        box(x,y,78,53,59,147,post,4)
        box(x,y,8,58,64,10,trim,3)
        rod((x,y,3),21,6,rubber,n=16)
        box(x,y,143,60,66,9,trim,2.8)
        outline = [(130,27),(143,27),(148,31),(157,31),(161,28),(163,27),
                   (168,29),(182,25),(200,20),(206,19),(210,24),(214,27),
                   (221,27),(226,20),(236,19),(249,17.6),(276,18.2),
                   (323,20),(350,22.4),(365,23),(373,22),(377,20),(382,25),(389,29),(398,29),(402,24),(410,22),
                   (418,22),(428,25),(439,30),(449,32.8),(457,33),(464,31.9),(479,25),(485,22),
                   (492,24),(495,30),(506,30),(512,26),(525,25),(532,33)]
        lathe((x,y,0),outline,post,32)
        for z,r in ((169,29),(214,28),(387,30),(502,32)):
            lathe((x,y,z),[(-3,r-3),(-2.5,r-1),(-1.5,r),
                           (1.5,r),(2.5,r-1),(3,r-3)],trim,24)
        box(x,y,565,70,74,80,post,4)
        box(x,y,532,77,80,10,trim,3)
        box(x,y,540,74,79,5,wood,1.5)
        if y < 0:
            screw(x,y-30,77,4.25)
    box(x,78,78,43,469,65,cheek,4)
    box(x,78,110,48,460,9,trim,2)
    box(x,78,611,61,521,90,cheek,4)
box(0,309,86,1085,45,71,wood,4)
box(0,305,390,1067,65,268,post,5)
box(0,267,267,1072,24,31,trim,3)
# Three inset screens behind the legs.
joint(COVER)
box(0,265,396,1006,16,203,void,3)
box(0,254,396,992,10,185,cloth,1)
joint()
for z in (300,492):
    box(0,246,z,1018,37,17,trim,4)
    box(0,226,z,1011,5,6,wood,2)
joint(COVER)
for x in (-500,-166,166,500):
    box(x,242,396,23,30,187,post,4)
    for z in (301,491):
        screw(x,223,z,2.65)
for center in (-333,0,333):
    for j in (-2,-1,0,1,2):
        box(center+j*52,239,396,13,23,184,post,4)
joint()
box(0,268,582,1084,127,148,wood,6)
box(0,76,641,1192,650,48,wood,6)
box(0,75,620,1199,655,9,trim,3)
box(0,72,646,1199,653,4,trim,1.4)
box(0,83,664,1212,668,21,trim,5)
box(0,145,696,1130,478,67,wood,3)
box(0,216,763,1107,354,100,wood,3)
box(0,290,855,1127,207,123,wood,3)
# Stepped end cheeks with a curved front and a rolled back edge.
for sign in [-1,1]:
    x=sign*569
    profile=[(-251,665),(413,665),(413,917),(138,917),(138,859),
             (45,859),(45,817),(-113,817),(-113,765),(-251,765)]
    moulding((x,0,0),74,profile,cheek,13,segments=6)
    box(x,82,671,77,666,13,wood,3)
    box(sign*517,-151,734,25,163,46,trim,3)
    box(sign*517,-23,796,25,151,41,trim,3)
    box(sign*568,270,910,74,292,24,trim,5)
    for y,z in [(-198,757.3),(-65,816.8)]:
        fastener(sign*516,y,z,3.1,gold,sign*.64)
# Rebate beneath the lid clears the retracted drawbar shafts.
moulding((0,0,0),1215,[(122,912),(141,912),(178,938),(187,938),(187,912),
                       (420,912),(420,946),(122,946)],wood,7,segments=5)
box(0,121,928,1199,9,14,trim,3)
box(0,116,921,1189,4,3,wood,.5)
box(0,124,910,1067,12,13,wood,3)
box(0,117.5,907,1054,2,1.7,gold,.45)
box(0,-242,697,1080,31,58,wood,7,segments=4)
box(0,-258,713,1061,2,2,gold,.4)
box(0,-257.8,709,1061,1.5,1.2,trim,.36)
box(0,-258,674,1064,3,4,trim,.6)
label((0,-258.7,693),'H A M M O N D',24)
for x in (-507,-362,362,507):
    screw(x,-258,692)
# The music rack rests folded against the top.
box(0,286,948.4,764,194,6,trim,2.7)
box(0,286,952.2,760,191,5.5,wood,2.3)
box(0,193,956,758,10,6,trim,2.5)
for x in (-287,287):
    box(x,187,947,54,22,2.8,patina,.9)
    for side in (-1,1):
        fastener(x+side*18,181,948.7,2.4,steel)
    for i in range(-1,2):
        rod((x+i*17.7,192,952),4.85,17.4,patina,(0,pi/2,0),14)
# Each manual has its own C–B reverse presets followed by a full A0–C8
# waterfall keyboard. Keep the existing case, rail and pivot depth.

group('02   Swell and Great  /  waterfall manuals')
def waterfall(loc, path, mat):
    # Continue the playing surface down the nose with a quarter round.
    # Keep the side bevel much smaller so adjacent keys remain distinct.
    count = len(path)
    r = 3.35
    vertices = [(x,y,-24) for x,y in path] + [(x,max(r,y),0) for x,y in path]
    faces = [tuple(reversed(range(count))), tuple(range(count,2*count))]
    nose = [(0,1)]
    for i in range(5):
        a = i*pi/10
        n = len(vertices)
        nose.append((n,n+1))
        vertices.extend((x,r*(1-cos(a)),r*(sin(a)-1)) for x,_ in path[:2])
    nose.append((count,count+1))
    for (a,b),(c,d) in zip(nose,nose[1:]):
        faces.append((a,b,d,c))
    for i in range(1,count):
        j = (i+1)%count
        edge = [i,j]
        if j == 0:
            edge.extend(left for left,_ in nose[1:-1])
        edge.extend((count+j,count+i))
        if i == 1:
            edge.extend(right for _,right in reversed(nose[1:-1]))
        faces.append(edge)
    ob = mesh(loc,vertices,faces,mat,.56)
    for i in range(2,2+len(nose)-1):
        ob.data.polygons[i].use_smooth = True

def accidental(loc, mat):
    # The moulded key has sloping cheeks and a receding leading edge.
    v = [(x*width*pitch,y,z) for z,width,start in [(-5,.268,44.5),(14,.224,47.1)]
         for x,y in ((-1,start),(1,start),(1,125),(-1,125))]
    faces = [(3,2,1,0),(4,5,6,7)]+[(i,(i+1)%4,(i+1)%4+4,i+4) for i in range(4)]
    mesh(loc,v,faces,mat,1.55,segments=3)

naturals = [0,2,4,5,7,9,11]
keys = list(range(PRESETS)) + list(range(LOW,HIGH+1))
whites = [j for j,n in enumerate(keys) if n%12 in naturals]
pitch = 1008 / len(whites)
for m,(front,top) in enumerate([(-94,809),(-224,748)]):
    joint()
    # Leave a full stroke below a played key, including its rounded lip.
    box(0,front+68,top-44,1026,125,14,void,1)
    box(0,front+129,top+4,1015,5,10,felt,1.4)
    box(0,front+131,top+10,1015,5,2.5,dark,.7)
    box(0,front+134,top-6,1020,12,30,trim,2)
    for i,j in enumerate(whites):
        preset = j < PRESETS
        x = (i-(len(whites)-1)/2)*pitch
        part = 1 + MANUAL*m + j
        joint(part,(x,front+162,top-8),angle=.052 if preset else .067)
        left = i > 0 and j-whites[i-1] == 2
        right = i+1 < len(whites) and whites[i+1]-j == 2
        l, r = -pitch*.484, pitch*.484
        a,b = l+pitch*.275*left, r-pitch*.275*right
        path = [(l,0),(r,0)]+([(r,44),(b,44)] if right else [])+[(b,125),(a,125)]+([(a,44),(l,44)] if left else [])
        waterfall((x,front,top),path,black_key if preset else white_key)
        if right:
            sharp = x+pitch/2
            joint(part+1,(sharp,front+162,top),angle=.075)
            accidental((sharp,front,top),preset_key if preset else black_key)
    joint()
    box(0,front+7,top-42,1008,15,12,trim,1.8)
    box(0,front-.65,top-38,1007,1.5,2.1,wood,.6)
    # Recess the divider so a latched B preset stays reachable at an angle.
    box(-504+7*pitch,front+60,top-10,.32,127,11,steel,.07)
# The 25 pedals form a shallow bowl. Narrow the oak at each accidental so
# either neighbour can travel the full stroke without touching its shoulder.
group('03   Pedal clavier and swell pedal')
box(0,-97,16,932,742,20,void,4)
for y in (-477,274):
    box(0,y,35,963,37,64,wood,7)
    box(0,y-18,49,954,3,7,trim,1.3)
    box(0,y-19,56,950,2,2,wood,.65)
    for x in (-435,435):
        screw(x,y-18.8,31,3.5)
for sign in (-1,1):
    box(468*sign,-106,46,36,709,86,cheek,5)
    box(468*sign,-101,88,40,717,9,trim,2)
    box(468*sign,-104,95,42,717,8,cheek,3)

def pedal(x, z, path, height, mat, radius):
    pts = [(x*(1-(y+112)*.00012)+u,y,z+h)
           for h in (-height/2,height/2) for u,y in path]
    n = len(path)
    faces = [tuple(reversed(range(n))),tuple(range(n,2*n))]
    faces.extend((i,(i+1)%n,n+(i+1)%n,n+i) for i in range(n))
    mesh((0,0,0),pts,faces,mat,radius,segments=3)

for i in range(15):
    x=(i-7)*57.8
    n=i//7*12+naturals[i%7]
    z=62+14*((i-7)/7)**2
    left=i>0 and (i-1)%7 in (0,1,3,4,5)
    right=i<14 and i%7 in (0,1,3,4,5)
    joint(PEDALS+n,(x,195,z),angle=.024)
    blade=[(-24.5,-449),(24.5,-449)]
    if right:
        blade.extend([(24.5,-198),(11,-189)])
    blade.extend([(11 if right else 24.5,189),(-11 if left else -24.5,189)])
    if left:
        blade.extend([(-11,-189),(-24.5,-198)])
    pedal(x,z,blade,32,oak,4.5)
    if right:
        sharp=x+28.9
        joint(PEDALS+1+n,(sharp,195,z+31),angle=.049)
        pedal(sharp,z+12,[(-12,-173),(12,-173),(11,189),(-11,189)],33,ebony,3)
        pedal(sharp,z+37,[(-15.5,-183),(15.5,-183),(14.5,184),(-14.5,184)],35,ebony,5)
joint()
box(0,230,109,903,66,144,wood,5)
box(0,194,90,895,5,105,void,1)
box(0,201,161,913,130,47,wood,5)
box(0,139,144,907,13,11,trim,3)
box(0,139,173,901,8,4,trim,1)
for x in (-420,-223,0,352,420):
    screw(x,135,159,3)
# A cast pivot carries the swell pedal above the highest sharp at heel down.
box(168,163,194,154,54,24,steel,4)
for side in (-1,1):
    x=168+side*64
    box(x,96,193,12,114,20,graphite,4,-.03)
    box(x,45,197,12,48,18,steel,3,-.35)
    rod((x,25,205),12,18,steel,(0,pi/2,0))
    rod((x+side*10,25,205),7,7,chrome,(0,pi/2,0))
rod((168,25,205),8,136,graphite,(0,pi/2,0))
joint(TABS+9,(168,25,205),angle=-.37)
for x in (130,206):
    lathe((x,25,205),[(-14,8.6),(-14,14),(-12,16),(12,16),
                        (14,14),(14,8.6),(-14,8.6)],steel,20,(0,pi/2,0))
def shoe(x,y,z):
    z+=11
    return 168+x,25+y*cos(.65)-z*sin(.65),205+y*sin(.65)+z*cos(.65)
box(*shoe(0,0,12),157,234,18,graphite,6,.65)
box(*shoe(0,0,21),155,231,5,steel,2.2,.65)
box(*shoe(0,0,25),151,228,9,rubber,4,.65)
for x in (-70,70):
    box(*shoe(x,0,30),4.5,218,5,dark,1.5,.65)
for i in range(-10,11):
    box(*shoe(0,9.2*i,30),133,7.3,5,dark,1.7,.65)
for y in (-104,104):
    box(*shoe(0,y,30),135,10,5,dark,2,.65)
    for x in (-54,54):
        rod(shoe(x,y,32.5),2.8,2,chrome,(.65,0,0),12)

# Drawbar rods slide through a sloping stop rail. Default pose is pushed in.
group('04   Stop rail  /  drawbars and tabs')
joint()
# Keep the lettering editable in Blender. The studio renderer filters
# these fine strokes into a texture on the supporting part.
def printed(index,kind):
    materials.append((*materials[index][:-1],kind))
    return len(materials)-1

silk=printed(letter,11)
digit=printed(ivory,12)
printed_plate=printed(faceplate,13)
printed_lip=printed(dark,14)
printed_bar=printed(bar,15)
tilt=.62
C,S=cos(tilt),sin(tilt)
def rail(x,along,lift):
    return x, 39+C*along-S*lift, 821+S*along+C*lift

def tab(x,t,h,w,d,l,m,r=1):
    return box(*rail(x,t,h),w,d,l,m,r,tilt)

def legend(x,t,body,size=7,mat=silk,height=2.84):
    return label(rail(x,t,height),body,size,mat,tilt,1.05)

tab(0,61,-8,1060,140,21,printed_plate,4)
tab(0,119,-4.5,1054,21,16,trim,3)
tab(0,119,21,1054,21,16,trim,3)
for x in (-441,441):
    tab(x,119,8,170,20,14,trim,1)
tab(0,1,1,1050,7,7,steel,1.3)
tab(0,1,4.7,1049,5.6,1.4,chrome,.64)
tab(0,104,18,700,15,11,printed_lip,1.6)
tab(0,97,16,698,1.7,2.1,steel,.45)
for x in (-352,352):
    tab(x,55,3,5,106,5,trim,1)
    tab(x,55,5,1.5,105,1.5,chrome,.4)
# The shanks enter individual felt-lined slots. The stationary footage
# markings remain legible at zero, when all eight numbers are tucked away.
footage=("16'","5 1/3'","8'","4'","2 2/3'","2'","1 3/5'","1 1/3'","1'")
for i in range(38):
    bank=sum(i>=n for n in (9,18,20,29))
    x=(i-18.5)*17+(bank-2)*11
    rank=(i if i<20 else i-20)%9
    tone=brown if rank<2 else dark if rank in (4,6,7) else cream
    joint()
    for side in (-1,1):
        tab(x+side*7.2,102,7.6,2.1,8,10,rubber,.44)
    word=("16'","8'")[i-18] if i in (18,19) else footage[rank]
    legend(x,103.4,word,5.15 if len(word)>3 else 6.45,height=23.82)
    joint(STOPS+i,travel=(0,-67*C,-67*S))
    tab(x,128,7.6,11.4,85,6,printed_bar,.8)
    for k in range(8):
        legend(x,100+k*8.375,str(k+1),8.9,digit,10.88)
    cap=[(-9,-8.4),(8.7,-8.4),(8.7,9),(7,10.6),
         (3.7,10.6),(0,9.5),(-3.7,10.6),(-7,10.6),(-9,8.8)]
    moulding(rail(x,87,12.2),16.1,cap,tone,1.45,tilt)
    tab(x,87,21.8,12.8,.94,.55,bar if tone==cream else gold,.22)
joint()
# Soft / normal, vibrato on each manual, and the four percussion tablets.
for x,body,w in [(-507,'VOLUME',0),(-465,'VIBRATO',8),(435,'PERCUSSION',42)]:
    legend(x,98,body,6.8,silk)
    if w:
        for side in (-1,1):
            tab(x+side*(w/2+len(body)*2.4),98,2.72,w,.66,.3,gold,.1)
rocker=[(-22,-3.6),(22,-3.6),(23.5,-1.8),(23.5,3.4),(21.5,5.3),
        (10,4.2),(0,3.9),(-10,4.2),(-21.5,5.3),(-23.5,3.4),(-23.5,-1.8)]
for i,(x,on,off) in enumerate([(-479,'SWELL','OFF'),(-451,'GREAT','OFF'),(-507,'SOFT','NORM'),
                                (379,'ON','OFF'),(416,'SOFT','NORM'),(453,'FAST','SLOW'),(490,'3RD','2ND')]):
    tab(x,48,3.2,26,54,1.35,void,.62)
    for side in (-1,1):
        tab(x+side*12,48,4.7,1.7,52,3.6,dark,.6)
        tab(x,48+side*25,4.6,23.4,2.5,2.5,steel,.68)
    legend(x,83,on,7.1)
    legend(x,13,off,6.5)
    joint(TABS+i,rail(x,48,15),angle=-.52)
    moulding(rail(x,48,15),21.8,rocker,cream,1.38,tilt+.26)
    joint()

# Fluted Bakelite scanner selector with a raked pointer and six detents.
x=-396.5
rod(rail(x,52,4.2),27.5,2.9,chrome,(tilt,0,0),44)
rod(rail(x,52,5.8),25.7,2,dark,(tilt,0,0),48)
for i,name in enumerate(['V1','V2','V3','C1','C2','C3']):
    a=-2.30+.92*i
    legend(x+35.4*sin(a),52+35.4*cos(a),name,7.6)
    rod(rail(x+28.9*sin(a),52+28.9*cos(a),3.2),.87,1,gold,(tilt,0,0),10)
joint(TABS+7,rail(x,52,0),(0,-S,C),-4.60)
def selector():
    profile=[(7,21),(9,23),(12,23),(23,21.5),(25,20)]
    n=72
    v=[]
    for z,r in profile:
        for i in range(n):
            radius=r-.85*(i%2)
            v.append((radius*cos(tau*i/n),radius*sin(tau*i/n),z))
    faces=[]
    for j in range(len(profile)-1):
        for i in range(n):
            a,b=n*j+i,n*j+(i+1)%n
            faces.append((a,b,b+n,a+n))
    mesh(rail(x,52,0),v,faces,dark,rot=(tilt,0,0))
selector()
lathe(rail(x,52,0),[(24.5,19.7),(25.1,19.8),(26.6,18.2),(27.5,13.8),
                     (27.7,5),(27.7,.01)],dark,48,(tilt,0,0))
# The marker starts at V1 and rotates with the same joint as the knob.
a=-2.30
tip=box(*rail(x+14*sin(a),52+14*cos(a),27.4),2.8,18,2.2,ivory,.65)
tip.rotation_euler=(Euler((tilt,0,0)).to_matrix() @ Euler((0,0,-a)).to_matrix()).to_euler()
joint()
# Both power switches share a recessed, nickel-edged mounting plate.
box(569,173,946.6,66,67,2.6,steel,1.25)
box(569,173,948,64,65,1.7,faceplate,.8)
for j,name in enumerate(['START','RUN']):
    x=554+j*30
    box(x,177,949,25,40,1.2,void,.5)
    label((x,149,949.3),name,6.8,letter,0)
    joint(TABS+10+j,(x,177,958),angle=-.58)
    moulding((x,177,958),20,[(u*.74,v*.76) for u,v in rocker],cream,1.3,.29)
    joint()
for y in (145,200):
    rod((569,y,949),1.76,1.2,chrome,n=12)
    box(569,y,949.65,2.9,.42,.22,dark,0)

# The lever travels through a real slot between two halves of the housing.
hub=(-429,-259,666)
turn=(0,0,pi)
lathe(hub,[(-14,.01),(-14,60),(-13,65),(-10,68),(-6,68),(-5,66),(-5,.01)],dark,50,turn,pi)
lathe(hub,[(5,.01),(5,66),(6,68),(10,68),(14,64),(15,61),(15,.01)],dark,50,turn,pi)
lathe(hub,[(-6,58),(6,58)],void,44,turn,pi)
for start in (pi,1.5*pi+.61):
    lathe(hub,[(-5,67),(5,67)],graphite,22,(0,0,start),pi/2-.61)
box(-429,-257,666,132,6,29,dark,2)
for x,word in [(-464,'CHORALE'),(-394,'TREMOLO')]:
    label((x,-283,681.45),word,8,letter,0)
for sign in (-1,1):
    a=sign*.475
    box(-429+sin(a)*51,-259-cos(a)*51,681.26,1.8,11,.65,letter,.28,spin=a)
    rod((-429+sign*54,-272,681),1.78,1.3,chrome,n=12)
joint(TABS+8,hub,(0,0,1),.95)
a=-.475
lathe(hub,[(58.2,3.8),(80,3.8),(80,7.5),(84,7.5)],chrome,22,(pi/2,0,a))
lathe(hub,[(83,6.3),(83,8.5),(85,9.6),(91,10),(105,11),(111,11.6),
           (115,10.4),(117,7.5),(118,.01)],cream,28,(pi/2,0,a))

# Counter-rotating 122, on the right and slightly behind the organ.
group('05   Leslie 122  /  cabinet')
joint()
X,Y=1040,313
# Rolled edge mouldings on the veneered plinth and crown.
for z,h,w,d,m,r in [(18,32,654,473,trim,3),(36,13,695,502,post,3),
                     (47,16,712,518,wood,5),(56,6,719,523,trim,2),
                     (64,10,715,520,wood,3),(1005,16,714,522,trim,4),
                     (1015,8,719,525,wood,2.5),(1021,5,710,518,trim,1.8),
                     (1034,24,724,526,wood,7)]:
    box(X,Y,z,w,d,h,m,r,segments=3)
box(X,Y+236,530,701,28,970,post,4)
# Each louver has a sloping mouth, undercut return and rounded nosing.
def louver(loc, span, pitch, side=0):
    profile=[(-15,-.25),(-12,-.31),(-2,-.31),(12,-.12),(12,.16),
             (7,.29),(-5,.29),(-10,.205),(-15,-.14)]
    ob=moulding(loc,span,[(q,h*pitch) for q,h in profile],cheek if side else wood,1.8)
    ob.rotation_euler.z=side*pi/2

for sign in (-1,1):
    x=X+sign*340
    for y in [Y-230,Y+219]:
        box(x,y,533,34,50,950,post,6)
    for z,h in [(86,50),(612,224),(985,48)]:
        box(x,Y,z,34,435,h,cheek,3)
    for z,h,count in [(305,394,10),(841,243,6)]:
        box(x-sign*17,Y,z,10,427,h,tweed,1)
        for i in range(count):
            louver((x,Y,z-h/2+(i+.5)*h/count),428,h/count,sign)
    for z in (110,502,723,964):
        box(x+sign*14,Y,z,6,430,7,trim,1.9)
# The two speakers project through apertures into separate rotor chambers.
def baffle(z, bore):
    n = 56
    verts, faces = [], []
    for i in range(n):
        # Walk around the outside edge so the four corners stay square.
        side, t = divmod(i,n//4)
        k = t*8/n-1
        x,y = ((1,k),(-k,1),(-1,-k),(k,-1))[side]
        x,y = x*326,y*228
        r=bore/sqrt(x*x+y*y)
        verts.extend([(x,y,-10),(x,y,10),(r*x,r*y,10),(r*x,r*y,-10)])
        for j in range(4):
            a,b=4*i,4*((i+1)%n)
            m=(j+1)%4
            faces.append((a+j,b+j,b+m,a+m))
    mesh((X,Y,z),verts,faces,trim,1.3)
baffle(501,171)
baffle(713,31)
for sign in (-1,1):
    box(X+sign*328,Y-244,533,57,32,945,post,6)
    box(X+sign*305,Y-260,534,8,8,937,trim,2.7)
    box(X+sign*336,Y-260,534,4,3.4,936,trim,1.25)
for z,h in [(93,64),(984,44),(492,29),(724,29)]:
    box(X,Y-246,z,606,24,h,wood,3.5)
for z in (114,502,714,975):
    box(X,Y-258,z,603,8,8,trim,2.2)
    box(X,Y-261,z,600,5,3,wood,1.25)
joint(COVER)
box(X,Y-246,608,609,24,212,panel,2)
# A brass rim, a fine inner keyline and two slotted fasteners.
box(X,Y-261,610,193,8,59,patina,3.5)
box(X,Y-265,610,189,3,55,dark,1.45)
for z in (585,635):
    box(X,Y-266.75,z,183,.6,.95,gold,.2)
for sign in (-1,1):
    box(X+sign*91,Y-266.75,610,.95,.6,50,gold,.2)
    box(X+sign*58,Y-266.8,594,25,.8,1.2,patina,.3)
    screw(X+sign*83,Y-267,610,2.7)
label((X,Y-267.2,594),'M O D E L   1 2 2',9.35,letter)
# Raised wire script on the speaker plate.
def script(path, r=1.45):
    wire([(X+1.28*x,Y-267.8,603+z) for x,z in path],r,bright,4)
script([(-49,10),(-55,15),(-51,23),(-40,26),(-34,22),(-37,11),
        (-46,2),(-53,1),(-52,5),(-42,4),(-32,1),(-22,2)])
script([(-39,13),(-29,14),(-22,21),(-23,24),(-28,20),(-29,14)],1.1)
script([(-31,5),(-21,9),(-19,15),(-23,14),(-27,8),(-25,3),(-18,3),
        (-10,11),(-8,17),(-10,15),(-8,10),(-6,4),(-10,1),(-14,4),(-8,3),
        (0,8),(10,22),(10,26),(6,24),(1,13),(-1,3),(3,1),(11,7),
        (15,15),(12,7),(12,2),(18,2),(26,9),(27,15),(23,14),(19,7),
        (20,3),(26,2),(34,6),(44,9),(54,9)])
rod((X+21,Y-268.5,624),2.1,2.9,bright,(pi/2,0,0),14)

for z,h,count in [(300,360,9),(852,232,6)]:
    box(X,Y-224,z,628,10,h,tweed,1)
    for i in range(count):
        louver((X,Y-246,z-h/2+(i+.5)*h/count),605,h/count)
group('06   Leslie 122  /  drivers and motors')
joint(COVER+3)

# A 15-inch downward firing cone, surround, stamped basket and magnet.
def ring(z, inner, outer, h, mat, count=48):
    d=min(h*.35,1.6)
    lathe((X,Y,z),[(0,inner),(0,outer-d),(d,outer),(h-d,outer),
                   (h,outer-d),(h,inner),(0,inner)],mat,count)
ring(511,168,194,7,basket)
ring(511,158,170,8,rubber)
lathe((X,Y,0),[(564,.02),(570,31),(581,44),(558,81),
               (519,147),(516,151),(516,159),(519,167)],paper,40)
lathe((X,Y,0),[(519,146),(558,80),(584,44),(587,46),(561,82),(521,147)],paper,40)
for i in range(8):
    a=tau*(i+.5)/8
    ob=moulding((X,Y,0),22,[(70,585),(154,537),(175,511),(190,511),(176,532),
                              (165,541),(74,596)],basket,3)
    ob.rotation_euler.z=a
    fastener(X-183*sin(a),Y+183*cos(a),518,4,chrome,a)
rod((X,Y,590),81,17,steel,n=40)
rod((X,Y,610),77,26,dark,n=40)
rod((X,Y,624),79,8,steel,n=40)

# Compression driver bolted to the underside of the treble shelf.
lathe((X,Y,0),[(640,.03),(640,47),(644,62),(649,71),(669,71),
               (677,63),(686,49),(689,33),(725,28),(725,20),(648,20)],steel,36)
ring(650,65,73,8,dark,36)
ring(672,57,69,4,chrome,36)
ring(696,30,83,7,basket,36)
ring(723,22,62,6,basket,36)
rod((X,Y,742),31,33,chrome)
for i in range(6):
    a=tau*i/6
    rod((X+73*sin(a),Y-73*cos(a),696),5,5,chrome,n=6)
# Driver leads run to the crossover at the right.
for x,y,z in [(39,-56,659),(125,-99,552)]:
    for side,mat in [(-1,copper),(1,dark)]:
        dx = side*7
        rod((X+x+dx,Y+y,z),4,15,patina,(pi/2,0,0),10)
        wire([(X+x+dx,Y+y-7,z),(X+x+17+dx,Y+y-33,z-10),
              (X+196,Y-120+dx,z-13),(X+236,Y-70,598+dx)],2.65,mat)
box(X+261,Y-59,603,71,119,150,graphite,8)
for i in [-1,0,1]:
    box(X+261,Y-119,635+11*i,46,4,5,void,1)
box(X+302,Y-56,603,39,108,142,steel,3)
for z in (550,650):
    box(X+300,Y-56,z,20,119,12,bar,2)
for i in (-1,1):
    screw(X+261+24*i,Y-119,544,4)

# Paired shaded-pole motors sit on isolation grommets. The large drums
# and their small stepped drive pulleys share the same external tangents.
mx,my=-253,-96
def drive(z, radius, pulley, direction):
    x,y=X+mx,Y+my
    for dz,r,h,mat in [(10,6,62,chrome),(0,pulley-3,11,patina),(-11,pulley-1,6,chrome),
                       (11,pulley+4,7,chrome),(23,pulley+7,7,patina)]:
        rod((x,y,z+direction*dz),r,h,mat,n=24)
    for dz,r,h,mat in [(48,24,20,steel),(64,38,20,basket),
                       (81,43,28,graphite),(99,38,11,basket),
                       (111,29,13,copper),(130,33,29,steel),(148,24,10,basket)]:
        rod((x,y,z+direction*dz),r,h,mat,n=20)
    for dz in (72,80,88,123,133):
        rod((x,y,z+direction*dz),45 if dz<90 else 35,3,steel,n=20)
    for side in (-1,1):
        rod((x+side*26,y-26,z+direction*82),3,56,chrome,n=8)
        rod((x+side*27,y,z+direction*157),10,16,rubber,n=12)
    box(x,y,z+direction*165,88,86,10,basket,3)
    box(x,y,z+direction*183,88,22,32,steel,3)
    # Laminations and a stamped motor frame.
    for side in (-1,1):
        box(x+side*32,y-6,z+direction*118,6,23,56,basket,2)
        screw(x+side*32,y-18,z+direction*135,3.5)
    for dz in (59,66,95,143,149):
        r=38 if dz<100 else 26
        lathe((x,y,z+direction*dz),[(-2,r),(-1,r+1),(1,r+1),(2,r)],bar,20)
    rod((x,y-22,z+direction*148),6,12,patina,n=12)
    wire([(x,y-32,z+direction*117),(x-35,y-45,z+direction*137),
          (x-46,y+39,z+direction*135),(x-38,Y+218,z+direction*116)],3.5,dark)
    a=atan2(my,mx)
    b=acos((radius-pulley)/sqrt(mx*mx+my*my))
    verts,faces=[],[]
    section=[(2.7,-3.8),(3.5,-2.8),(3.5,2.8),(2.7,3.8),(-2,2.5),(-2,-2.5)]
    for cx,cy,r,start,end,n in [(0,0,radius,a+b,a+tau-b,36),(mx,my,pulley,a-b,a+b,16)]:
        for i in range(n+1):
            theta=start+(end-start)*i/n
            for u,v in section:
                verts.append((cx+(r+u)*cos(theta),cy+(r+u)*sin(theta),v))
    m=len(section)
    for i in range(0,len(verts),m):
        nex=(i+m)%len(verts)
        for j in range(m):
            k=(j+1)%m
            faces.append((i+j,nex+j,nex+k,i+k))
    mesh((X,Y,z),verts,faces,belt,smooth=True)
drive(751,79,19,1)
drive(426,209,42,-1)
for z in (261,916):
    box(X-306,Y-96,z,40,69,16,steel,3)
    box(X-258,Y-107,z+(17 if z<500 else -17),77,4,17,bar,1.5)
    for dx in (-29,29):
        screw(X-258+dx,Y-110,z+(17 if z<500 else -17),3.1)
    for dz in (-19,19):
        box(X-313,Y-96,z+dz,12,64,28,basket,3)
# Stationary bearings above and below the bass rotor.
rod((X,Y,90),59,42,graphite,n=24)
rod((X,Y,112),45,9,basket,n=24)
rod((X,Y,129),13,28,chrome,n=20)
rod((X,Y,473),21,27,basket,n=24)
for i in range(3):
    a=tau*i/3
    box(X+102*sin(a),Y-102*cos(a),481,12,181,13,steel,2,spin=a)

group('06a   Leslie 122  /  treble rotor')
joint(COVER+1,(X,Y,0),(0,0,1),tau)
# The belt sits between two lips on a grooved phenolic pulley.
lathe((X,Y,751),[(-10,32),(-10,78),(-9,81),(-5,81),(-3,76),
                 (3,76),(5,81),(9,81),(10,78),(10,32),(-10,32)],steel,44)
ring(760,29,76,4,patina,44)
rod((X,Y,782),32,42,graphite)
ring(796,28,38,9,chrome,32)
lathe((X,Y,0),[(804,25),(804,36),(808,38),(832,39),(865,35),(887,34),
               (906,29),(911,17),(911,.01)],graphite)
rod((X,Y,910),26,6,steel,n=32)
rod((X,Y,917),13,9,patina,n=6)
# At zero azimuth the sound port faces the front (-Y). A dummy bell
# balances it on the opposite side. Both carry their conical diffusers.
for side in (-1,1):
    turn=(-side*pi/2,0,0)
    at=(X,Y,871)
    lathe(at,[(0,32),(39,28),(81,25),(117,29),(138,34),(159,43),
              (171,54),(182,69),(184,74),(189,74),(190,70),(187,65),
              (178,52),(161,39),(137,30),(111,25),(83,21),(14,23)],graphite,36,turn)
    lathe(at,[(182,68),(183,74),(184,76),(189,76),(191,73),(191,70),(190,69)],steel,36,turn)
    # Thin mould seam catches light as the horn turns.
    for sign in (-1,1):
        wire([(X+sign*r,Y+side*d,871) for d,r in [(33,29),(83,25),(117,29),
              (138,34),(159,43),(171,54),(183,70)]],1.5,graphite,2)
    rod((X,Y+side*65,871),23,6,void,turn)
    if side==1:
        rod((X,Y+side*166,871),43,4,dark,turn)
    box(X,Y+side*187,871,8,8,141,diffuser,2)
    lathe(at,[(157,.02),(159,5),(169,11),(179,20),(188,35),(192,43),
              (195,43),(195,37),(190,27),(189,13),(191,.02)],diffuser,32,turn)
    rod((X,Y+side*192,871),5,7,chrome,turn,10)

group('06b   Leslie 122  /  bass rotor')
joint(COVER+2,(X,Y,0),(0,0,1),tau)
# The drum is open to the woofer above it. A sloping reflector directs
# its output through a single cloth-lined mouth, also centred on -Y.
rod((X,Y,145),24,3,steel,n=20)
rod((X,Y,151),208,13,graphite,n=52)
ring(155,197,210,5,steel)
ring(403,170,210,9,steel)
for z in (412,432):
    ring(z,170,211,8,graphite)
ring(420,170,206,12,patina)
rod((X,Y,447),17,22,chrome)
for i in range(3):
    a=tau*i/3+.36
    box(X+95*sin(a),Y-95*cos(a),438,12,178,10,basket,2,spin=a)
half=.94
arc=tau-2*half
for z in [166,394]:
    lathe((X,Y,z),[(-4,203),(-3,208),(3,208),(4,203)],steel,40,(0,0,half-pi/2),arc)
lathe((X,Y,0),[(157,201),(160,205),(401,205),(404,201),(401,197),
               (158,197),(157,201)],rotor,40,(0,0,half-pi/2),arc)
for sign in (-1,1):
    a=sign*half
    box(X+201*sin(a),Y-201*cos(a),281,12,14,246,graphite,3,spin=a)
    for z in [176,385]:
        rod((X+208*sin(a),Y-208*cos(a),z),4,4,chrome,(pi/2,0,a),10)
# The curved reflector meets the inside wall. Its front edge ends just
# above the floor, leaving a clear path from the cone down to the mouth.
verts,faces=[],[]
for i in range(19):
    a=half-pi/2+(pi-half)*i/18
    w=198*cos(a)+.1
    y=198*sin(a)
    t=(sin(a)+cos(half))/(1+cos(half))
    z=162+235*t-22*sin(pi*t)
    verts.extend([(-w,y,z-7),(w,y,z-7),(w,y,z),(-w,y,z)])
    if i:
        for j in range(4):
            a,b=4*i-4,4*i
            m=(j+1)%4
            faces.append((a+j,b+j,b+m,a+m))
faces.extend([(0,1,2,3),(75,74,73,72)])
# The section runs in the XZ plane and the extrusion travels along Y.
scoop=mesh((X,Y,0),verts,faces,graphite)
for i in range(18):
    scoop.data.polygons[4*i+2].use_smooth=True
box(X,Y-117,161,325,11,11,bar,3)
# Sewn cloth hems, reinforcement tapes, and a row of pins.
for a in (half+.055,tau/3,pi,2*tau/3,tau-half-.055):
    box(X+204*sin(a),Y-204*cos(a),281,13,5,223,graphite,1.5,spin=a)
    for z in (191,281,370):
        rod((X+207*sin(a),Y-207*cos(a),z),2.7,2,steel,(pi/2,0,a),8)
for z in (179,381):
    lathe((X,Y,z),[(-1.2,203),(-1,206),(1,206),(1.2,203)],graphite,40,(0,0,half-pi/2),arc)

# Reveal the generator as two open rows behind the console screen.
# The twelve gear ratios each supply a family of octaves. Leave the
# five unpopulated positions at the treble end open.
group('06c   B-3  /  tone generator')
joint(COVER+3)
axial=(0,pi/2,0)
for z in (315,478):
    box(0,213,z,955,90,7,steel,1.5)
    box(0,166,z,951,5,10,basket,1.5)
for x in (-469,469):
    box(x,222,396,14,86,161,basket,3)
    for z in (330,463):
        screw(x,178,z,4)
# Twelve dividers and the end plates supporting the shaft bearings.
for i in range(13):
    x=(i-6)*65
    for delta in (-42,42):
        box(x,220,396+delta,3.5,66,68,steel,1.5)
    lathe((x,209,396),[(-3,6.5),(-3,11),(3,11),(3,6.5),(-3,6.5)],patina,12,axial)
    for z in (361,431):
        box(x,192,z,6,17,13,basket,1.5)
        screw(x,183,z,2.4)
    if i<12:
        x+=32.5
        for z in (361,431):
            rod((x,209,z),4,65,steel,axial,10)
            rod((x,209,z),18.1,6,bar,axial,16)
for side in (-1,1):
    x=side*425
    rod((x,209,396),36,55,graphite,axial,24)
    rod((x,209,396),25,73,steel,axial,22)
    for dx in (-23,23):
        rod((x+dx,209,396),38,6,basket,axial,24)
    for i in range(-3,4):
        lathe((x+i*5,209,396),[(-2,34),(-1,37),(1,37),(2,34)],
              copper if side<0 else steel,18,axial)
    for dz in (-23,23):
        rod((x,182,396+dz),2,66,chrome,axial,8)
    wire([(x,201,433),(x+side*2,194,453),(x-side*30,170,466),
          (side*264,154,471),(side*198,142,468)],3.3,brown)
    for dz in (-60,60):
        box(x,208,396+dz,68,56,18,steel,4)
        box(x,178,396+dz,53,6,11,dark,1)
        for dx in (-19,19):
            screw(x+dx,175,396+dz,3)
# Coupling shaft and brass collars, at display speed.
joint(SHAFT,(0,209,396),(1,0,0),tau)
rod((0,209,396),6,776,chrome,axial,16)
for i in range(12):
    x=(i-5.5)*65
    rod((x,209,396),15,7,patina,axial,14)
    for a in range(6):
        angle=tau*a/6
        box(x,209-15*cos(angle),396+15*sin(angle),6,3,4,gold,0,-angle)

for i in range(91):
    octave,pitch=divmod(i,12)
    x=(pitch-5.5)*65+14*(octave%4-1.5)
    side=-1 if octave<4 else 1
    z=396+side*35
    joint(COVER+3)
    lathe((x,209,z),[(-2,4),(-2,20),(-.9,22),(.9,22),(2,20),(2,4)],basket,14,axial)
    angle=.88 if side==1 else pi-.88
    pole=Vector((0,-sin(angle),cos(angle)))
    at=Vector((x,209,z))+pole*40
    # Each pickup has a separate centre and lighting channel. The enlarged
    # section above the console shows one of these assemblies in profile.
    joint(PICKUPS+i,at)
    lathe(at,[(-16,2),(-11,2),(-10,6.2),(-8,6.2),(-8,5.5),
              (9,5.5),(9,6.1),(11,6.1),(11,2),(14,2),(14,.1)],winding,8,(angle,0,0))
    joint(COVER+3)
    box(x,181,z+side*40.5,7,12,7,bar,0)
for side in (-1,1):
    box(0,160,396+side*69,779,6,5,patina,1)
    for i in range(12):
        x=(i-5.5)*65
        end=396+side*69
        wire([(x-21,167,end-side*5),(x-18,158,end),(x-6,158,end+side*2),
              (x+9,155,end),(x+20,165,end-side*5)],1.7,brown,2)

# The enlarged section selects the wheel family feeding the indicated
# 8-foot contact. Turning the whole profile avoids separate gear teeth
# and keeps the air gap continuous through a rotation.
group('07   X-ray  /  generator detail')
face=(pi/2,0,0)
axial=(0,pi/2,0)
for octave,teeth in enumerate([2,4,8,16,32,64,128,192]):
    joint(GENERATOR+octave,(0,0,0),(0,1,0),tau)
    samples=24 if teeth<=16 else 12 if teeth<=32 else 8 if teeth<=64 else 6
    n=max(96,teeth*samples)
    verts,faces=[],[]
    depth=min(24,236/teeth)
    for k in range(n):
        a=tau*k/n
        wave=cos(a*teeth)
        if teeth>=8:
            wave*=1.21-.21*wave*wave
        r=85-depth*.5*(1-wave)
        bevel=min(1.9,depth*.28)
        for z,radius in [(-8,21),(-8,r-bevel),(-6,r),(6,r),(8,r-bevel),(8,21)]:
            verts.append((radius*cos(a),radius*sin(a),z))
        j=k*6
        nex=(k+1)%n*6
        for t in range(5):
            faces.append((j+t,nex+t,nex+t+1,j+t+1))
    rim=mesh((0,0,0),verts,faces,alloy,rot=face)
    for i,f in enumerate(rim.data.polygons):
        f.use_smooth=i%5 in (1,2,3)
    rim.name='Profile  /  %03d teeth'%teeth

# Turned boss, pressed steel washer, collar, keyway and lock nut.
joint(HUB,(0,0,0),(0,1,0),tau)
def disc(distance,r,h,mat,count=48):
    return rod((0,-distance,0),r,h,mat,face,count)
disc(0,23,27,steel)
disc(10,46,5,steel)
lathe((0,-12,0),[(0,38),(0,43),(1,45),(2,45),(3,44),(3,40),(2,39)],chrome,48,face)
disc(13,36,6,patina)
disc(16,26,3,dark)
disc(21,22,9,gold,6)
disc(25,13,8,basket,24)
disc(29,10,3,steel,24)
box(0,-31,0,15,1.4,2,void,0)
for i in range(3):
    a=tau*i/3
    rod((31*sin(a),-16.5,31*cos(a)),2.5,1.6,steel,face,10)
# A gauged steel pole and a continuous helix of enamelled copper.
joint(COIL)
lathe((0,0,0),[(92,.1),(92,7),(95,8),(110,8),(114,11),(249,11),
               (252,9),(252,.1)],chrome,28,axial)
rod((180,0,0),27,97,brown,axial,28)
for x in (122,230):
    rod((x,0,0),38,10,bar,axial,36)
    rod((x,0,0),40,6,dark,axial,36)
    rod((x,0,0),40.4,1.6,steel,axial,36)
    rod((x,0,0),15,13,steel,axial,24)
rod((241,0,0),17,8,patina,axial,6)
verts,faces=[],[]
turns,steps,section=29,22,6
for i in range(turns*steps+1):
    a=tau*i/steps
    for j in range(section):
        b=tau*j/section
        r=30+2.05*cos(b)
        verts.append((128+95*i/(turns*steps)+1.7*sin(b),-r*cos(a),r*sin(a)))
        if i:
            k=i*section
            m=(j+1)%section
            faces.append((k-section+j,k-section+m,k+m,k+j))
mesh((0,0,0),verts,faces,copper,smooth=True)
for x,dx in [(128,-1),(223,1)]:
    wire([(x,-30,0),(x+dx,-26,-12),(x+dx*3,-19,-23),(x+dx*4,-12,-34)],1.64,copper)
for i,x in enumerate((122,230)):
    box(x,0,-39,11,23,21,graphite,3)
    box(x,-2,-50,7,11,15,patina,2)
    rod((x,-8,-51),3.5,5,chrome,face,14)
    exit_z=-62+8*i
    wire([(x,-10,-51),(x+6,-15,exit_z),(x+19,-12,exit_z-3),
          (257,-3,exit_z),(268,-1,exit_z+4),(276,0,exit_z+4)],
         2.65,brown if i else steel)
    rod((278,0,exit_z+4),2.8,7,patina,axial,12)


group('08   X-ray  /  capacitive vibrato scanner')
joint(SCAN)
# A cut sector of an annulus, measured clockwise from twelve o'clock.
# Depth is measured towards the player, along the scanner axle.
def plate(angle,span,distance,width,inner,outer,mat,n=5):
    verts,faces=[],[]
    low,high=distance-width/2,distance+width/2
    for i in range(n+1):
        a=pi/2-angle+span*(i/n-.5)
        verts.extend((r*cos(a),r*sin(a),z) for z,r in
                     [(low,inner),(low,outer),(high,outer),(high,inner)])
        if i:
            for j in range(4):
                k=(j+1)%4
                a,b=4*i-4,4*i
                faces.append((a+j,b+j,b+k,a+k))
    faces.extend([(0,1,2,3),tuple(range(4*n+3,4*n-1,-1))])
    ob=mesh((0,0,0),verts,faces,mat,.47 if distance>=40 else 0,rot=face,segments=1)
    return ob

def scanner_pin(a,r,distance,width,radius,mat,n=12):
    return rod((r*sin(a),-distance,r*cos(a)),radius,width,mat,face,n)
lathe((0,0,0),[(-18,.1),(-18,75),(-16,80),(-12,82),(1,82),(3,87),(8,87),
               (11,86),(12,83),(12,79),(9,76),(6,76),(6,.1)],steel,64,face)
lathe((0,0,0),[(8,85),(9,87),(11,87),(13,85),(13,81),(11,80)],chrome,64,face)
disc(10,77,9,dark,56)
disc(15,44,8,brown,48)
disc(18,34,5,bar,44)
disc(18,19,9,patina,36)
for i in range(16):
    a=tau*i/16
    # Capacitive pickup. Plates pass between one another without contact.
    plate(a,.351,16,5,51,77,brown,4)
    scanner_pin(a,69,30,26,5.8,patina)
    for z in (22,31,40):
        plate(a,.318,z,2.4,46,72,basket,4)
    scanner_pin(a,69,43,3.5,5.1,chrome,10)
    box(69*sin(a),-45,69*cos(a),1,0.8,7.4,dark,0).rotation_euler.y=a+.35
    # The tapped leads curve back under the edge of the insulating wafer.
    wire([(sin(a)*71,-17,cos(a)*71),(sin(a+.04)*77,-20,cos(a+.04)*77),
          (sin(a+.11)*82,-18,cos(a+.11)*82),(sin(a+.14)*83,-12,cos(a+.14)*83)],1.6,copper,2)
    if i%2==0:
        angle=a+pi/16
        scanner_pin(angle,83,13.5,2,2.6,chrome,8)
# The rotor overlaps neighbouring stator plates. Its two blades travel
# inside the two air gaps, with the carrier entirely outside that stack.
joint(SCAN+1,(0,0,0),(0,1,0),tau)
disc(32,15,18,steel,32)
disc(31,22,7,graphite,36)
for z in (26.5,35.5):
    plate(0,.62,z,2.35,29,62,gold,8)
plate(0,.6,36,26,31,41,patina,6)
plate(pi,.96,39,12,22,36,bar,8)
box(0,-42,4,17,8,65,gold,4)
box(0,-46.5,25,5,1.2,21,brown,.5)
plate(0,.50,48,4,35,59,gold,6)
for side in (-1,1):
    scanner_pin(side*.136,51,50.5,2.2,2.4,chrome,10)
disc(45,19,10,steel,32)
disc(51,16,4,chrome,32)
disc(54,12,6,dark,32)
disc(58,7,7,patina,6)
disc(62,4,2,basket,16)
box(0,-63,0,5,.7,1.1,void,0)

# Export welded triangles with split normals. Each record has a pivot,
# signed rotation, slide vector and its own contiguous index range.
bpy.context.view_layer.update()
deps = bpy.context.evaluated_depsgraph_get()
geometry = []
points, triangles = [], []
# Bevelled panels often have all four corners tucked under rails or
# mouldings. Give the lighting bake samples on the exposed face as well.
def intervals(length):
    if length<46:
        return [0,1]
    pad=min(.25,22/length)
    n=max(1,round(length/146))
    return [0]+[pad+(1-2*pad)*i/n for i in range(n+1)]+[1]

def emit(pos, normal):
    tag = (*[round(x*16) for x in pos],*[round(x*127) for x in normal],mat)
    if tag not in lookup:
        lookup[tag] = len(verts)
        verts.append(tag)
    return lookup[tag]

def grid(poly):
    if len(poly.vertices)!=4 or poly.area<2900:
        return False
    a,b,c,d=[coords[k] for k in poly.vertices]
    w,h=(b-a).length,(d-a).length
    if min(w,h)<5 or max(w,h)<120 or (a+c-b-d).length>.05:
        return False
    normal=norms[poly.loop_start]
    if any(norms[k].dot(normal)<.9999 for k in poly.loop_indices):
        return False
    previous=[]
    for v in intervals(h):
        line=[emit(a+(b-a)*u+(d-a)*v,normal) for u in intervals(w)]
        if previous:
            for i in range(len(line)-1):
                faces.extend(((previous[i],previous[i+1],line[i+1]),
                              (previous[i],line[i+1],line[i])))
        previous=line
    return True

for part in sorted(parts):
    verts, faces, lookup = [], [], {}
    for ob,mat in parts[part]:
        source = ob.evaluated_get(deps)
        me = source.to_mesh()
        me.calc_loop_triangles()
        matrix = ob.matrix_world
        coords = [matrix @ v.co for v in me.vertices]
        if part < COVER:
            offset = len(points)
            points.extend(coords)
            triangles.extend(tuple(i+offset for i in tri.vertices) for tri in me.loop_triangles)
        rotate = matrix.to_3x3()
        norms = [rotate @ v.vector for v in me.corner_normals]
        divided=set()
        if part in (0,COVER) and materials[mat][-1] in (1,2,3,4,5,6):
            divided={f.index for f in me.polygons if grid(f)}
        for tri in me.loop_triangles:
            if tri.polygon_index in divided:
                continue
            face_indices = [emit(coords[k],norms[i]) for k,i in zip(tri.vertices,tri.loops)]
            if len(set(face_indices)) == 3:
                faces.append(face_indices)
        source.to_mesh_clear()
    geometry.append((part,verts,faces))
print('Articulation groups, vertices, triangles:', len(geometry),
      sum(len(v) for _,v,_ in geometry),sum(len(f) for _,_,f in geometry), flush=True)
if not draft:
    bvh = BVHTree.FromPolygons(points,triangles,all_triangles=True)
    rays = []
    for i in range(24):
        a, r = i*2.399963, sqrt((i+.5)/24)
        rays.append(Vector((r*cos(a),r*sin(a),sqrt(1-r*r))))
def occlusion(v):
    if draft or v[6] in (bright,letter,silk,digit):
        return 255
    n = Vector(v[3:6]).normalized()
    p = Vector(v[:3])*(1/16)+n*.65
    rotate = n.to_track_quat('Z','Y')
    total=0.
    for r in rays:
        dist = blockers.ray_cast(p,rotate @ r,170)[3]
        if dist is not None:
            total += 1/(1+dist*.027)
    return round(255*(1-.72*total/len(rays)))

with (out/'organ.r3d').open('wb') as stream:
    stream.write(pack('<4sII',b'B3D1',len(materials),len(geometry)))
    for _,rgb,spec,gloss,grain in materials:
        stream.write(pack('<3sBff',rgb,grain,spec,gloss))
    for part,verts,faces in geometry:
        if not draft:
            # Keep moving chambers and the enlarged studies independent.
            # No trace of a parked rotor should appear after it turns.
            blockers=bvh
            if part>COVER:
                local=[Vector(v[:3])*(1/16) for v in verts]
                blockers=BVHTree.FromPolygons(local,faces,all_triangles=True)
        stream.write(pack('<III10f',part,len(verts),len(faces),*joints[part]))
        for v in verts:
            stream.write(pack('<3h3b3B',*v,occlusion(v),0))
        for face in faces:
            stream.write(pack('<3I',*face))
        if part%50==0:
            print('Wrote group',part,flush=True)

if not draft:
    # The native renderer uses studio.frag. Keep the Blender file self-contained
    # for material previews, close inspections and an animation of the rig.
    for mat, _, spec, _, grain in materials:
        if grain>=11:  # Reuse the original Blender material.
            continue
        mat.use_nodes = True
        nodes = mat.node_tree.nodes
        link = mat.node_tree.links.new
        surface = nodes.get("Principled BSDF")
        socket = surface.inputs
        rgb = mat.diffuse_color[:3]
        socket['Base Color'].default_value = mat.diffuse_color
        socket['Metallic'].default_value = max(0., min(.96, (spec-.42)*2.))
        socket['Roughness'].default_value = mat.roughness
        if spec>.55:
            socket['Roughness'].default_value = .27
        if grain in (7,8):
            socket['Roughness'].default_value = .24
            socket['Coat Weight'].default_value = .17
            socket['Coat Roughness'].default_value = .21
            continue
        if not grain:
            continue
        if grain==9:
            socket['Anisotropic'].default_value=.64
            socket['Roughness'].default_value=.34
            continue

        def shader(kind, name, x, y=180):
            node=nodes.new('ShaderNode'+kind)
            node.label=name
            node.location=(x,y)
            return node
        def noise(label, pos, scale, detail, x, y):
            node=shader('TexNoise',label,x,y)
            node.inputs['Scale'].default_value=scale
            node.inputs['Detail'].default_value=detail
            link(pos,node.inputs['Vector'])
            return node.outputs['Fac']
        def ramp(source, values, label, x, y):
            node=shader('ValToRGB',label,x,y)
            stops=node.color_ramp.elements
            for stop,t,value in zip(stops,(.28,.72),values):
                stop.position=t
                stop.color=(*value,1.)
            link(source,node.inputs[0])
            return node.outputs[0]
        def relief(source, amount, distance):
            node=shader('Bump','Surface relief',-310,-270)
            node.inputs['Strength'].default_value=amount
            node.inputs['Distance'].default_value=distance
            link(source,node.inputs['Height'])
            link(node.outputs[0],socket['Normal'])

        # Adjacent cut panels share the same stock. Use object coordinates
        # for the pedalboard and rotating parts so their pattern travels.
        moving=grain in (6,10)
        pos=shader('TexCoord','Part',-1980).outputs['Object'] if moving else \
            shader('NewGeometry','Board',-1980).outputs['Position']
        if grain==5:
            for op,x in [('SUBTRACT',-1780),('ABSOLUTE',-1590)]:
                mirror=shader('VectorMath','Matched veneer',x)
                mirror.operation=op
                if op=='SUBTRACT':
                    mirror.inputs[1].default_value=(X,0,0)
                link(pos,mirror.inputs[0])
                pos=mirror.outputs[0]

        if grain in (4,10):
            # Crossed threads in the grille and the open drum.
            warp=shader('TexWave','Warp',-1040,230)
            weft=shader('TexWave','Weft',-1040,-140)
            for node,direction,scale in [(warp,'DIAGONAL',.43),(weft,'Z',.27)]:
                node.bands_direction=direction
                node.inputs['Scale'].default_value=scale
                node.inputs['Distortion'].default_value=.28
                link(pos,node.inputs[0])
            cross=shader('Math','Interlace',-795)
            cross.operation='MULTIPLY'
            link(warp.outputs['Fac'],cross.inputs[0])
            link(weft.outputs['Fac'],cross.inputs[1])
            ink=ramp(cross.outputs[0],[[c*g for c in rgb] for g in (.48,1.52)],'Thread',-570,230)
            link(ink,socket['Base Color'])
            relief(cross.outputs[0],.36,.25)
            socket['Roughness'].default_value=.74
            socket['Sheen Weight'].default_value=.15
            continue
        grain_scale=[.017,.017,.017]
        grain_scale[{1:0,2:2,3:1,5:2,6:1}[grain]]=.0017
        axis=shader('VectorMath','Cut along grain',-1360)
        axis.operation='MULTIPLY'
        axis.inputs[1].default_value=grain_scale
        link(pos,axis.inputs[0])
        figure=noise('Figure',axis.outputs[0],1.08,3.2,-1130,200)
        pores=noise('Pores',axis.outputs[0],6.8,2.6,-1130,-160)
        mix=shader('MixRGB','Fibre',-885)
        mix.inputs[0].default_value=.34
        link(figure,mix.inputs[1])
        link(pores,mix.inputs[2])
        tones = ((.44,.46,.48),(1.43,1.49,1.50)) if grain==6 else \
                ((.246,.328,.49),(1.09,1.43,1.71))
        ink=ramp(mix.outputs[0], [[v*w for v,w in zip(t,rgb)] for t in tones],
                 'Oil finish' if grain==6 else 'Black walnut',-580,250)
        link(ink,socket['Base Color'])
        link(ramp(pores,[(.32,)*3,(.48,)*3],'Polish',-580,-40),socket['Roughness'])
        relief(pores,.17,.12)
        socket['Coat Weight'].default_value=.09 if grain==6 else .26
        socket['Coat Roughness'].default_value=.25
        socket['Specular IOR Level'].default_value=.33
    scene.render.engine = 'CYCLES'
    scene.cycles.use_adaptive_sampling=True
    scene.cycles.adaptive_threshold=.018
    scene.cycles.samples = 96
    scene.render.resolution_x = 2240
    scene.render.resolution_y = 1400
    scene.render.resolution_percentage = 100
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.render.fps = 60
    scene.frame_end = 180
    # The Swell's last key selects the wheel enlarged above the console.
    chord=[(2,38),(1,53),(1,57),(0,62),(0,65),(0,69),(0,72)]
    profile=GENERATOR+(chord[-1][1]-24)//12
    def detail_origin(index):
        return Vector((-200 if index<SCAN else 320,0,1210))
    for i in range(GENERATOR,SCAN+2):
        for ob,_ in parts[i]:
            ob.location += detail_origin(i)
    for i in range(COVER,SCAN+2):
        for ob,_ in parts[i]:
            for frame in (1,91):
                ob.hide_viewport = ob.hide_render = (i==COVER)==(frame==91) or (GENERATOR<=i<HUB and i!=profile)
                ob.keyframe_insert(data_path='hide_viewport',frame=frame)
                ob.keyframe_insert(data_path='hide_render',frame=frame)
    group('09   Studio  /  softboxes')
    scene.world = bpy.data.worlds.new('Studio')
    scene.world.color = (.002,.002,.002)
    def softbox(name, pos, target, power, w, h, colour, reveal=False):
        light=bpy.data.lights.new(name,'AREA')
        ob=bpy.data.objects.new(name,light)
        layer.objects.link(ob)
        ob.location=pos
        light.shape='RECTANGLE'
        light.energy=power*1e6
        light.color=colour
        light.size,light.size_y=w,h
        ob.rotation_euler=(Vector(target)-ob.location).to_track_quat('-Z','Y').to_euler()
        if reveal:
            for frame in (1,91):
                ob.hide_viewport = ob.hide_render = frame<91
                ob.keyframe_insert(data_path='hide_viewport',frame=frame)
                ob.keyframe_insert(data_path='hide_render',frame=frame)
    warm=(1.,.948,.88)
    silver=(.78,.88,1.)
    softbox('North light', (-1240,-1270,2270),(-85,-35,620),111,1460,1820,warm)
    softbox('Right card', (2380,-850,1690),(610,95,651),88,1220,2120,silver)
    softbox('Lid reflection', (-1640,1510,2340),(0,151,756),32,1780,600,silver)
    softbox('Key return', (330,-1700,325),(150,15,342),16,1680,355,silver)
    softbox('Generator service light', (0,25,468),(0,235,360),.29,823,52,warm,True)
    for name,z in [('Horn',855),('Woofer',604),('Drum',335)]:
        softbox(name+' service light', (1090,-41,z+60),(1020,330,z-54),.59,480,133,silver,True)
    group('10   Studio  /  cameras')
    def view(name, loc, target, lens, shot=None):
        data=bpy.data.cameras.new(name)
        ob=bpy.data.objects.new(name,data)
        layer.objects.link(ob)
        data.clip_end, data.lens = 10000,lens
        data.display_size=55
        target=Vector(target)
        ob.location=Vector(loc)
        ob.rotation_euler=(target-ob.location).to_track_quat('-Z','Y').to_euler()
        if shot:
            first,last,arc=shot
            scene.timeline_markers.new(name,frame=first).camera=ob
            for frame,angle in [(first,0.),(last,arc)]:
                v=Vector(loc)-target
                v.rotate(Euler((0.,0.,angle)))
                ob.location=target+v
                ob.rotation_euler=(-v).to_track_quat('-Z','Y').to_euler()
                ob.keyframe_insert(data_path='location',frame=frame)
                ob.keyframe_insert(data_path='rotation_euler',frame=frame)
        return ob
    cam=scene.camera=view('Whole console', (1740,-3630,1980),(433,30,500),54,(1,45,-.064))
    view('Manuals',(-260,-1640,1940),(8,0,765),61,(46,90,.123))
    view('Open cabinet',(-400,-4120,1660),(360,0,552),55,(91,180,.078))
    # Additional lenses for inspecting single mechanisms in the editor.
    view('Tonewheel and pickup',(-24,-550,1220),(-98,0,1210),46)
    view('Vibrato scanner',(393,-437,1219),(326,-18,1210),45)
    view('Bass rotor',(971,-865,380),(1025,315,280),52)
    view('Treble horn',(1138,-748,890),(1030,313,842),49)
    view('Pickup rack',(-48,-722,454),(0,203,396),30)
    def joint_name(i):
        if i < PEDALS:
            manual, offset = divmod(i-1,MANUAL)
            name = ('Swell','Great')[manual]
            if offset < PRESETS:
                return f'{name} preset {offset:02d}'
            return f'{name} {keys[offset]:03d}'
        if i < STOPS:
            return 'Pedal %03d' % (36+i-PEDALS)
        if i < TABS:
            return 'Drawbar %02d' % (i-STOPS+1)
        if i < COVER:
            return ('Swell vibrato','Great vibrato','Soft volume','Percussion','Soft',
                    'Fast','Third','Scanner selector','Half moon','Expression','Start','Run')[i-TABS]
        if GENERATOR<=i<HUB:
            return 'Tonewheel %d'%(i-GENERATOR)
        return {SHAFT:'Generator drive shaft', COVER+1:'Treble horn',COVER+2:'Bass rotor',HUB:'Spindle',SCAN+1:'Scanner rotor'}[i]
    pivots = {}
    # Keep each assembly together when inspecting or keyframing the file.
    for index, group_objects in parts.items():
        if index in (0,COVER,COVER+3,COIL,SCAN) or PICKUPS<=index<GENERATOR:
            continue
        pivot = pivots[index] = bpy.data.objects.new(joint_name(index), None)
        group_objects[0][0].users_collection[0].objects.link(pivot)
        pivot.location = Vector(joints[index][:3])
        if index>=GENERATOR:
            pivot.location += detail_origin(index)
        pivot.empty_display_size = 5
        pivot["axis"] = joints[index][3:6]
        pivot["max_angle"] = joints[index][6]
        pivot["travel"] = joints[index][7:]
        for ob,_ in group_objects:
            ob.parent=pivot
            ob.location -= pivot.location
    def move(i,frame,value):
        joint = pivots[i]
        if any(joint["travel"]):
            joint.location = Vector(joints[i][:3])+Vector(joint["travel"])*value
            joint.keyframe_insert(data_path='location',frame=frame)
        else:
            joint.rotation_mode = 'AXIS_ANGLE'
            joint.rotation_axis_angle = (joint["max_angle"]*value,*joint["axis"])
            joint.keyframe_insert(data_path='rotation_axis_angle',frame=frame)
    # Same registration as Panel::lush, including both inactive banks.
    stops = '888000006' '888600000' '74' '008530000' '838000000'
    for i,v in enumerate(stops):
        move(STOPS+i,1,int(v)/8)
    for i in (PRESETS,MANUAL+PRESETS-1,TABS,TABS+3,TABS+4,TABS+5,TABS+6,TABS+7,TABS+11):
        move(i,1,1)
    for frame,value in [(1,104/127),(48,104/127),(65,.99),(86,104/127)]:
        move(TABS+9,frame,value)
    for frame,value in [(57,.75),(65,1),(71,1),(83,.75)]:
        move(STOPS+12,frame,value)
    for frame in (97,103):
        move(TABS+8,frame,float(frame==103))

    # A held chord opens the generator. Match the amber/blue key and
    # pickup colors to the two manuals in the native cutaway.
    buses = {}
    def highlight(part, great):
        for ob,material_id in parts[part]:
            key=(material_id,great)
            if key not in buses:
                mat=materials[material_id][0].copy()
                mat.name=materials[material_id][0].name+(' · Great' if great else ' · Swell and pedals')
                inputs=mat.node_tree.nodes.get("Principled BSDF").inputs
                tint=(.04,.57,1.,1.) if great else (1.,.405,.021,1.)
                inputs['Emission Color'].default_value=tint
                amount=inputs['Emission Strength']
                for frame,v in [(90,0.),(91,1.),(169,1.),(173,0.)]:
                    if material_id==white_key:
                        color=inputs['Base Color']
                        color.default_value=tint if v else mat.diffuse_color
                        color.keyframe_insert(data_path='default_value',frame=frame)
                    amount.default_value=(3.4 if material_id==winding else .48)*v
                    amount.keyframe_insert(data_path='default_value',frame=frame)
                buses[key]=mat
            ob.data.materials[0]=buses[key]

    contacts={}
    for j,(manual,n) in enumerate(chord):
        key=PEDALS+n-36 if manual==2 else 1+MANUAL*manual+keys.index(n)
        frame=48+j*.75
        for t,v in [(frame,0),(frame+1.5,1),(169,1),(173,0)]:
            move(key,t,v)
        highlight(key,manual==1)
        # Only the four low drawbars are engaged for this chord.
        levels=[stops[9:13],stops[20:24],stops[18]+'0'+stops[19]][manual]
        for level,offset in zip(levels,(-12,7,0,12)):
            if level=='0':
                continue
            pickup=n+offset-24
            if pickup not in contacts or level>contacts[pickup][0]:
                contacts[pickup]=(level,manual==1)
    for i,(_,great) in contacts.items():
        highlight(PICKUPS+i,great)

    # The scanner turns at performance speed. The enlarged wheel and
    # generator shaft turn slowly so the passing lobes stay readable.
    def linear(index):
        for curve in pivots[index].animation_data.action.fcurves:
            for point in curve.keyframe_points:
                point.interpolation='LINEAR'
    for i,hz in [(SHAFT,.21),(profile,.21),(HUB,.21),(SCAN+1,412/60)]:
        move(i,1,0.)
        move(i,scene.frame_end,(scene.frame_end-1)*hz/scene.render.fps)
        linear(i)
    # Integrate each motor's first-order run-up to Tremolo. The drum
    # goes the opposite way and takes longer to gather speed.
    for part,initial,direction,slow,fast,rise in [
            (COVER+1,0.,1,40,400,.39),(COVER+2,.3,-1,36,342,1.75)]:
        for frame in [1,100,*range(102,scene.frame_end+1,2)]:
            t=(frame-1)/scene.render.fps
            u=max(0.,(frame-100)/scene.render.fps)
            integral=slow*t+(fast-slow)*(u-rise*(1-exp(-u/rise)))
            move(part,frame,initial+direction*integral/60)
        linear(part)
    scene.frame_set(1)
    bpy.ops.object.select_all(action='DESELECT')
    for area in bpy.context.screen.areas:
        if area.type=='VIEW_3D':
            space=area.spaces.active
            space.clip_end=15000
            space.shading.color_type = 'MATERIAL'
            space.shading.show_cavity = True
            space.overlay.show_overlays = False
            space.region_3d.view_distance=2350
            space.region_3d.view_location=Vector((380,0,530))
            space.region_3d.view_rotation=cam.rotation_euler.to_quaternion()
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(Path('art/Hammond B-3.blend').resolve()),compress=True)
