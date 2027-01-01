"""Alpine rescue equipment. World units are metres; radio dimensions below are in mm."""

from math import cos, degrees, pi, sin, tau

from geometry import cross, sub


_ORANGE = '#F15B29'
_RUST = '#A7361D'
_GOLD = '#FFBD35'
_IVORY = '#F4F1DE'
_NAVY = '#193347'
_STEEL = '#507084'
_ALLOY = '#A1B7BE'
_TIRE = '#19232D'
_SOLE = '#344450'
_INK = '#101E29'
_LAMP = '#FFECA6'


def _surface(m, project):
    """Paint flush layers on an oriented plane, including mirrored body panels."""
    origin = project(0, 0, 0)
    normal = cross(sub(project(1, 0, 0), origin), sub(project(0, 1, 0), origin))
    reverse = sum(a*b for a, b in zip(normal, sub(project(0, 0, 1), origin))) < 0

    def draw(vertices, depth, color, mat='paint'):
        order = reversed(vertices) if reverse else vertices
        m.face((project(u, v, depth) for u, v in order), color, mat)

    return draw


def _rect(left, bottom, right, top, cut=0):
    if not cut:
        return [(left, bottom), (right, bottom), (right, top), (left, top)]
    return [(left+cut, bottom), (right-cut, bottom), (right, bottom+cut),
            (right, top-cut), (right-cut, top), (left+cut, top),
            (left, top-cut), (left, bottom+cut)]


def _cross(draw, x, y, u, depth, color):
    draw(_rect(x-u, y-3*u, x+u, y+3*u), depth, color)
    for i in (-3, 1):
        draw(_rect(x+i*u, y-u, x+(i+2)*u, y+u), depth, color)


def _hull(m, levels, color, mat='paint'):
    # Octagonal transverse sections: height, half-width, rear, front, corner cut.
    m._shell([[(x, y, -z) for x, z in _rect(-w, -front, w, -rear, cut)]
              for y, w, rear, front, cut in levels], color, mat)


def _belt(m, s):
    # Hollow belt: straight runs between two semicircular end wraps.
    cx, cy, run = s*1.08, .535, 1.67
    count = 6 if m.lod else 9
    path = [(end*run, end*sin(i*pi/count), end*cos(i*pi/count))
            for end in (1, -1) for i in range(count+1)]
    for i, (z, dz, dy) in enumerate(path):
        last_z, last_dz, last_dy = path[i-1]
        for x1, r1, x2, r2, color in ((-.34, .46, .34, .46, _SOLE),
                                       (.34, .46, .34, .372, _TIRE),
                                       (.34, .372, -.34, .372, _INK),
                                       (-.34, .372, -.34, .46, _TIRE)):
            m.face([(cx+x1, cy+last_dy*r1, last_z+last_dz*r1),
                    (cx+x1, cy+dy*r1, z+dz*r1), (cx+x2, cy+dy*r2, z+dz*r2),
                    (cx+x2, cy+last_dy*r2, last_z+last_dz*r2)], color, 'rubber')

    def shoe(z, angle, length, index):
        rot = (degrees(angle), 0, 0)
        dy, dz = cos(angle), sin(angle)
        mid, height = (.49, .09) if m.lod else (.483, .074)
        # Keep the corners of the end-wrap shoes above the flat contact patch.
        inset = .535*(1-cos(pi/(2*count))) if abs(dz) > .001 else 0
        mid -= inset
        m.box((cx, cy+mid*dy, z+mid*dz), (.739, height, length),
              _SOLE if index % 2 else '#2D3A46', 'rubber', bevel=.015, rot=rot)
        if m.lod:
            return
        # Alternating staggered grousers and the riveted outboard end of the shoe.
        hand = 1 if index % 2 else -1
        for half in (-1, 1):
            offset = hand*half*.023
            m.box((cx+half*.181, cy+(.519-inset)*dy-offset*dz, z+(.519-inset)*dz+offset*dy),
                  (.323, .032, .053), '#617583', 'steel', rot=rot)
        m.box((cx+s*.368, cy+mid*dy, z+mid*dz), (.014, .041, .077), _STEEL, 'steel', rot=rot)

    steps = 14 if m.lod else 19
    for end in (-1, 1):
        for i in range(steps):
            shoe(end*run*((2*i+1)/steps-1), 0 if end > 0 else pi, 1.68*run/steps, i)
        for i in range(count):
            shoe(end*run, (i+.5)*pi/count + (pi if end < 0 else 0), 1.25/count, i)


