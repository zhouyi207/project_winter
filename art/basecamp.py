"""Static polar outpost, communications relay and expedition trunk."""

from math import atan, cos, degrees, hypot, radians, sin, tau
from random import Random

from geometry import transform


PETROL = '#193347'
INK = '#112536'
RUBBER = '#192331'
STEEL = '#627F90'
SILVER = '#B4CCD2'
FROST = '#EBF4F3'
ORANGE = '#F15B29'
RUST = '#B3391E'
GOLD = '#FFBD35'
ICE = '#B9D9EB'
SNOW = '#E8F4FA'
OAK = '#804631'
BEAM = '#562E25'
PINE = ('#AF6240', '#B56945', '#C57549', '#AA5738', '#BD6841')


def _extrude(m, outline, z0, z1, color, mat='paint'):
    """Extrude a convex counterclockwise XY profile."""
    back = [(x, y, z0) for x, y in outline]
    front = [(x, y, z1) for x, y in outline]
    m.face(reversed(back), color, mat)
    m.face(front, color, mat)
    for i in range(len(outline)):
        m.face((back[i-1], back[i], front[i], front[i-1]), color, mat)


def _trail(m, points, radius, color, mat='rubber', sides=7):
    for a, b in zip(points, points[1:]):
        m.rod(a, b, radius, color, mat, sides=sides)
    for p in points[1:-1]:
        m.ball(p, (radius,)*3, color, mat, sides=sides, rings=4)


def _mark(m, at, width, color=FROST):
    """The split summit insignia, drawn in the local XY plane."""
    for points in (((-.5, -.29), (-.31, -.29), (.06, .26), (-.035, .4)),
                   ((-.19, -.29), (.005, -.29), (.20, .007), (.101, .152)),
                   ((.106, -.29), (.50, -.29), (.3, .003)),
                   ((-.327, .123), (-.24, .21), (-.327, .297), (-.414, .21))):
        m.face([at((width*x, width*y, 0)) for x, y in points], color)


def _stripes(m, at, count, pitch, height, color=GOLD):
    for i in range(count):
        x = (i - count/2)*pitch
        m.face([at((x + u*pitch, v*height, 0))
                for u, v in ((0, -.5), (.52, -.5), (1, .5), (.48, .5))], color)


def _window(m, center, yaw, w, h, columns):
    at = transform(center, (0, yaw, 0))

    def trim(x, y, z, a, b, d, color, mat='paint', bevel=0):
        m.box(at((x, y, z)), (a, b, d), color, mat, rot=(0, yaw, 0), bevel=bevel)

    trim(0, 0, .028, w+.31, h+.31, .13, BEAM, 'wood')
    trim(0, 0, .082, w+.22, h+.21, .119, '#285362', bevel=.019)
    trim(0, 0, .129, w+.064, h+.064, .067, PETROL)
    trim(0, 0, .158, w, h, .03, '#FFB252', 'light')
    if not m.lod:
        trim(0, h*.337, .171, w-.004, h*.322, .009, '#FFDE8A', 'light')
        for s in (-1, 1):
            trim(s*(w/2+.07), 0, .145, .065, h+.18, .053, FROST)
            trim(0, s*(h/2+.07), .148, w+.12, .067, .055, FROST)
            for sy in (-1, 1):
                m.rod(at((s*(w/2+.07), sy*(h/2+.07), .174)),
                      at((s*(w/2+.07), sy*(h/2+.07), .19)), .015, STEEL, 'steel', sides=6)
    for i in range(1, columns):
        trim(w*(i/columns-.5), 0, .18, .053, h+.05, .055, PETROL)
    trim(0, h*.17, .184, w+.045, .051, .057, PETROL)
    trim(0, -h/2-.124, .144, w+.41, .105, .32, OAK, 'wood', .018)
    trim(0, h/2+.138, .117, w+.42, .082, .267, PETROL)
    trim(-.05, h/2+.195, .123, w+.273, .081, .241, SNOW, 'snow', .035)
    if not m.lod:
        trim(w*.2, -h/2-.064, .241, w*.57, .054, .11, SNOW, 'snow', .025)


