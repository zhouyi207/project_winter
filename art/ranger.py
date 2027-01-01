"""The Ridgeline courier. Tailoring and joint dimensions below are in cm."""

from itertools import pairwise
from math import cos, sin, tau

from geometry import cross, sub, unit
from motion import animate


INK = '#102338'
NAVY = '#193347'
SLATE = '#30516A'
DENIM = '#466780'
RUBBER = '#131E28'
LEATHER = '#754533'
OCHRE = '#CA7322'
SUN = '#FFBD35'
ORANGE = '#F15B29'
ICE = '#9EE7F2'
WHITE = '#FAF2DC'
WOOL = '#DFC39E'
STEEL = '#9EB7BE'


# Dyed shell: deep seam, turned-away panel, sunlit fold. Shift the hue in
# the folds so snow light doesn't wash the four colourways into pastels.
_SHELL = {
    '#ED5025': ('#8E2930', '#C33B21', '#FF7637'),
    '#169F9D': ('#104967', '#0D797F', '#39CCB9'),
    '#FFAE16': ('#9A4421', '#DC7915', '#FFCC44'),
    '#9258E4': ('#492C8C', '#703EB8', '#B787FF'),
}


def _m(p):
    return tuple(x * .01 for x in p)


def _shade(color, k):
    return '#' + ''.join(f'{min(255, round(int(color[i:i+2], 16)*k)):02x}' for i in (1, 3, 5))


def _blend(*zones):
    """Chains ordered from the lowest part of a garment to its highest."""
    def weights(p):
        y = 100*p[1]
        for lower, mid, span, upper in zones:
            t = (y-mid)/span + .5
            if t <= 0:
                return {lower: 1.}
            if t < 1:
                t = t*t*(3-2*t)
                return {lower: 1-t, upper: t}
        return {upper: 1.}
    return weights