def _bogie(m, s):
    def wheel(z, y, back, front, radius, color, mat='paint', n=16):
        m.rod((s*back, y, z), (s*front, y, z), radius, color, mat, sides=n)

    m.box((s*.975, .603, 0), (.33, .297, 3.57), _NAVY, bevel=.06)
    m.box((s*1.171, .712, 0), (.242, .168, 3.21), _STEEL, 'steel', bevel=.045)
    for z in (-1.67, -.972, -.324, .324, .972, 1.67):
        drive = abs(z) > 1.5
        y = .535 if drive else .452
        r = .35 if drive else .296
        wheel(z, y, .795, 1.344, r, _TIRE, 'rubber', 20)
        wheel(z, y, 1.331, 1.366, r*.81, _STEEL if drive else '#40586A', 'steel')
        wheel(z, y, 1.359, 1.384, r*.623, _NAVY)
        if not drive:
            lean = .177 if abs(z) < .6 else -.177
            lever = z + (lean if z > 0 else -lean)
            m.rod((s*1.387, y, z), (s*1.387, .736, lever), .059, _STEEL, 'steel', sides=6)
            wheel(lever, .736, 1.232, 1.423, .073, _ALLOY, 'steel', 8)
        elif not m.lod:
            for i in range(12):
                a = i*tau/12
                m.box((s*1.321, y+.339*cos(a), z+.339*sin(a)), (.103, .081, .087),
                      _STEEL, 'steel', rot=(degrees(a), 0, 0))
        wheel(z, y, 1.378, 1.45, r*.414, _ORANGE if drive else _STEEL, n=12)
        wheel(z, y, 1.433, 1.473, r*.22, _GOLD if drive else _ALLOY, 'steel', 8)
        if not m.lod:
            for i in range(6):
                a = (i+.5)*tau/6
                wheel(z+r*.704*sin(a), y+r*.704*cos(a), 1.36, 1.379,
                      .018, _ALLOY, 'steel', 6)
    if not m.lod:
        for z in (-.76, .76):
            wheel(z, .796, 1.035, 1.347, .113, _TIRE, 'rubber', 12)
            wheel(z, .796, 1.338, 1.368, .069, _ALLOY, 'steel', 8)


def _chassis(m):
    _hull(m, [(.376, .605, -1.615, 1.668, .188), (.84, .893, -2.03, 2.09, .272),
              (1.218, .927, -2.09, 2.165, .272)], _NAVY)
    _hull(m, [(1.087, 1.447, -2.128, 2.11, .113), (1.215, 1.504, -2.183, 2.166, .17)], _STEEL)
    _hull(m, [(1.207, 1.509, -2.19, 2.172, .174), (1.262, 1.509, -2.19, 2.172, .174),
              (1.291, 1.474, -2.155, 2.137, .139)], _ORANGE)
    for s in (-1, 1):
        _belt(m, s)
        _bogie(m, s)
        # Rub rail and slotted step below the cab door.
        m.box((s*1.482, 1.151, .046), (.07, .097, 3.954), _NAVY, bevel=.021)
        m.box((s*1.347, 1.299, .528), (.314, .04, 1.29), _TIRE, 'rubber', bevel=.016)
        if not m.lod:
            for i in range(11):
                m.box((s*1.361, 1.32, -.052+.115*i), (.254, .016, .034), _ALLOY, 'steel')
        for end in (-1, 1):
            m.box((s*1.522, 1.153, end*1.71), (.026, .068, .269), _GOLD, 'light', bevel=.01)
        m.box((s*1.1, .894, -2.196), (.679, .485, .052), _TIRE, 'rubber', rot=(7, 0, 0))
        m.box((s*1.1, 1.083, -2.212), (.667, .069, .06), _STEEL, 'steel')
    for end in (-1, 1):
        # Crash bar, diagonal black warning tape and recessed recovery shackle.
        m.box((0, .995, end*2.174), (1.767, .279, .257), _TIRE, 'rubber', bevel=.056)
        for s in (-1, 1):
            m.box((s*.551, .996, end*2.302), (.487, .15, .027), _GOLD, bevel=.011)
            tape = _surface(m, lambda u, v, d: (s*(.551+u), .996+v, end*(2.3155+d)))
            for t in (-.17, -.034, .102):
                tape([(t-.04, -.075), (t+.024, -.075), (t+.104, .075), (t+.04, .075)], .002, _INK)
            m.box((s*.122, .96, end*2.318), (.049, .113, .179), _ALLOY, 'steel', bevel=.018)
        m.rod((-.132, .954, end*2.39), (.132, .954, end*2.39), .035, _RUST, sides=8)
        if not m.lod:
            for x in (-.43, -.215, 0, .215, .43):
                m.box((x, .63, end*1.918), (.092, .538, .074), _STEEL, 'steel',
                      bevel=.017, rot=(end*42, 0, 0))


