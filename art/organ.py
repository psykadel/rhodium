"""Rebuild the B-3 / Leslie scene and articulated mesh from the repository root.

blender -b -t 4 -P art/organ.py
Append -- draft to skip the ambient occlusion pass during modeling.
Dimensions in millimetres, Z up, player at negative Y. The scene origins
and travel exported here are also used for touch rays and camera framing.
"""
import bpy
from collections import defaultdict
from math import sin, cos, tau, pi, sqrt
from mathutils import Vector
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
current = 0
materials = []
# Colour, specular reflectance, sheen width and grain orientation.
def material(name, rgb, spec=.22, gloss=32, grain=0):
    m = bpy.data.materials.new(name)
    c = bytes.fromhex(rgb)
    m.diffuse_color = (*[(v / 255) ** 2.2 for v in c], 1)
    m.roughness = (2 / gloss) ** .25
    m.metallic = max(0, min(1, spec - .3))
    materials.append((m, c, spec, gloss, grain))
    return len(materials)-1

wood = material("Black walnut · long", "834729", .32, 52, 1)
post = material("Black walnut · upright", "693419", .33, 47, 2)
trim = material("Hand rubbed edge", "532616", .40, 66, 1)
panel = material("Matched leaf", "8a4c2d", .29, 61, 2)
cheek = material("Walnut · return", "70391f", .31, 54, 3)
oak = material("Pedal oak", "c6904d", .21, 32, 3)
dark = material("Black phenolic", "181619", .28, 76)
rubber = material("Rubber", "29282a", .09, 18)
void = material("Shadow", "070609", .02, 12)
ivory = material("Waterfall ivory", "fff7e7", .22, 86)
cream = material("Bakelite", "ebdbb8", .29, 58)
brown = material("Subharmonic", "864422", .25, 49)
gold = material("Satin brass", "d99e4f", .98, 65)
bright = material("Inlay", "ffdc94", .87, 61)
chrome = material("Nickel", "b9b7b4", .96, 87)
steel = material("Blued steel", "4d5056", .56, 40)
felt = material("Burgundy felt", "8e1a18", .03, 13)
graphite = material("Rotor enamel", "424248", .29, 33)
copper = material("Enamel winding", "d06531", .69, 33)
cloth = material("Grille cloth", "332921", .07, 10, 4)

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

def screw(x,y,z,r=3):
    rod((x,y,z),r,2,chrome,(pi/2,0,0),12)
    box(x,y-1.15,z,1.4*r,.6,.72,void,0,.0)

# Cabinet and four turned legs.
group('01   Console  /  walnut case')
joint()
for x in (-545,545):
    for y in (-156,312):
        box(x,y,78,53,59,147,post,4)
        box(x,y,5,58,64,10,trim,3)
        outline = [(130,27),(143,27),(148,31),(157,31),(161,28),(163,27),
                   (168,29),(182,25),(200,20),(206,19),(210,24),(214,27),
                   (221,27),(226,20),(236,19),(254,18),(356,23),(370,23),
                   (377,20),(382,25),(389,29),(398,29),(402,24),(410,22),
                   (423,23),(439,30),(452,33),(460,33),(479,25),(485,22),
                   (492,24),(495,30),(506,30),(512,26),(525,25),(532,33)]
        lathe((x,y,0),outline,post,32)
        for z,r in ((169,29),(213,28),(387,30),(502,32)):
            rod((x,y,z),r,4,trim)
        box(x,y,565,70,74,80,post,4)
        box(x,y,532,77,80,10,trim,3)
    box(x,78,78,43,469,65,cheek,4)
    box(x,78,110,48,460,9,trim,2)
    box(x,78,611,61,521,90,cheek,4)
box(0,309,86,1085,45,71,wood,4)
box(0,305,390,1067,65,268,post,5)
box(0,267,267,1072,24,31,trim,3)
box(0,254,408,971,10,174,cloth,1)
for j in range(17):
    box((j-8)*56,245,411,9,13,162,post,2)
