"""Seamless albedo multipliers (sRGB) and tangent-space detail normals (linear)."""

from functools import cache
from math import sin, sqrt, tau
from random import Random
from struct import pack
from zlib import compress, crc32

# Metallic, perceptual roughness, metres per texture repeat. No tile on optical surfaces.
FINISH = {
    'paint':  (.12, .51, .72),
    'steel':  (.68, .34, .46),
    'rubber': (0, .84, .39),
    'fabric': (0, .91, .26),
    'wood':   (0, .78, 1.6),
    'snow':   (0, .87, 1.18),
    'stone':  (0, .93, 1.5),
    'glass':  (.24, .19, 0),
    'light':  (0, .45, 0),
}
SIZE = 128


def png(rows, *, width=SIZE, height=SIZE, alpha=False):
    def chunk(tag, data):
        return pack('>I', len(data)) + tag + data + pack('>I', crc32(tag + data))

    header = pack('>IIBBBBB', width, height, 8, 6 if alpha else 2, 0, 0, 0)
    raw = b''.join(b'\0' + row for row in rows)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header) + chunk(b'IDAT', compress(raw)) + chunk(b'IEND', b'')


def noise(rng, width, height):
    grid = [[rng.uniform(-1, 1) for _ in range(width)] for _ in range(height)]

    def sample(u, v):
        x, y = u*width, v*height
        i, j = int(x), int(y)
        s, t = x-i, y-j
        a, b = grid[j], grid[(j+1) % height]
        k = (i+1) % width
        return (1-t)*((1-s)*a[i] + s*a[k]) + t*((1-s)*b[i] + s*b[k])

    return sample


@cache
def tiles(mat):
    rng = Random('frost/' + mat)
    cloud, grit, streak = noise(rng, 8, 8), noise(rng, 42, 42), noise(rng, 7, 128)

    def height(x, y):
        u, v = x/SIZE, y/SIZE
        fine = rng.random() - .5
        match mat:
            case 'fabric':
                # Offset twill weave and a larger ripstop grid.
                return 2.5*sin((x + y)*tau/4) + 2*sin(y*tau/4) + 3*fine - 6*(x%32 == 0 or y%32 == 0)
            case 'wood':
                w = v*17 + .32*cloud(u, v) + .11*sin(tau*2*u)
                return 7*sin(tau*w) + 5*streak(u, v) + 3*fine - 10*(w % 1 < .12)
            case 'stone':
                return 13*cloud(u, v) + 10*grit(u, v) + 8*fine
            case 'snow':
                return 4*cloud(u, v) + 3*grit(u, v) + 3*fine + 6*(fine > .47)
            case 'steel':
                return 5*streak(u, v) + 4*fine
            case 'rubber':
                return 5*grit(u, v) + 6*fine
            case 'paint':
                return 1.8*cloud(u, v) + 3*fine - 12*(streak(u, v) > .94)
            case _:
                raise ValueError(mat)

    field = [[height(x, y) for x in range(SIZE)] for y in range(SIZE)]
    diffuse, normal = [], []
    for y, row in enumerate(field):
        albedo, relief = bytearray(), bytearray()
        for x, value in enumerate(row):
            c = min(255, round(244 + value))
            albedo.extend((c, c, c))
            dx = row[x-1] - row[(x+1) % SIZE]
            dy = field[y-1][x] - field[(y+1) % SIZE][x]
            length = sqrt(dx*dx + dy*dy + 52*52)
            relief.extend(round(127.5*(1 + a/length)) for a in (dx, dy, 52))
        diffuse.append(albedo)
        normal.append(relief)
    return png(diffuse), png(normal)