def _window(m, draw, bottom, top, cut=.071):
    """Map the gasket, glass and sky bands into a trapezoidal opening."""
    def patch(points, depth, color, mat='glass'):
        def warp(u, v):
            a, b, y = bottom
            l, r, h = top
            return ((1-v)*(a+(b-a)*u) + v*(l+(r-l)*u), y+v*(h-y))
        draw([warp(u, v) for u, v in points], depth, color, mat)

    patch(_rect(0, 0, 1, 1, cut), .003, _INK, 'rubber')
    patch(_rect(.027, .045, .973, .955, cut*.78), .008, '#205471')
    patch([(.028, .53), (.972, .43), (.972, .88), (.904, .949),
           (.096, .949), (.028, .88)], .01, '#357D9A')
    patch([(.158, .053), (.311, .053), (.577, .949), (.424, .949)], .012, '#579EB6')
    if not m.lod:
        patch([(.35, .053), (.381, .053), (.647, .949), (.616, .949)], .013, '#8EC9D3')
        patch([(.742, .53), (.834, .53), (.949, .884), (.853, .884)], .014, '#68AEBD')
        patch([(.062, .09), (.934, .09), (.967, .135), (.967, .186),
               (.027, .277), (.027, .15)], .015, '#143A54')
        patch([(.07, .917), (.928, .917), (.901, .946), (.099, .946)], .016, '#B6EBEA')


def _cab(m):
    _hull(m, [(1.249, 1.088, -.447, 1.95, .211), (1.387, 1.15, -.48, 2.04, .248),
              (1.911, 1.15, -.48, 2.04, .248)], _ORANGE)
    # The sloped face is repeated exactly for the windshield and both corner lights.
    def front(y):
        return 2.04-.45*(y-1.89)
    _hull(m, [(1.89, 1.153, -.483, 2.04, .248),
              (2.753, 1.153, -.483, front(2.753), .248)], _IVORY)
    wind = _surface(m, lambda x, y, d: (x, y, front(y)+d))
    for s in (-1, 1):
        left, right = (-.89, -.004) if s < 0 else (.004, .89)
        _window(m, wind, (left, right, 1.937), (left, right, 2.709), .052)
        corner = _surface(m, lambda u, y, d: (s*(.905+u+d), y, front(y)-u+d))
        _window(m, corner, (.004, .244, 1.94), (.004, .244, 2.708), .047)

        # Driver's door with a fixed quarter window behind the latch.
        side = _surface(m, lambda z, y, d: (s*(1.153+d), y, z))
        _window(m, side, (.158, 1.743, 1.939), (.158, 1.396, 2.708))
        _window(m, side, (-.198, .112, 1.939), (-.198, .112, 2.708))
        side([(.125, 1.366), (1.378, 1.366), (1.736, 1.89), (.125, 1.89)], .002, _RUST)
        side([(.151, 1.387), (1.36, 1.387), (1.696, 1.874), (.151, 1.874)], .005, '#FA662F')
        side(_rect(-.218, 1.793, 1.784, 1.848), .007, _IVORY)
        _cross(side, .802, 1.594, .053, .011, _IVORY)
        for i in range(3):
            z = .99+.097*i
            side([(z, 1.473), (z+.06, 1.473), (z+.17, 1.68), (z+.11, 1.68)], .011, _GOLD)

        m.box((s*1.168, 1.706, .327), (.046, .099, .239), _RUST, bevel=.019)
        m.box((s*1.199, 1.72, .327), (.061, .051, .199), _NAVY, 'rubber', bevel=.018)
        for y in (1.506, 1.751):
            m.box((s*1.173, y, 1.366+.69*(y-1.366)), (.059, .059, .158), _ALLOY, 'steel', bevel=.014)
        if not m.lod:
            for y in (1.492, 1.772):
                m.rod((s*1.139, y, -.065), (s*1.238, y, -.065), .022, _NAVY, sides=8)
            m.rod((s*1.238, 1.472, -.065), (s*1.238, 1.792, -.065), .024, _ALLOY, 'steel', sides=8)

        # Heated mirrors with amber turn repeaters and two tubular stays.
        for y, rise in ((1.86, .245), (2.385, -.13)):
            m.rod((s*1.138, y, 1.453), (s*1.411, y+rise, 1.366), .023, _NAVY, sides=8)
        m.box((s*1.437, 2.178, 1.365), (.217, .369, .122), _NAVY, 'rubber', bevel=.044)
        m.box((s*1.437, 2.178, 1.305), (.174, .302, .016), '#80BBCC', 'glass', bevel=.007)
        m.box((s*1.437, 2.216, 1.425), (.162, .046, .018), _GOLD, 'light', bevel=.008)

        # Parallel blades rake across the reflection. Keep both clear of the glass.
        x = .446*s
        def wiper(u, y, d):
            return x+u, y, front(y)+d
        m.rod(wiper(-.294, 1.941, -.016), wiper(-.294, 1.941, .052), .04, _INK, sides=8)
        m.rod(wiper(-.294, 1.94, .048), wiper(.059, 2.194, .048), .017, _INK, sides=6)
        m.rod(wiper(.186, 2.018, .038), wiper(-.114, 2.43, .038), .021, _TIRE, 'rubber', sides=6)
    m.rod((0, 1.908, 2.041), (0, 2.733, front(2.733)+.012), .026, _NAVY, sides=8)
    rear = _surface(m, lambda x, y, d: (x, y, -.483-d))
    _window(m, rear, (-.814, .814, 2.059), (-.814, .814, 2.657))