class _Tailor:
    def __init__(self, m, coat):
        self.m = m
        self.detail = not m.lod
        self.coat = coat
        if coat in _SHELL:
            self.seam, self.shadow, self.bright = _SHELL[coat]
        else:
            self.seam, self.shadow, self.bright = (_shade(coat, k) for k in (.54, .79, 1.16))

    def box(self, p, size, c, material='fabric', bevel=0, rot=(0, 0, 0)):
        self.m.box(_m(p), _m(size), c, material, bevel=bevel*.01, rot=rot)

    def rod(self, a, b, r, c, material='fabric', end=None, n=8):
        self.m.rod(_m(a), _m(b), r*.01, c, material, end=None if end is None else end*.01, sides=n)

    def oval(self, p, radii, c, material='fabric', rot=(0, 0, 0), n=10, rings=6):
        self.m.ball(_m(p), _m(radii), c, material, rot=rot, sides=n, rings=rings)

    def loft(self, rows, c, material='fabric', n=16):
        self.m.loft([_m(row) for row in rows], c, material, sides=n)

    def face(self, pts, c, material='fabric'):
        self.m.face(map(_m, pts), c, material)

    def stripe(self, rows, c, material='fabric'):
        for (a, b), (d, e) in pairwise(rows):
            self.face((a, b, e, d), c, material)

    def panels(self, rings, colors, material='fabric', caps=False):
        if caps:
            self.face(reversed(rings[0]), colors[0], material)
        for (a, b), color in zip(pairwise(rings), colors, strict=True):
            for i in range(len(a)):
                self.face((a[i-1], a[i], b[i], b[i-1]), color, material)
        if caps:
            self.face(rings[-1], colors[-1], material)

    def quilt(self, rows, colors, n=16):
        # Biased cuts: height at centre, optional rise at +X and at +Z.
        # Keep the cardinal points at both LODs for snug straps and cuffs.
        sides = n if self.detail else (n+4)//8*4
        circle = [(sin(tau*i/sides), cos(tau*i/sides)) for i in range(sides)]
        rings = []
        for row in rows:
            x, y, z, rx, rz = row[:5]
            dx, dz = row[5:] if len(row) > 5 else (0, 0)
            rings.append([(x+rx*u, y+dx*u+dz*v, z+rz*v) for u, v in circle])
        self.panels(rings, colors, caps=True)

    def webbing(self, sections, half_width, color, material='fabric', cant=0):
        # Sweep the four corners as each strap turns from vertical to horizontal.
        corners = [(-1, 1), (1, 1), (1, -1), (-1, -1)]
        rings = [[(x+u*half_width, y+v*dy, z+(v-u*cant)*dz) for u, v in corners]
                 for x, y, z, dy, dz in sections]
        self.panels(rings, [color]*(len(rings)-1), material)

    def path(self, points, r, color, material='fabric', n=7):
        # Sweep connected circular sections so bends share a single seam.
        closed = sum(v*v for v in sub(points[0], points[-1])) < 1e-8
        if closed:
            points = points[:-1]
        circle = [(r*cos(tau*i/n), r*sin(tau*i/n)) for i in range(n)]
        rings = []
        for i, p in enumerate(points):
            a = points[i-1] if i or closed else p
            b = points[(i+1) % len(points)] if i+1 < len(points) or closed else p
            tangent = unit(sub(b, a))
            if not i:
                u = (1, 0, 0) if abs(tangent[0]) < .9 else (0, 1, 0)
            v = unit(cross(tangent, u))
            u = cross(v, tangent)
            rings.append([tuple(p[k]+x*u[k]+y*v[k] for k in range(3)) for x, y in circle])
        if closed:
            rings.append(rings[0])
        else:
            self.face(reversed(rings[0]), color, material)
            self.face(rings[-1], color, material)
        for a, b in pairwise(rings):
            for i in range(n):
                self.face((a[i-1], a[i], b[i], b[i-1]), color, material)

    def crest(self, center, u, v):
        # A split glacial peak, trail and four-point pole star on a cut shield.
        def patch(xy, c, depth):
            nx, nz = -u[2], u[0]
            self.face([(center[0]+u[0]*x+v[0]*y+nx*depth,
                        center[1]+u[1]*x+v[1]*y,
                        center[2]+u[2]*x+v[2]*y+nz*depth) for x, y in xy], c)
        rim = [(0, -1.12), (.94, -.52), (.94, .83), (0, 1.04), (-.94, .83), (-.94, -.52)]
        patch(rim, SUN, 0)
        patch([(.88*x, .88*y) for x, y in rim], INK, .07)
        patch([(-.74, -.37), (-.24, -.37), (.1, .18), (-.14, .53)], WHITE, .14)
        patch([(-.08, -.37), (.73, -.37), (.3, .04)], ICE, .15)
        patch([(-.17, -.49), (.11, -.76), (.48, -.49)], ORANGE, .15)
        patch([(.24, .43), (.49, .36), (.74, .43), (.49, .5)], SUN, .16)
        patch([(.49, .17), (.56, .43), (.49, .73), (.42, .43)], SUN, .21)

    def head(self):
        m = self.m
        m.bone = 'Head'
        # The hood and its lining share one opening. Comb the shearling
        # down each cheek; break up the longer locks at the crown.
        count = 56 if self.detail else 24
        angles = [i*tau/count for i in range(count)]
        def rim(rx, ry, z, nap=0):
            ring = []
            scoop = min(1, (z+21)/25)
            for a in angles:
                tuft = .88*sin(13*a+1.6*sin(3*a)) + .61*cos(19*a+.3) + .48*sin(6*a)
                t = a-.067*nap*cos(a)
                u, v = cos(t), sin(t)
                ring.append(((rx+nap*tuft)*u, 177+(ry+nap*tuft)*v,
                             z+scoop*(3*v-3*u*u)+nap*(.66*tuft+.6*sin(11*a))))
            return ring
        rings = [rim(*r) for r in [(7, 8, -21), (15.5, 16.5, -17.6), (20, 21, -12),
                                   (23.4, 24.5, -5.4), (24, 25, 2), (23.8, 24.3, 7.6),
                                   (25.3, 25.6, 10.9, .55), (24, 24.7, 14.3, 1),
                                   (20.9, 21.6, 16.4, 1), (17.8, 18.5, 15, 1.05),
                                   (16.7, 17.8, 11.8, .36), (16, 17, 1)]]
        # Keep the three cut panels and the centre adjuster even at map distance.
        panel = _shade(self.coat, .86)
        self.face(reversed(rings[0]), panel)
        for a, b in pairwise(rings[:5]):
            for i in range(count):
                color = panel if sin(angles[i]-tau/(2*count)) < .1 else self.coat
                self.face((a[i-1], a[i], b[i], b[i-1]), color)
        self.panels(rings[4:], [self.bright, '#B4865E', WOOL, '#FFEAC8', '#F7D9A6', '#CCA375', INK])
        for s in (-1, 1):
            # Curved panel seams converge under the hood tensioner.
            if self.detail:
                seam = [rings[0][14-s*i] for i in (16, 13, 10, 7, 5)]
                self.path(seam+[ring[14-s*4] for ring in rings[1:7]], .43, self.shadow, n=5)
            self.box((s*9, 176, -20.3), (8.5, 3.5, 1.65), self.shadow, bevel=.5, rot=(0, -22*s, 0))
        self.box((0, 176, -21.3), (11.5, 3.6, 1.3), self.seam, bevel=.5)
        self.box((0, 176, -22.4), (5.6, 5.4, 2.2), INK, 'rubber', .73)
        self.box((0, 176, -23.6), (2.4, 2.8, .6), SUN, 'paint')
        self.oval((0, 176.6, 4.8), (18.6, 21.4, 14.4), INK, n=16, rings=8)
        # Saffron watch cap with a doubled rib cuff.
        self.loft([(0, 185, 4, 17.8, 15.2), (0, 190, 3, 18, 15.5),
                   (0, 195.5, 4, 12, 11.5), (0, 197.5, 4, 6, 7)], OCHRE)
        self.loft([(0, 184.7, 4, 18, 15.6), (0, 185.6, 4, 18.9, 16.4),
                   (0, 191, 4, 18.4, 16), (0, 192, 4, 17, 14)], SUN)
        if self.detail:
            for i in range(-9, 10):
                a = i*.126
                self.rod((18.7*sin(a), 185.5, 4+16.15*cos(a)),
                         (18.3*sin(a), 191, 4+15.9*cos(a)), .35, '#FFCE5C', n=5)
            self.box((6, 189, 19.4), (3.7, 5.8, .8), LEATHER, bevel=.3, rot=(0, 20, 0))
            self.box((6, 189, 19.95), (2.2, 1, .3), WHITE, rot=(0, 20, -28))
        # Folded neck gaiter rises to a sharp nose bridge.
        self.quilt([(0, 152, 4, 13, 11), (0, 160, 5, 16.5, 13.8), (0, 164, 6, 17.6, 14),
                    (0, 168, 6, 18, 14.4), (0, 175.4, 6, 17, 13.9), (0, 177.2, 6, 14.4, 12)],
                   [INK, NAVY, '#27485E', SLATE, INK], 20)
        for s in (-1, 1):
            def panel(points, color):
                pts = [(x*s, y, z) for x, y, z in points]
                self.face(pts if s > 0 else reversed(pts), color)
            panel([(0, 163, 20.3), (12, 169, 17.6), (10, 175.4, 18.9), (0, 178.7, 23.1)], NAVY)
            panel([(0, 169.2, 22.5), (8.1, 173.6, 20.7), (0, 179.2, 23.6)], DENIM if s > 0 else SLATE)
            if self.detail:
                for j in range(3):
                    x = 2.2+j*1.65
                    self.rod((s*x, 166.5+j*.86, 20.9-j*.49),
                             (s*(x+.33), 169.1+j*.85, 21.64-j*.52), .48, INK, 'rubber', n=5)
            self.box((s*17.85, 180.4, 10), (3.3, 6.7, 7.5), RUBBER, 'rubber', 1.1, (0, 24*s, 0))
            if self.detail:
                self.box((s*19, 180.7, 11.7), (2, 4.2, 3.9), SUN, 'paint', .5, (0, 24*s, 0))
        self.visor()

    def visor(self):
        # Wrapped shield with a pinched bridge; all reflections track the shield curvature.
        half = [(0, 178.3, 186.4, 23.8), (3.3, 177.6, 186.7, 23.6), (6.2, 174.5, 187, 23.1),
                (10.9, 174.2, 187, 21.5), (14.8, 175.2, 186.4, 19),
                (17.1, 177, 185.1, 16), (17.8, 179, 183, 13.2)]
        cols = [(-x, b, t, z) for x, b, t, z in half[:0:-1]] + half
        def pos(i, h, border=0, depth=0):
            x, b, t, z = cols[i]
            return (x*(1+border*.034), b+h*(t-b)+border*(2*h-1), z+depth)
        def band(lo, hi, edge, z, c, mat):
            rows = [(pos(i, hi, edge, z), pos(i, lo, edge, z)) for i in range(len(cols))]
            self.stripe(rows, c, mat)
        # Back, rubber surround, amber gasket, then mirror.
        for edge, z, c, mat in [(1.55, -.9, INK, 'rubber'), (.6, -.44, SUN, 'paint')]:
            band(0, 1, edge, z, c, mat)
        for h in (0, 1):
            rows = [(pos(i, h, 1.55, -.9), pos(i, h, 1.55, -4.6)) for i in range(len(cols))]
            self.stripe([(b, a) for a, b in rows] if h else rows, RUBBER, 'rubber')
        # A continuous horizon of snow and a second, darker ridge. Sharing
        # edges rather than stacking decals keeps it crisp in the far mesh.
        ridge = [.37, .32, .48, .31, .53, .19, .23, .36, .24, .58, .32, .5, .28]
        rows = [[pos(i, h) for i, h in enumerate(heights)] for heights in
                ([0]*len(cols), ridge, [.55+.25*h for h in ridge], [.79]*len(cols), [1]*len(cols))]
        for (low, high), c in zip(pairwise(rows), ['#4CE0E4', '#187697', '#174268', '#071E39']):
            self.stripe(list(zip(high, low)), c, 'glass')
        if self.detail:
            band(.04, .105, 0, .13, '#B7FFF3', 'glass')
            for i, j, h in [(2, 5, .88), (7, 10, .87), (10, 11, .82)]:
                self.stripe([(pos(k, h, depth=.15), pos(k, h-.06, depth=.15)) for k in range(i, j+1)], ICE, 'glass')
        for i, w, h in [(3, .36, .84), (4, .12, .84), (9, .17, .78)]:
            def glint(t, y):
                a, b = pos(i, y, depth=.22), pos(i+1, y, depth=.22)
                return tuple(x+t*(v-x) for x, v in zip(a, b))
            self.face([glint(0, .37), glint(w, .4), glint(.52+w, h), glint(.54, h)], WHITE, 'glass')

    def torso(self):
        m = self.m
        torso = _blend(('Hips', 106, 24, 'Spine'), ('Spine', 128, 25, 'Chest'))

        def skirt(p):
            # The front quarters lift separately with a high step. Crossfade
            # over the placket; the dropped tail rests against the pack.
            x, y, z = p
            if y >= .94:
                return torso(p)
            turn = min(1, max(0, .5+7*x))
            lift = min(.56, (.94-y)*3.9)*min(1, max(.18, .56+3*z))
            return {'Hips': 1-lift, 'LeftThigh': lift*turn, 'RightThigh': lift*(1-turn)}
        m.bone = skirt
        # A dropped back hem, belted waist and a high-visibility storm yoke.
        self.quilt([(0, 79, 0, 25.4, 18, 0, 2.2), (0, 80, 0, 27.1, 19.2, 0, 2.2),
                    (0, 81.4, 0, 27.6, 19.6, 0, 2.2), (0, 83, 0, 27.6, 19.8, 0, 2),
                    (0, 91, 0, 26.9, 19.4, 0, 1), (0, 97, 0, 24.9, 18.2),
                    (0, 101, 0, 23.4, 17), (0, 106, 0, 22, 16.4),
                    (0, 110, 0, 25.4, 19.1, 1, 0), (0, 114, 0, 25.6, 19.5, .6, 0),
                    (0, 117.5, 0, 25.3, 19, -.8, 1), (0, 123, 0, 26.8, 19.9, -1, 0),
                    (0, 131, 0, 27.8, 20), (0, 136.5, 0, 28.7, 19.5, 0, -1.8),
                    (0, 141.5, 0, 29.5, 18.8), (0, 146.5, 0, 25, 16.6), (0, 150, 0, 15, 13)],
                   [INK, NAVY, self.shadow, self.coat, self.coat, self.shadow, self.seam,
                    self.shadow, self.coat, self.shadow, self.coat, self.coat, self.bright,
                    INK, NAVY, SLATE], 24)
        self.loft([(0, 99.6, 0, 24.8, 18.2), (0, 101, 0, 25.2, 18.7),
                   (0, 107, 0, 24.9, 18.5), (0, 108, 0, 24.5, 18)], RUBBER, 'rubber', 20)
        # Storm flap sections follow the bend at the belt.
        for y, z, h, tilt in [(91.5, 19.3, 16, -6), (115, 19.45, 14, 4), (129, 19.9, 14, -2), (140, 18.7, 9, -11)]:
            self.box((0, y, z), (4.9, h, 1.75), self.shadow, bevel=.52, rot=(tilt, 0, 0))
            if self.detail:
                self.box((-1.64, y, z+.86), (.47, h-.4, .38), self.seam, rot=(tilt, 0, 0))
                self.rod((.52, y, z+.8), (.52, y, z+1.27), .73, STEEL, 'steel')
        self.box((0, 103.8, 19.25), (10.3, 7.5, 3), STEEL, 'steel', .83)
        self.box((0, 103.8, 20.95), (7.8, 5, 1.3), INK, 'rubber', .37)
        self.box((.8, 103.8, 21.7), (3.5, 2.8, .55), SUN, 'paint')
        for s, side in _SIDES:
            # The gusset hinges at the belt; the flap, stud and pouch move as one.
            yaw = 26*s
            m.bone = _blend((side+'Pouch', 99, 6, 'Hips'))
            self.box((15.1*s, 99, 14.7), (7.2, 9, 2.6), NAVY, bevel=.6, rot=(0, yaw, 0))
            m.bone = side+'Pouch'
            self.box((15.4*s, 91.5, 16.45), (15, 13.6, 6.1), self.shadow, bevel=2, rot=(0, yaw, 0))
            self.box((16.25*s, 94.8, 18.7), (15.5, 5.4, 2.6), self.seam, bevel=.8, rot=(4, yaw, -5*s))
            self.box((16.25*s, 95.7, 18.85), (15.5, 5.2, 2.8), self.bright, bevel=1, rot=(4, yaw, -5*s))
            self.box((16.95*s, 93.3, 20.2), (3.5, 5.8, 1.2), NAVY, bevel=.3, rot=(0, yaw, 0))
            if self.detail:
                self.rod((16.95*s, 93, 20.25), (17.65*s, 93, 21.2), .77, STEEL, 'steel')
                m.bone = torso
                for x, z in [(8.8, 18.2), (20.7, 10.1)]:
                    self.box((x*s, 104, z), (3.2, 10, 2), SLATE, bevel=.37, rot=(0, x*2*s, 0))
            m.bone = torso
            # Continuous load lifters, rolled over the shoulders and into
            # the frame. Each section follows the local pitch of the coat.
            self.webbing([(19*s, 105, 11, 0, 1.6), (19*s, 114, 14.4, -.4, 1.8),
                          (18*s, 124, 15.8, 0, 1.8), (17.5*s, 135, 15.7, 0, 1.8),
                          (17*s, 143, 13.6, .75, 1.6), (17*s, 147.4, 8.7, 1.6, .8),
                          (17*s, 148, 1, 2, 0), (17*s, 146, -12, 2, -.3),
                          (17*s, 142, -23, 1.7, -.7)], 3.1, INK, cant=.84*s)
            self.box((18.7*s, 117.5, 17), (6.9, 6.2, 2.2), SLATE, 'paint', .7, (12, s*24, 0))
            self.box((19.1*s, 118.2, 18.1), (4.8, 2, .51), SUN, 'paint', rot=(12, s*24, 0))
            if self.detail:
                self.box((18*s, 134, 17.5), (5, 2.4, .55), WHITE, rot=(0, s*24, 0))
        # A bellows pocket opposite the inset map zip keeps the chest
        # clear of the radio and its cable.
        self.box((-9.7, 119.4, 18.65), (11.7, 14.6, 4.7), self.shadow, bevel=1.45, rot=(0, -16, 0))
        self.box((-9.8, 124.1, 20.9), (11.9, 4.8, 1.7), self.bright, bevel=.62, rot=(0, -16, 5))
        self.box((9.15, 120.2, 18.85), (3.4, 16.2, 1.2), self.seam, bevel=.47, rot=(-2, 15, -24))
        if self.detail:
            self.box((9.15, 120.2, 19.57), (1.3, 15.3, .54), INK, rot=(-2, 15, -24))
            self.box((11.58, 125.7, 20), (2.2, 2.6, 1.26), STEEL, 'steel', .4, (-2, 15, -24))
            self.box((11.2, 123.4, 20.9), (1.6, 4.2, .7), SUN, bevel=.23, rot=(-12, 15, -11))
            self.box((-10, 119.2, 21.4), (5.3, 1.55, .6), NAVY, rot=(0, -16, 0))
        self.box((0, 132, 20.15), (23, 3.1, 1.5), INK, bevel=.45)
        for s in (-1, 1):
            self.box((14.7*s, 132, 18.95), (9, 3.1, 1.6), INK, bevel=.4, rot=(0, 21*s, 0))
        self.box((3, 132, 21.2), (6, 4.2, 1.6), STEEL, 'steel', .4)
        self.box((3.6, 132, 22.1), (2, 2.6, .5), RUBBER, 'rubber')
        m.bone = 'Chest'
        self.box((-16.5, 134, 19.6), (8.5, 11, 4.5), RUBBER, 'rubber', 1.3, (0, -19, -9))
        self.box((-16.7, 136.4, 22), (5, 2.2, .6), ICE, 'light', rot=(0, -19, -9))
        if self.detail:
            for y in range(131, 135):
                self.box((-17.3, y, 21.9), (5.9, .46, .65), DENIM, 'paint', rot=(0, -19, -9))
            self.path([(-20, 138, 19), (-23, 140, 16), (-23, 148, 11), (-20, 151, -13)], .68, RUBBER, 'rubber')
        # The scarf is one closed, biased wrap. The upper return tucks
        # inside the mask and the bottom inside the chest, even in a nod.
        m.bone = _blend(('Chest', 149, 13, 'Neck'), ('Neck', 160, 9, 'Head'))
        self.quilt([(0, 139, 1, 16, 14), (0, 144, 1, 19, 18, -2, -2.1),
                    (0, 146, 2, 21, 19.7, -2.8, -2.6), (0, 149, 2, 22.5, 20.8, -3.2, -2.9),
                    (0, 151, 2, 21.8, 19.8, -2.4, -2.6), (0, 154, 2, 21.8, 19.6, .15, -2.1),
                    (0, 156, 2, 22.8, 21.2, 2, -2), (0, 158.6, 2, 23.3, 21.6, 3.5, -1.6),
                    (0, 160.8, 2, 22.3, 20.7, 3.8, -1.1), (0, 161.9, 2, 20.1, 19.7, 3.4, -.8),
                    (0, 163, 3, 16, 15.8, 2.2, -.45), (0, 165.2, 3, 13, 13)],
                   [INK, NAVY, '#3C617C', SLATE, INK, NAVY, SLATE, '#426980', '#36546B', NAVY, INK], 24)
        self.quilt([(6.2, 134.9, 22.1, 4.1, 1.25, -1.4, 0), (6.6, 136.3, 22.1, 4.3, 1.3, -1.45, 0),
                    (7, 137.45, 22, 4.4, 1.3, -1.45, 0), (7.5, 139.1, 21.6, 4.45, 1.45, -1.5, 0),
                    (7.9, 140, 21.5, 4.5, 1.45, -1.5, 0), (10, 145.5, 20, 4.8, 1.9, -1.65, 0),
                    (11.4, 151, 17.5, 4.2, 1.8, -1.25, 0)], [INK, SUN, SLATE, SUN, SLATE, NAVY], 12)


    def arm(self, s, side):
        m = self.m
        upper, lower, hand = (side+j for j in ('UpperArm', 'Forearm', 'Hand'))
        # Share the sleeve cap with the yoke at the inside shoulder. The
        # outer shoulder and the badge still follow the raised arm.
        bend = _blend((hand, 92, 10, lower), (lower, 113, 23, upper))
        def sleeve(p):
            anchor = min(1, max(0, (p[1]-1.34)*8))*min(1, max(0, (.33-s*p[0])*6))
            if anchor:
                return {upper: 1-anchor, 'Chest': anchor}
            return bend(p)
        m.bone = sleeve
        self.quilt([(35*s, 96, 4, 8.5, 8.9), (35*s, 99, 3.9, 9.1, 9.9),
                    (34.7*s, 102, 2.4, 9.9, 10.6, .5*s, 1.1),
                    (34*s, 107, .3, 10.1, 10.8, 1.4*s, -.7),
                    (33.6*s, 110, -.6, 9.4, 9.8, .7*s, -1.3),
                    (33*s, 113, -1.8, 10.1, 10.8, 0, -.5),
                    (32*s, 116, -1, 10.2, 11, -.8*s, 1),
                    (32*s, 119.7, -.3, 9.5, 10.5, -.7*s, .8),
                    (31*s, 123, 0, 10.2, 11.5), (30*s, 129, 0, 10.8, 12),
                    (29.6*s, 133, 0, 11.45, 12.4, -1.3*s, .75),
                    (29.2*s, 135.6, 0, 11.75, 12.65, -1.3*s, .75),
                    (28.7*s, 138.6, 0, 11.65, 12.4, -1.3*s, .75),
                    (27.8*s, 142.6, 0, 10.9, 11.7, -1.5*s, .4),
                    (26*s, 146, 0, 9.2, 9.6, -1.6*s, .3), (24*s, 148, 0, 6, 6.5)],
                   [self.seam, self.shadow, self.coat, self.shadow, self.coat, self.coat, self.shadow,
                    self.coat, self.coat, self.bright, WHITE, INK, NAVY, '#25425A', SLATE])
        # A curved reinforcement sewn over the back of the elbow.
        patch = [(-6.5, -5), (-7.6, 2), (-5.4, 8), (4.3, 8), (7.4, 3),
                 (7, -4.5), (4.5, -7.5), (-3.5, -8)]
        rings = [[(33.3*s+(u-.12*s*v)*k, 113+v*k, z+.072*k*k*u*u+.18*v)
                  for u, v in patch] for k, z in [(1, -10), (1, -12.4), (.8, -13), (.32, -13.2)]]
        self.panels(rings, [RUBBER, NAVY, INK], 'rubber', caps=True)
        # Rib-knit inner cuff is weighted all the way into the palm.
        self.quilt([(35*s, 87.8, 6, 5.6, 6.8), (35*s, 90, 5.8, 6.9, 7.4),
                    (35*s, 91.5, 5.2, 7.3, 7.9), (35*s, 92.3, 5, 8.2, 8.7),
                    (35*s, 96.7, 4, 9.35, 10.1), (35*s, 97.8, 3.8, 9.85, 10.65),
                    (35*s, 99, 3.6, 10, 10.8), (35*s, 100.1, 3.2, 9.7, 10.5)],
                   [LEATHER, RUBBER, NAVY, INK, NAVY, SUN, INK])
        if self.detail:
            self.box((43*s, 95, 5.5), (2.7, 3.5, 7.7), SLATE, 'rubber', .73)
            self.box((44.45*s, 95, 4), (.71, 2.1, 2.4), STEEL, 'steel')
        m.bone = upper
        self.box((39.2*s, 126.6, 1.3), (4.7, 12.1, 13.8), self.shadow, bevel=1.25, rot=(0, 0, 9*s))
        self.crest((42*s, 126.5, 1.3), (0, 0, -5.4*s), (-.77*s, 4.76, 0))
        m.bone = hand
        # One continuous glove shell. The leather turns under the knuckles,
        # with a recessed thumb root that still clears a tool in the palm.
        n = 12 if self.detail else 8
        rings = [[(s*x+rx*sin(i*tau/n), y, z+rz*cos(i*tau/n)) for i in range(n)]
                 for x, y, z, rx, rz in [(34, 78.1, 8, 4.4, 5.9), (35, 80.7, 8.2, 6.7, 7.1),
                                          (35.4, 85.7, 7.4, 6.7, 8.3), (35.3, 90.5, 5.9, 6, 7.4),
                                          (35, 93.2, 5.4, 5.4, 6.3)]]
        self.face(reversed(rings[0]), RUBBER, 'rubber')
        for k, (a, b) in enumerate(pairwise(rings)):
            for i in range(n):
                leather = s*sin((i-.5)*tau/n) > .13 and k < 3
                self.face((a[i-1], a[i], b[i], b[i-1]),
                          (LEATHER, '#A1613A', '#905130')[k] if leather else RUBBER,
                          'fabric' if leather else 'rubber')
        self.oval((31.25*s, 86.1, 12.1), (3.3, 6.5, 3.72), '#AF6836', rot=(-29, 0, -26*s), n=8)
        if self.detail:
            for i in range(4):
                self.oval((34*s, 80.8 + (i-1.4)**2*.47, 2.4+3.5*i), (5.15, 5.7, 2.35),
                          RUBBER if i % 2 else '#23313A', 'rubber', rot=(-12, 0, -35*s), n=8, rings=5)
            self.box((41.8*s, 86, 7), (1.04, 1.8, 7.2), '#DE914C', bevel=.47, rot=(-10, 0, 5*s))
        else:
            self.oval((34*s, 80, 7), (5.5, 5, 7.3), RUBBER, 'rubber')

    def leg(self, s, side):
        m = self.m
        x = 12.4*s
        thigh, shin, foot = (side+j for j in ('Thigh', 'Shin', 'Foot'))
        leg = _blend((foot, 13, 12, shin), (shin, 52.75, 24, thigh), (thigh, 89, 25, 'Hips'))
        m.bone = leg
        self.quilt([(x, 21, 0, 9, 9.5), (x, 37, -.9, 11.2, 11.7),
                    (x, 42, -.9, 11.4, 11.7, s, -.5), (x, 46.5, 0, 10.6, 11, .9*s, .4),
                    (x, 50, .5, 10.9, 11), (x, 53, .8, 11.1, 11.1), (x, 56.5, .4, 11, 11.4),
                    (x, 59.4, 0, 10.7, 11.8, -1.2*s, -.6), (x, 62.8, 0, 11.8, 12.7, -1.5*s, -1.4),
                    (x, 68, -.5, 11.6, 13.2, .9*s, -.5), (x, 75.5, -1, 12.3, 13, .8*s, 0),
                    (x, 79, -1.9, 12.4, 12.8), (x*.9, 87, -1.8, 13.3, 13.5),
                    (x*.86, 96, 0, 10.4, 14)],
                   [NAVY, SLATE, '#28465F', NAVY, NAVY, NAVY, '#28465F', SLATE,
                    '#355670', SLATE, SLATE, '#233E56', NAVY])
        # A rigid shell on the shin. Averaging two opposing rotations
        # collapses the cap into the knee just when it should take the load.
        m.bone = shin
        self.oval((x, 52.6, 6.2), (10.6, 11.7, 6.6), INK, 'rubber', n=12)
        outline = [(-4, -8), (4, -8), (6.7, -5), (7.5, 3), (5, 7.8), (-5, 7.8), (-7.5, 3), (-6.7, -5)]
        rings = [[(x+u*k, 52.7+v*k, z) for u, v in outline] for k, z in
                 [(1, 8.4), (1, 12.4), (.81, 14.55), (.57, 15.4), (.25, 15.8)]]
        self.panels(rings, [NAVY, SLATE, DENIM, DENIM], 'paint', caps=True)
        if self.detail:
            for y, w in [(50.6, 7.2), (53, 8.8), (55.4, 9.4)]:
                self.box((x, y, 15.6), (w, .91, 1.1), NAVY, 'rubber', .34)
        m.bone = leg
        self.box((x+9.5*s, 70, 1), (6, 14, 16.4), NAVY, bevel=2.2)
        self.box((x+12*s, 74.8, 1), (2.7, 5.7, 17), DENIM, bevel=.83)
        if self.detail:
            self.box((x+13.4*s, 72.6, 2.1), (1.35, 4.2, 4.8), SUN, bevel=.4)
        # Gaiters: a cinch above the calf and wrap over the boot tongue.
        self.quilt([(x, 16, 0, 9.7, 11.6), (x, 18.2, 0, 10.6, 12.3),
                    (x, 20.8, 0, 11, 12.6, 1.1*s, -.5), (x, 24, 0, 10.2, 11.2, 1.2*s, -.3),
                    (x, 30.3, -.5, 11.7, 12.4, -.8*s, .5), (x, 33, -.8, 11.3, 11.8),
                    (x, 34.5, -.9, 12, 12.7), (x, 38, -.9, 12.2, 12.5),
                    (x, 39.4, -.9, 11.6, 12)], [INK, NAVY, '#23415B', NAVY, INK, self.shadow, self.coat, INK])
        self.box((x, 28, 11.2), (4, 20, 2.5), INK, bevel=.75, rot=(-5, 0, 0))
        if self.detail:
            self.box((x, 35, 12.7), (3.3, 4.4, 1.1), STEEL, 'steel', .3)
            self.box((x, 35, 13.3), (1.9, 2.4, .5), SUN, 'paint')
        m.bone = foot
        self.loft([(x, 1.35, 5.2, 10.6, 18.2), (x, 4.7, 5.4, 11, 19.6),
                   (x, 7.1, 5, 10.9, 19.2), (x, 8, 4.6, 10.5, 18)], RUBBER, 'rubber')
        self.loft([(x, 6.5, 5, 11.13, 19.7), (x, 8.4, 4.6, 11, 19.2)], OCHRE, 'rubber')
        self.loft([(x, 8, 4.5, 10.4, 18.8), (x, 12, 4, 10.3, 18.6), (x, 14, 3, 9.8, 16),
                   (x, 17, .5, 9.6, 12.6), (x, 22, 0, 9.6, 11.2)], LEATHER)
        self.oval((x, 10, 16.4), (9.3, 4.9, 7.9), INK, 'rubber', n=16, rings=8)
        self.box((x, 15.3, 12.8), (11.6, 13.3, 4), OCHRE if self.detail else LEATHER,
                 bevel=1.6, rot=(-37, 0, 0))
        if self.detail:
            for i in range(2):
                for d in (-1, 1):
                    self.rod((x+5*d, 13.4+i*3, 17.4-i*2.3),
                             (x-5*d, 16.4+i*3, 15.1-i*2.3), .6, WHITE, n=6)
            self.box((x, 11.4, -12.8), (8.5, 8, 3.3), INK, 'rubber', 1)
            self.box((x, 9.4, -14.6), (7.8, 2, 1.6), SUN, 'paint', .43)
            self.path([(x-8.9, 6, 14), (x-7, 9, 21), (x, 10.3, 24.2),
                       (x+7, 9, 21), (x+8.9, 6, 14)], .75, STEEL, 'steel')
        for z, w, tooth in [(-9, 11, -11.7), (2, 18, 2.75), (12, 18, 12.75), (20, 12, 22.7)]:
            self.box((x, 1.4, z), (w, 2.8, 5.4), RUBBER, 'rubber', .47)
            if self.detail:
                for d in (-1, 1):
                    self.rod((x+d*(w/2-.3), 4.2, z), (x+d*(w/2+.64), 0, tooth),
                             1.85, STEEL, 'steel', end=0, n=5)

    def pack(self):
        self.m.bone = 'Pack'
        # A soft crown gathered under the compression straps and a
        # reinforced floor. The harness stays on the moving shoulders.
        self.box((0, 125, -18), (36, 53, 12), INK, bevel=4.5)
        self.box((0, 125, -28.6), (40.5, 53.7, 24), SLATE, bevel=6.2)
        self.box((0, 106, -25), (39, 15, 24), NAVY, bevel=4.2)
        self.box((0, 124, -39), (34, 36.7, 11), NAVY, bevel=4)
        canopy = _shade(self.coat, .87)
        self.quilt([(0, 137.7, -29.6, 21.2, 14.2), (0, 141, -29.6, 22.8, 14.8),
                    (0, 148, -29.6, 23, 15.2), (0, 152, -29.6, 21, 14.6),
                    (0, 155, -29, 17, 12), (0, 155.8, -28.7, 11.7, 8)],
                   [self.seam, self.shadow, canopy, canopy, self.coat], 20)
        self.box((0, 142.3, -42), (37.5, 11.5, 6.8), canopy, bevel=2.6)
        self.box((0, 123.2, -44.1), (18.7, 20.3, 3.1), SLATE, bevel=1.2)
        self.crest((0, 123.3, -45.8), (-8.4, 0, 0), (0, 8.2, 0))
        for s in (-1, 1):
            self.path([(s*18.3, 148, -20.6), (s*18.3, 105, -20.6),
                       (s*18.3, 99, -23.3), (s*18.3, 98, -30)], 1.65, STEEL, 'steel', n=7 if self.detail else 5)
            x = s*12.8
            self.webbing([(x, 103, -43.5, 0, 1), (x, 111, -45, 0, 1), (x, 136, -45.3, 0, 1),
                          (x, 145.6, -45.6, -.34, .94), (x, 148.6, -44, -.7, .7),
                          (x, 152.7, -40.3, -.8, .6), (x, 155.6, -35, -1, .2),
                          (x, 155.8, -29.7, -1, 0), (x, 154.7, -23.6, -.93, -.36),
                          (x, 150.8, -18.4, -.56, -.82), (x, 144, -17, 0, -1)], 2.25, RUBBER, 'rubber')
            self.box((s*12.8, 136.2, -46.8), (6.1, 7, 2.7), STEEL, 'steel', .75)
            self.box((s*12.8, 136.2, -48.2), (4, 3.8, .58), SUN, 'paint')
            self.box((s*20.8, 121.4, -30), (9.1, 22, 16.5), INK, bevel=3.1)
            self.box((s*21, 128, -30), (10.1, 4.4, 17.5), DENIM, bevel=1.4)
        # Rolled sleeping mat with a spiral exposed at each end.
        self.rod((-27, 100, -35), (27, 100, -35), 9.1, '#DA8D34', n=16)
        for s in (-1, 1):
            self.rod((10*s, 100, -35), (15*s, 100, -35), 9.6, INK, n=16)
            self.rod((26.6*s, 100, -35), (27.5*s, 100, -35), 7, OCHRE, n=14)
            if self.detail:
                self.path([(27.58*s, 100+r*cos(i*.68), -35+r*sin(i*.68))
                           for i in range(19) for r in (1+i*.3,)], .49, '#FFDB7A', n=5)
                self.box((12.5*s, 100, -44.6), (3, 3.3, 1.3), STEEL, 'steel', .48)
        # Enamel thermos and a receiver with flexible whip.
        self.rod((21, 130, -29), (21, 145, -29), 5.2, WHITE, 'paint', n=12)
        self.rod((21, 144, -29), (21, 149, -29), 4.7, STEEL, 'steel', n=12)
        self.rod((21, 140, -29), (21, 143, -29), 5.4, ORANGE, 'paint', n=12)
        self.box((-22, 135, -30), (9, 15, 13.7), RUBBER, 'rubber', 2)
        self.rod((-23, 141, -30), (-24, 153, -30), 1.65, DENIM, 'paint', end=1.2)
        self.m.bone = 'Whip'
        self.rod((-24, 152, -30), (-27.4, 178, -30), .74, RUBBER, 'rubber', end=.46)
        self.rod((-27.3, 177, -30), (-27.8, 180, -30), .88, ORANGE, 'paint')
        self.m.bone = 'Pack'
        if self.detail:
            # Bundled rescue cord lashed to the side frame.
            for k in range(3):
                self.path([(25.8+k*.86, 114+(11.2+.23*k)*cos(i*tau/10), -32+(5.1+k)*sin(i*tau/10))
                           for i in range(11)], .93, (OCHRE, SUN, ORANGE)[k])
            self.box((26.6, 116, -32), (6.1, 5, 14), SLATE, bevel=1.6)
            self.path([(-24, 120, -37), (-28, 117, -38), (-27, 108, -40),
                       (-24, 106, -40), (-21, 109, -40), (-21, 118, -38), (-24, 120, -37)],
                      .96, SUN, 'paint')
            self.rod((-27.5, 113, -39), (-27, 109, -40), 1.4, STEEL, 'steel')
            for i in (-1, 1):
                self.box((4.5*i, 142, -45.6), (5.9, 2.6, 1), WHITE, rot=(0, 0, 35))
            self.box((-24, 136, -36.8), (2.4, 3.4, 1.2), ICE, 'light')


