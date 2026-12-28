"""Build the magnified Mark I action for the Rhodes X-ray illustration.

Run from the repo root with Blender 4.3 (Cycles, CPU):
    blender -b --factory-startup --python-exit-code 1 -P art/xray.py -- bake
    cp target/xray/studio/action.{png,r3d} assets/

Omit 'bake' for a side elevation. Use 'draft' for faster lighting checks.
After a bake, 'bake reuse' repacks the cached passes. Render afresh after
changing any material, geometry, light or camera.
Dimensions are in mm. Radii, clearances and the range of tine lengths are
adjusted for legibility.
"""
import struct
import numpy as np
from math import cos, sin, pi, tau
from pathlib import Path
import sys
import bpy
import bmesh
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[1]
args = sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
draft = 'draft' in args
OUT = ROOT / 'target/xray/studio'
if draft:
    OUT = OUT / 'draft'
OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.samples = 18 if draft else 512
scene.cycles.adaptive_threshold = .04 if draft else .009
scene.cycles.use_denoising = False
scene.cycles.max_bounces = 6
scene.cycles.sample_clamp_indirect = 2.5
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = 'PNG'
scene.render.image_settings.color_mode = 'RGBA'
scene.render.film_transparent = True
scene.view_settings.view_transform = 'AgX'
scene.view_settings.look = 'AgX - Medium High Contrast'
scene.view_settings.exposure = -0.57
scene.world = bpy.data.worlds.new('Studio')
scene.world.use_nodes = True
scene.world.node_tree.nodes['Background'].inputs[0].default_value = (0.085, 0.085, 0.095, 1.)
scene.world.node_tree.nodes['Background'].inputs[1].default_value = 0.4

def mm(p):
    return Vector(p) * 0.001

def material(name, color, rough, metal=0, texture=0, depth=0.01, grain=(1,1,1)):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    bs = nt.nodes['Principled BSDF']
    bs.inputs['Base Color'].default_value = (*color, 1)
    bs.inputs['Metallic'].default_value = metal
    bs.inputs['Roughness'].default_value = rough
    if texture:
        node = nt.nodes.new
        wire = nt.links.new
        coords = node('ShaderNodeTexCoord')
        scale = node('ShaderNodeVectorMath')
        scale.operation = 'MULTIPLY'
        scale.inputs[1].default_value = grain
        wire(coords.outputs['Object'], scale.inputs[0])
        noise = node('ShaderNodeTexNoise')
        noise.inputs['Scale'].default_value = texture
        noise.inputs['Detail'].default_value = 4.
        noise.inputs['Roughness'].default_value = 0.7
        wire(scale.outputs[0], noise.inputs[0])
        bump = node('ShaderNodeBump')
        bump.inputs['Strength'].default_value = 0.65
        bump.inputs['Distance'].default_value = depth * 0.001
        wire(noise.outputs['Fac'], bump.inputs['Height'])
        wire(bump.outputs[0], bs.inputs['Normal'])
        variation = node('ShaderNodeMapRange')
        variation.inputs[3].default_value = max(0., rough-0.10)
        variation.inputs[4].default_value = rough+0.10
        wire(noise.outputs['Fac'], variation.inputs[0])
        wire(variation.outputs[0], bs.inputs['Roughness'])
        if name in ('Maple shank', 'Wool', 'Cast tone generator', 'Hammer rubber'):
            # Fibre and casting detail are part of the original surface.
            ramp = node('ShaderNodeValToRGB')
            lo, hi = ramp.color_ramp.elements
            lo.position = .33
            hi.position = .65
            amount = .41 if name == 'Maple shank' else .68
            lo.color = (*[c*amount for c in color],1.)
            hi.color = (*color,1.)
            wire(noise.outputs['Fac'],ramp.inputs[0])
            wire(ramp.outputs[0],bs.inputs['Base Color'])
    return mat

