"""Evaluate the saved C5, its contact points, key throw and rig timeline."""
import bpy
from mathutils import Matrix
from bpy_extras.object_utils import world_to_camera_view
from pathlib import Path
import json

sc=bpy.context.scene
sc.frame_set(1)
keys=sorted([o for o in sc.objects if 'midi' in o],key=lambda o:o['midi'])
pedals=sorted([o for o in sc.objects if 'angle' in o and 'midi' not in o],key=lambda o:o.location.x)
wheels=[o for o in sc.objects if o.name.startswith('Brass wheel')]
assert [o['midi'] for o in keys]==list(range(21,109))
assert len({o.data for o in keys})==88
# C8 must be full width from the lip back to the fallboard.
assert len(keys[-1].data.vertices)==8 and len(keys[0].data.vertices)==12
assert len(pedals)==3 and len(wheels)==6
assert not [o for o in sc.objects if o.type=='FONT']
for name in ['Concert','Manual','Belly','Lyre']:
    assert sc.objects[name].type=='CAMERA'

def vertices(o):
    obj=o.evaluated_get(bpy.context.evaluated_depsgraph_get())
    return [obj.matrix_world@v.co for v in obj.data.vertices]

def dip(o):
    p=min(o.data.vertices,key=lambda v:v.co.y).co
    return ((o.matrix_world@p).z-(o.matrix_world@(Matrix.Rotation(o['angle'],3,'X')@p)).z)*1000

def bottom(o):
    return min(v.z for v in vertices(o))*1000

inlay=sorted((o for o in sc.objects if o.name.startswith('Fallboard inlay')),key=lambda o:min(v.x for v in vertices(o)))
assert ''.join(o['copy'] for o in inlay)=='YAMAHA'
bounds=[]
for o in inlay:
    vv=vertices(o)
    bounds.append((min(v.x for v in vv),max(v.x for v in vv)))
    assert abs(1000*(max(v.z for v in vv)-min(v.z for v in vv))-20.8)<0.08
    assert all(p.area>1e-12 for p in o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.polygons),o.name
assert all(l[1]<r[0] for l,r in zip(bounds,bounds[1:]))
word_width=(bounds[-1][1]-bounds[0][0])*1000
assert 137.5<word_width<138.1
heights=[bottom(o) for o in wheels]
assert max(map(abs,heights))<0.1,heights
travel=[dip(o) for o in keys]
assert min(travel)>8.8 and max(travel)<10, (min(travel),max(travel))
for camera,items in [('Concert',keys+pedals+wheels),('Manual',keys)]:
    cam=sc.objects[camera]
    for o in items:
        for v in vertices(o):
            p=world_to_camera_view(sc,cam,v)
            assert p.z>0 and 0<p.x<1 and 0<p.y<1,(o.name,p)
clearance=1000.
for f in range(1,61):
    sc.frame_set(f)
    clearance=min(clearance,min(map(bottom,pedals)))
    for o in keys+pedals:
        assert -1e-6<=o.rotation_euler.x<=o['angle']+1e-6
        if f in (1,46,60):
            assert abs(o.rotation_euler.x)<1e-6
        if f in (7,39):
            on=o.get('midi') in [38,45,50,57,60,64,65] or o==pedals[-1]
            assert abs(o.rotation_euler.x-o['angle']*on)<1e-6
assert clearance>0
report=dict(inlay_width_mm=round(word_width,3),keys=len(keys),key_dip_mm=[round(min(travel),3),round(max(travel),3)],
            pedals=len(pedals),pedal_clearance_mm=round(clearance,3),
            wheel_floor_error_mm=round(max(map(abs,heights)),4),wheels=len(wheels),frames=f)
print(report)
Path(__file__).with_name('c5-checks.json').write_text(json.dumps(report,indent=2)+'\n')