def _nose(m):
    _hull(m, [(1.303, 1.084, 1.764, 2.081, .123), (1.42, 1.159, 1.748, 2.254, .16),
              (1.732, 1.159, 1.748, 2.254, .16), (1.881, 1.023, 1.766, 2.062, .119)], _ORANGE)
    m.box((0, 1.554, 2.247), (1.246, .353, .091), _NAVY, bevel=.039)
    m.box((0, 1.552, 2.29), (1.13, .276, .028), _INK, 'rubber', bevel=.013)
    for i in range(4):
        m.box((0, 1.445+i*.069, 2.306), (1.075, .026, .043), _STEEL, 'steel', rot=(-12, 0, 0))
    m.box((0, 1.555, 2.339), (.307, .307, .052), _IVORY, bevel=.023)
    _cross(_surface(m, lambda x, y, d: (x, y, 2.365+d)), 0, 1.555, .038, .002, _ORANGE)
    for s in (-1, 1):
        x = s*.833
        m.box((x, 1.566, 2.258), (.383, .369, .111), _RUST, bevel=.048)
        for z1, z2, r, color, mat in ((2.272, 2.331, .168, _NAVY, 'paint'),
                                        (2.322, 2.352, .139, _ALLOY, 'steel'),
                                        (2.343, 2.37, .116, _LAMP, 'light')):
            m.rod((x, 1.566, z1), (x, 1.566, z2), r, color, mat, sides=12)
        m.box((s*1.158, 1.59, 1.913), (.026, .104, .213), _GOLD, 'light', bevel=.011)
        if not m.lod:
            for dx in (-.061, .061):
                m.rod((x+dx, 1.444, 2.377), (x+dx, 1.687, 2.377), .009, _NAVY, sides=6)
                for y in (1.444, 1.687):
                    m.rod((x+dx, y, 2.342), (x+dx, y, 2.382), .011, _NAVY, sides=6)
            m.box((s*.752, 1.806, 2.174), (.504, .027, .117), _IVORY, rot=(38, 0, 0))