steel = material('Nickel steel', (.58, .59, .62), .235, .96, 4600, .005)
bright = material('Machined edge', (.89, .87, .82), .145, 1)
bar = material('Yellow passivated bar', (.55, .355, .145), .255, .925, 3500, .010, (1,.03,1))
brass = material('Aged brass', (.64, .39, .13), .235, .91, 2400, .005)
block = material('Cast tone generator', (.37, .345, .31), .33, .87, 2200, .017)
carbon = material('Phosphate finish', (.105, .098, .092), .32, .89, 3800, .008)
spool = material('Phenolic bobbin', (.03, .028, .027), .285, .23, 2600, .014)
rubber = material('Grommet', (.012, .011, .010), .55, 0, 3100, .014)
copper = material('Enamelled copper', (.53, .106, .018), .275, .89, 6500, .002)
wire = material('Lacquer', (.53, .134, .046), .219, .94)
lead = material('Ivory braid', (.68, .54, .34), .62, 0, 3100, .11)
felt = material('Wool', (.76, .61, .426), .94, 0, 1620, .35)
felt.node_tree.nodes['Principled BSDF'].inputs['Sheen Weight'].default_value = .38
red = material('Damper strip', (.39, .024, .012), .82, 0, 2800, .14)
tip = material('Hammer rubber', (.175, .055, .028), .59, .04, 3200, .055)
maple = material('Maple shank', (.53, .262, .096), .41, 0, 740, .063, (1,.027,1))
slot = material('Recess', (.004, .004, .004), .56, 0)

def cluster(name):
    global collection
    collection = bpy.data.collections.new(name)
    scene.collection.children.link(collection)

def obj(name, data):
    ob = bpy.data.objects.new(name, data)
    collection.objects.link(ob)
    return ob

def geo(name, vertices, faces, mat, bevel=0):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([mm(v) for v in vertices], [], faces)
    mesh.update()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    ob = obj(name, mesh)
    mesh.materials.append(mat)
    if bevel:
        for face in mesh.polygons:
            face.use_smooth = True
        mod = ob.modifiers.new('Edge roll','BEVEL')
        mod.width = bevel * 0.001
        mod.segments = 3
        mod.harden_normals = True
        mod.limit_method = 'ANGLE'
        mod.angle_limit = .49
        ob.modifiers.new('Face weights','WEIGHTED_NORMAL').keep_sharp = True
    return ob

def loft(name, sections, mat, bevel=0):
    n = len(sections[0])
    verts = [v for row in sections for v in row]
    faces = [list(range(n)), list(range(len(verts)-n,len(verts)))]
    for row in range(len(sections)-1):
        for i in range(n):
            a, b = row*n + i, row*n + (i+1)%n
            faces.append((a,b,b+n,a+n))
    return geo(name, verts, faces, mat, bevel)

def profile(name, yz, w, mat, bevel=0, x=0):
    return loft(name,[[(x+d,y,z) for y,z in yz] for d in (-w/2,w/2)],mat,bevel)

def box(name, centre, size, mat, bevel=0):
    x,y,z = centre
    w,d,h = [a/2 for a in size]
    return profile(name,[(y-d,z-h),(y+d,z-h),(y+d,z+h),(y-d,z+h)],2*w,mat,bevel,x)

def rod(name, a, b, radius, mat, bevel=.15, n=32, end=None):
    direction = Vector(b)-Vector(a)
    vertices = [[(r*cos(tau*i/n),r*sin(tau*i/n),z) for i in range(n)]
                for z, r in ((0,radius),(direction.length,radius if end is None else end))]
    ob = loft(name, vertices, mat, bevel)
    ob.location = mm(a)
    ob.rotation_euler = direction.to_track_quat('Z','Y').to_euler()
    for f in ob.data.polygons:
        f.use_smooth = len(f.vertices)==4
    return ob

def cable(name, points, radius, mat):
    data = bpy.data.curves.new(name,'CURVE')
    data.dimensions = '3D'
    data.bevel_resolution = 2
    data.materials.append(mat)
    data.bevel_depth = radius * .001
    path = data.splines.new('POLY' if len(points)>24 else 'NURBS')
    if path.type=='NURBS':
        path.use_endpoint_u=True
        path.order_u=3
        path.resolution_u=6
    path.points.add(len(points)-1)
    for p, v in zip(path.points,points):
        p.co = (*mm(v),1.)
    return obj(name,data)

