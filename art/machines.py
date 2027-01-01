"""Stationary power and signal gear, ski plane and coastal rescue launch. +Z forward."""

from math import cos, degrees, pi, sin, tau

from geometry import transform


_INK = '#101F30'
_NAVY = '#203C54'
_STEEL = '#587489'
_CHROME = '#ACC4CB'
_SNOW = '#EFF9FF'
_IVORY = '#FFF3D6'
_GOLD = '#FFB51C'
_RED = '#E64226'
_RUST = '#952E20'
_COPPER = '#EA7840'
_TEAL = '#157977'
_GLASS = '#185069'
_SKY = '#66B9CA'


def _pipe(m, path, r, color, mat='steel'):
    for a, b in zip(path, path[1:]):
        m.rod(a, b, r, color, mat, sides=8)
    if not m.lod:
        for p in path[1:-1]:
            m.ball(p, (r, r, r), color, mat, sides=8, rings=4)


def _ring(m, pos, radius, tube, color, mat, *, bands=None, rot=(0, 0, 0)):
    """Circular guard or a life buoy with four contrasting tapes."""
    move = transform(pos, rot)
    count, sides = (12, 4) if m.lod else (24, 8)
    section = [(radius+tube*cos(tau*i/sides), tube*sin(tau*i/sides)) for i in range(sides)]

    def loop(i):
        a = tau*i/count
        return [move((r*cos(a), r*sin(a), z)) for r, z in section]

    last = loop(0)
    for i in range(count):
        new = loop(i+1)
        paint = bands if bands and i % (count//4) < count//12 else color
        for j in range(sides):
            m.face([last[j-1], new[j-1], new[j], last[j]], paint, mat)
        last = new


def _dial(m, x, y, z, r, angle):
    m.rod((x, y, z), (x, y, z+.05), r, _INK, 'rubber', sides=16)
    m.rod((x, y, z+.048), (x, y, z+.058), r*.83, _IVORY, sides=16)
    if not m.lod:
        for i in range(-3, 4):
            a = i*.63
            m.box((x+r*.67*sin(a), y+r*.67*cos(a), z+.059), (r*.063, r*.19, .004),
                  _RED if i > 1 else _NAVY, rot=(0, 0, -degrees(a)))
        m.rod((x, y, z+.06), (x+r*.65*sin(angle), y+r*.65*cos(angle), z+.06),
              r*.06, _RED, sides=6)
        m.rod((x, y, z+.058), (x, y, z+.066), r*.13, _NAVY, sides=8)


def _flywheel(m):
    # The open turbine end is visible behind a copper guard and two retaining hoops.
    x, y = -.83, .96
    for z, end, radius, paint in ((-.66, .55, .644, _TEAL), (.52, .69, .61, _STEEL),
                                  (.68, .714, .544, _INK), (.71, .86, .153, _CHROME)):
        m.rod((x, y, z), (x, y, end), radius, paint, sides=24)
    for z in (-.55, .36):
        m.rod((x, y, z), (x, y, z+.115), .678, _NAVY, sides=24)
    for i in range(8):
        a = i*tau/8
        m.box((x+.3*sin(a), y+.3*cos(a), .754), (.156, .395, .07), _STEEL, 'steel',
              rot=(0, 0, 18-degrees(a)), bevel=.03)
    _ring(m, (x, y, .819), .555, .044, _GOLD, 'paint')
    if not m.lod:
        for radius in (.274, .416):
            _ring(m, (x, y, .828), radius, .014, _CHROME, 'steel')
        for i in range(4):
            a = i*pi/4
            m.box((x, y, .849), (1.12, .032, .029), _NAVY, rot=(0, 0, degrees(a)))
        for i in range(12):
            a = i*tau/12
            p = x+.584*sin(a), y+.584*cos(a)
            m.rod((*p, .68), (*p, .707), .023, _CHROME, 'steel', sides=6)
    m.rod((x, y, .839), (x, y, .91), .122, _GOLD, sides=12)


def _flue(m):
    x, z = 1.14, -.37
    for bottom, top, r, color in ((1.67, 2.71, .128, _INK), (1.81, 2.39, .208, _STEEL),
                                 (1.76, 1.87, .228, _NAVY), (2.35, 2.41, .224, _CHROME),
                                 (2.47, 2.54, .154, _COPPER)):
        m.rod((x, bottom, z), (x, top, z), r, color, 'steel', sides=16)
    m.rod((x, 2.666, z), (x, 2.8, z), .235, _NAVY, end=.066, sides=16)
    if not m.lod:
        for i in range(10):
            a = i*tau/10
            m.box((x+.208*sin(a), 2.106, z+.208*cos(a)), (.052, .35, .016),
                  _INK, 'steel', rot=(0, degrees(a), 0))
    # Ceramic bushings and the heavy loop feeding the transformer.
    for x in (-.84, .125):
        m.rod((x, 1.48, 0), (x, 2.084, 0), .093, _NAVY, sides=12)
        for i in range(3):
            y = 1.759+i*.103
            m.rod((x, y, 0), (x, y+.068, 0), .166, _IVORY, end=.116, sides=12)
    _pipe(m, [(-.84, 2.046, 0), (-.84, 2.248, 0), (-.68, 2.39, 0),
              (-.04, 2.39, 0), (.125, 2.248, 0), (.125, 2.046, 0)], .057, _COPPER)
    for x in (-.607, -.102):
        m.rod((x, 2.39, 0), (x+.056, 2.39, 0), .076, _NAVY)


def generator(m):
    for s in (-1, 1):
        m.box((s*1.249, .097, 0), (.361, .194, 2), _INK, 'rubber', bevel=.042)
    m.box((0, .257, 0), (3.4, .206, 1.936), _NAVY, bevel=.061)
    m.box((0, .367, 0), (3.338, .062, 1.856), _GOLD, bevel=.018)
    _flywheel(m)
    m.box((.679, 1.051, 0), (1.744, 1.391, 1.445), _GOLD, bevel=.107)
    m.box((.68, 1.723, 0), (1.8, .117, 1.499), _NAVY, bevel=.048)
    m.box((.715, 1.05, .74), (1.362, 1.061, .103), _TEAL, bevel=.044)
    m.box((.482, 1.24, .801), (.774, .424, .052), _NAVY, bevel=.025)
    for x, angle in ((.306, -.72), (.66, 1.12)):
        _dial(m, x, 1.248, .819, .151, angle)
    m.box((1.128, 1.248, .81), (.319, .415, .072), _INK, bevel=.03)
    m.rod((1.128, 1.248, .84), (1.128, 1.248, .89), .133, _GOLD, sides=14)
    m.rod((1.128, 1.248, .88), (1.128, 1.248, .977), .091, _RED, sides=12)
    m.box((.479, .778, .793), (.773, .259, .04), _INK, bevel=.02)
    for i in range(3):
        m.box((.479, .7+i*.078, .824), (.704, .033, .058), _STEEL, rot=(-18, 0, 0))
    # Lightning stencil. Two convex strokes share the same diagonal.
    for stroke in (((1.119, .988), (.971, .782), (1.162, .782), (1.268, .988)),
                   ((1.139, .832), (1.012, .564), (1.29, .832))):
        m.face([(x, y, .797) for x, y in stroke], _GOLD)
    for s in (-1, 1):
        x = 1.587*s
        _pipe(m, [(x, .34, .808), (x, 1.528, .808), (x, 1.712, .621),
                  (x, 1.712, -.621), (x, 1.528, -.808), (x, .34, -.808)], .062, _CHROME)
        for z in (-.808, .808):
            m.rod((x, .398, z), (x, .57, z), .087, _NAVY, sides=8)
    m.box((.674, 1.04, -.72), (1.377, 1.066, .084), _NAVY, bevel=.039)
    for i in range(7):
        m.box((.674, .612+i*.14, -.787), (1.209, .064, .117), _TEAL, rot=(24, 0, 0))
    m.box((1.547, 1.003, 0), (.04, .951, .991), _INK)
    for i in range(6):
        m.box((1.577, .66+i*.135, 0), (.068, .068, .93), _STEEL, rot=(0, 0, -20))
    _flue(m)
    m.box((.841, 1.798, .431), (1.28, .082, .51), _SNOW, 'snow', bevel=.04)
    if not m.lod:
        m.box((.487, 1.812, .313), (.476, .113, .572), _SNOW, 'snow', bevel=.05, rot=(0, 6, 0))
        for x in (.105, 1.323):
            for y in (.597, 1.506):
                m.rod((x, y, .787), (x, y, .809), .026, _CHROME, 'steel', sides=6)
        for i in range(6):
            x = -1.453+.164*i
            m.face([(x, .208, .97), (x+.091, .208, .97),
                    (x+.157, .31, .97), (x+.066, .31, .97)], _GOLD)


def _aerial(m):
    # Two collapsible crossarms, striped dipoles and a telescoping whip.
    z = -.369
    for lo, hi, r, paint in ((1.26, 1.99, .087, _NAVY), (1.88, 3.065, .051, _CHROME),
                             (2.95, 3.456, .024, _STEEL), (3.39, 3.5, .05, _RED)):
        m.rod((0, lo, z), (0, hi, z), r, paint, sides=12)
    for y, w in ((2.273, .709), (2.923, .497)):
        m.rod((-w, y, z), (w, y, z), .039, _IVORY, sides=8)
        m.box((0, y, z), (.169, .19, .152), _RED, bevel=.028)
        for s in (-1, 1):
            x = s*w
            m.rod((x, y-.204, z), (x, y+.204, z), .032, _STEEL, sides=8)
            for t in (-1, 1):
                m.rod((x, y+t*.143, z), (x, y+t*.219, z), .04, _RED, sides=8)
            if not m.lod:
                m.rod((0, y-.237, z), (s*w*.74, y, z), .016, _CHROME, 'steel', sides=6)
    for x in (-.563, .563):
        m.rod((x, 1.354, z), (0, 1.875, z), .041, _STEEL, 'steel')
    m.rod((0, 1.848, z), (0, 1.962, z), .097, _GOLD)


def transmitter(m):
    for x in (-.573, .573):
        m.box((x, .075, 0), (.264, .15, 1.2), _INK, 'rubber', bevel=.044)
    m.box((0, .166, 0), (1.6, .15, 1.134), _NAVY, bevel=.037)
    m.box((0, .592, -.088), (1.334, .789, .886), _RED, bevel=.07)
    m.box((0, .553, .361), (1.128, .536, .058), _RUST, bevel=.028)
    for i in range(4):
        m.box((-.206, .389+i*.087, .4), (.593, .046, .051), _INK, rot=(-24, 0, 0))
    m.box((.343, .546, .399), (.331, .348, .038), _IVORY, bevel=.018)
    for w, h in ((.25, .078), (.078, .25)):
        m.box((.343, .546, .42+w*.01), (w, h, .01), _RED)
    m.box((0, .945, 0), (1.546, .148, 1.159), _NAVY, bevel=.039)
    m.box((0, 1.222, -.209), (1.461, .567, .681), _IVORY, bevel=.061)
    m.box((0, 1.496, -.212), (1.551, .092, .743), _RED, bevel=.04)
    m.box((-.25, 1.25, .135), (.788, .368, .056), _NAVY, bevel=.027)
    m.box((-.25, 1.25, .163), (.728, .304, .023), '#0E404F', 'glass', bevel=.011)
    # Phosphor trace, channel ticks and large mechanical tuning wheel.
    for i, h in enumerate((.032, .063, .111, .061, .159, .246, .122, .056, .079, .039, .048)):
        m.box((-.547+.059*i, 1.121+h*.5, .177), (.035, h, .007), '#8AFFC9', 'glass')
    m.rod((.339, 1.237, .122), (.339, 1.237, .181), .155, _NAVY, sides=16)
    m.rod((.339, 1.237, .174), (.339, 1.237, .261), .115, _STEEL, 'steel', sides=16)
    m.box((.322, 1.289, .262), (.023, .081, .009), _IVORY, rot=(0, 0, 18))
    # Coiled lead down the side of a rubber handset.
    m.box((.609, 1.249, .209), (.104, .404, .114), _INK, 'rubber', bevel=.04)
    for y in (1.086, 1.413):
        m.box((.609, y, .251), (.161, .124, .154), _NAVY, 'rubber', bevel=.04)
    if not m.lod:
        path = [(.63, 1.07, .23), (.739, .912, .36)]
        for i in range(37):
            a = i*tau/6
            path.append((.726+.036*sin(a), .845-.012*i, .37+.036*cos(a)))
        path.extend([(.688, .34, .37), (.594, .388, .341)])
        for a, b in zip(path, path[1:]):
            m.rod(a, b, .014, _INK, 'rubber', sides=5, caps=False)
        for i in range(7):
            a = (i-3)*.59
            m.box((.339+.173*sin(a), 1.237+.173*cos(a), .134), (.016, .042, .01),
                  _RED if i == 6 else _STEEL, rot=(0, 0, -degrees(a)))
        for x in (-.47, .47):
            m.box((x, 1.551, -.283), (.444, .083, .483), _SNOW, 'snow', bevel=.036)
    # Raised send key and short-throw preset switches on a splash-proof deck.
    m.box((-.25, 1.018, .366), (.802, .039, .318), _STEEL, bevel=.016)
    for i in range(6):
        for j in range(2):
            m.box((-.565+.126*i, 1.056, .3+.13*j), (.096, .061, .089),
                  _GOLD if i == 5 else _IVORY, bevel=.018)
    m.rod((.34, 1.006, .387), (.34, 1.053, .387), .144, _GOLD, sides=16)
    m.rod((.34, 1.045, .387), (.34, 1.114, .387), .103, _RED, sides=16)
    for x in (-.639, .639):
        m.box((x, .571, -.117), (.094, .668, .625), _NAVY, bevel=.026)
        m.box((x, .648, -.115), (.107, .121, .616), _IVORY)
    m.box((0, .59, -.525), (1.154, .605, .075), _RUST, bevel=.034)
    for i in range(5):
        m.box((0, .395+.09*i, -.566), (.948, .049, .044), _NAVY, rot=(19, 0, 0))
    _aerial(m)


def _wing(m, tail=False):
    # Root to tip sections (span, height, leading edge, trailing edge, thickness, paint).
    if tail:
        sections = [(0, 1.49, -2.328, -3.542, .13, _GOLD),
                    (1.097, 1.53, -2.627, -3.569, .094, _GOLD),
                    (1.305, 1.542, -2.683, -3.575, .088, _IVORY),
                    (1.545, 1.563, -2.987, -3.534, .069, _RED)]
    else:
        sections = [(0, 2.674, 1.857, -.329, .259, _GOLD),
                    (3.238, 2.796, 1.795, -.09, .219, _GOLD),
                    (3.444, 2.804, 1.79, -.074, .215, _NAVY),
                    (3.728, 2.814, 1.785, -.053, .212, _IVORY),
                    (4.36, 2.838, 1.773, -.006, .204, _RED),
                    (4.641, 2.848, 1.626, .058, .163, _RED),
                    (4.8, 2.854, 1.361, .286, .1, _RED)]
    for s in (-1, 1):
        last = None
        for span, y, front, back, h, color in sections:
            chord = front-back
            loop = [(span*s, y+v*h, front-u*chord) for u, v in
                    ((.073, -.48), (.411, -.48), (1, -.19), (1, .014), (.39, .52),
                     (.117, .52), (.019, .301), (0, -.079))]
            if s < 0:
                loop.reverse()
            if last:
                m._shell([last, loop], color, 'paint', caps=False)
            last = loop
        m.face(last, _RED)
        if tail:
            continue
        m.ball((s*4.708, 2.852, 1.312), (.085, .082, .162),
               '#5EE59E' if s < 0 else '#FF6C58', 'glass', sides=8, rings=4)
        # Lift struts and the high-contrast rescue insignia on each upper surface.
        for z in (.018, 1.432):
            m.rod((s*.625, .954, .866), (s*2.857, 2.751, z+.264), .057, _NAVY, sides=8)
        m.rod((s*1.933, 1.998, .518), (s*1.933, 2.752, .466), .031, _CHROME, 'steel')
        # Project each arm onto both sides of the camber break at 39% chord.
        def enamel(x, u):
            t = x/3.238
            v = .52-.506*max(0, u-.39)/.61
            return s*x, 2.681+.122*t+v*(.259-.04*t), 1.857-.062*t-u*(2.186-.301*t)

        for left, right, length in ((2.117, 2.389, .236), (1.795, 2.117, .069),
                                    (2.389, 2.711, .069)):
            for start, end in ((.39-length, .39), (.39, .39+length)):
                patch = [enamel(left, start), enamel(right, start), enamel(right, end), enamel(left, end)]
                m.face(patch if s > 0 else reversed(patch), _NAVY)
        if not m.lod:
            m.rod((s*.915, 2.701, .102), (s*4.337, 2.844, .314), .012, _RUST, sides=6)
            for i in range(5):
                x = 1.021+.774*i
                m.box((s*x, 2.679+.038*x, -.19+.075*x), (.062, .113, .284), _STEEL,
                      bevel=.018, rot=(0, 0, s*2))
            m.box((s*1.38, 2.727, 1.839), (.474, .144, .092), _NAVY, bevel=.042)
            m.box((s*1.38, 2.727, 1.891), (.361, .096, .042), _IVORY, 'glass', bevel=.02)


def _ski(m, x, z, scale):
    # Rockered tips, steel runners and an articulated binding.
    loops = []
    for dz, y, w in ((-1.232, .104, .159), (-.968, 0, .221), (.813, 0, .221),
                     (1.169, .114, .204), (1.353, .307, .154)):
        loops.append([(x+u*scale, (y+v)*scale, z+dz*scale) for u, v in
                      ((-w, 0), (w, 0), (w, .087), (-w, .087))])
    m._shell(loops, _NAVY, 'paint')
    m.box((x, .118*scale, z), (.266*scale, .078*scale, 1.807*scale), _RED, bevel=.021)
    m.box((x, .202*scale, z), (.33*scale, .193*scale, .576*scale), _STEEL, 'steel', bevel=.04)
    if not m.lod:
        for s in (-1, 1):
            u = x+s*.13*scale
            m.rod((u, .079*scale, z+.799*scale), (u, .354*scale, z+1.328*scale),
                  .027*scale, _GOLD, sides=6)
        m.rod((x-.184*scale, .202*scale, z), (x+.184*scale, .202*scale, z),
              .081*scale, _CHROME, 'steel', sides=8)


def _engine(m):
    # Radial engine cowl with a recessed face, exposed cylinder heads and a spinner.
    def disk(z, end, r, paint, tip=None):
        m.rod((0, 1.424, z), (0, 1.424, end), r, paint, end=tip, sides=24)

    disk(2.213, 2.482, .699, _NAVY, .767)
    disk(2.469, 2.914, .773, _RED)
    disk(2.899, 3.061, .77, _RED, .667)
    disk(3.059, 3.079, .563, _INK)
    disk(3.072, 3.351, .23, _STEEL)
    _ring(m, (0, 1.424, 3.071), .571, .037, _IVORY, 'paint')
    if not m.lod:
        for i in range(9):
            a = tau*i/9
            m.box((.37*sin(a), 1.424+.37*cos(a), 3.115), (.125, .239, .144),
                  _STEEL, 'steel', bevel=.038, rot=(0, 0, -degrees(a)))
            m.rod((.167*sin(a), 1.424+.167*cos(a), 3.147),
                  (.435*sin(a+.17), 1.424+.435*cos(a+.17), 3.19), .023, _CHROME, 'steel', sides=6)
    for s in (-1, 1):
        move = transform((0, 1.424, 3.339), (0, 0, -33 if s == 1 else 147))
        last = None
        for y, x, w, color in ((.127, 0, .054, _NAVY), (.636, .027, .138, _NAVY),
                               (1.098, .108, .11, _NAVY), (1.149, .119, .104, _IVORY),
                               (1.289, .164, .045, _GOLD)):
            loop = [move((x+u*w, y, v*.047+u*.027)) for u, v in
                    ((-1, 0), (0, 1), (1, 0), (0, -1))]
            if last:
                m._shell([last, loop], color, 'paint', caps=False)
            last = loop
        m.face(last, _GOLD)
    disk(3.292, 3.491, .242, _IVORY, .204)
    disk(3.489, 3.75, .204, _RED, .04)


def _airframe(m):
    # Longitudinal taper, a dark belly and a continuous ivory coach line.
    last = None
    for z, width, lo, hi in ((-3.75, .062, 1.32, 1.511), (-3.389, .143, 1.267, 1.584),
                             (-1.795, .39, 1.038, 1.739), (-.53, .665, .765, 1.808),
                             (.091, .8, .65, 1.801), (1.864, .8, .657, 1.785),
                             (2.459, .631, .767, 1.966)):
        loop = [(u*width, lo+(hi-lo)*v, z) for u, v in
                ((-.631, 0), (.631, 0), (1, .229), (1, .56), (1, .678), (1, .801),
                 (.863, 1), (-.863, 1), (-1, .801), (-1, .678), (-1, .56), (-1, .229))]
        if last:
            for i, color in enumerate((_NAVY, _NAVY, _GOLD, _NAVY, _IVORY, _GOLD,
                                       _GOLD, _GOLD, _IVORY, _NAVY, _GOLD, _NAVY)):
                j = (i+1) % len(loop)
                m.face([last[i], last[j], loop[j], loop[i]], color)
        else:
            # Fan from the keel, not a collinear pair of stripe edges.
            m.face([loop[0], *loop[:0:-1]], _RED)
        last = loop
    m.face(last, _GOLD)
    # Canted, wrap-around windscreen. Structural mullions meet each pane edge.
    sill = [(-.742, 1.538, 1.801), (.742, 1.538, 1.801), (.742, 1.55, .046),
            (.584, 1.62, -.774), (-.584, 1.62, -.774), (-.742, 1.55, .046)]
    roof = [(-.669, 2.629, 1.409), (.669, 2.629, 1.409), (.669, 2.629, .046),
            (.545, 2.479, -.415), (-.545, 2.479, -.415), (-.669, 2.629, .046)]
    for i, (a, b) in enumerate(zip(sill, roof)):
        m.face([sill[i-1], a, b, roof[i-1]], _GLASS if i != 1 else '#2E738A', 'glass')
        m.rod(a, b, .046, _GOLD, sides=8)
        m.rod(roof[i-1], b, .058, _NAVY, sides=8)
    m.rod((0, 1.538, 1.801), (0, 2.629, 1.409), .036, _NAVY, sides=8)
    m.box((0, 2.528, .505), (1.391, .104, 1.866), _GOLD, bevel=.049)
    # Dorsal fin, stepped rudder paint and an aft tie-down ski.
    last = None
    for y, rear, front, w, color in ((1.408, -3.738, -2.006, .104, _GOLD),
                                     (2.22, -3.667, -2.696, .078, _GOLD),
                                     (2.382, -3.654, -2.833, .073, _IVORY),
                                     (2.793, -3.612, -3.182, .05, _RED)):
        loop = [(-w, y, front), (w, y, front), (w, y, rear), (-w, y, rear)]
        if last:
            m._shell([last, loop], color, 'paint', caps=False)
        last = loop
    m.face(last, _RED)
    _ski(m, 0, -3.045, .414)
    m.rod((0, 1.354, -2.807), (0, .094, -3.045), .07, _STEEL, 'steel')
    for s in (-1, 1):
        _ski(m, s*1.156, 1.404, 1)
        for z in (.341, 2.037):
            m.rod((s*.638, .862, z), (s*1.156, .204, 1.404), .079, _NAVY, sides=8)
        m.rod((s*.447, .728, 1.405), (s*1.156, .204, 1.404), .061, _CHROME, 'steel')
        if not m.lod:
            m.rod((s*1.156, .32, 2.718), (s*.645, 1.028, 2.411), .014, _STEEL, sides=6)
            m.rod((s*.702, 2.12, .011), (s*.702, 2.12, 1.58), .019, _SKY, 'glass', sides=6)
            m.box((s*.802, 1.492, .489), (.036, .064, .256), _NAVY, bevel=.016)
            for z in (.202, 1.553):
                m.box((s*.805, 1.24, z), (.015, .663, .015), _RUST)
            _pipe(m, [(s*.71, .882, .364), (s*.976, .713, .364),
                      (s*.976, .713, .95), (s*.71, .882, .95)], .023, _CHROME)


def airplane(m):
    _airframe(m)
    _engine(m)
    _wing(m)
    _wing(m, tail=True)


def _hull(m):
    # The same plan cut at successive heights gives the keel, chines, sheer and gunwale.
    plan = [(-2.452, .751), (-2.122, 1.032), (.759, 1.032), (1.608, .866),
            (2.264, .544), (2.756, .06)]
    last = None
    for y, beam, length, color in ((-.598, .246, .863, _NAVY), (-.263, .839, .953, _NAVY),
                                   (.091, .962, .985, _NAVY), (.189, .976, .991, _IVORY),
                                   (.551, 1, 1, _RED), (.645, 1.019, 1.004, _INK),
                                   (.689, 1, 1, _GOLD)):
        loop = [(s*x*beam, y, z*length) for s in (-1, 1)
                for z, x in (plan if s < 0 else reversed(plan))]
        if last:
            m._shell([last, loop], color, 'paint', caps=False)
        else:
            m.face(reversed(loop), _NAVY)
        last = loop
    m.face(last, '#AC7045', 'wood')
    for s in (-1, 1):
        rim = [(s*x, .705, z) for z, x in plan]
        _pipe(m, rim, .044, _IVORY, 'paint')
        # Stainless stanchions taper with the bow and leave a boarding gap aft.
        rail = [(s*.981, 1.038, -2.098), (s*.981, 1.038, -1.361)]
        bow = [(s*.979, 1.077, .625), (s*.826, 1.132, 1.599),
               (s*.51, 1.177, 2.247), (s*.057, 1.187, 2.71)]
        for path in (rail, bow):
            _pipe(m, path, .034, _CHROME)
            for x, y, z in path:
                m.rod((x, .671, z), (x, y, z), .026, _STEEL, 'steel', sides=8)
        for z in (-1.881, .701):
            x = s*1.059
            m.rod((x, .233, z), (x, .733, z), .088, _INK, 'rubber', sides=12)
            m.rod((x, .53, z), (x, .609, z), .091, _GOLD, sides=12)
            m.rod((x, .689, z), (s*.979, .914, z), .021, _IVORY, sides=6)
        if not m.lod:
            for i in range(3):
                z = -1.417+.24*i
                m.box((s*1.017, .367, z), (.018, .371, .111), _IVORY, rot=(-27, 0, 0))
            for z in (-2.144, 1.442):
                x = s*(.734 if z < 0 else .654)
                m.rod((x, .69, z), (x, .786, z), .048, _STEEL, 'steel')
                m.rod((x, .775, z-.135), (x, .775, z+.135), .033, _CHROME, 'steel')
    m.rod((-.057, 1.187, 2.71), (.057, 1.187, 2.71), .034, _CHROME, 'steel')
    if not m.lod:
        for i in range(-5, 6):
            x = i*.166
            front = 2.66-.748*abs(x)-.92*x*x
            m.box((x, .689, (front-2.29)*.5), (.017, .007, front+2.29), '#734330', 'wood')


def _wheelhouse(m):
    m.box((0, .98, .122), (1.602, .633, 1.988), _IVORY, bevel=.128)
    m.box((0, 1.241, .122), (1.64, .138, 2.037), '#138580', bevel=.052)
    # Faceted wraparound windows, pale corner posts and a forward-raked screen.
    def ring(y, w, rear, front):
        return [(x, y, z) for x, z in ((-w+.19, front), (w-.19, front), (w, front-.217),
                                      (w, rear+.138), (w-.157, rear), (-w+.157, rear),
                                      (-w, rear+.138), (-w, front-.217))]

    low, high = ring(1.287, .749, -.807, .92), ring(2.016, .686, -.786, 1.092)
    m._shell([low, high], _GLASS, 'glass')
    for a, b in zip(low, high):
        m.rod(a, b, .037, _IVORY, sides=8)
    for z, end in ((.92, 1.092), (-.807, -.786)):
        m.rod((0, 1.287, z), (0, 2.016, end), .038, _IVORY, sides=8)
    m.box((0, 2.029, .137), (1.685, .158, 2.163), _RED, bevel=.074)
    m.box((0, 2.103, .112), (1.522, .059, 1.913), _IVORY, bevel=.027)
    for s in (-1, 1):
        m.rod((s*.749, 1.287, .037), (s*.686, 2.016, .037), .044, _IVORY, sides=8)
        m.box((s*.72, 2.127, .653), (.147, .088, .262), _NAVY, bevel=.029)
        m.box((s*.72, 2.192, .653), (.104, .077, .146),
              '#FF5234' if s > 0 else '#51ECB6', 'glass', bevel=.035)
        _ring(m, (s*.863, 1.222, -.463), .301, .074, _RED, 'rubber',
              bands=_IVORY, rot=(0, 90, 0))
        if not m.lod:
            m.box((s*.782, 1.29, -.465), (.152, .116, .658), _NAVY, bevel=.031)
            m.rod((s*.341, 1.306, .941), (s*.11, 1.918, 1.09), .018, _INK, sides=6)
            m.rod((s*.041, 1.653, 1.034), (s*.219, 1.927, 1.099), .023, _INK, sides=6)
            m.rod((s*.745, 1.48, .101), (s*.745, 1.48, .699), .016, _SKY, 'glass', sides=6)
    m.box((0, 1.36, -.814), (.753, 1.33, .101), _NAVY, bevel=.04)
    m.box((0, 1.341, -.863), (.661, 1.246, .069), _TEAL, bevel=.03)
    m.box((0, 1.627, -.906), (.474, .46, .045), _GLASS, 'glass', bevel=.022)
    m.box((.245, 1.205, -.91), (.132, .043, .054), _CHROME, 'steel', bevel=.016)
    # Navigation mast, radar bar and gimballed searchlight.
    m.rod((0, 2.115, -.27), (0, 2.945, -.27), .072, _NAVY, end=.036)
    m.box((0, 2.462, -.27), (1.134, .091, .166), _STEEL, 'steel', bevel=.032)
    m.rod((0, 2.785, -.27), (0, 2.912, -.27), .14, _STEEL, 'steel')
    m.box((0, 2.975, -.27), (.752, .146, .198), _IVORY, bevel=.054, rot=(0, -23, 0))
    m.rod((-.492, 2.431, -.27), (-.492, 3.287, -.387), .02, _NAVY, sides=8)
    m.rod((.492, 2.458, -.27), (.492, 2.608, -.27), .062, _GOLD, 'glass', sides=8)
    m.box((0, 2.226, .776), (.202, .202, .214), _NAVY, bevel=.037)
    m.rod((0, 2.389, .661), (0, 2.389, 1.021), .169, _NAVY, end=.202, sides=16)
    m.rod((0, 2.389, 1.015), (0, 2.389, 1.041), .164, _IVORY, 'glass', sides=16)


def launch(m):
    _hull(m)
    _wheelhouse(m)
    # Flush foredeck hatch, bow bollard, aft storage locker and strapped emergency reel.
    m.box((0, .738, 1.608), (.932, .126, .647), _NAVY, bevel=.042)
    m.box((0, .803, 1.608), (.816, .073, .537), _TEAL, bevel=.027)
    m.rod((0, .682, 2.247), (0, .903, 2.247), .097, _STEEL, 'steel')
    m.rod((0, .883, 2.247), (0, .937, 2.247), .134, _CHROME, 'steel')
    m.box((-.517, .858, -1.536), (.573, .37, .927), _GOLD, bevel=.05)
    m.box((-.517, 1.038, -1.536), (.616, .112, .976), _IVORY, bevel=.041)
    for z in (-1.81, -1.261):
        m.box((-.517, .916, z), (.624, .372, .077), _NAVY, bevel=.024)
    m.rod((.146, .991, -1.567), (.746, .991, -1.567), .205, '#CF9950', 'fabric', sides=16)
    for x in (.159, .735):
        m.rod((x-.031, .991, -1.567), (x+.031, .991, -1.567), .281, _TEAL, sides=16)
        m.box((x, .838, -1.567), (.115, .315, .19), _NAVY, bevel=.044)
    if not m.lod:
        for i in range(9):
            x = .205+.057*i
            m.rod((x, .991, -1.567), (x+.047, .991, -1.567), .221, '#FFD38D', 'fabric', sides=16)
        _pipe(m, [(-.142, .823, 1.597), (-.142, .892, 1.597),
                  (.142, .892, 1.597), (.142, .823, 1.597)], .021, _CHROME)
    # Stern drive drops below the waterline.
    m.box((0, .245, -2.504), (.283, 1.259, .318), _STEEL, 'steel', bevel=.081)
    m.box((0, .756, -2.521), (.611, .646, .558), _NAVY, bevel=.126)
    m.box((0, .832, -2.521), (.62, .09, .556), _RED, bevel=.042)
    m.rod((0, -.304, -2.39), (0, -.304, -2.794), .113, _INK, end=.045)
    for i in range(3):
        a = i*tau/3
        m.box((.133*sin(a), -.304+.133*cos(a), -2.719), (.122, .256, .042),
              _CHROME, 'steel', bevel=.018, rot=(0, 17, -degrees(a)))
