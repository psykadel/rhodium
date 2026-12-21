"""Headless validation of the saved Blender file, including evaluated modifiers."""
import bpy
from mathutils import Vector
from bpy_extras.object_utils import world_to_camera_view
from pathlib import Path
import json, mathutils
sc=bpy.context.scene
objs=sc.objects
keys=sorted([o for o in objs if 'midi' in o],key=lambda o:o['midi'])
assert [o['midi'] for o in keys]==list(range(21,109))
assert len({o.data for o in keys})==88
# C8 must be full width from the lip back to the fallboard.
assert len(keys[-1].data.vertices)==8 and len(keys[0].data.vertices)==12
assert not [o for o in objs if o.type=='FONT']
assert all(o.name in objs for o in [objs['Keyboard'],objs['Stage']])
feet=[o for o in objs if o.name.startswith('Foot ')]+[objs['Pedal sole']]
assert len(feet)==5
def points(o):
 ob=o.evaluated_get(bpy.context.evaluated_depsgraph_get())
 return [ob.matrix_world@v.co for v in ob.data.vertices]
def bottom(o):
 return min(v.z for v in points(o))
sc.frame_set(1)
assert all(abs(bottom(o))<.00001 for o in feet)
dip=[]
for k in keys:
 lever=Vector((0,-.248 if k['dip']<9.2 else -.302,.013))
 a=k.matrix_world@lever
 b=k.matrix_world@(mathutils.Matrix.Rotation(k['angle'],3,'X')@lever)
 d=(a.z-b.z)*1000
 assert abs(d-k['dip'])<.04
 dip.append(d)
for o in keys+feet+[objs['Damper pedal']]:
 for p in points(o):
  uv=world_to_camera_view(sc,objs['Stage'],p)
  assert uv.z>0 and .005<uv.x<.995 and .005<uv.y<.995
for o in keys:
 for p in points(o):
  uv=world_to_camera_view(sc,objs['Keyboard'],p)
  assert uv.z>0 and .005<uv.x<.995 and .005<uv.y<.995
motion=[]
for n in range(1,31):
 sc.frame_set(n)
 rod=points(objs['Pedal linkage'])
 ends=min(v.z for v in rod),max(v.z for v in rod)
 assert .046<ends[0]<.069 and .606<ends[1]<.624
 clearance=bottom(objs['Damper pedal'])
 assert clearance>0
 active=[k['midi'] for k in keys if k.rotation_euler.x>.00001]
 assert active==([] if n in (1,30) else [40,52,56,59,63,66]),(n,active)
 for k in keys:
  assert -.00001<=k.rotation_euler.x<k['angle']+.00001
 motion.append([clearance,*ends,keys[52-21].rotation_euler.x])
assert all(abs(a-b)<1e-6 for a,b in zip(motion[0],motion[-1]))
assert all(motion[i][0]>=motion[i+1][0] for i in range(5))
assert all(motion[i][0]<=motion[i+1][0] for i in range(23,29))
report=dict(keys=len(keys),ground_contacts=len(feet),frames=len(motion),
            key_dip_mm=[round(v,3) for v in [min(dip),max(dip)]],
            pedal_floor_clearance_mm=round(min(m[0] for m in motion)*1000,3),
            rod_lift_mm=round((motion[5][1]-motion[0][1])*1000,3))
print(report)
(Path(__file__).parent/'checks.json').write_text(json.dumps(report,indent=2)+'\n')