box(0,268,582,1084,127,148,wood,6)
box(0,76,641,1192,650,48,wood,6)
box(0,83,664,1212,668,21,trim,5)
box(0,122,696,1130,524,67,wood,3)
box(0,212,763,1107,363,100,wood,3)
box(0,290,855,1127,207,123,wood,3)
# Stepped end cheeks with a curved front and a rolled back edge.
for sign in [-1,1]:
    x=sign*569
    box(x,81,715,74,664,99,cheek,11,segments=5)
    box(x,150,781,74,526,68,cheek,11,segments=5)
    box(x,229,830,74,366,56,cheek,9,segments=4)
    box(x,276,877,74,269,80,cheek,9,segments=4)
    box(x,82,671,77,666,13,wood,3)
    box(sign*517,-151,734,25,163,46,trim,3)
    box(sign*517,-23,796,25,151,41,trim,3)
    box(sign*568,270,910,74,292,24,trim,5)
    for y,z in [(-198,751),(-65,812)]:
        rod((sign*516,y,z),3,6,gold)
box(0,271,929,1215,298,34,wood,9,segments=5)
box(0,121,928,1199,9,14,trim,3)
box(0,116,921,1189,4,3,wood,.5)
box(0,129,904,1067,22,15,wood,3)
box(0,131,895,1054,3,2,gold,.45)
box(0,-239,697,1080,36,58,wood,7,segments=4)
box(0,-258,713,1061,2,2,gold,.4)
box(0,-258,674,1064,3,4,trim,.6)
label((0,-258.7,693),'H A M M O N D',24)
for x in (-507,-362,362,507):
    screw(x,-258,692)
# Two banks of radiused waterfall keys. Each natural has the actual
# cutouts for its neighbouring sharps, including reverse preset keys.
group('02   Swell and Great  /  waterfall manuals')
for m,(front,top) in enumerate([(-94,809),(-224,748)]):
    joint()
    box(0,front+62,top-38,1026,131,19,void,1)
    box(0,front+127,top+3,1015,6,9,felt,1)
    box(0,front+134,top-6,1020,12,30,trim,2)
    for i in range(43):
        note = i//7*12 + [0,2,4,5,7,9,11][i%7]
        x = (i-21)*23.45
        joint(1+73*m+note,(x,front+162,top-8),angle=.067 if i>=7 else .052)
        left = i%7 in (1,2,4,5,6)
        right = i<42 and i%7 in (0,1,3,4,5)
        l, r = -11.32, 11.32
        a,b = l+6.45*left, r-6.45*right
        path = [(l,0),(r,0)]+([(r,44),(b,44)] if right else [])+[(b,125),(a,125)]+([(a,44),(l,44)] if left else [])
        n = len(path)
        mesh((x,front,top),[(u,v,w) for w in (-24,0) for u,v in path],
             [tuple(reversed(range(n))),tuple(range(n,2*n))]+[(j,(j+1)%n,n+(j+1)%n,j+n) for j in range(n)],
             dark if i<7 else ivory,1.1)
        if right:
            joint(2+73*m+note,(x+11.725,front+162,top),angle=.075)
            box(x+11.725,front+84.9,top+5,12.7,80.8,19,cream if i<7 else dark,1.65,segments=3)
    joint()
    box(0,front+6,top-38,1008,16,21,trim,2)
    box(0,front-2.3,top-29,1007,1,1.6,wood,.3)
    box(-340,front+60,top-3,1.1,129,11,steel,.2)
# Pedal clavier, rear pivots, toe caps and ribbed expression shoe.
group('03   Pedal clavier and swell pedal')
box(0,-97,24,932,742,33,void,4)
for y in (-477,274):
    box(0,y,35,963,37,64,wood,7)
    box(0,y-14,56,955,6,8,trim,2)
for sign in (-1,1):
    box(467*sign,-106,46,36,709,86,cheek,5)
    box(466*sign,-103,91,41,714,10,wood,3)
for i in range(15):
    x=(i-7)*58.4
    n=i//7*12+[0,2,4,5,7,9,11][i%7]
    z=62+14*((i-7)/7)**2
    joint(147+n,(x,195,z),angle=.024)
    box(x,-112,z,49,664,32,oak,6,spin=x*.000121,segments=3)
    if i%7 in (0,1,3,4,5) and i<14:
        joint(148+n,(x+29,195,z+31),angle=.049)
        box(x+29,-24,z+35,31,318,40,dark,5,spin=(x+29)*.000121)
joint()
box(0,201,122,903,100,128,wood,5)
box(0,145,144,900,14,11,trim,3)
box(168,112,156,88,140,66,steel,5)
joint(219,(168,15,174),angle=-.37)
box(168,15,174,157,234,31,trim,7,.65)
box(168,6,189,154,232,17,rubber,6,.65)
for i in range(-10,11):
    box(168,-1+i*8,199+i*6.08,143,6.5,5,dark,1.45,.65)