def helix(name, start, end, z, turns, r, thickness, mat):
    n = turns * 28
    cable(name,[(r*cos(tau*turns*i/n), start+(end-start)*i/n, z+r*sin(tau*turns*i/n))
                for i in range(n+1)],thickness,mat)

def bolt(x, y, z, r, mat=steel):
    rod('Seating washer',(x-1.,y,z),(x,y,z),r+1.,carbon,.24)
    rod('Pan head',(x,y,z),(x+1.25,y,z),r,mat,.46)
    rod('Crown',(x+1.21,y,z),(x+1.6,y,z),r-.45,mat,.08,32,r-1.)
    for angle in (0.43,0.43+pi/2):
        ob = box('Cross drive',(0,0,0),(.36,r*1.25,.93),slot,.12)
        ob.location = mm((x+1.52,y,z))
        ob.rotation_euler.x = angle

def fork():
    cluster('Generator')
    profile('Tine block',[(-48,58),(-46,55.8),(-27,55.8),(-23,58.5),(-23,77.6),(-25,80),(-49,80)],14,block,1.4)
    box('Cap shim',(0,-36,85.95),(13,22,.48),carbon,.16)
    box('Generator shim',(0,-36,80.4),(13,24,1.3),carbon,.28)
    rod('Recess shoulder',(6.92,-36,68.2),(7.15,-36,68.2),7.3,carbon,.11)
    rod('Insert rim',(7.1,-36,68.2),(7.56,-36,68.2),6.93,steel,.18)
    bolt(8.,-36,68.2,4.6)
    rod('Collet',(0,-25,62),(0,-20.5,62),4.85,steel,.44)
    rod('Shoulder',(0,-20.5,62),(0,-18,62),3.75,bright,.18,32,2.55)
    rod('Seat',(0,-36,85.5),(0,-36,87.3),6,rubber,.48)
    rod('Belleville washer',(0,-36,87.1),(0,-36,88.4),5.3,bright,.23)
    rod('Harp bolt',(0,-36,88.),(0,-36,91.),4.4,steel,.35,6)
    box('Head slot',(0,-36,91.),(7.5,.92,.2),slot,.06)
    # The seven lowest notes have a short clamp in place of the long bar.
    # Nest it inside the long version so it can share the generator mesh.
    box('Bass clamp',(0,-36.5,83.45),(10.6,29.,4.5),carbon,.64)
    cluster('Tone bar')
    sections = []
    stations = [(-53,0),(-20,0)] + [(-20+i*2,pi/2*(1-cos(pi*i/18))/2) for i in range(1,19)]
    stations += [(40,pi/2),(72,pi/2),(86,pi/2)]
    for y,angle in stations:
        sections.append([(x*cos(angle)-z*sin(angle),y,83.45+x*sin(angle)+z*cos(angle))
                         for x,z in [(-5.8,-2.35),(5.8,-2.35),(5.8,2.35),(-5.8,2.35)]])
    loft('Twisted tone bar',sections,bar,.65)
    cluster('Tine')
    rod('Swage',(0,-20,62),(0,-10,62),2.3,steel,.15,32,1.34)
    sections = [[(1.34*cos(tau*i/20), y,62+1.34*sin(tau*i/20)) for i in range(20)] for y in range(-10,101,5)]
    ob = loft('Spring steel', sections, steel, .18)
    for f in ob.data.polygons:
        f.use_smooth = len(f.vertices)==4
    helix('Tuning spring',81,94,62,9,2.14,.78,bright)

