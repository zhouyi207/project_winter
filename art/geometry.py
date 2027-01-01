"""Right-handed metres, Y up, +Z front. Angles in degrees; colors are sRGB hex."""

from itertools import product
from math import cos, hypot, pi, radians, sin, tau


def sub(a, b):
    return a[0] - b[0], a[1] - b[1], a[2] - b[2]


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return y*k - z*j, z*i - x*k, x*j - y*i


def unit(v):
    norm = hypot(*v)
    if norm < 1e-12:
        raise ValueError(f'Degenerate geometry: {v}')
    return tuple(x/norm for x in v)


def transform(pos, rot):
    a, b, c = map(radians, rot)
    ca, cb, cc = cos(a), cos(b), cos(c)
    sa, sb, sc = sin(a), sin(b), sin(c)

    def apply(v):
        x, y, z = v
        y, z = y*ca - z*sa, y*sa + z*ca
        x, z = x*cb + z*sb, z*cb - x*sb
        return pos[0] + x*cc - y*sc, pos[1] + x*sc + y*cc, pos[2] + z

    return apply


class Model:
    def __init__(self, lod):
        self.lod = lod
        self.surfaces = {}
        self.parts = {}
        self.joints = {}
        self.bone = None
        self.clips = {}

    def part(self, name):
        """Rigid submesh with its own transform in the assembled scene."""
        if name not in self.parts:
            self.parts[name] = Model(self.lod)
        return self.parts[name]

    def joint(self, name, parent, pos):
        """Rest positions are absolute; the skeleton must be in parent-first order."""
        if name in self.joints or (parent is None) != (not self.joints) or (parent and parent not in self.joints):
            raise ValueError(f'Bad joint {name} under {parent}')
        self.joints[name] = parent, pos

    def clip(self, name, seconds, frames, pose):
        """pose(phase in [0,1]) -> (local XYZ degrees or XYZW quaternions, local offsets), by bone."""
        self.clips[name] = seconds, frames, pose

    def face(self, points, color, mat='paint'):
        """Counter-clockwise convex polygon, flat shaded. Bone can be a name or weight function."""
        self.surfaces.setdefault(mat, []).append((tuple(points), color, self.bone))

    def box(self, pos, size, color, mat='paint', *, bevel=0, rot=(0, 0, 0)):
        move = transform(pos, rot)
        half = tuple(w * .5 for w in size)
        if min(half) <= 0:
            raise ValueError(f'Invalid box size: {size}')
        b = 0 if self.lod else min(bevel, min(half)*.9)

        def patch(direction, points):
            normal = cross(sub(points[1], points[0]), sub(points[2], points[0]))
            if sum(a*d for a, d in zip(normal, direction)) < 0:
                points.reverse()
            self.face(map(move, points), color, mat)

        # Six faces inset around the perimeter, twelve edge strips, eight corner cuts.
        cycle = ((-1, -1), (1, -1), (1, 1), (-1, 1))
        for i in range(3):
            j, k = (i+1) % 3, (i+2) % 3
            for s in (-1, 1):
                points = []
                for u, v in cycle:
                    p = [0]*3
                    p[i], p[j], p[k] = s*half[i], u*(half[j]-b), v*(half[k]-b)
                    points.append(p)
                patch(points[0], points)
            if b:
                for u, v in cycle:
                    points = []
                    for s, side in cycle:
                        p = [0]*3
                        p[i] = s*(half[i]-b)
                        p[j] = u*(half[j] - (b if side > 0 else 0))
                        p[k] = v*(half[k] - (b if side < 0 else 0))
                        points.append(p)
                    patch(points[0], points)
        if b:
            for corner in product((-1, 1), repeat=3):
                patch(corner, [[s*(half[k] - (0 if k == i else b))
                                for k, s in enumerate(corner)] for i in range(3)])

    def _shell(self, loops, color, mat, caps=True):
        if caps and len(loops[0]) > 1:
            self.face(reversed(loops[0]), color, mat)
        for bottom, top in zip(loops, loops[1:]):
            for i in range(max(len(bottom), len(top))):
                if len(bottom) == 1:
                    face = bottom[0], top[i], top[i-1]
                elif len(top) == 1:
                    face = bottom[i-1], bottom[i], top[0]
                else:
                    face = bottom[i-1], bottom[i], top[i], top[i-1]
                self.face(face, color, mat)
        if caps and len(loops[-1]) > 1:
            self.face(loops[-1], color, mat)

    def _circle(self, sides, phase=0):
        n = max(5, sides//2) if self.lod and sides > 5 else sides
        return [(cos(a), sin(a)) for a in (radians(phase) + i*tau/n for i in range(n))]

    def rod(self, a, b, radius, color, mat='paint', *, end=None, sides=10, caps=True):
        axis = unit(sub(b, a))
        u = unit(cross(axis, (0, 1, 0) if abs(axis[1]) < .9 else (0, 0, 1)))
        v = cross(axis, u)
        circle = self._circle(sides)
        loops = [[tuple(p[k] + r*(x*u[k] + y*v[k]) for k in range(3)) for x, y in circle]
                 if r else [p] for p, r in ((a, radius), (b, radius if end is None else end))]
        self._shell(loops, color, mat, caps)

    def loft(self, rings, color, mat='paint', *, sides=12, phase=0, caps=True):
        """Bottom to top profiles of (x, y, z, x_radius, z_radius)."""
        circle = self._circle(sides, phase)
        loops = [[(x + rx*u, y, z - rz*v) for u, v in circle] if rx and rz else [(x, y, z)]
                 for x, y, z, rx, rz in rings]
        self._shell(loops, color, mat, caps)

    def ball(self, pos, radii, color, mat='paint', *, rot=(0, 0, 0), sides=12, rings=8):
        move = transform(pos, rot)
        circle = self._circle(sides)
        rx, ry, rz = radii
        loops = [[move((0, -ry, 0))]]
        steps = max(3, rings//2) if self.lod else rings
        for i in range(1, steps):
            t = pi*(i/steps - .5)
            loops.append([move((rx*cos(t)*u, ry*sin(t), -rz*cos(t)*v)) for u, v in circle])
        loops.append([move((0, ry, 0))])
        self._shell(loops, color, mat)
