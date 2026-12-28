"""The open harp, seen from the keyboard. See xray.py for shared materials.

Run from the repository root:
    blender -b --factory-startup --python-exit-code 1 -P art/xray_harp.py -- bake
    cp target/xray/studio/harp/harp.{png,r3d} assets/

The camera looks along the key lanes. This keeps their light maps separate
even with all 88 forks, damper leaves and hammers in the scene at once.
The 'draft' and 'reuse' options work as described in xray.py.
"""
from math import cos, sin, exp, pi, tau
from pathlib import Path
import sys
import bpy
import numpy as np
from mathutils import Vector, Matrix

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import xray as xr
from xray import (
    scene, args, draft, material, box, rod, profile, loft, cable, area, mm,
    steel, bright, carbon, spool, block, red, felt, rubber, brass, slot,
    maple, tip, wire, lead,
)

OUT = xr.OUT / 'harp'
OUT.mkdir(parents=True, exist_ok=True)
PITCH = 13.95
COUNT = 88
GROUPS = ('Frame', 'Generator', 'Tone bar', 'Tine', 'Hammer', 'Damper', 'Pickup')
assert GROUPS[1:] == xr.GROUPS[:6]  # Shared part order in stage/xray/mesh.rs

# Reflect the studio's long strips in the gently crowned tops of the bars.
zinc = material('Yellow zinc', (.398, .291, .166), .335, .926, 2880, .011, (1,.045,1))
aluminium = material('Anodised brace', (.226,.222,.202), .373, .88, 3200, .009, (1,.03,1))
paint = material('Undercoat', (.018,.016,.014), .43, .32, 2500, .022)
charcoal = material('Black felt', (.013,.008,.008), .91, 0, 2000, .095)
solder = material('Solder', (.50,.46,.415), .36, .91, 2150, .011)
sleeve = material('Coil', (.389,.086,.023), .325, .85)
walnut = material('Harp wood', (.218,.098,.045), .468, .01, 710, .098, (.016,1,1))


def woodgrain():
    nt = walnut.node_tree
    ramp = nt.nodes.new('ShaderNodeValToRGB')
    lo, hi = ramp.color_ramp.elements
    lo.position, hi.position = .26, .72
    lo.color = (.076,.028,.012,1.)
    hi.color = (.38,.192,.085,1.)
    nt.links.new(nt.nodes['Noise Texture'].outputs[0], ramp.inputs[0])
    nt.links.new(ramp.outputs[0], nt.nodes['Principled BSDF'].inputs['Base Color'])


def windings():
    # Only a few dozen pixels per bobbin. Model its lacquer ridges with
    # an axial height map so the studio strips also pick out each turn.
    nt = sleeve.node_tree
    wave = nt.nodes.new('ShaderNodeTexWave')
    wave.bands_direction = 'Z'
    wave.inputs['Scale'].default_value = 293.
    coords = nt.nodes.new('ShaderNodeTexCoord')
    nt.links.new(coords.outputs['Object'], wave.inputs[0])
    bump = nt.nodes.new('ShaderNodeBump')
    bump.inputs['Strength'].default_value = .66
    bump.inputs['Distance'].default_value = .00012
    nt.links.new(wave.outputs[0],bump.inputs['Height'])
    nt.links.new(bump.outputs[0],nt.nodes['Principled BSDF'].inputs['Normal'])


# Small parts whose relief is wholly on the receiving surface need only
# appear in the lighting pass, not in the runtime mesh.
def relief(ob):
    ob['relief'] = True
    return ob


def screw(x, y, z, r, angle, metal=steel):
    yield rod('Washer',(x,y,z),(x,y,z+1.05),r+.9,carbon,.22,12)
    yield rod('Crown',(x,y,z+1.),(x,y,z+3.5),r,metal,.67,10)
    for a in (angle,angle+pi*.5):
        ob = box('Recess',(0,0,0),(1.23,1.65*r,.24),slot,.08)
        ob.location = mm((x,y,z+3.45))
        ob.rotation_euler.z = a
        yield relief(ob)