def hammer():
    cluster('Hammer')
    profile('Hammer moulding',[(-82,19),(-50,21),(-42,24),(1,24),(11,22),(11,29),
            (-39,30),(-53,34),(-82,34)],10,spool,.86)
    profile('Maple insert',[(-36,25),(10,23),(12,24),(12,30),(-34,30)],10.8,maple,.66)
    box('Laminate',(0,3.5,24.3),(10.92,16.,.65),brass,.16)
    box('Tip seat',(0,5.6,30),(11.6,14.6,2.3),carbon,.45)
    profile('Reinforcing rib',[(-76,30),(-49,29),(-49,31),(-76,33)],1,carbon,.36,5.)
    profile('Moulded relief',[(-69,23),(-54,24),(-48,26),(-52,27),(-69,27.4)],.4,slot,.13,5.1)
    rod('Retaining pin',(5.1,-48,27.5),(5.4,-48,27.5),1.28,carbon,.1,24)
    rod('Bearing',(-7,-82,25),(7,-82,25),9,spool,.8)
    rod('Bushing',(6,-82,25),(7.7,-82,25),6.3,brass,.48)
    bolt(8.2,-82,25,3.38)
    cluster('Rubber tip')
    profile('Neoprene tip',[(-.2,31),(11.5,31),(10.,41.3),(1.8,41.3)],10.6,tip,.75)
    box('Grade strip',(0,5.65,32.2),(10.9,11.5,1.15),red,.22)


def wrapped_tip():
    # The treble tip presents the same striking surface, but the thin
    # rubber is folded around a block of wood. Leave the end grain visible.
    cluster('Wrapped tip')
    core = material('Maple shank', (.70,.398,.143), .47, 0, 920, .086, (1,1,.14))
    wrap = material('Hammer rubber', (.037,.029,.026), .68, 0, 3240, .078)
    profile('Wood core',[(1.2,31.),(10.2,31.),(8.95,39.9),(2.65,39.9)],10.6,core,.48)
    profile('Rubber jacket',[(-.2,31.),(1.3,31.),(2.85,39.6),(8.75,39.6),
            (10.15,31.),(11.5,31.),(10.,41.3),(1.8,41.3)],10.95,wrap,.46)
    box('Underlay',(0,5.65,31.5),(11.,11.55,1.1),brass,.22)


def pedestal():
    # Cut through the key just ahead of the pedestal. A rounded felt
    # crown rides against the heel of the hammer until it escapes.
    cluster('Key')
    wood = material('Maple shank', (.59,.379,.202), .52, 0, 870, .11, (1,.037,1))
    shoe = material('Maple shank', (.445,.252,.128), .56, 0, 620, .091, (.038,1,1))
    profile('Key tail',[(-103,9.5),(-41,9.5),(-39,10.5),(-39,12.2),
            (-40,12.7),(-101,12.7)],13.35,wood,.38)
    profile('Pedestal',[(-69,12.6),(-47,12.6),(-47,17.8),(-65,17.8),
            (-69,15.8)],12.3,shoe,.53)
    profile('Pedestal felt',[(-69,16),(-67,15.8),(-65,17.6),(-47,17.6),
            (-47,19.5),(-54,19.7),(-60,20.25),(-62.5,20.15),
            (-65,19.45),(-68,18.4)],12.85,red,.45)

def damper():
    cluster('Damper')
    profile('Felt pad',[(56.8,49.4),(71.2,49.4),(71,57.2),(69,60.65),
                        (59,60.65),(57,57.2)],10.3,felt,.89)
    box('Damper cushion',(0,64,48.5),(11.,16.,2.35),red,.4)
    box('Felt seat',(0,64,46.7),(11.3,17.,1.65),steel,.33)
    # The leaf flexes while the felt and its seat move as one.
    leaf = [(69,46.65),(72,46.65),(75,45.6)] + [
        (y,45.6-(y-75)*.515) for y in range(78,114,3)
    ] + [(114.,25.8),(117.,25.6),(127.,25.6)]
    loft('Damper spring',[[(x,y,z+dz) for x,dz in
         [(-4.6,-.9),(4.6,-.9),(4.6,.9),(-4.6,.9)]] for y,z in leaf],steel,.37)