# Drawbar rods slide through a sloping stop rail. Default pose is pushed in.
group('04   Stop rail  /  drawbars and tabs')
joint()
tilt=.62
C,S=cos(tilt),sin(tilt)
def rail(x,along,lift):
    return x, 39+C*along-S*lift, 821+S*along+C*lift

def tab(x,t,h,w,d,l,m,r=1):
    return box(*rail(x,t,h),w,d,l,m,r,tilt)
tab(0,61,-8,1060,140,21,dark,4)
tab(0,118,7,1054,21,34,trim,4)
tab(0,1,1,1050,7,7,chrome,1)
tab(0,104,9,706,15,20,rubber)
for i in range(38):
    bank=sum(i>=n for n in (9,18,20,29))
    x=(i-18.5)*17+(bank-2)*11
    j=i if i<20 else i-20
    p=j%9
    tone=brown if p<2 else dark if p in (4,6,7) else cream
    joint(172+i,travel=(0,-67*C,-67*S))
    tab(x,98,8,11.4,27,6,steel)
    # The shank retracts beneath the rail; the apron hides the rear ends.
    tab(x,131,8,11.4,77,6,steel)
    for k in range(8):
        label(rail(x,100+k*8.375,11.23),str(k+1),8.2,ivory,tilt)
    tab(x,87,12,16.5,19,20,tone,2.4)
    tab(x,83,22,14,6,1.7,tone,.7)
    tab(x,87,22.35,13,.93,.64,steel if tone==cream else gold,.2)
joint()
for x in (-354,354):
    tab(x,55,2,5,106,6,trim,1)
for i,(x,name) in enumerate(zip((-499,-470,-441,386,417,448,479),
                                 ('SWELL','GREAT','SOFT','PERC','SOFT','FAST','3RD'))):
    tab(x,48,4,27,55,8,void)
    label(rail(x,86,4),name,7,cream,tilt)
    joint(210+i,rail(x,48,11),angle=-.52)
    box(*rail(x,48,11),23,47,10,cream,2.8,tilt+.26)
    joint()
x=-394
rod(rail(x,53,7),30,9,chrome,(tilt,0,0),32)
joint(217,rail(x,53,0),(0,-S,C),-4.2)
rod(rail(x,53,19),26,24,dark,(tilt,0,0),36)
rod(rail(x,53,32),19,3,rubber,(tilt,0,0),36)
tab(x,70,34,3,16,1,ivory,.45)
joint()
for i,name in enumerate(['V1','V2','V3','C1','C2','C3']):
    label(rail(x+34*sin(.84*i),53+34*cos(.84*i),4),name,7,cream,tilt)
for j,name in enumerate(['START','RUN']):
    x=551+j*35
    box(x,165,947,30,53,6,dark,1)
    label((x,187,950.2),name,7,cream,0)
    joint(220+j,(x,160,949),angle=-.58)
    box(x,160,953,21,32,9,cream,2,.29)
    joint()
# Chorale / Tremolo half-moon mounted beneath the lower manual.
rod((-429,-256,666),66,23,dark,n=48)
box(-429,-306,666,92,18,20,dark,4)
for x,word in [(-469,'CHORALE'),(-389,'TREMOLO')]:
    label((x,-284,678.2),word,8,cream,0)
joint(218,(-429,-256,666),(0,0,1),.95)
box(-449,-295,667,10,89,10,chrome,2,spin=-.475)
box(-468,-332,667,22,33,21,cream,5,spin=-.475)

# Counter-rotating 122, on the right and slightly behind the organ.
group('05   Leslie 122  /  cabinet')
joint()
X,Y=1040,313
for z,h,w,d,m in [(18,32,654,473,trim),(42,23,710,510,wood),
                   (58,10,716,518,trim),(1025,22,724,523,wood),
                   (1009,10,719,520,trim),(1040,12,724,522,wood)]:
    box(X,Y,z,w,d,h,m,3)
box(X,Y+236,530,701,28,970,post,4)
for sign in (-1,1):
    x=X+sign*340
    for y in [Y-230,Y+219]:
        box(x,y,533,34,50,950,post,6)
    for z,h in [(86,50),(612,224),(985,48)]:
        box(x,Y,z,34,435,h,cheek,3)
    for z,h,count in [(305,394,10),(841,243,6)]:
        box(x-sign*12,Y,z,12,427,h,cloth,1)
        for i in range(count):
            box(x,Y,z-h/2+(i+.5)*h/count,32,428,h/count-14,cheek,3)