def frame():
    xr.cluster('Frame')
    box('Floor',(0,67,13.6),(1335,355,6.4),paint,1.8)
    for name, y, z, depth, h, mat, bevel in [
            ('Key return rail',-86.,22.,22.,14.,paint,1.),
            ('Felt',-102.,23.,10.,9.,red,1.6),
            ('Front lip',-108.,21.,4.5,8.,carbon,.86),
            ('Harp rail',-58.,34.,54.,36.,walnut,2.),
            ('Bed felt',-56.,52.,38.,3.,charcoal,.82),
            ('Back rail',196.,29.,70.,25.,walnut,1.8),
            ('Pickup strip',186.,41.,49.,3.,paint,.92),
            ('Back lip',238.,28.,14.,24.,paint,1.6),
            ('Rim',243.,40.,4.,3.5,aluminium,1.2)]:
        box(name,(0,y,z),(1304.,depth,h),mat,bevel)
    for side in (-1,1):
        x = side*650.
        box('End block',(x,67,33.8),(34.,356.,37.),paint,1.84)
        box('Harp end',(x,67,53.5),(30.,351.,5.),aluminium,1.34)
        for k in (-1.,1.):
            box('Fold',(x+k*13.8,67,56.7),(2.4,343.,3.6),carbon,.65)
        for j,y in enumerate((-79.,-46.,198.,224.)):
            list(screw(x,y,56.,5.5,j+side*.136))
        for y in (-45.,211.):
            list(screw(side*623.,y,53. if y<0 else 42.,5.3,y*.071,brass))
    # Two folded cross braces arch over the forks, between key centres.
    for side in (-1,1):
        x = side*21*PITCH
        path = [(-95,29),(-84,29),(-82,42),(-76,88),(-69,98),(-62,101),
                (177,92),(186,90),(190,86),(201,46),(205,44),(222,44)]
        section = [(-4.,0.),(-4.,-7.),(-2.8,-7.),(-2.8,-1.45),
                   (2.8,-1.45),(2.8,-7.),(4.,-7.),(4.,0.)]
        loft('Harp brace',[[(x+u,y,z+v) for u,v in section] for y,z in path],aluminium,.45)
        for y,z in [(-91.,29.),(217.,44.)]:
            list(screw(x,y,z,3.2,side*.61))
    for j,mat in enumerate((lead,red,wire)):
        y = 222. + j*3.4
        cable('Harp loom',[(x,y+1.5*sin(.01*x+j),43.5+.68*sin(.035*x-j)) for x in range(-624,625,12)],1.32,mat)
    for i in range(2,COUNT,12):
        x = (i-43.5)*PITCH
        box('Bus clamp',(x,222.,46.),(5.,21.,3.),carbon,.78)
        list(screw(x,214.,47.6,2.3,x*.5,brass))


def generator(i, end):
    # Compression springs and grommets isolate the tone generator from
    # the wood rail. A pair of staggered screws fixes the escapement.
    yield box('Cast block',(0,-36.5,68.3),(11.8,25.,24.),block,1.5)
    yield rod('Tine collar',(0,-25,62),(0,-18,62),4.2,steel,.72,10,2.8)
    for j,y in enumerate((-67.,-53.)):
        yield rod('Stand-off',(0,y,52.7),(0,y,81.6),4.,carbon,.41,8)
        for z in range(54,81,5):
            yield relief(rod('Coil',(0,y,z),(0,y,z+2.9),5.21,steel,.9,12))
        yield rod('Grommet',(0,y,85.5),(0,y,88.1),6.1,rubber,.84,12)
        yield from screw(0,y,88.,4.5,i*1.271+j*.83)
    yield from screw(0,-35.5,86.,4.2,i*.071,bright)
    if i<7:
        yield box('Bass plate',(0,-47.,83.4),(11.8,55.,5.2),carbon,.76)


def bar(i, end):
    if i < 7:
        return
    stations = [(-75.,0.),(-20.,0.)] + [
        (-20.+6.*k, pi/4*(1.-cos(pi*k/6.))) for k in range(1,7)
    ] + [((end-2.)*.52,pi/2),(end-14.,pi/2)]
    sections = []
    w,h = 5.8,2.54
    for y,a in stations:
        sections.append([(x*cos(a)-z*sin(a), y, 83.45+x*sin(a)+z*cos(a))
                        for x,z in [(-w,-h),(w,-h),(w,h),(-w,h)]])
    yield loft('Tone bar',sections,zinc,.65)