def pickup():
    cluster('Pickup')
    for y,z,l,r,mat in [(104,62,75,4.15,steel),(111,62,5,6.1,spool),
                        (115,62,5,14.1,spool),(120,62,42,11.8,copper),
                        (162,62,5,14.1,spool),(167,62,6,6.8,carbon)]:
        rod('Pickup',(0,y,z),(0,y+l,z),r,mat,.48,56)
    for y in (116.,165.3):
        rod('Flange edge',(0,y,62),(0,y+.52,62),14.15,carbon,.12,56)
    helix('Copper windings',120,162,62,83,11.90,.26,wire)
    # The last turn clears the flange and is soldered to a brass eyelet.
    cable('Flying end',[(11.9,161,62),(13.1,162,61),(13.3,163,59),(13,165,57),
                         (12.9,166,55),(10.,166,53),(7,166,52)],.32,wire)
    rod('Tin bead',(5,166,51),(7.5,166,51),1.45,bright,.50,24)
    profile('Support ear',[(161,59),(167,59),(167,34),(161,29),(134,29),(134,33),(160,36)],11.5,carbon,1.12)
    bolt(6.2,163,42,2.95,brass)
    box('Damper anchor',(0,128,22),(13,18,6),spool,1.)
    box('Leaf stop',(0,130,26),(13,8.5,2.6),steel,.5)
    rod('Support screw',(0,132,27),(0,132,35),3.7,brass,.42)
    rod('Lock washer',(0,132,34),(0,132,35.3),5,steel,.27)
    rod('Support head',(0,132,35.3),(0,132,38),4.5,carbon,.65)
    box('Pickup lug',(4,166,51),(4,7,7),brass,.72)
    box('Lead clip',(0,151,28.),(11.,3.2,9.2),spool,1.)
    box('Cable terminal',(0,140,24.),(11.,10.,7.),carbon,.74)
    bolt(6.,140,24.,1.65,brass)
    cable('Return lead',[(5,168,50),(5,173,47),(4,177,42),(4,178,37),(4,177,33),(4,174,30),
                           (4,168,28),(4,151,28),(4,144,26)],.94,lead)
    cable('Output lead',[(2,168,49),(2,176,47),(2,180,43),(2,181,36),(2,179,31),(2,175,28),
                           (2,166,26),(2,148,26),(2,144,24)],.88,red)

def area(name,p,aim,w,h,power,c):
    data = bpy.data.lights.new(name,'AREA')
    ob = obj(name,data)
    ob.location = mm(p)
    ob.rotation_euler = (mm(aim)-mm(p)).to_track_quat('-Z','Y').to_euler()
    data.shape = 'RECTANGLE'
    data.size = w*.001
    data.size_y = h*.001
    data.energy = power
    data.color = c

def studio():
    cluster('Light')
    area('Key', (154,-76,318), (0,38,52), 312,96,1.53,(1,.91,.78))
    area('Rim', (-135,83,211), (0,54,63), 106,392,1.86,(.73,.84,1))
    area('Return', (202,152,161), (0,67,58), 54,202,.56,(1,.93,.85))
    area('Pencil', (235,54,63), (0,10,57), 245,12,.065,(1.,.93,.88))
    area('Bottom rim', (-142,-36,-43), (0,32,51), 335,41,.64,(.68,.82,1.))
    area('Bar sweep', (160,42,63), (0,6,83), 15,58,.04,(1.,.84,.63))
    area('Front strip', (158,-174,74), (0,-11,36), 43,225,.50,(.83,.92,1))
    area('Low strip', (85,102,-92), (0,53,62), 258,21,.24,(1.,.70,.50))
    area('End catch', (-48,-260,115), (0,128,64), 156,244,1.21,(1.,.92,.81))
    data = bpy.data.cameras.new('Action')
    camera = obj('Action',data)
    scene.camera = camera
    # Same elevation and azimuth as the live side camera in xray.rs.
    basis = Matrix.Rotation(1.30,3,'Z') @ Matrix.Rotation(pi/2-0.109,3,'X')
    camera.rotation_euler = basis.to_euler()
    camera.location = mm((0,48,54)) + basis @ Vector((0,0,4))
    data.type = 'ORTHO'
    data.ortho_scale = .312
    scene.render.resolution_x = 1560 if draft else 2496
    scene.render.resolution_y = 560 if draft else 896