def _roof(m):
    _hull(m, [(2.731, 1.177, -.518, 1.713, .213), (2.782, 1.239, -.57, 1.799, .26)], _NAVY)
    _hull(m, [(2.776, 1.253, -.582, 1.811, .271), (2.841, 1.253, -.582, 1.811, .271),
              (2.93, 1.087, -.449, 1.632, .189)], _ORANGE)
    # White escape hatch with a rescue marking visible from above.
    m.box((0, 2.936, .474), (1.131, .067, 1.137), _NAVY, 'rubber', bevel=.027)
    m.box((0, 2.974, .474), (1.059, .067, 1.064), _IVORY, bevel=.03)
    _cross(_surface(m, lambda x, z, d: (x, 3.0075+d, .474+z)), 0, 0, .125, .002, _ORANGE)
    for s in (-1, 1):
        x = s*.939
        for z in (-.151, 1.102):
            m.box((x, 2.969, z), (.147, .12, .125), _NAVY, bevel=.022)
        m.rod((x, 3.014, -.252), (x, 3.014, 1.207), .035, _ALLOY, 'steel', sides=8)
        m.box((s*.689, 2.979, 1.465), (.504, .197, .268), _NAVY, bevel=.057)
        m.box((s*.689, 2.991, 1.597), (.426, .111, .032), '#DDF8F5', 'light', bevel=.013)
        if not m.lod:
            for i in (-1, 0, 1):
                m.box((s*.689+.103*i, 2.99, 1.616), (.019, .135, .015), _STEEL, 'steel')
            for z in (.048, .901):
                m.box((s*.543, 2.995, z), (.142, .046, .128), _STEEL, 'steel', bevel=.019)

    # Amber roof light and spring-loaded whip, set to opposite sides of the hatch.
    m.rod((.715, 2.89, -.217), (.715, 3.008, -.217), .147, _NAVY, sides=12)
    m.loft([(.715, 2.992, -.217, .122, .122), (.715, 3.136, -.217, .107, .107),
            (.715, 3.17, -.217, .082, .082)], '#FF9A25', 'light')
    m.rod((-.743, 2.895, -.231), (-.743, 3.084, -.231), .063, _NAVY, sides=10)
    m.rod((-.743, 3.056, -.231), (-.743, 3.573, -.444), .017, _ALLOY, 'steel', end=.009, sides=7)
    m.rod((-.743, 3.527, -.425), (-.743, 3.579, -.447), .019, _GOLD, sides=7)
    if not m.lod:
        for i in range(4):
            y = 2.965+.029*i
            m.rod((-.743, y, -.231), (-.743, y+.014, -.231), .068, _STEEL, 'steel', sides=10)


def _shovel(m):
    # Stored outside the load rails, with a folded aluminium scoop and D-grip.
    x, y = 1.375, 1.731
    m.rod((x, y, -1.759), (x, y, -.77), .036, '#CE8741', 'wood', sides=8)
    for z in (-1.511, -.962):
        m.box((1.321, y, z), (.168, .128, .069), _NAVY, bevel=.021)
        m.box((1.411, y, z), (.036, .103, .055), _GOLD, bevel=.016)
    for s in (-1, 1):
        m.rod((x, y+s*.025, -.793), (x, y+s*.108, -.642), .023, _ALLOY, 'steel', sides=7)
    m.rod((x, y-.121, -.642), (x, y+.121, -.642), .033, _GOLD, sides=8)
    m.box((x, y, -1.887), (.047, .332, .398), _ALLOY, 'steel', bevel=.021)
    for s in (-1, 1):
        m.box((x+.029, y+s*.171, -1.907), (.084, .025, .348), _STEEL, 'steel', rot=(0, 0, -s*25))
    m.rod((x+.014, y, -1.982), (x, y, -1.621), .021, _STEEL, 'steel', end=.054, sides=8)