def tine(i, end):
    stations = [-19., 0., end*.3, end*.58, end*.8, end]
    sections = [[(1.44*cos(k*tau/6),y,62.+1.44*sin(k*tau/6)) for k in range(6)] for y in stations]
    yield loft('Tine',sections,bright,.19)
    yield rod('Spring',(0,end-19.,62),(0,end-6.,62),2.95,steel,.41,8)
    for j in range(8):
        y = end-18.8+j*1.6
        yield relief(rod('Winding',(0,y,62),(0,y+.68,62),3.02,bright,.3,12))


def hammer(i, end):
    yield box('Hammer moulding',(0,-61,24.8),(10.,51.,13.),spool,1.24)
    yield box('Shank',(0,-16.,26.6),(10.8,56.,7.4),maple,.85)
    yield box('Tip seat',(0,5.6,30.),(11.6,14.6,2.3),carbon,.45)
    # At keyboard scale only the jacket is visible on the treble hammers.
    jacket = rubber if i >= 85 - 21 else tip
    yield profile('Hammer tip',[(-.2,31.),(11.5,31.),(10.,41.3),(1.8,41.3)],10.6,jacket,.75)


def damper(i, end):
    y = end-36.
    yield box('Pad',(0,y,55.),(10.3,14.4,11.3),felt,1.52)
    yield box('Damper cushion',(0,y,48.4),(11.,16.,2.5),red,.4)
    yield box('Felt seat',(0,y,46.7),(11.3,17.,1.65),steel,.33)
    leaf = [(5,46.65),(9,45.6),(23,38.4),(37,31.1),(50,25.6),(63,25.6)]
    yield loft('Leaf',[[(x,y+dy,z+dz) for x,dz in
        [(-4.6,-.9),(4.6,-.9),(4.6,.9),(-4.6,.9)]] for dy,z in leaf],steel,.37)


def pickup(i, end):
    y = end
    yield box('Pickup bracket',(0,(y+260.)*.5,44.),(10.8,168.-y,3.),aluminium,.7)
    yield box('Support ear',(0,y+54.,52.),(10.8,9.,17.),carbon,.93)
    yield from screw(0.,207.,45.5,4.1,i*1.771)
    for offset,length,r,mat in [(4.,12.,3.7,steel),(12.,4.,6.28,spool),
                                (16.,38.,5.64,sleeve),(54.,4.,6.28,spool),
                                (58.,4.,3.65,carbon)]:
        yield rod('Bobbin',(0,y+offset,62.),(0,y+offset+length,62.),r,mat,.61,10)
    for side in (-1,1):
        u = side*4.5
        yield rod('Eyelet',(u,y+60.,53.),(u,y+60.,58.),1.85,solder,.46,8)
        yield cable('Coil lead',[(u,y+60.,58.),(u,y+64.,56.),(u,y+67.,47.5),
                                (u,208.,46.),(u,221.,44.)],.78,wire if side==1 else red)


def bank(group, author):
    xr.cluster(group)
    for i in range(COUNT):
        end = 79.+64.*exp(-i/36.)
        for ob in author(i,end):
            ob.location.x += (i-43.5)*PITCH*.001
            ob['note'] = i


def studio():
    xr.cluster('Lights')
    # A dark box with a broad warm softbox over the keys, cool rim and two
    # narrow strips. Avoid a single level of reflected light across the span.
    area('Softbox',(-420,-610,1310),(0,90,48),1370,760,27.,(1.,.91,.79))
    area('Rim',(-531,631,647),(-135,29,62),720,115,3.8,(.76,.85,1.))
    area('Edge',(706,615,431),(172,114,44),232,496,4.5,(.90,.94,1.))
    area('Overhead',(530,-65,1242),(370,21,65),440,580,13.,(1.,.93,.83))
    area('Kick',(-893,-129,328),(-420,11,70),49,490,2.6,(.95,.84,.73))
    area('Backlight',(-102,928,592),(42,66,70),314,210,3.3,(1.,.87,.62))
    scene.view_settings.exposure = -1.18
    data = bpy.data.cameras.new('Harp')
    camera = xr.obj('Harp',data)
    scene.camera = camera
    basis = Matrix.Rotation(pi/2-.5737,3,'X')
    camera.rotation_euler = basis.to_euler()
    camera.location = mm((0,64,44)) + basis @ Vector((0,0,3))
    data.type = 'ORTHO'
    data.ortho_scale = 1.395
    scene.render.resolution_x = 1800 if draft else 3600
    scene.render.resolution_y = 360 if draft else 720