# Each group is one moving assembly. Photograph parts in situ, showing only
# the desired group to the camera. All neighbours still cast shadows and
# reflections. The exposed backs of overlapping parts then have valid UVs.
GROUPS = ('Generator', 'Tone bar', 'Tine', 'Hammer', 'Damper', 'Pickup', 'Key', 'Rubber tip')

def photograph(group, groups, directory):
    for col in groups:
        for ob in bpy.data.collections[col].objects:
            ob.visible_camera = col == group
    target = directory/(group+'.png')
    if 'reuse' not in args or not target.exists():
        scene.render.filepath = str(target)
        bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(target))
    image.colorspace_settings.name = 'Non-Color'
    w,h = image.size
    assert (w, h) == (scene.render.resolution_x, scene.render.resolution_y), target
    data = np.empty((h,w,4),dtype='f')
    image.pixels.foreach_get(data.ravel())
    bpy.data.images.remove(image)
    # Blender exposes the pixel array starting at the lower left.
    y,x = np.where(data[:,:,3]>.05)
    left,right = x.min()-4,x.max()+5
    bottom,top = y.min()-4,y.max()+5
    assert 0<=left<right<=w and 0<=bottom<top<=h
    rgba = data[bottom:top,left:right].copy()
    # Expand the light field beyond each silhouette for bilinear filtering.
    rgb = rgba[:,:,:3]
    mask = rgba[:,:,3] > .5
    for _ in range(4):
        count = np.zeros_like(mask,dtype='f')
        value = np.zeros_like(rgb)
        for axis in (0,1):
            for step in (-1,1):
                count += np.roll(mask,step,axis)
                value += np.roll(rgb*mask[:,:,None],step,axis)
        fill = ~mask & (count>0)
        rgb[fill] = value[fill]/count[fill,None]
        mask |= fill
    rgb[~mask]=0
    print(group, 'patch', rgb.shape, left, bottom, flush=True)
    return rgb, np.array([left,bottom])

def group_mesh(objects, uv, deps, walls, visible):
    verts = []
    indices = []
    for ob in objects:
        ev = ob.evaluated_get(deps)
        mesh = ev.to_mesh()
        mesh.calc_loop_triangles()
        first = len(verts)
        for v in mesh.vertices:
            p = ev.matrix_world @ v.co
            verts.append([*p*1000, *uv(p)])
        # The lateral faces of the harp have zero area in its straight-on
        # projection. Give those faces their own UV seams, sharing vertices
        # within the face and sampling the return light across its height.
        transform = ev.matrix_world.to_3x3()
        wall = walls.get(ob.data.materials[0])
        if wall:
            heights = [v[2] for v in verts[first:]]
            bottom = min(heights)
            span = max(max(heights)-bottom, .01)
            split = {}
        for tri in mesh.loop_triangles:
            normal = transform @ tri.normal
            if visible and not visible(normal):
                continue
            if wall and abs(normal.x) > .97:
                for i in tri.vertices:
                    if i not in split:
                        x,y,z = verts[first+i][:3]
                        split[i] = len(verts)
                        verts.append([x,y,z,*wall(.5+x/1400, (z-bottom)/span)])
                    indices.append(split[i])
            else:
                indices.extend(i+first for i in tri.vertices)
        ev.to_mesh_clear()
    verts = np.array(verts)
    if visible and indices:
        used, indices = np.unique(indices, return_inverse=True)
        verts = verts[used]
    return verts, indices