_SIDES = ((1, 'Left'), (-1, 'Right'))


def _skeleton(m):
    m.joint('Hips', None, (0, .93, 0))
    m.joint('Spine', 'Hips', (0, 1.06, 0))
    m.joint('Chest', 'Spine', (0, 1.28, 0))
    m.joint('Neck', 'Chest', (0, 1.49, 0))
    m.joint('Head', 'Neck', (0, 1.61, 0))
    for s, side in _SIDES:
        m.joint(side+'UpperArm', 'Chest', (.26*s, 1.39, 0))
        m.joint(side+'Forearm', side+'UpperArm', (.33*s, 1.13, -.01))
        m.joint(side+'Hand', side+'Forearm', (.35*s, .92, .05))
        m.joint(side+'Thigh', 'Hips', (.124*s, .93, 0))
        m.joint(side+'Shin', side+'Thigh', (.124*s, .5275, 0))
        m.joint(side+'Foot', side+'Shin', (.124*s, .125, 0))
    m.joint('Pack', 'Chest', (0, 1.407, -.20))
    m.joint('Whip', 'Pack', (-.24, 1.52, -.30))
    for s, side in _SIDES:
        m.joint(side+'Pouch', 'Hips', (.16*s, .978, .161))


def build(m, coat):
    _skeleton(m)
    tailor = _Tailor(m, coat)
    for s, side in _SIDES:
        tailor.leg(s, side)
        tailor.arm(s, side)
    tailor.torso()
    tailor.pack()
    tailor.head()
    animate(m)