for z in [501,713]:
    box(X,Y,z,674,469,20,trim,3)
for x in [X-330,X+330]:
    box(x,Y-246,530,53,23,948,post,4)
    box(x,Y-258,529,3,2,939,trim,.4)
box(X,Y-246,608,617,24,211,panel,2)
for z,h in [(93,64),(987,40),(492,29),(724,29)]:
    box(X,Y-246,z,627,24,h,wood,2)
for z in (69,1000):
    box(X,Y-259,z,700,3,3,trim,.6)
box(X,Y-262,612,190,10,56,gold,3)
box(X,Y-268,612,185,4,51,dark,2)
label((X,Y-270.7,616),'L E S L I E',29)
label((X,Y-270.7,598),'M O D E L    1 2 2',9,cream)
for sign in (-1,1):
    screw(X+sign*86,Y-271,612,2.5)
joint(222)
for z,h,count in [(300,360,9),(852,232,6)]:
    box(X,Y-231,z,628,10,h,cloth,1)
    for i in range(count):
        box(X,Y-250,z-h/2+(i+.5)*h/count,629,23,h/count-14,wood,3,-.29,segments=3)
# Shelves, stationary drivers, motors, brass hubs and drive pulleys.
group('06   Leslie 122  /  rotating assembly')
joint(225)
for z in (447,745):
    rod((X,Y,z),123,58,graphite,n=44)
    rod((X,Y,z-23),128,9,chrome,n=44)
    rod((X,Y,z+18),135,9,steel,n=44)
    box(X-254,Y-108,z,65,89,83,steel,7)
    rod((X-254,Y-108,z+45),23,14,gold,n=24)
    for h in [-18,-3,12]:
        box(X-254,Y-154,z+h,41,3,4,void,.5)
rod((X,Y,271),14,394,chrome)
rod((X,Y,830),16,168,chrome)
joint(223,(X,Y,0),(0,0,1),tau)
rod((X,Y,849),36,133,graphite)
rod((X,Y,832),41,7,gold)
rod((X,Y,800),79,13,steel)
rod((X,Y,805),75,6,gold)
rod((X,Y,909),39,12,steel)
for side in (-1,1):
    turn=(0,side*pi/2,0)
    lathe((X,Y,865),[(0,29),(30,24),(82,22),(119,26),(146,34),(175,50),(193,73),
                      (197,78),(202,78),(203,72),(194,66),(183,51),(157,33),(98,19),(12,18)],graphite,40,turn)
    lathe((X,Y,865),[(196,77),(197,80),(201,80),(202,77)],steel,40,turn)
    # One bell is a counterweight. Only the other is open.
    rod((X+side*163,Y,865),38 if side==-1 else 27,5,void,turn,36)
    if side==-1:
        rod((X-196,Y,865),70,4,rubber,turn,40)
joint(224,(X,Y,0),(0,0,1),tau)
for z in [163,382]:
    rod((X,Y,z),213,17,graphite,n=56)
    rod((X,Y,z+9),214,4,steel,n=56)
rod((X,Y,149),82,17,steel)
for i in range(9):
    lathe((X,Y,0),[(179+i*22,209),(180+i*22,211),(182+i*22,211),(183+i*22,209)],graphite,42,(0,0,-.70),pi*1.45)
rod((X,Y,137),30,10,gold)
lathe((X,Y,0),[(166,203),(168,210),(372,210),(375,203),(372,196),(169,196),(166,203)],rubber,44,(0,0,-.70),pi*1.45)
box(X,Y+27,265,336,15,251,graphite,4,-.62)

# Enlarged generator and scanner detail, separate camera in X-ray.
group('07   X-ray  /  generator detail')
joint(226,(0,0,0),(0,1,0),tau)
face=(pi/2,0,0)
rod((0,0,0),77,15,gold,face,56)
rod((0,-9,0),68,5,steel,face,56)
rod((0,-13,0),55,5,gold,face,56)
for i in range(24):
    a=tau*i/24
    ob=box(80*sin(a),0,80*cos(a),11,14,13,gold,1)
    ob.rotation_euler.y=a
for i in range(6):
    a=tau*i/6
    rod((36*sin(a),-16,36*cos(a)),11,2,void,face,16)
joint(227)
rod((0,-21,0),19,23,chrome,face,24)
rod((0,-35,0),11,9,steel,face,16)
rod((188,0,0),11,181,chrome,(0,pi/2,0))
for x in [126,246]:
    rod((x,0,0),39,11,steel,(0,pi/2,0),32)
