"""Full-size keyboard in millimetres, shared by both Blender generators."""

NOTES = range(21, 109)


def sharp(note):
    # Only keys physically present in this manual can cut an adjacent natural.
    return note in NOTES and note % 12 in (1, 3, 6, 8, 10)


WHITE_COUNT = sum(not sharp(k) for k in NOTES)


def natural(note, x, width, inset, front, back):
    a, b = x + inset, x + width - inset
    left = x + 7.4 if sharp(note - 1) else a
    right = x + width - 7.4 if sharp(note + 1) else b
    points = [(a, front), (b, front)]
    if right < b:
        points.extend([(b, -209), (right, -209)])
    points.extend([(right, back), (left, back)])
    if left > a:
        points.extend([(left, -209), (a, -209)])
    return points
