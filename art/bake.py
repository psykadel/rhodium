"""Produce isolated contact-lighting poses in a temporary copy of the scene."""
import bpy
from pathlib import Path
sc=bpy.context.scene
keys=sorted([o for o in sc.objects if 'midi' in o],key=lambda k:k['midi'])
white=0
for o in keys:
    o.animation_data_clear()
    sharp=o['midi']%12 in (1,3,6,8,10)
    pose=3 if sharp else white%2+1
    white+=int(not sharp)
    for n in [1,2,3]:
        o.rotation_euler.x=o['angle'] if n==pose else 0
        o.keyframe_insert('rotation_euler',frame=n)
assert white in (43,52)
if white==52:
    for o in sc.objects:
        if o.name.startswith('Pedal ') and 'angle' in o:
            o.animation_data_clear()
            o.rotation_euler.x=0
sc.frame_set(1)
sc.frame_end=3
path=Path(__file__).resolve().parents[1]/'target/studio'/('c5-bake.blend' if white==52 else 'bake.blend')
path.parent.mkdir(exist_ok=True,parents=True)
bpy.ops.wm.save_as_mainfile(filepath=str(path),compress=True)