for i in range(30):
    rod((133+i*3.76,0,0),35,3.7,copper,(0,pi/2,0),20)
group('08   X-ray  /  vibrato scanner')
joint(228)
rod((0,0,0),84,49,steel,face,52)
rod((0,-26,0),77,8,dark,face,52)
for i in range(16):
    a=tau*i/16
    rod((62*sin(a),-36,62*cos(a)),9,13,gold,face,16)
    rod((62*sin(a),-44,62*cos(a)),4,7,chrome,face,10)
joint(229,(0,0,0),(0,1,0),tau)
box(0,-50,25,12,8,83,gold,3)
rod((0,-52,0),19,13,chrome,face,22)
rod((0,-62,0),10,10,dark,face,22)

# Export welded triangles with split normals. Each record has a pivot,
# signed rotation, slide vector and its own contiguous index range.
bpy.context.view_layer.update()
deps = bpy.context.evaluated_depsgraph_get()
geometry = []
points, triangles = [], []
for part in sorted(parts):
    verts, faces, lookup = [], [], {}
    for ob,mat in parts[part]:
        source = ob.evaluated_get(deps)
        me = source.to_mesh()
        me.calc_loop_triangles()
        matrix = ob.matrix_world
        coords = [matrix @ v.co for v in me.vertices]
        if part < 222 or part == 225:
            offset = len(points)
            points.extend(coords)
            triangles.extend(tuple(i+offset for i in tri.vertices) for tri in me.loop_triangles)
        rotate = matrix.to_3x3()
        norms = [rotate @ v.vector for v in me.corner_normals]
        for tri in me.loop_triangles:
            face_indices = []
            for k,i in zip(tri.vertices,tri.loops):
                pos = coords[k]
                normal = norms[i]
                tag = (*[round(x*16) for x in pos],*[round(x*127) for x in normal],mat)
                if tag not in lookup:
                    lookup[tag] = len(verts)
                    verts.append(tag)
                face_indices.append(lookup[tag])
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
def occlusion(part, v):
    if draft or part>=223 or v[6] == bright or (172<=part<210 and v[6]==ivory):
        return 255
    n = Vector(v[3:6]).normalized()
    p = Vector(v[:3])*(1/16)+n*.65
    rotate = n.to_track_quat('Z','Y')
    total=0.
    for r in rays:
        dist = bvh.ray_cast(p,rotate @ r,170)[3]
        if dist is not None:
            total += 1/(1+dist*.027)
    return round(255*(1-.84*total/len(rays)))

with (out/'organ.r3d').open('wb') as stream:
    stream.write(pack('<4sII',b'B3D1',len(materials),len(geometry)))
    for _,rgb,spec,gloss,grain in materials:
        stream.write(pack('<3sBff',rgb,grain,spec,gloss))
    for part,verts,faces in geometry:
        stream.write(pack('<III10f',part,len(verts),len(faces),*joints[part]))
        for v in verts:
            stream.write(pack('<3h3b3B',*v,occlusion(part,v),0))
        for face in faces:
            stream.write(pack('<3I',*face))
        if part%50==0:
            print('Wrote group',part,flush=True)