def export(path, light, meshes, width, sides=None, visibility=None):
    # Pack the isolated projections together. A change in UV only affects
    # one assembly even when two of them touch in the assembled instrument.
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    dims = np.array([scene.render.resolution_x,scene.render.resolution_y])
    cam = scene.camera
    projection = cam.calc_matrix_camera(deps,x=int(dims[0]),y=int(dims[1])) @ cam.matrix_world.inverted()
    slots = {}
    skyline = np.zeros(width,dtype=int)
    for material,chart in (sides or {}).items():
        light[material] = (chart,None)
    for group in sorted(light,key=lambda group:-light[group][0].shape[0]):
        h,w,_ = light[group][0].shape
        assert w <= width, f'{group} is too wide for the lighting atlas'
        v,u = min((skyline[x:x+w].max(),x) for x in range(width-w+1))
        skyline[u:u+w] = v+h
        slots[group]=np.array([u,v])
    height = int(max(skyline))
    paper = np.zeros((height,width,3),dtype='f')
    walls = {}
    for group,(patch,_) in light.items():
        u,v = slots[group]
        h,w,_ = patch.shape
        paper[v:v+h,u:u+w] = patch
        if sides and group in sides:
            walls[group] = lambda x,z,u=u,v=v,w=w,h=h: (
                (u+.5+x*(w-1))/width,1-(v+.5+z*(h-1))/height)
    # Every mesh has its own local index origin. An absent part is an
    # empty record. The player can use the same part order for all notes.
    n = faces = 0
    with open(path.with_suffix('.r3d'),'wb') as out:
        out.write(struct.pack('<4sII', b'ACT1',width,height))
        for group,objects in meshes:
            offset = slots[group]-light[group][1]
            def uv(p):
                co = projection @ p.to_4d()
                pixel = (np.array(co[:2])/co.w+1)*dims*.5
                x,y = (pixel+offset) / [width,height]
                return x,1-y
            visible = visibility.get(group) if visibility else None
            pts, indices = group_mesh(objects, uv, deps, walls, visible)
            assert len(pts)<65536 and len(indices)%3==0
            out.write(struct.pack('<II',len(pts),len(indices)))
            out.write(pts.astype('<f4').tobytes())
            out.write(np.array(indices,dtype='<u2').tobytes())
            n += len(pts)
            faces += len(indices)//3
    assert n <= 65536, 'Live mesh exceeds the 16-bit vertex range'
    tex = bpy.data.images.new('Studio lighting',width,height)
    tex.colorspace_settings.name='Non-Color'
    pixels = np.ones((height,width,4),dtype='f')
    pixels[:,:,:3] = paper
    tex.pixels.foreach_set(pixels.ravel())
    tex.filepath_raw = str(path.with_suffix('.png'))
    tex.file_format = 'PNG'
    tex.save()
    print('Atlas',width,height,'Vertices',n,'Triangles',faces)


def bake():
    scene.render.resolution_x = 2496
    scene.render.resolution_y = 896
    light = {}
    for group in GROUPS:
        bpy.data.objects['Twisted tone bar'].hide_render = group == 'Generator'
        bpy.data.objects['Bass clamp'].hide_render = group != 'Generator'
        light[group] = photograph(group, GROUPS, OUT)
    bpy.data.objects['Bass clamp'].hide_render = False
    bpy.data.collections['Rubber tip'].hide_render = True
    wrapped_tip()
    groups = (*GROUPS, 'Wrapped tip')
    light['Wrapped tip'] = photograph('Wrapped tip', groups, OUT)
    # The winding is finer than a pixel at playing distance. The live mesh
    # carries those reflections on the underlying cylinder.
    coil = bpy.data.objects['Copper windings']
    bpy.data.objects.remove(coil,do_unlink=True)
    for ob in scene.objects:
        if ob.type=='CURVE':
            ob.data.bevel_resolution=1
        for m in ob.modifiers:
            if m.type=='BEVEL':
                m.segments=1
    meshes = [(group,bpy.data.collections[group].objects) for group in groups]
    export(OUT/'action', light, meshes, 2048)


if __name__ == '__main__':
    fork()
    hammer()
    pedestal()
    damper()
    pickup()
    studio()
    if 'bake' in args:
        bake()
    else:
        scene.render.filepath = str(OUT/'profile.png')
        bpy.ops.render.render(write_still=True)