def _bed(m):
    _hull(m, [(1.281, 1.108, -1.296, -.464, .096), (1.918, 1.108, -1.296, -.464, .096),
              (1.998, 1.017, -1.221, -.523, .096)], _RUST)
    m.box((0, 1.998, -.882), (2.112, .076, .751), _ORANGE, bevel=.037)
    for s in (-1, 1):
        m.box((s*1.109, 1.674, -.864), (.056, .397, .522), _INK, bevel=.024)
        for i in range(5):
            m.box((s*1.147, 1.525+i*.074, -.864), (.063, .037, .486), _STEEL, 'steel', rot=(0, 0, s*24))
        # Tubular rack and armoured tail lamps.
        for z in (-2.049, -1.345, -.728):
            m.rod((s*1.223, 1.269, z), (s*1.223, 1.762, z), .037, _NAVY, sides=8)
        m.rod((s*1.223, 1.721, -2.072), (s*1.223, 1.721, -.697), .046, _ALLOY, 'steel', sides=8)
        m.box((s*1.026, 1.369, -2.144), (.493, .184, .119), _NAVY, bevel=.028)
        m.box((s*1.127, 1.373, -2.206), (.197, .108, .032), '#FF412A', 'light', bevel=.013)
        m.box((s*.907, 1.373, -2.206), (.15, .108, .032), _GOLD, 'light', bevel=.013)
    m.rod((-1.227, 1.553, -2.094), (1.227, 1.553, -2.094), .044, _NAVY, sides=8)
    _shovel(m)
    # Insulated exhaust riser on the opposite flank.
    m.rod((-.938, 1.966, -.806), (-.938, 2.581, -.806), .079, _INK, 'steel', sides=10)
    m.rod((-.938, 2.104, -.806), (-.938, 2.492, -.806), .11, _ALLOY, 'steel', sides=10)
    m.rod((-.938, 2.548, -.806), (-.938, 2.654, -.969), .085, _TIRE, 'steel', sides=10)
    if not m.lod:
        for i in range(4):
            y = 2.14+.092*i
            m.rod((-.938, y, -.806), (-.938, y+.027, -.806), .114, _STEEL, 'steel', sides=10)

    # Fuel cans with pressed ribs and grab cut-outs.
    for x, color in ((-.904, _ORANGE), (-.485, _GOLD)):
        m.box((x, 1.649, -1.686), (.393, .721, .608), color, bevel=.066)
        m.box((x, 2.109, -1.743), (.127, .077, .357), color, bevel=.024)
        for z in (-1.606, -1.88):
            m.box((x, 2.035, z), (.124, .121, .081), color, bevel=.022)
        m.rod((x, 1.998, -1.476), (x, 2.095, -1.476), .077, _NAVY, sides=8)
        if not m.lod:
            for a in (-29, 29):
                m.box((x, 1.732, -1.988+.0001*a), (.046, .467, .029), _RUST, bevel=.012, rot=(0, 0, a))

    # Water-tight field trunk and an olive canvas roll cinched to its lid.
    m.box((.456, 1.539, -1.717), (1.329, .534, .703), _NAVY, bevel=.071)
    m.box((.456, 1.784, -1.717), (1.354, .158, .715), _STEEL, bevel=.049)
    m.rod((-.144, 2.048, -1.72), (1.043, 2.048, -1.72), .223, '#759281', 'fabric', sides=14)
    for x in (.037, .873):
        m.rod((x-.044, 2.048, -1.72), (x+.044, 2.048, -1.72), .234, _TIRE, 'fabric', sides=14)
        m.box((x, 1.965, -1.923), (.098, .254, .034), _TIRE, 'fabric', rot=(27, 0, 0))
        m.box((x, 1.809, -1.988), (.106, .207, .212), _TIRE, 'fabric')
        m.box((x, 1.755, -2.086), (.134, .143, .057), _GOLD, bevel=.018)
    if not m.lod:
        for i in range(3):
            m.rod((1.039+i*.008, 2.048, -1.72), (1.05+i*.008, 2.048, -1.72),
                  .171-i*.052, '#9EAF8D' if i % 2 == 0 else '#567162', 'fabric', sides=14)
        m.box((.453, 1.685, -2.083), (.418, .068, .059), _ALLOY, 'steel', bevel=.024)


def crawler(m):
    _chassis(m)
    _cab(m)
    _nose(m)
    _roof(m)
    _bed(m)