def return_lights():
    # Studio reflection profiles for the sides revealed by camera travel.
    # Each strip goes from the occluded bottom edge up to the key light.
    def strip(dark, body, edge):
        def rgb(hex_color):
            return np.frombuffer(hex_color.to_bytes(3,'big'),dtype='u1')/255.
        stops = [rgb(c) for c in (dark, body, edge)]
        ramp = np.stack([np.interp(np.linspace(0,1,32),[0,.74,1],ch) for ch in zip(*stops)],axis=1)
        x = np.linspace(-1,1,64)
        light = .87+.1*np.cos(7*x-.6)+.06*np.cos(14*x+.5)
        return ramp[:,None,:]*light[None,:,None]
    return {
        zinc:strip(0x30261e,0x776146,0xb49765),
        aluminium:strip(0x181719,0x565657,0x959696),
        paint:strip(0x101013,0x212021,0x353436),
        walnut:strip(0x20150f,0x583721,0x7a4b2f),
        block:strip(0x191717,0x4e4843,0x837c73),
        carbon:strip(0x111014,0x2c2b2b,0x5e5c59),
        spool:strip(0x0f0f10,0x252324,0x363536),
        felt:strip(0x473528,0x968471,0xb9a58d),
    }


def visible_from_keyboard(n):
    # A fixed part can only be seen from above the front edge. Keep any
    # triangle facing a ray (x, -1, z) in this conservative cone, wider
    # than the two cameras even at the extreme ends of the keyboard.
    return abs(n.x) - n.y + max(.24*n.z, 1.36*n.z) >= 0.


def bake():
    scene.render.resolution_x = 2400 if draft else 3200
    scene.render.resolution_y = scene.render.resolution_x//5
    scene.cycles.samples = 8 if draft else 128
    scene.cycles.adaptive_threshold = .08 if draft else .027
    light = {g:xr.photograph(g, GROUPS, OUT) for g in GROUPS}
    # Rendered bevels and reliefs need only a few plane changes at the
    # scale of the keyboard. Keep the actual silhouettes and cable routes.
    keyed = {(group, i):[] for group in GROUPS for i in range(COUNT)}
    for group in GROUPS:
        for ob in bpy.data.collections[group].objects:
            if ob.get('relief'):
                continue
            ob.modifiers.clear()
            if ob.type=='CURVE':
                ob.data.bevel_resolution=0
                for spline in ob.data.splines:
                    spline.resolution_u=2
            keyed[group,ob.get('note',0)].append(ob)
    # Draw the broad floor last. The rails and pickups hide most of it,
    # so the depth test can skip those samples on the first software frame.
    frame_parts = sorted(keyed['Frame',0], key=lambda ob: ob.name == 'Floor')
    meshes = [('Frame', frame_parts)]
    for i in range(COUNT):
        meshes.extend((g,keyed[g,i]) for g in GROUPS[1:])
    visibility = {group:visible_from_keyboard for group in GROUPS}
    for group in ('Tone bar', 'Tine', 'Hammer', 'Damper'):
        visibility[group] = lambda n: 1.7*abs(n.x) - n.y + max(.08*n.z, 2.6*n.z) >= 0.
    xr.export(OUT/'harp', light, meshes, 2368 if draft else 3072, return_lights(), visibility)


if __name__ == '__main__':
    woodgrain()
    windings()
    frame()
    for group,author in zip(GROUPS[1:],(generator,bar,tine,hammer,damper,pickup)):
        bank(group,author)
        print(group,len(scene.objects),flush=True)
    studio()
    if 'bake' in args:
        bake()
    else:
        scene.render.filepath = str(OUT/'check.png')
        bpy.ops.render.render(write_still=True)
