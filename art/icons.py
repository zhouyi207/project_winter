"""Orthographic ink illustrations for the inventory, made from the near meshes."""

from math import ceil
from pathlib import Path
from struct import unpack_from
from zlib import decompress

from geometry import cross, sub, transform, unit
from surfaces import png


CELL = 96
SAMPLES = 3
SIZE = CELL*SAMPLES


def _original():
    """Unfilter the original 27 RGBA columns (menu through steak), byte for byte."""
    source = Path(__file__).with_name('symbols.png').read_bytes()
    width, height, bits, mode, _, _, interlace = unpack_from('>IIBBBBB', source, 16)
    if (width, height, bits, mode, interlace) != (27*CELL, CELL, 8, 6, 0):
        raise ValueError('Expected the original 27-column RGBA source atlas')
    data = bytearray()
    pos = 8
    while pos < len(source):
        length, name = unpack_from('>I4s', source, pos)
        if name == b'IDAT':
            data.extend(source[pos+8:pos+8+length])
        pos += 12+length
    raw = decompress(data)
    previous = bytearray(width*4)
    for pos in range(0, len(raw), width*4+1):
        method = raw[pos]
        row = bytearray(raw[pos+1:pos+1+width*4])
        if method:
            for i, delta in enumerate(row):
                a = row[i-4] if i >= 4 else 0
                b = previous[i]
                if method == 1:
                    base = a
                elif method == 2:
                    base = b
                elif method == 3:
                    base = (a+b)//2
                elif method == 4:
                    c = previous[i-4] if i >= 4 else 0
                    p = a+b-c
                    da, db, dc = abs(p-a), abs(p-b), abs(p-c)
                    base = a if da <= db and da <= dc else b if db <= dc else c
                else:
                    raise ValueError('Invalid PNG filter')
                row[i] = (base+delta) & 255
        previous = row
        yield row


def atlas(cells):
    rows = (source + b''.join(cell[y] for cell in cells) for y, source in enumerate(_original()))
    return png(rows, width=(27+len(cells))*CELL, height=CELL, alpha=True)


def _pigment(color, normal, mat):
    # Cool bounce below, warm sun at upper left. Give machined edges a sharp glint.
    x, y, z = normal
    diffuse = max(0, -.48*x+.71*y+.51*z)
    shine = max(0, -.27*x+.4*y+.875*z)**16 if mat in ('glass', 'steel') else 0
    rgb = bytes.fromhex(color[1:])
    return tuple(min(255, round(c*(.61+.65*diffuse)+shine*57+(1-diffuse)*fill))
                 for c, fill in zip(rgb, (2, 8, 17)))


def _paint(points, color, depth, image):
    # Faces in the forge are convex. Interpolate depth across each scan line.
    spans = {}
    for i, b in enumerate(points):
        a = points[i-1]
        if a[1] > b[1]:
            a, b = b, a
        for y in range(ceil(a[1]-.5), ceil(b[1]-.5)):
            t = (y+.5-a[1])/(b[1]-a[1])
            x = a[0]+t*(b[0]-a[0])
            z = a[2]+t*(b[2]-a[2])
            if y not in spans:
                spans[y] = x, z
                continue
            x0, z0 = spans[y]
            if x < x0:
                x, z, x0, z0 = x0, z0, x, z
            for u in range(ceil(x0-.5), ceil(x-.5)):
                v = z0+(z-z0)*(u+.5-x0)/(x-x0)
                index = y*SIZE+u
                if depth[index] < v:
                    depth[index] = v
                    image[index] = color


def _ink(image):
    # A coloured rim facing the light and a heavier dark lower contour. Downsample
    # using coverage, not transparent black, to avoid dull antialiased edges.
    r = SAMPLES
    edges = (-r, r, -r*SIZE, r*SIZE, -2*SIZE-2, -2*SIZE+2, 2*SIZE-2, 2*SIZE+2)
    rows = [bytearray(CELL*4) for _ in range(CELL)]
    for y in range(1, CELL-1):
        for x in range(1, CELL-1):
            red = green = blue = count = 0
            for j in range(r):
                pos = (y*r+j)*SIZE+x*r
                for i in range(pos, pos+r):
                    pixel = image[i]
                    if pixel:
                        if not image[i-r*SIZE-r]:
                            pixel = tuple((c*2+255)//3 for c in pixel)
                    elif any(image[i+offset] for offset in edges):
                        pixel = (25, 36, 54)
                    else:
                        continue
                    red += pixel[0]
                    green += pixel[1]
                    blue += pixel[2]
                    count += 1
            if count:
                rows[y][4*x:4*x+4] = bytes((red//count, green//count, blue//count,
                                             round(255*count/(r*r))))
    return rows


def draw(model, angles, scale=(1, 1, 1)):
    # Thicken slender tools for legibility at HUD size; never affect the actual GLB.
    pitch, yaw, roll = angles
    turn = transform((0, 0, 0), (0, yaw, 0))
    tilt = transform((0, 0, 0), (pitch, 0, roll))
    faces = []
    for part in (model, *model.parts.values()):
        for mat, surface in part.surfaces.items():
            for points, color, _ in surface:
                p = [tilt(turn((x*scale[0], y*scale[1], z*scale[2]))) for x, y, z in points]
                normal = unit(cross(sub(p[1], p[0]), sub(p[2], p[0])))
                if normal[2] > 0:
                    faces.append((p, _pigment(color, normal, mat)))
    xs, ys, _ = zip(*(v for p, _ in faces for v in p))
    cx, cy = (min(xs)+max(xs))/2, (min(ys)+max(ys))/2
    k = (CELL-7)*SAMPLES/max(max(xs)-min(xs), max(ys)-min(ys))
    depth = [float('-inf')]*(SIZE*SIZE)
    image = [None]*(SIZE*SIZE)
    for points, color in faces:
        projected = [(SIZE/2+(x-cx)*k, SIZE/2-(y-cy)*k, z) for x, y, z in points]
        _paint(projected, color, depth, image)
    return _ink(image)