def _channel(m, draw):
    """Backlit channel 07, received power bars and battery state."""
    cyan = '#9FF9EC'
    draw(_rect(-36, 133, 36, 173, 3), 38.2, '#123749', 'glass')
    draw([(-36, 151), (36, 157), (36, 170), (33, 173), (-33, 173), (-36, 170)],
         38.35, '#20546A', 'glass')
    for left, active in ((-7, (0, 1, 2, 3, 4, 5)), (14, (0, 1, 2))):
        for i, bounds in enumerate(((2, 165, 14, 168), (13, 154, 16, 164),
                                    (13, 142, 16, 152), (2, 138, 14, 141),
                                    (0, 142, 3, 152), (0, 154, 3, 164), (2, 151.5, 14, 154.5))):
            if m.lod and i not in active:
                continue
            a, b, c, d = bounds
            draw(_rect(left+a, b, left+c, d, 0 if m.lod else .8), 38.56,
                 cyan if i in active else '#2D606E', 'light' if i in active else 'glass')
    for i in range(4):
        x = -31+4*i
        draw(_rect(x, 139, x+2.7, 143+3*i), 38.59, cyan, 'light')
    if not m.lod:
        draw(_rect(-31, 160, -17, 168, 1), 38.52, cyan, 'light')
        draw(_rect(-29.8, 161.2, -18.2, 166.8), 38.65, '#143548', 'glass')
        draw(_rect(-17, 162, -15, 166), 38.52, cyan, 'light')
        for i in range(2):
            draw(_rect(-29+i*3.6, 162, -26.3+i*3.6, 166), 38.79, _GOLD, 'light')


def _lanyard(m):
    # A continuous fabric wrist loop, leaning out from the captive swivel.
    count = 12 if m.lod else 26
    section = [(-2, -5), (2, -5), (2, 5), (-2, 5)] if m.lod else [
        (-2, -5), (2, -5), (2, 3), (2, 6), (2, 8), (-2, 8), (-2, 6), (-2, 3)]
    def ring(i):
        a = tau*i/count
        return [((95-24*sin(a)+(18+r)*cos(a))*.001,
                 (84+(72+r)*sin(a))*.001, z*.001) for r, z in section]

    last = ring(count-1)
    for i in range(count):
        current = ring(i)
        for j in range(len(section)):
            color = _GOLD if not m.lod and j in (3, 7) else _NAVY
            m.face([last[j-1], current[j-1], current[j], last[j]], color, 'fabric')
        last = current