def _walls(m):
    m.box((0, .225, -.37), (6.06, .45, 3.57), '#485668', 'stone', bevel=.063)
    m.box((0, .459, -.37), (6.31, .19, 3.8), BEAM, 'wood', bevel=.025)
    north, south = m.part('NorthWall'), m.part('SouthWall')
    west, east = m.part('WestWall'), m.part('EastWall')
    # Separate solid log courses leave a clear 1.26 m opening, not a painted door.
    for wall, sign in ((north, -1), (south, 1)):
        z = -.37 + sign*1.81
        for i in range(12):
            y = .647+i*.204
            color = PINE[(i*2+i//4) % len(PINE)]
            end = 3.134+.089*(i % 2)
            spans = ((-end, .118), (1.378, end)) if sign > 0 and i < 10 else ((-end, end),)
            for left, right in spans:
                wall.box(((left+right)*.5, y, z-sign*.045), (right-left, .205, .18), color, 'wood',
                         bevel=.009)
        for s in (-1, 1):
            wall.box((2.917*s, 1.79, z+sign*.062), (.155, 2.577, .153), BEAM, 'wood', bevel=.013)
            wall.box((2.917*s, .677, z+sign*.08), (.197, .235, .168), PETROL)
            wall.box((2.917*s, .721, z+sign*.17), (.166, .028, .014), ORANGE)
        wall.box((0, 2.983, z), (6.38, .125, .26), BEAM, 'wood')
    for wall, s in ((west, -1), (east, 1)):
        for i in range(12):
            y = .647+i*.204
            wall.box((3.025*s, y, -.37), (.205, .205, 3.795+.161*(1-i%2)),
                     PINE[(i*2+i//4)%len(PINE)], 'wood', bevel=.009)
        for t in (-1, 1):
            wall.box((3.14*s, 1.754, -.37+t*1.675), (.124, 2.51, .165), BEAM, 'wood')
        wall.box((3.026*s, 2.983, -.37), (.266, .125, 3.94), BEAM, 'wood')
        wall.box((2.91*s, .679, -.37), (.11, .199, 3.6), BEAM, 'wood')
    m = m.part('Roof')
    apex = -.72
    _extrude(m, [(-3.082, 2.9), (3.082, 2.9), (apex, 4.938), (-3.082, 3.012)],
             -2.209, 1.469, BEAM, 'wood')
    for s in (-1, 1):
        z = -.37+s*1.865
        # Board-and-batten gables framed by a king-post truss.
        n = 12 if m.lod else 28
        for i in range(n):
            x1, x2 = -3.074+i*6.148/n, -3.074+(i+.976)*6.148/n
            def top(x):
                pitch = 2.029/(3.082-apex) if x > apex else 1.923/(3.082+apex)
                return 4.932-abs(x-apex)*pitch
            m.face([(x, y, z) for x, y in ((x1, 2.896), (x2, 2.896),
                                           (x2, top(x2)), (x1, top(x1)))][::s], PINE[i%3], 'wood')
        m.box((0, 2.948, z+.055*s), (6.51, .184, .21), PETROL, 'wood', bevel=.018)
        m.box((apex, 3.91, z+.027*s), (.179, 1.806, .17), BEAM, 'wood')
        for side, span in ((-1, 1.26), (1, 2.067)):
            rise = .932
            m.box((apex+side*span*.5, 3.474, z+.038*s), (hypot(span, rise), .125, .155+side*.008),
                  BEAM, 'wood', rot=(0, 0, -side*degrees(atan(rise/span))))
        for r, length, c in ((.545, .197, PETROL), (.46, .224, '#CE7845'), (.403, .237, INK)):
            m.rod((apex, 3.786, z+s*(.5-r)), (apex, 3.786, z+s*length), r, c, sides=12)
        if not m.lod:
            for i in range(-2, 3):
                m.box((apex, 3.786+.132*i, z+s*.25), (.771-.056*i*i, .065, .077),
                      STEEL, rot=(-s*22, 0, 0))
    _window(south, (-1.479, 1.703, 1.48), 0, 1.981, 1.186, 3)
    _window(east, (3.123, 1.971, -.78), 90, 1.882, 1.01, 3)
    _window(west, (-3.123, 1.757, -.963), -90, 1.412, 1.224, 2)
    _window(north, (.61, 1.731, -2.22), 180, 1.775, 1.184, 3)
    # Frosted inner panes with deep timber reveals and a brass latch.
    for wall, pos, yaw, w in ((north, (.61, 1.986, -2.025), 0, 1.77),
                              (south, (-1.479, 1.816, 1.292), 180, 1.97),
                              (west, (-2.914, 1.911, .518), 90, 1.05)):
        at = transform(pos, (0, yaw, 0))
        def trim(x, y, z, size, tint):
            wall.box(at((x, y, z)), size, tint, rot=(0, yaw, 0))
        trim(0, 0, .015, (w+.19, 1.23, .078), BEAM)
        trim(0, 0, .058, (w, 1.057, .027), '#9DD3E6')
        trim(0, .297, .076, (w, .445, .02), '#D5EFF3')
        for x in (-w/6, w/6):
            trim(x, 0, .089, (.044, 1.08, .043), PETROL)
        trim(0, .077, .092, (w, .045, .045), PETROL)
        trim(0, -.585, .067, (w+.25, .095, .213), OAK)
        trim(0, -.526, .128, (.117, .06, .041), GOLD)


def _roof(m):
    ridge, peak = -.72, 4.981
    front, back = 1.893, -2.633
    rng = Random(617)
    for s in (-1, 1):
        span = 3.521-ridge*s
        slope = 2.238/span
        edge = ridge+s*span
        # Each deck has a vertical rake so the two bevels meet at the ridge.
        _extrude(m, [(ridge, peak-.123), (edge, peak-2.361), (edge, peak-2.238),
                     (ridge, peak)][::s], back, front, PETROL)
        for t, z in ((1, front), (-1, back)):
            angle = -s*degrees(atan(slope))
            length = hypot(span, 2.238)
            m.box(((edge+ridge)/2, peak-1.198, z+t*(.012+s*.004)), (length+.103, .237, .121),
                  '#284F62', rot=(0, 0, angle))
            m.box(((edge+ridge)/2, peak-1.245, z+t*(.074+s*.004)), (length+.077, .049, .018),
                  ORANGE, rot=(0, 0, angle))
        m.box((edge, 2.654, -.37), (.151, .263, 4.585), PETROL)
        if not m.lod:
            for k in range(7):
                z = -2.37+k*.668
                m.box((edge-s*.271, 2.687, z), (.658, .131, .113), BEAM, 'wood',
                      rot=(0, 0, -s*degrees(atan(slope))))
        # A wind-carved blanket: irregular facets over the slope, with a rolled
        # lip and a blue undercut. Windward and leeward eaves carry different loads.
        n = 5 if m.lod else 11
        bands = (0, .53, .966, 1.028) if m.lod else (0, .172, .405, .626, .829, .97, 1.033)
        rows = []
        for i in range(n+1):
            row = []
            for j, f in enumerate(bands):
                eave = j == len(bands)-1
                dx = span*f + (rng.uniform(-.042, .074) if eave else 0)
                dz = rng.uniform(-.06, .06) if j else 0
                z = back-.115 + (front-back+.23)*i/n + dz
                if j and i not in (0, n):
                    dx += rng.uniform(-.046, .046)
                height = (.226 if s > 0 else .163) + rng.uniform(-.056, .046)
                if not j:
                    height = .238
                elif eave:
                    height = rng.uniform(.058, .162)
                elif j == len(bands)-2:
                    height += .113*sin(26*i/n)+.049
                row.append((ridge+s*dx, peak-dx*slope+height, z))
            rows.append(row)
        for i, (a, b) in enumerate(zip(rows, rows[1:])):
            for j in range(1, len(a)):
                tint = (SNOW, '#F1F7FA', '#DFEFF8', '#E4F1F7')[(i+3*j)%4]
                m.face((a[j-1], b[j-1], b[j])[::s], tint, 'snow')
                m.face((a[j-1], b[j], a[j])[::s], SNOW, 'snow')

        def lip(points):
            base = [(x, peak-abs(x-ridge)*slope-.04, z) for x, y, z in points]
            for i in range(1, len(points)):
                m.face((points[i-1], base[i-1], base[i]), ICE, 'snow')
                m.face((points[i-1], base[i], points[i]), '#D0E8F4', 'snow')

        lip(rows[-1][::s])
        lip(rows[0][::-s])
        lip([row[-1] for row in rows][::-s])
        # Underside of the overhanging snow follows the same planar rake.
        for i in range(n):
            a, b = rows[i], rows[i+1]
            for j in range(1, len(a)):
                if i in (0, n-1) or j == len(a)-1:
                    m.face([(x, peak-abs(x-ridge)*slope-.04, z)
                            for x, y, z in (a[j-1], a[j], b[j], b[j-1])][::s], ICE, 'snow')
        if not m.lod:
            for i in range(22):
                z = rng.uniform(back+.04, front)
                length = rng.uniform(.108, .405)
                m.rod((edge, 2.712, z), (edge-.015, 2.491-length, z+.012),
                      .029+.069*length, ICE, 'glass', end=0, sides=5)
            for f in (.329, .366, .395, .822, .876, .9, .921, .962):
                x, y = ridge+s*span*f, peak-2.238*f
                m.rod((x, y, front+.042), (x, y-rng.uniform(.33, .586), front+.033),
                      .049, '#C9ECF5', 'glass', end=0, sides=6)
    # Raised photovoltaic array and etched cell busbars on the larger roof.
    slope = 2.238/(3.521-ridge)
    tilt = -degrees(atan(slope))
    center = (1.526, peak-(1.526-ridge)*slope+.435, -.47)
    at = transform(center, (0, 0, tilt))
    for x in (-.875, .875):
        for z in (-1.186, 1.186):
            m.box(at((x, -.235, z)), (.129, .47, .133), PETROL, rot=(0, 0, tilt))
    for y, a, b, d, color in ((0, 2.274, 3.054, .132, PETROL),
                               (.064, 2.22, 3.004, .047, SILVER), (.088, 2.13, 2.915, .031, '#24405C')):
        m.box(at((0, y, 0)), (a, d, b), color, rot=(0, 0, tilt), bevel=.014)
    for i in range(4):
        for j in range(6):
            p = ((i-1.5)*.521, .106, (j-2.5)*.476)
            m.box(at(p), (.501, .013, .459), ('#315882', '#3E6B8D')[(i+j//2)%2], 'glass', rot=(0, 0, tilt))
    if not m.lod:
        for i in range(-3, 4):
            m.box(at((i*.261, .115, 0)), (.009, .007, 2.84), '#8BB9D6', 'steel', rot=(0, 0, tilt))


def _entry(root):
    # The door travels into the thickness of the south wall.
    x, z = .748, 1.395
    m = root.part('StormDoor')
    m.box((x, 1.57, z), (1.257, 2.033, .078), ORANGE, bevel=.016)
    for s in (-1, 1):
        for dx, dy, dz, w, h, color in ((0, 1.92, .043, .85, .92, INK),
                                        (0, 1.92, .055, .71, .77, '#FFCD70'),
                                        (0, 1.92, .067, .047, .77, PETROL),
                                        (0, 1.92, .068, .71, .044, PETROL),
                                        (0, .727, .043, 1.215, .248, STEEL),
                                        (-.455, 1.288, .043, .133, .32, PETROL)):
            m.box((x+dx, dy, z+s*dz), (w, h, .011), color, 'light' if color == '#FFCD70' else 'paint')
        m.box((x-.445, 1.33, z+s*.059), (.247, .05, .029), SILVER, 'steel')
    _mark(m, transform((x, 1.087, z+.044), (0, 0, 0)), .45)
    m = root.part('SouthWall')
    for s in (-1, 1):
        m.box((x+s*.656, 1.562, 1.432), (.097, 2.08, .321), PETROL, bevel=.012)
    m.box((x, 2.621, 1.43), (1.435, .144, .326), PETROL, bevel=.02)
    m.box((x, 2.621, 1.601), (.81, .041, .025), '#95E0C4', 'light')
    m.box((1.985, 1.886, 1.544), (.563, .782, .117), PETROL, bevel=.024)
    m.box((1.985, 1.899, 1.606), (.493, .7, .023), ORANGE)
    _mark(m, transform((1.985, 1.979, 1.622), (0, 0, 0)), .427)
    _stripes(m, transform((1.985, 1.667, 1.622), (0, 0, 0)), 6, .069, .07, PETROL)
    m.box((-.042, 2.316, 1.605), (.218, .412, .188), PETROL, bevel=.034)
    m.box((-.042, 2.325, 1.699), (.177, .289, .18), '#FFCF65', 'light', bevel=.047)
    for y in (2.153, 2.495):
        m.box((-.042, y, 1.694), (.264, .06, .26), PETROL)
    # Keep the walkable exterior separate from both the indoor floor and
    # the posts that can hide the player on the way up the stairs.
    m = root.part('Exterior')
    m.box((1.103, .386, 2.064), (2.98, .206, 1.183), BEAM, 'wood')
    for i in range(6):
        m.box((1.103, .5, 1.65+i*.188), (3.027, .101, .178), PINE[i%4], 'wood')
    m = root.part('Porch')
    for cx in (-.199, 2.402):
        m.box((cx, .157, 2.433), (.321, .314, .327), '#687C88', 'stone', bevel=.036)
        m.box((cx, 1.527, 2.432), (.171, 2.478, .179), BEAM, 'wood', bevel=.014)
        for y in (.645, 2.455):
            m.box((cx, y, 2.432), (.195, .184, .209), STEEL, 'steel')
            if not m.lod:
                m.rod((cx, y, 2.52), (cx, y, 2.559), .037, PETROL, sides=6)
        m.box((cx, 1.364, 2.041), (.12, .111, 1.01), OAK, 'wood')
        m.box((cx, 1.433, 2.097), (.138, .063, .831), SNOW, 'snow', bevel=.026)
        for z in (1.745, 2.107):
            m.box((cx, .938, z), (.078, .814, .08), PETROL)
        direction = 1 if cx < 0 else -1
        m.box((cx+.184*direction, 2.412, 2.432), (.651, .117, .123), OAK, 'wood', rot=(0, 0, 47*direction))
    m = root.part('Roof')
    m.box((1.109, 2.716, 2.43), (2.901, .184, .211), PETROL)
    for y, d, w, color, mat in ((2.815, .173, 3.25, RUST, 'paint'), (2.901, .088, 3.292, ORANGE, 'paint'),
                                 (2.995, .155, 3.314, SNOW, 'snow')):
        m.box((1.103, y, 2.14), (w, d, 1.511), color, mat, rot=(10, 0, 0), bevel=.036)
    m = root.part('Exterior')
    for i in range(2):
        z = 3.127-i*.33
        top = .182*(1+i)
        m.box((x, top/2, z), (1.462, top, .329), BEAM, 'wood')
        m.box((x, top-.031, z+.039), (1.522, .081, .323), PINE[2], 'wood', bevel=.011)
        m.box((x, top-.021, z+.2), (1.509, .045, .021), GOLD)
    for s in (-1, 1):
        post = x+s*.833
        m.box((post, .543, 3.157), (.112, .966, .12), PETROL, bevel=.018)
        m.box((post, .114, 3.157), (.17, .228, .181), STEEL)
        m.box((post, 1.173, 2.869), (.107, .11, 1.076), ORANGE, rot=(29, 0, 0), bevel=.019)
        if s > 0:
            m.box((post, .948, 2.487), (.121, .937, .126), PETROL)
            m.box((1.983, 1.371, 2.465), (.868, .103, .136), OAK, 'wood')
            m.box((1.983, 1.441, 2.465), (.817, .063, .131), SNOW, 'snow', bevel=.023)
            for offset in (-.147, .147):
                m.box((1.983+offset, .929, 2.468), (.071, .781, .078), PETROL)
        else:
            m.box((post, .922, 2.497), (.133, 1.007, .135), PETROL)


def _utilities(root):
    # Twin-wall flue with a crimped rain cap and a tapered flashing.
    m = root.part('Roof')
    x, z = -2.077, -.974
    m.loft([(x, 3.471, z, .395, .395), (x, 4.417, z, .269, .269),
            (x, 4.497, z, .182, .182)], PETROL, sides=8)
    m.rod((x, 4.42, z), (x, 5.463, z), .171, STEEL, 'steel', sides=12)
    for y in (4.589, 5.218, 5.469):
        m.rod((x, y-.049, z), (x, y+.051, z), .203, PETROL, sides=12)
    m.rod((x, 5.473, z), (x, 5.657, z), .144, INK, sides=8)
    m.rod((x, 5.619, z), (x, 5.782, z), .316, PETROL, end=.077, sides=12)
    if not m.lod:
        for i in range(6):
            a = tau*i/6
            m.box((x+.182*cos(a), 5.572, z+.182*sin(a)), (.035, .188, .034), STEEL)
    # Ridge-mounted VHF aerial on three stays.
    x, z = -.278, .717
    m.rod((x, 4.46, z), (x, 6.247, z), .039, STEEL, 'steel', end=.02, sides=8)
    m.rod((x, 4.55, z), (x, 5.207, z), .107, PETROL, end=.066, sides=8)
    for i in range(3):
        y = 5.582+i*.255
        d = .623-.133*i
        m.rod((x-d, y, z), (x+d, y, z), .026, SILVER, 'steel', sides=6)
        m.box((x, y, z), (.116, .105, .125), ORANGE)
    if not m.lod:
        for foot in ((-1.73, 4.16, 1.512), (.929, 4.071, 1.545), (-.251, 4.714, -.573)):
            m.rod((x, 5.46, z), foot, .012, PETROL, 'steel', sides=5)
    # Cut logs in a crib under the window on the east wall.
    m = root.part('Exterior')
    m.box((3.413, .083, -.819), (.627, .166, 2.409), BEAM, 'wood')
    for s in (-1, 1):
        m.box((3.516, .553, -.819+s*1.123), (.129, .965, .11), PETROL)
    rng = Random(89)
    for j in range(4):
        for i in range(8-j):
            z = -.819+(i-(7-j)*.5)*.267
            y = .289+j*.218
            end = rng.uniform(3.621, 3.818)
            m.rod((3.12, y, z), (end, y, z), .131, (OAK, BEAM)[(i+j)%2], 'wood', sides=8)
            if not m.lod:
                m.rod((end-.006, y, z), (end+.009, y, z), .108, '#E3AE6C', 'wood', sides=8)
                if (i+j)%3:
                    m.rod((end, y+.017, z), (end+.014, y+.017, z), .039, '#BB7546', 'wood', sides=6)
    m.box((3.399, 1.073, -.819), (.677, .088, 2.435), OAK, 'wood', rot=(0, 0, -4))
    m.box((3.406, 1.143, -.798), (.701, .136, 2.38), SNOW, 'snow', rot=(0, 0, -4), bevel=.059)
    # Rear maintenance ladder and heat exchanger.
    for x in (-2.258, -1.689):
        m.rod((x, 0, -2.503), (x, 3.711, -2.503), .045, STEEL, 'steel', sides=8)
        for y in (.646, 2.816):
            m.box((x, y, -2.349), (.106, .099, .341), PETROL)
    for i in range(11):
        y = .251+i*.322
        m.rod((-2.258, y, -2.503), (-1.689, y, -2.503), .034, ORANGE if i%3==0 else SILVER, sides=6)
    for s in (1, -1):
        at = transform((3.128*s, 1.377, .827), (0, s*90, 0))
        for depth, a, b, d, color in ((.108, .694, 1.142, .263, PETROL),
                                      (.247, .607, .996, .054, STEEL), (.279, .491, .591, .031, INK)):
            m.box(at((0, 0, depth)), (d, b, a), color, bevel=.015)
        if not m.lod:
            for i in range(6):
                m.box(at((0, -.232+.092*i, .307)), (.074, .046, .507), SILVER, rot=(0, 0, -s*18))
            for i in (-1, 1):
                _trail(m, [at((.153*i, -.49, .126)), at((.153*i, -.836, .126)),
                           at((.153*i, -.949, .084)), at((.153*i, -.949, -.14))], .031, RUBBER)
        m.box(at((0, .589, .119)), (.258, .098, .684), SNOW, 'snow', bevel=.041)
        m.box(at((0, .406, .275)), (.027, .073, .42), GOLD)


def _interior(m):
    # Waxed planks, a woven runner and a matching non-slip sill.
    for i in range(17):
        m.box((0, .562, -1.96+i*.198), (5.867, .022, .195), PINE[(i*3)%5], 'wood')
    for w, d, y, color in ((2.73, 1.38, .578, '#80312C'), (2.61, 1.27, .584, '#E9A453'),
                            (2.53, 1.19, .59, '#9D3931')):
        m.box((.1, y, -.048), (w, .009, d), color)
    for i in range(-3, 4):
        for w, y, color in ((.183, .597, '#EFC375'), (.113, .601, '#205668')):
            m.box((.1+i*.337, y, -.048), (w, .005, w), color, rot=(0, 45, 0))
    for s in (-1, 1):
        m.box((.1, .597, -.048+s*.429), (2.47, .006, .047), FROST)
    m.box((.748, .566, 1.429), (1.225, .034, .43), STEEL, 'steel')
    # Low sills outline the blocked wall even with the foreground cut away.
    for a, b in ((-3.05, .12), (1.376, 3.05)):
        m.box(((a+b)*.5, .648, 1.394), (b-a, .19, .229), BEAM, 'wood', bevel=.01)
    for s in (-1, 1):
        m.box((.748+s*.481, .589, 1.429), (.083, .012, .395), GOLD)
        m.box((.748+s*.113, .59, 1.436), (.287, .014, .069), GOLD, rot=(0, 29*s, 0))
    if m.lod:
        return

    # Cast iron stove, ember grille, heat shield and flue under the chimney.
    x, z = -2.077, -.974
    m.box((x, .605, z), (1.23, .063, 1.16), '#354551', 'stone', bevel=.024)
    m.box((-2.886, 1.411, z), (.078, 1.76, 1.34), '#755048', 'stone')
    for side in (-1, 1):
        for dz in (-.29, .29):
            m.box((x+side*.324, .757, z+dz), (.088, .28, .097), INK)
    m.box((x, 1.162, z), (.868, .752, .746), PETROL, bevel=.047)
    m.box((x, 1.551, z), (.94, .075, .825), INK, bevel=.017)
    m.rod((x, 1.55, z), (x, 2.998, z), .136, '#3C4656', 'steel', sides=10)
    for y in (1.608, 2.361, 2.92):
        m.rod((x, y, z), (x, y+.046, z), .168, INK, sides=10)
    for yaw in (0, 90):
        at = transform((x, 1.172, z), (0, yaw, 0))
        depth = .381 if yaw == 0 else .444
        for w, h, dz, color in ((.61, .517, 0., STEEL), (.528, .407, .024, INK),
                                 (.464, .338, .041, '#F95721'), (.454, .205, .052, '#FFBA49')):
            m.box(at((0, -.04*dz, depth+dz)), (w, h, .022), color,
                  'light' if dz > .03 else 'paint', rot=(0, yaw, 0))
        for i in range(-2, 3):
            m.box(at((i*.098, 0, depth+.07)), (.024, .427, .028), INK, rot=(0, yaw, 0))
    for i in range(3):
        for j in range(3-i):
            hx, y = -2.61+(j+i*.5)*.19, .684+i*.153
            m.rod((hx, y, -.18), (hx, y, .55), .093, BEAM, 'wood', sides=8)
            m.rod((hx, y, .55), (hx, y, .561), .077, '#DEAC76', 'wood', sides=8)

    # Map table with a paper route, task lamp, logbook and equipment drawers.
    for xx in (-1.135, .207):
        for zz in (-1.923, -1.424):
            m.box((xx, .91, zz), (.084, .674, .084), BEAM, 'wood')
    m.box((-.46, 1.252, -1.68), (1.59, .082, .675), '#DA8851', 'wood', bevel=.019)
    m.box((-.915, .963, -1.67), (.54, .51, .56), OAK, 'wood')
    for i in range(2):
        m.box((-.915, .854+.23*i, -1.373), (.47, .185, .042), PINE[1], 'wood')
        m.box((-.915, .884+.23*i, -1.345), (.127, .028, .025), SILVER, 'steel')
    m.box((-.376, 1.298, -1.659), (.643, .009, .446), '#F9D694', rot=(0, 7, 0))
    for i in range(3):
        m.box((-.533+.131*i, 1.306, -1.755+.077*i), (.153, .005, .016), RUST, rot=(0, -27, 0))
    m.box((.116, 1.337, -1.62), (.199, .081, .33), PETROL, rot=(0, -12, 0))
    m.rod((-1.013, 1.29, -1.68), (-1.013, 1.34, -1.68), .127, INK)
    m.rod((-1.013, 1.34, -1.68), (-1.013, 1.732, -1.68), .026, GOLD)
    m.rod((-1.013, 1.69, -1.68), (-1.013, 1.89, -1.68), .156, ORANGE, end=.068)
    m.rod((-1.013, 1.659, -1.68), (-1.013, 1.689, -1.68), .145, '#FFDE8A', 'light')

    # A pine bunk against the east wall, rolled blankets and an access ladder.
    for x in (2.031, 2.829):
        for z in (-1.818, .331):
            m.box((x, 1.35, z), (.079, 1.558, .079), OAK, 'wood', bevel=.012)
    for level, color in ((.847, '#A5412F'), (1.834, '#217575')):
        m.box((2.43, level, -.75), (.884, .128, 2.245), PINE[1], 'wood', bevel=.02)
        m.box((2.43, level+.12, -.75), (.794, .151, 2.027), FROST, bevel=.051)
        m.box((2.43, level+.189, -.487), (.825, .088, 1.478), color, bevel=.029)
        m.box((2.43, level+.242, -1.115), (.828, .027, .092), GOLD)
        m.box((2.43, level+.237, -1.517), (.643, .122, .33), '#F8EFE0', bevel=.054)
        m.box((2.43, level+.283, .328), (.857, .174, .068), OAK, 'wood')
    for z in (-.227, .189):
        m.box((1.946, 1.291, z), (.049, 1.417, .043), PETROL)
    for i in range(5):
        m.box((1.936, .736+.26*i, -.019), (.062, .048, .463), STEEL)


def lodge(m):
    _walls(m)
    _roof(m.part('Roof'))
    _entry(m)
    _utilities(m)
    _interior(m)


def _trestle(m):
    # Four independently levelled screw feet. The lattice narrows by a
    # constant amount per bay, so every brace meets a collar on a leg.
    def corner(i, a, b):
        r = .854-.096*i
        return a*r, .337+.735*i, b*r

    for a in (-1, 1):
        for b in (-1, 1):
            x, y, z = corner(0, a, b)
            m.box((x, .093, z), (.564, .186, .564), '#758392', 'stone', bevel=.039)
            m.box((x, .182, z), (.47, .062, .47), PETROL, bevel=.019)
            m.rod((x, .178, z), (x, .353, z), .122, STEEL, 'steel', sides=8)
            m.rod((x, .247, z), (x, .317, z), .176, GOLD, sides=6)
            if not m.lod:
                for dx in (-.179, .179):
                    for dz in (-.179, .179):
                        m.rod((x+dx, .203, z+dz), (x+dx, .263, z+dz), .033, SILVER, 'steel', sides=6)
            for i in range(5):
                foot = corner(i, a, b)
                m.box(foot, (.196, .143, .192), PETROL, bevel=.015 if i%2==0 else 0)
                for u, v in ((-a, b), (a, -b)):
                    if (u, v) < (a, b):
                        continue
                    end = corner(i, u, v)
                    m.rod(foot, end, .064, STEEL if i%2 else ORANGE, sides=8)
                    if i < 4:
                        m.rod(foot, corner(i+1, u, v), .041, FROST if i%2 else ORANGE, sides=6)
                        if not m.lod:
                            m.rod(end, corner(i+1, a, b), .034, ORANGE if i%2 else SILVER, sides=6)
                if i < 4:
                    m.rod(foot, corner(i+1, a, b), .087, FROST if i in (1, 3) else ORANGE, sides=8)
    # Galvanized climbing ladder and two anti-fall hoops. The end of the
    # ladder projects past the edge of the service platform.
    for s in (-1, 1):
        x = -.248+s*.237
        m.rod((x, .287, 1.152), (x, 3.854, 1.152), .042, PETROL, sides=7)
        m.rod((x, 3.493, 1.152), (x, 3.858, 1.152), .044, GOLD, sides=7)
        for i in (0, 2, 4):
            _, y, z = corner(i, 1, 1)
            m.rod((x, y, z), (x, y, 1.152), .034, STEEL, sides=6)
    for i in range(12):
        y = .337+i*.274
        m.rod((-.485, y, 1.152), (-.011, y, 1.152), .031, GOLD if i%3==0 else SILVER, sides=6)
    if not m.lod:
        for y in (2.049, 2.874):
            hoop = [(-.248+.404*cos(k*tau/16), y, 1.152+.491*sin(k*tau/16)) for k in range(9)]
            m.box((-.248, y, 1.15), (.843, .061, .049), PETROL)
            for a, b in zip(hoop, hoop[1:]):
                m.rod(a, b, .031, ORANGE, sides=5)
        m.rod((-.248, 2.049, 1.643), (-.248, 2.874, 1.643), .021, STEEL, sides=6)
    m.box((0, 3.381, -.01), (2.197, .213, 1.938), PETROL, bevel=.041)
    m.box((0, 3.482, -.01), (2.08, .066, 1.888), STEEL)
    for s in (-1, 1):
        m.box((0, 3.368, s*.969-.01), (2.074, .122, .029), ORANGE)
        m.box((s*1.087, 3.369, -.01), (.034, .133, 1.781), INK)
        _stripes(m, transform((s*1.107, 3.369, -.01), (0, 90*s, 0)), 12, .142, .113)
        for z in (-.791, .658):
            m.rod((s*.499, 2.553, .566*(1 if z>0 else -1)),
                  (s*.993, 3.331, z), .068, ORANGE, sides=7)
        if not m.lod:
            m.box((s*.829, 3.526, .269), (.382, .09, 1.156), SNOW, 'snow', bevel=.038)
            for x in (.136, .562, .981):
                m.rod((s*x, 3.375, -.896), (s*x, 3.985, -.896), .032, GOLD, sides=6)
    if not m.lod:
        m.rod((-.985, 3.975, -.896), (.985, 3.975, -.896), .033, GOLD, sides=7)


def _dish(m):
    # Azimuth pedestal, geared elevation bearing and dish mounting yoke.
    m.rod((.09, 3.484, -.377), (.09, 3.816, -.377), .316, ORANGE, end=.228, sides=10)
    m.rod((.09, 3.794, -.377), (.09, 4.642, -.377), .166, PETROL, 'steel', sides=10)
    for y in (3.84, 4.039):
        m.rod((.09, y, -.377), (.09, y+.093, -.377), .198, STEEL, 'steel', sides=10)
    m.rod((-.278, 4.567, -.36), (.458, 4.567, -.36), .2, ORANGE, sides=12)
    for x in (-.28, .46):
        m.rod((x-.034, 4.567, -.36), (x+.034, 4.567, -.36), .147, INK, sides=10)
        m.rod((x-.061, 4.567, -.36), (x+.061, 4.567, -.36), .083, SILVER, 'steel', sides=6)
    at = transform((-.017, 4.757, .181), (-21, -11, 0))
    m.rod(at((0, 0, -.596)), at((0, 0, -.034)), .158, PETROL, end=.312, sides=10)
    m.rod(at((0, 0, -.195)), at((0, 0, .078)), .344, ORANGE, sides=12)
    # Parabolic panels, a rolled rim and a ribbed back. The two surfaces
    # share a profile, with a different paint scheme on the windward side.
    sectors = 12 if m.lod else 24

    def point(i, r, z):
        a = tau*(i % sectors)/sectors
        return at((r*cos(a), r*sin(a), z))

    profile = ((.253, .013), (.697, .109), (1.074, .287), (1.154, .334),
               (1.19, .329), (1.19, .264), (1.133, .205), (.688, -.004), (.23, -.092))
    for i in range(sectors):
        quadrant = int(12*i/sectors)
        signal = quadrant in (0, 5, 8, 9)
        for j, (a, b) in enumerate(zip(profile, profile[1:])):
            if j < 2:
                color = ('#E6F0EE', '#CFDFE2', '#F6F5E9', '#DDE9E9')[quadrant % 4]
            elif j <= 4:
                color = ORANGE if signal else FROST
            elif j == 5:
                color = PETROL
            else:
                color = '#CC512F' if signal else '#8BA4AC'
            m.face((point(i, *a), point(i, *b), point(i+1, *b), point(i+1, *a)), color)
        if not m.lod and i % 2 == 0:
            m.rod(point(i, .273, -.101), point(i, .688, -.018), .032, STEEL, sides=6)
            m.rod(point(i, .684, -.018), point(i, 1.161, .215), .027, STEEL, sides=6)
    m.rod(at((0, 0, .031)), at((0, 0, .105)), .274, PETROL, sides=12)
    m.rod(at((0, 0, .099)), at((0, 0, .129)), .196, SILVER, 'steel', sides=12)
    # Tripod-fed horn and return cable.
    for i in (1, 5, 9):
        k = i*sectors//12
        m.rod(point(k, 1.131, .302), point(k, .104, 1.019), .031, PETROL, sides=7)
        m.rod(point(k, 1.13, .295), point(k, .952, .433), .049, ORANGE, sides=7)
    for a, b, r, end, color in ((.767, .97, .206, .11, PETROL), (.745, .797, .212, .212, STEEL),
                               (.937, 1.208, .153, .153, ORANGE), (1.191, 1.236, .146, .146, PETROL),
                               (1.229, 1.253, .085, .085, GOLD)):
        m.rod(at((0, 0, a)), at((0, 0, b)), r, color, end=end, sides=10)
    if not m.lod:
        _trail(m, [at(p) for p in ((.11, -.05, 1.102), (.207, -.298, .943), (.137, -.623, .749),
                                     (.027, -1.138, .408), (.032, -1.21, .266), (.038, -1.09, .103),
                                     (.072, -.653, -.155), (0, 0, -.188))], .018, RUBBER, sides=5)


def _instruments(m):
    # Red obstruction lamp and a three-cup wind sensor on opposite outriggers.
    for x, top in ((-.905, 5.792), (.943, 5.351)):
        z = -.647
        m.rod((x, 3.506, z), (x, top, z), .054, FROST, end=.034, sides=8)
        for y, h, r in ((3.497, .37, .113), (4.278, .27, .058), (top-.26, .207, .051)):
            m.rod((x, y, z), (x, y+h, z), r, ORANGE, sides=8)
        m.rod((x, 3.47, z+.622), (x, 4.07, z), .036, STEEL, sides=7)
    x = -.905
    m.rod((x, 5.669, z), (x, 5.823, z), .121, PETROL, end=.142, sides=8)
    m.rod((x, 5.807, z), (x, 6.021, z), .106, '#FF5136', 'light', end=.093, sides=10)
    m.rod((x, 6.016, z), (x, 6.056, z), .123, PETROL, end=.067, sides=10)
    x = .943
    m.rod((x, 5.267, z), (x, 5.478, z), .077, STEEL, sides=8)
    for i in range(3):
        a = tau*i/3+.22
        cx, cz = x+.296*cos(a), z+.296*sin(a)
        m.rod((x+.051*cos(a), 5.383, z+.051*sin(a)), (cx, 5.383, cz), .019, PETROL, sides=6)
        def cup(t):
            return cx+t*sin(a), 5.383, cz-t*cos(a)
        m.rod(cup(-.103), cup(.042), .034, GOLD, end=.113, sides=8)
        m.rod(cup(.031), cup(.05), .096, INK, sides=8)


def _cabinet(m):
    x, z = 1.63, .504
    m.box((x, .134, z), (.967, .268, .877), '#6C7888', 'stone', bevel=.048)
    m.box((x, .298, z), (.864, .157, .81), PETROL, bevel=.022)
    m.box((x, .997, z), (.839, 1.301, .739), '#CEDDDC', bevel=.063)
    m.box((x, 1.636, z), (.932, .118, .846), ORANGE, bevel=.031)
    m.box((x-.044, 1.713, z), (.816, .146, .804), SNOW, 'snow', bevel=.068)
    m.box((x, .978, .889), (.749, 1.137, .083), PETROL, bevel=.029)
    m.box((x, .98, .929), (.688, 1.072, .026), ORANGE)
    m.box((x, 1.254, .95), (.485, .289, .047), INK, bevel=.014)
    m.box((x, 1.277, .972), (.361, .151, .02), '#6EE8EE', 'light')
    for j in range(3):
        m.box((x-.143+j*.143, 1.146, .977), (.071, .027, .021), (GOLD, RUST, ICE)[j])
    m.box((x-.232, .846, .965), (.069, .31, .074), PETROL, bevel=.019)
    _mark(m, transform((x+.068, .836, .945), (0, 0, 0)), .349)
    m.box((x, .542, .945), (.631, .137, .014), PETROL)
    _stripes(m, transform((x, .542, .955), (0, 0, 0)), 6, .097, .105)
    m.box((x+.422, .891, z), (.054, .588, .486), PETROL)
    for i in range(6 if not m.lod else 3):
        m.box((x+.456, .701+i*(.081 if not m.lod else .162), z), (.059, .044, .401), SILVER, rot=(0, 0, -27))
    m.box((x+.423, 1.395, z), (.036, .149, .54), RUST)
    _stripes(m, transform((x+.444, 1.395, z), (0, 90, 0)), 5, .097, .117, FROST)
    if not m.lod:
        for y in (.641, 1.308):
            m.box((x+.365, y, .924), (.076, .126, .09), STEEL, 'steel', bevel=.009)
        # A separate loop of spare coax on the cable cleat at the back.
        m.box((.134, 1.823, -.72), (.28, .109, .381), PETROL)
        for j in range(2):
            loops = []
            for i in range(12):
                a = tau*i/12
                loops.append([(.134+(.359+.042*cos(b))*cos(a), 1.341+(.463+.042*cos(b))*sin(a),
                               -.78-.091*j+.042*sin(b)) for b in (k*tau/6 for k in range(6))])
            for i, loop in enumerate(loops):
                last = loops[i-1]
                for k in range(6):
                    m.face((last[k-1], loop[k-1], loop[k], last[k]), RUBBER, 'rubber')
        for d in (-1, 1):
            m.box((.134+.359*d, 1.341, -.824), (.106, .089, .197), GOLD)
    _trail(m, [(x-.295, 1.414, .19), (1.296, 1.206, -.268), (1.064, 1.128, -.452),
               (.855, 1.282, -.599), (.717, 1.813, -.629), (.613, 2.527, -.57),
               (.507, 3.311, -.471)], .052, RUBBER)
    _trail(m, [(.487, 3.475, -.471), (.461, 3.835, -.518), (.539, 4.254, -.629),
               (.455, 4.534, -.472)], .046, RUBBER)


def relay(m):
    _trestle(m)
    _dish(m)
    _instruments(m)
    _cabinet(m)


def _clasp(m, x):
    # Over-centre buckle with a folded catch, hinge pins and rubber thumb tab.
    m.box((x, .457, .371), (.176, .322, .046), RUBBER, bevel=.016)
    m.box((x, .581, .397), (.158, .052, .027), SILVER, 'steel', bevel=.007)
    m.box((x, .455, .4), (.123, .132, .039), STEEL, 'steel')
    m.box((x, .365, .416), (.104, .137, .045), SILVER, 'steel', rot=(-10, 0, 0), bevel=.009)
    m.box((x, .331, .444), (.085, .039, .017), INK, 'rubber', rot=(-10, 0, 0))
    if m.lod:
        return
    for s in (-1, 1):
        m.box((x+s*.058, .499, .428), (.021, .146, .027), SILVER, 'steel', rot=(-6, 0, 0))
        m.rod((x+s*.05, .579, .404), (x+s*.05, .579, .421), .012, PETROL, sides=6)
    for y, z in ((.555, .423), (.433, .435)):
        m.rod((x-.077, y, z), (x+.077, y, z), .016, '#D6E0DF', 'steel', sides=8)
    m.box((x, .386, .439), (.065, .025, .007), GOLD, rot=(-10, 0, 0))


def _case_end(m, s):
    # Captive recessed bar for team lifting.
    m.box((s*.613, .285, 0), (.056, .301, .493), STEEL, 'steel', bevel=.026)
    m.box((s*.641, .298, 0), (.021, .217, .409), RUBBER, 'rubber')
    for t in (-1, 1):
        m.box((s*.662, .318, t*.174), (.065, .118, .049), ORANGE, bevel=.012)
    m.rod((s*.674, .334, -.169), (s*.674, .334, .169), .029, SILVER, 'steel', sides=8)
    m.rod((s*.674, .334, -.12), (s*.674, .334, .12), .036, RUBBER, 'rubber', sides=8)
    m.box((s*.612, .586, 0), (.025, .071, .415), PETROL)
    _stripes(m, transform((s*.627, .586, 0), (0, 90*s, 0)), 6, .064, .057)
    if not m.lod:
        for t in (-1, 1):
            m.rod((s*.687, .32, t*.173), (s*.702, .32, t*.173), .017, PETROL, 'steel', sides=6)
            m.box((s*.655, .211, t*.072), (.008, .009, .091), STEEL, 'steel')


def _case_labels(m):
    # White split summit in a painted lozenge and the two-digit stores ID.
    m.box((0, .308, .366), (.332, .222, .034), ORANGE, bevel=.01)
    _mark(m, transform((0, .305, .385), (0, 0, 0)), .245)
    _mark(m, transform((0, .686, -.082), (-90, 0, 0)), .398)
    if m.lod:
        return
    # Crisp stencil bars on the brass field tag.
    m.box((0, .682, .17), (.375, .017, .117), GOLD, bevel=.005)
    for x, pattern in ((-.122, 'abged'), (-.041, 'ac')):
        for letter, u, v, a, b in (('a', 0, -.035, .059, .014), ('b', .0225, -.0175, .014, .021),
                                    ('c', .0225, .007, .014, .07), ('d', 0, .035, .059, .014),
                                    ('e', -.0225, .0175, .014, .021), ('g', 0, 0, .059, .014)):
            if letter in pattern:
                m.face([(x+u+i*a, .692, .17+v+k*b)
                        for i, k in ((-.5, -.5), (-.5, .5), (.5, .5), (.5, -.5))], PETROL)
    for i, width in enumerate((3, 1, 1, 2, 1, 3, 2, 1, 3, 1, 2)):
        x = .031+.012*i
        m.face([(x, .692, .132), (x, .692, .208), (x+.003*width, .692, .208),
                (x+.003*width, .692, .132)], PETROL)
    m.box((0, .584, .37), (.279, .049, .013), PETROL)
    for i in range(3):
        m.box((-.094+.047*i, .584, .38), (.028, .017, .009), '#83E2EB', 'light')
    for x in (.049, .089):
        m.box((x, .584, .379), (.021, .023, .011), GOLD)
    m.box((0, .29, -.362), (.307, .157, .013), FROST)
    for i, w in enumerate((.215, .14, .186, .078)):
        m.box((.124-w/2, .341-i*.033, -.37), (w, .013, .006), PETROL)


def cache(m):
    # An insulated two-shell packing case with a compression gasket.
    m.box((0, .075, 0), (1.24, .097, .744), RUBBER, 'rubber', bevel=.036)
    m.box((0, .292, 0), (1.214, .405, .716), '#2B5266', bevel=.056)
    m.box((0, .478, 0), (1.244, .066, .753), STEEL, 'steel', bevel=.016)
    m.box((0, .508, 0), (1.251, .042, .759), RUBBER, 'rubber', bevel=.012)
    m.box((0, .593, 0), (1.225, .154, .736), ORANGE, bevel=.036)
    m.box((0, .663, 0), (.724, .04, .608), RUST, bevel=.018)
    m.box((0, .671, 0), (.681, .027, .571), PETROL, bevel=.011)
    for s in (-1, 1):
        # Running skids and matching stacking channels.
        x = .467*s
        m.box((x, .044, 0), (.171, .088, .804), PETROL, 'rubber', bevel=.021)
        m.box((x, .662, 0), (.139, .097, .784), ORANGE, bevel=.025)
        m.box((x, .703, 0), (.092, .042, .739), PETROL, 'rubber', bevel=.013)
        for t in (-1, 1):
            # Full-height corner shoes with inset wear strips and shock caps.
            m.box((.576*s, .291, .322*t), (.153, .467, .157), PETROL, 'rubber', bevel=.036)
            m.box((.579*s, .089, .324*t), (.166, .158, .169), INK, 'rubber', bevel=.021)
            m.box((.58*s, .585, .327*t), (.149, .139, .148), PETROL, 'rubber', bevel=.023)
            m.box((x, .29, .368*t), (.083, .39, .066), '#41687A', bevel=.014)
            m.box((.58*s, .307, .402*t), (.052, .185, .012), STEEL)
            m.box((x, .601, .372*t), (.108, .133, .044), ORANGE)
            if not m.lod:
                for y in (.248, .366):
                    m.rod((s*.58, y, t*.403), (s*.58, y, t*.415), .013, RUBBER, sides=6)
                m.box((.584*s, .591, .405*t), (.079, .031, .013), GOLD)
        _case_end(m, s)
        _clasp(m, .293*s)
        m.box((.301*s, .485, -.371), (.197, .195, .041), PETROL)
        m.rod((.301*s-.112, .503, -.398), (.301*s+.112, .503, -.398), .034, STEEL, 'steel', sides=8)
        if not m.lod:
            for d in (-.073, .073):
                m.rod((.301*s+d-.021, .503, -.398), (.301*s+d+.021, .503, -.398),
                      .039, SILVER, 'steel', sides=8)
    _case_labels(m)