if not draft:
    # The native renderer uses studio.frag. Keep the Blender file self-contained
    # for material previews, close inspections and an animation of the rig.
    for mat, _, spec, gloss, grain in materials:
        mat.use_nodes = True
        nodes = mat.node_tree.nodes
        link = mat.node_tree.links.new
        surface = nodes.get("Principled BSDF")
        surface.inputs['Base Color'].default_value = mat.diffuse_color
        surface.inputs['Metallic'].default_value = mat.metallic
        surface.inputs['Roughness'].default_value = mat.roughness
        if not 1 <= grain <= 3:
            continue
        coords = nodes.new('ShaderNodeTexCoord')
        axis = nodes.new('ShaderNodeVectorMath')
        axis.operation = 'MULTIPLY'
        grain_scale = [.043,.043,.043]
        grain_scale[[0,2,1][grain-1]] = .0022
        axis.inputs[1].default_value = grain_scale
        link(coords.outputs['Object'], axis.inputs[0])
        texture = nodes.new('ShaderNodeTexNoise')
        texture.inputs['Scale'].default_value = 1.7
        texture.inputs['Detail'].default_value = 5
        texture.inputs['Distortion'].default_value = 1.5
        link(axis.outputs[0], texture.inputs[0])
        colors = nodes.new('ShaderNodeValToRGB')
        for stop,t,gain in zip(colors.color_ramp.elements, (.25,.77), (.42,1.6)):
            stop.position = t
            stop.color = (*[c*gain for c in mat.diffuse_color[:3]],1)
        link(texture.outputs[0], colors.inputs[0])
        link(colors.outputs[0],surface.inputs['Base Color'])
        for i,node in enumerate((coords,axis,texture,colors)):
            node.location = (-1290+i*260,140)
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 96
    scene.render.resolution_x = 2240
    scene.render.resolution_y = 1400
    scene.render.resolution_percentage = 100
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.render.fps = 60
    scene.frame_end = 180
    # Display the cutaway studies above the instrument in the editable file.
    for i in range(226,230):
        for ob,_ in parts[i]:
            ob.location += Vector((-200 if i<228 else 320,0,1210))
    for i in (222,226,227,228,229):
        for ob,_ in parts[i]:
            for frame in (1,91):
                ob.hide_viewport = ob.hide_render = (i==222)==(frame==91)
                ob.keyframe_insert(data_path='hide_viewport',frame=frame)
                ob.keyframe_insert(data_path='hide_render',frame=frame)
    scene.world = bpy.data.worlds.new('Studio')
    scene.world.color = (.008,.008,.008)
    for pos, watts, size in [((-1400,-1500,2600),160000000,1600),
                             ((2250,-600,1650),115000000,1300),
                             ((560,1400,2200),175000000,1400)]:
        bpy.ops.object.light_add(type='AREA',location=pos)
        ob=bpy.context.object
        ob.data.energy, ob.data.size = watts, size
        ob.rotation_euler=(Vector((300,0,600))-ob.location).to_track_quat('-Z','Y').to_euler()
    def view(name, loc, target, lens):
        bpy.ops.object.camera_add(location=loc)
        ob=bpy.context.object
        ob.name = name
        ob.data.clip_end, ob.data.lens = 10000,lens
        ob.rotation_euler=(Vector(target)-ob.location).to_track_quat('-Z','Y').to_euler()
        return ob
    cam=scene.camera=view('Whole console', (1855,-3583,1957),(433,30,495),54)
    close=view('Manuals',(-310,-1620,1940),(20,0,760),63)
    opened=view('Open cabinet',(-400,-3960,1570),(360,0,641),55)
    for frame,ob in [(1,cam),(46,close),(91,opened)]:
        scene.timeline_markers.new(ob.name,frame=frame).camera=ob
    def joint_name(i):
        if i<=146:
            return ('Swell' if i<=73 else 'Great')+' %03d' % (24+(i-1)%73)
        if i<=171:
            return 'Pedal %03d' % (36+i-147)
        if i<=209:
            return 'Drawbar %02d' % (i-171)
        if i<=221:
            return ('Swell vibrato','Great vibrato','Soft volume','Percussion','Soft',
                    'Fast','Third','Scanner selector','Half moon','Expression','Start','Run')[i-210]
        return {223:'Treble horn',224:'Bass rotor',226:'Tonewheel',229:'Scanner wiper'}[i]
    pivots = {}
    # Keep each assembly together when inspecting or keyframing the file.
    for index, group_objects in parts.items():
        if index in (0,222,225,227,228):
            continue
        pivot = pivots[index] = bpy.data.objects.new(joint_name(index), None)
        group_objects[0][0].users_collection[0].objects.link(pivot)
        pivot.location = Vector(joints[index][:3])
        if index>=226:
            pivot.location += Vector((-200 if index<228 else 320,0,1210))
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
    stops = [8,8,8,8,0,0,0,0,0,8,8,8,0,0,0,0,0,0,7,4,0,0,8,6,0,0,0,0,0,8,3,8,0,0,0,0,0,0]
    for i,v in enumerate(stops):
        move(172+i,1,v/8)
    for i in (12,84,213,214,215,216,217,221):
        move(i,1,1)
    for i in [37,41,44,74+29,74+36,147+5]:
        for frame,v in [(1,0),(46,0),(50,1),(124,1),(131,0)]:
            move(i,frame,v)
    for i,up,down in [(184,59,86),(219,1,72),(218,100,108)]:
        move(i,up,0)
        move(i,down,1)
    for i,speed in [(223,5.6),(224,-3.8),(226,.30),(229,1.5)]:
        move(i,91,0)
        move(i,180,89*speed/60)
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