def radio(m):
    def mm(p):
        return tuple(v*.001 for v in p)

    def block(p, size, color, mat='paint', bevel=0, rot=(0, 0, 0)):
        m.box(mm(p), mm(size), color, mat, bevel=bevel*.001, rot=rot)

    def pin(a, b, r, color, mat='steel', sides=10):
        m.rod(mm(a), mm(b), r*.001, color, mat, sides=sides)

    front = _surface(m, lambda x, y, d: mm((x, y, d)))
    # Splash-proof two-piece case with replaceable rubber boots.
    block((0, 105, 0), (102, 195, 58), _NAVY, bevel=10)
    block((0, 106, 23), (97, 191, 19), _ORANGE, bevel=8)
    block((0, 10, 0), (108, 20, 66), _TIRE, 'rubber', 7)
    block((0, 198, -1), (107, 21, 62), _SOLE, 'rubber', 7)
    for s in (-1, 1):
        block((s*50, 114, 2), (10, 132, 43), _TIRE, 'rubber', 4)
        if not m.lod:
            for y in (26, 190):
                x = s*37
                pin((x, y, 31), (x, y, 33.7), 3.4, _ALLOY, sides=8)
                block((x, y, 33.8), (4, 1, .6), _NAVY, rot=(0, 0, 32))
    # Recessed display and a lit receive indicator.
    block((0, 153, 33), (86, 54, 10), _TIRE, 'rubber', 4)
    _channel(m, front)
    block((23, 190, 33), (12, 5.5, 3), '#8DFFBF', 'light', 1)
    for i in range(3):
        x = -27+i*6
        front([(x, 186), (x+4, 186), (x+8, 193), (x+4, 193)], 32.8, _IVORY)
    # A guarded call key and a tactile pair of up/down keys.
    for s in (-1, 1):
        x = s*29
        block((x, 104, 34), (23, 25, 9), _NAVY, 'rubber', 4)
        block((x, 104, 39), (17, 18, 6), _STEEL, 'rubber', 2)
        front([(x-5*s, 104-3*s), (x+5*s, 104-3*s), (x, 104+4*s)], 42.2, _IVORY)
    pin((0, 104, 32), (0, 104, 39), 15, _NAVY, 'rubber', 16)
    pin((0, 104, 38), (0, 104, 43), 11.6, _GOLD, 'paint', 16)
    _cross(front, 0, 104, 2.3, 43.25, _INK)
    # Slotted speaker grille, three recessed microphone holes and fleet stripe.
    block((0, 57, 32), (79, 50, 7), _RUST, bevel=3)
    for i in range(-2, 3):
        w = 65-5*abs(i)
        y = 57+9*i
        block((0, y, 35.5), (w, 5.6, 3), _INK, 'rubber', 1.4)
        if not m.lod:
            block((0, y+1.3, 37), (w-5, 1.1, 1), _STEEL, 'steel')
    for x in (-6, 0, 6):
        pin((x, 26, 32), (x, 26, 33.3), 1.65, _INK, 'rubber', 7)
    block((0, 9, 32.9), (49, 3.6, 1.5), _GOLD, bevel=.6)

    # Rubber push-to-talk, waterproof headphone cover and cradle connections.
    block((55.5, 129, 1), (8, 65, 35), _RUST, bevel=3.5)
    block((59.5, 129, 1), (8, 54, 27), _GOLD, 'rubber', 3.5)
    block((-55, 139, 0), (7, 54, 33), _SOLE, 'rubber', 3)
    for y in (121, 147):
        pin((-58, y, 0), (-60, y, 0), 7, _INK, 'rubber', 10)
    for y in (52, 67, 82):
        pin((49, y, 1), (56.5, y, 1), 4.6, '#EFB452', sides=8)
    if not m.lod:
        for i in range(5):
            block((63, 111+i*9, 1), (1.9, 3.2, 19), '#CE771C', 'rubber', .8)
        for i in range(6):
            block((-55, 55+i*8, 0), (3, 3.4, 33), _SOLE, 'rubber', 1.2)

    # Rear battery, spring clip with rolled lip and bright release catch.
    block((0, 82, -29), (86, 132, 17), _SOLE, 'rubber', 7)
    block((0, 155, -29), (44, 13, 6), _ORANGE, bevel=2)
    block((0, 177, -32), (42, 23, 15), _TIRE, 'rubber', 5)
    pin((-22, 176, -40), (22, 176, -40), 6, _ALLOY)
    block((0, 123, -43), (26, 110, 6), _STEEL, 'steel', 2.5)
    block((0, 67, -44.8), (25, 12, 5), _STEEL, 'steel', 2, (-26, 0, 0))
    if not m.lod:
        block((0, 124, -46), (10, 77, 2), _ALLOY, 'steel', .8)
        for s in (-1, 1):
            block((s*31, 86, -37), (6, 90, 4), _NAVY, 'rubber', 1.6)
            pin((s*35, 180, -28), (s*35, 180, -31), 3.9, _ALLOY, sides=8)
        _cross(_surface(m, lambda x, y, d: mm((x, y, -d))), 0, 42, 3.5, 37.8, _IVORY)

    # Metal telescopic mast, rubber strain relief and a knurled channel selector.
    for y0, y1, r, color, mat in ((205, 219, 14, _INK, 'rubber'), (218, 228, 11, _ALLOY, 'steel'),
                                  (227, 249, 8, _TIRE, 'rubber'), (248, 295, 4.4, _ALLOY, 'steel'),
                                  (293, 300, 5, _STEEL, 'steel'), (299, 354, 2.75, '#DAE6E5', 'steel'),
                                  (352, 360, 4.3, _ORANGE, 'paint')):
        pin((-29, y0, 0), (-29, y1, 0), r, color, mat, 12)
    pin((27, 207, 0), (27, 215, 0), 17, _GOLD, 'paint', 16)
    pin((27, 214, 0), (27, 235, 0), 14, _TIRE, 'rubber', 16)
    block((27, 235, 7), (3, 1.2, 11), _IVORY, bevel=.5)
    if not m.lod:
        for i in range(4):
            pin((-29, 230+i*5, 0), (-29, 232+i*5, 0), 9.2, _SOLE, 'rubber', 12)
        for i in range(12):
            a = tau*i/12
            block((27+14*sin(a), 224, 14*cos(a)), (3, 16, 2.6), _SOLE, 'rubber', 1, (0, degrees(a), 0))
    pin((47, 184, 0), (62, 184, 0), 6, _ALLOY, sides=8)
    pin((61, 184, 0), (69, 160, 0), 3, _INK, 'fabric', 8)
    block((69, 158, 1), (23, 15, 17), _ORANGE, bevel=4, rot=(0, 0, 10))
    _lanyard(m)
