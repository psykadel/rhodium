"""Generate separate Cycles projections of the C5 lid supports and background.

Run in Blender on the original C5, then render frames 1–3 of layers.blend
through Concert and Manual. Run again on the original with -- pack.
"""
from pathlib import Path
import struct
import subprocess
import sys
import bpy

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target/lid'
WIDTH, HEIGHT = 3200, 2000
NAMES = ('Long prop', 'Short prop')


def prepare(scene, rods):
    # The sticks continue to cast shadows and appear in glossy reflections.
    # Only primary visibility changes. Keep keys and pedals at rest.
    for obj in scene.objects:
        if obj.type != 'MESH' or not obj.visible_camera or obj.hide_render:
            continue
        obj.animation_data_clear()
        layer = rods.index(obj) + 2 if obj in rods else 1
        for frame in range(1, 4):
            obj.visible_camera = frame == layer
            obj.keyframe_insert(data_path='visible_camera', frame=frame)

    scene.frame_end = 3
    scene.render.threads_mode = 'FIXED'
    scene.render.threads = 2
    scene.render.film_transparent = True
    for frame in range(1, 4):
        scene.frame_set(frame)
        visible = [o for o in scene.objects if o.type == 'MESH'
                   and o.visible_camera and not o.hide_render]
        if frame == 1:
            assert len(visible) > 100 and not set(visible).intersection(rods)
        else:
            assert visible == [rods[frame-2]]
    scene.frame_set(1)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / 'layers.blend'), compress=True)


def read_pass(camera, frame):
    path = OUT / 'passes' / f'camera-{camera:02}_frame-{frame:06}.png'
    data = subprocess.check_output(['ffmpeg', '-v', 'error', '-i', str(path),
                                    '-pix_fmt', 'rgba', '-f', 'rawvideo', '-'])
    assert len(data) == WIDTH * HEIGHT * 4
    return data


def projection(camera, rods):
    base = read_pass(camera, 1)
    result = bytearray()
    for frame, rod in enumerate(rods, 2):
        pixels = read_pass(camera, frame)
        # Store only the spans touched by this prop, with a two-pixel
        # guard for filtering. Include both the prop and what it hides.
        spans = {}
        for y in range(HEIGHT):
            a = pixels[(y * WIDTH * 4 + 3):((y + 1) * WIDTH * 4):4]
            body = a.strip(b'\0')
            if body:
                left = len(a) - len(a.lstrip(b'\0'))
                spans[y] = (left, left + len(body))
        x0 = min(a for a, _ in spans.values()) - 2
        x1 = max(b for _, b in spans.values()) + 2
        y0, y1 = max(min(spans) - 2, 0), max(spans) + 3
        assert 0 < x0 < x1 < WIDTH and y1 <= HEIGHT
        result.extend(struct.pack('<3f4I', *rod.matrix_world.translation, x0, y0, x1-x0, y1-y0))
        for y in range(y0, y1):
            row = max(min(spans), min(max(spans), y))
            left, right = spans[row]
            result.extend(struct.pack('<II', left - 2, right - left + 4))
            for x in range(left - 2, right + 2):
                k = (y * WIDTH + x) * 4
                result.extend(bytes((v * base[k+3] + 127) // 255 for v in base[k:k+3]))
                # Straight-alpha isolated colour, extended at the silhouette.
                k = (row * WIDTH + max(left, min(right-1, x))) * 4
                result.extend(pixels[k:k+3])
    return result


scene = bpy.context.scene
scene.frame_set(1)
props = [scene.objects[name] for name in NAMES]
if '--' in sys.argv and 'pack' in sys.argv[sys.argv.index('--')+1:]:
    wide, close = [projection(i, props) for i in (1, 2)]
    (ROOT / 'assets/c5-lid.rgb').write_bytes(struct.pack('<4sII', b'LID1', 12, 12+len(wide)) + wide + close)
else:
    prepare(scene, props)
