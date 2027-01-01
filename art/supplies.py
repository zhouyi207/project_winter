"""Grounded supply pickups. Keep the printed lid graphics intact at both LODs."""

from basecamp import FROST, GOLD, INK, ORANGE, PETROL, RUBBER, RUST, SILVER, STEEL
from geometry import transform


YELLOW = '#FFE66A'
CREAM = '#FFF1BC'


def wood(m):
    # Oblique saw cuts expose the end grain from above, even on the bottom logs.
    profile = [(-.068, -.039), (-.027, -.073), (.028, -.076), (.062, -.046),
               (.072, .012), (.056, .055), (.011, .079), (-.042, .064), (-.068, .032)]
    bark = ('#58291E', '#743521', '#994628', '#6A3223', '#A64E2B',
            '#C06A35', '#813923', '#5F2B22', '#8D4228')
    for n, (pos, yaw, length) in enumerate([
            ((-.024, .068, -.083), -4, .209), ((.018, .068, .079), -5, .201),
            ((.002, .193, .003), 17, .183)]):
        at = transform(pos, (0, yaw, 0))

        def cut(s, y, z, lift=0):
            return at((s*(length-.44*y+lift), y, z))

        # Tapered bark scales and split fibres follow the face, not the world axes.
        def grain(i, u, v):
            a, b = profile[i-1], profile[i]
            y, z = (p+(q-p)*u for p, q in zip(a, b))
            return at(((length-.44*y)*v, y*1.018, z*1.018))

        left, right = [[cut(s, y, z) for y, z in profile] for s in (-1, 1)]
        for i, color in enumerate(bark):
            if n < 2 and i in (4, 5):
                color = '#F6B55F' if i == 4 else '#DB803B'
            m.face((left[i-1], left[i], right[i], right[i-1]), color, 'wood')
            if m.lod or not 2 <= i <= 6:
                continue

            shade = '#AD5326' if n < 2 and i in (4, 5) else '#512820'
            side = 1 if (i+n) % 2 else -1
            for patch, pigment in [
                    (((.12, -.88), (.4, -.52), (.3, .42), (.21, -.12)), shade),
                    (((.61, -.38), (.8, .47), (.69, .93)), '#E18A48')]:
                m.face([grain(i, u, v*side) for u, v in patch[::side]], pigment, 'wood')

        for s, outer in ((-1, left[::-1]), (1, right)):
            rings = ((.86, '#52281E'), (.57, '#FFCF7C'), (.43, '#BE672E'))
            if not m.lod:
                rings += ((.26, '#FFBA59'), (.17, '#B95A25'))
            for scale, color in rings:
                inner = [cut(s, y*scale+.008*(1-scale), z*scale-.009*(1-scale))
                         for y, z in profile[::s]]
                m._shell([outer, inner], color, 'wood', caps=False)
                outer = inner
            m.face(outer, '#FFE29C', 'wood')
            if not m.lod:
                check = ((-.027, -.053), (.003, -.016), (-.036, -.047))
                m.face([cut(s, y, z, .001) for y, z in check[::s]], '#73341E', 'wood')

        if n == 2:
            # A snapped branch on the unpeeled upper log.
            root, tip = at((-.054, .026, .029)), at((-.066, .056, .083))
            m.rod(root, tip, .038, '#743521', 'wood', end=.027, sides=8)
            m.rod(tip, at((-.067, .059, .088)), .024, '#FFBE62', 'wood', end=.021, sides=8)


def _veined_rock(m, size, yaw, shades, vein):
    # Successive cross sections from back to front. The break changes width
    # and direction at the ridge. Its faces share edges with the two banks.
    at = transform((0, 0, 0), (0, yaw, 0))
    w, h, d = size
    rows = []
    for left, (x, y, z, gap), right in (
            ((-.74, .37, -.61), (-.43, .56, -.91, .04), (.27, .41, -.81)),
            ((-.89, .59, -.19), (-.29, 1, -.42, .085), (.76, .68, -.52)),
            ((-.82, .48, .32), (.16, .91, -.03, .052), (.93, .34, .03)),
            ((-.49, .35, .76), (.06, .82, .18, .087), (.69, .51, .57)),
            ((-.12, .27, .91), (.41, .47, .8, .036), (.56, .29, .71))):
        row = (left, (x-gap, y, z), (x+gap*.32, y-.026, z), (x+gap, y, z), right)
        rows.append([at((a*w, b*h, c*d)) for a, b, c in row])

    dark, shadow, body, blue, light = shades
    for a, b, colors in zip(rows, rows[1:], (
            (body, blue, shadow, body), (light, blue, body, shadow),
            (shadow, body, light, blue), (body, shadow, blue, body))):
        for i, (c1, c2) in enumerate(((colors[0], colors[1]), (vein[0], vein[0]),
                                      (vein[1], vein[1]), (colors[2], colors[3]))):
            m.face((a[i], b[i], b[i+1]), c1, 'stone')
            m.face((a[i], b[i+1], a[i+1]), c2, 'stone')

    rim = [r[0] for r in rows[:-1]] + rows[-1] + [r[-1] for r in rows[-2:0:-1]] + rows[0][:0:-1]
    base = [(x*.84, 0, z*.84) for x, _, z in rim]
    m._shell([[(0, 0, 0)], base], dark, 'stone', caps=False)
    if not m.lod:
        foot = [(x*1.06, y*.35, z*1.06) for x, y, z in rim]
        m._shell([base, foot], dark, 'stone', caps=False)
        base = foot
    for i in range(len(rim)):
        color = (shadow, body, shadow, dark)[i % 4]
        m.face((base[i-1], base[i], rim[i]), color, 'stone')
        m.face((base[i-1], rim[i], rim[i-1]), color, 'stone')


def _spur(m, x, z, width, height, yaw, shades):
    # Wedged into the parent rock, never scattered around a thrown projectile.
    at = transform((x, .004, z), (0, yaw, 0))
    dark, shadow, body, blue, light = shades
    edge = [(-.94, .21, .12), (-.42, .47, .73), (.71, .35, .52),
            (.89, .48, -.21), (.11, .58, -.78), (-.78, .35, -.54)]
    rim = [at((u*width, v*height, w*width)) for u, v, w in edge]
    base = [at((u*width*.8, 0, w*width*.8)) for u, _, w in edge]
    m.face(reversed(base), dark, 'stone')
    if not m.lod:
        foot = [at((u*width, .12*height, w*width)) for u, _, w in edge]
        m._shell([base, foot], dark, 'stone', caps=False)
        base = foot
    m._shell([base, rim], shadow, 'stone', caps=False)
    a = at((-.49*width, height, -.13*width))
    b = at((.54*width, .76*height, .09*width))
    for i, color in enumerate((shadow, body, blue, light, shadow, body)):
        m.face((rim[i-1], rim[i], a if i in (0, 1, 5) else b), color, 'stone')
    m.face((a, rim[1], b), blue, 'stone')
    m.face((b, rim[4], a), light, 'stone')


def stone(m):
    slate = ('#202D3D', '#344354', '#47596B', '#697F94', '#91A8B4')
    _veined_rock(m, (.197, .206, .161), -12, slate, ('#F3E6BC', '#9EB3B4'))
    _spur(m, -.124, .096, .092, .119, -28, slate)
    _spur(m, .119, -.098, .086, .141, 48, slate)


def _bolt(m, at, scale=1):
    # Split the two re-entrant corners of the flash into convex ink patches.
    points = [at((x*scale, y*scale, 0)) for x, y in (
        (.006, .15), (-.116, -.022), (-.018, -.022), (-.04, -.15),
        (.116, .03), (.019, .03), (.067, .15))]
    for patch in ((0, 1, 2, 5), (0, 5, 6), (2, 3, 4, 5)):
        m.face([points[i] for i in patch], YELLOW)


def cell(m):
    # Enamel shell, yellow seals and a recessed charge display on the front.
    m.box((0, .119, 0), (.532, .212, .352), PETROL, bevel=.022)
    for y, h in ((.038, .038), (.219, .046)):
        m.box((0, y, 0), (.54, h, .36), GOLD, bevel=.011)
    m.box((0, .244, 0), (.316, .026, .344), INK, bevel=.009)
    _bolt(m, transform((0, .259, 0), (-90, 0, 0)))
    m.box((0, .126, .175), (.286, .115, .018), STEEL, bevel=.008)
    m.box((0, .126, .184), (.267, .097, .01), INK, bevel=.004)
    _bolt(m, transform((-.094, .126, .191), (0, 0, 0)), .27)
    for i in range(4):
        m.box((-.039+.044*i, .126, .19), (.031, .059, .006),
              '#65FACC' if i < 3 else '#365569')

    for s in (-1, 1):
        # Continuous octagonal shock bands also form the feet. Keep their cut
        # corners in the distance mesh, where box bevels disappear.
        x = .2*s
        band = [(0, -.151), (.043, -.194), (.221, -.194), (.264, -.151),
                (.264, .151), (.221, .194), (.043, .194), (0, .151)]
        m._shell([[(edge, y, z) for y, z in band] for edge in (x-.038, x+.038)],
                 RUBBER, 'rubber')
        for end in (-1, 1):
            m.box((x, .13, .194*end), (.063, .078, .013), STEEL, 'steel', bevel=.006)
            m.box((x, .13, .201*end), (.044, .039, .009), GOLD, bevel=.004)

        # Insulated collars and opposite polarity stamps on the terminal posts.
        z = -.105
        m.rod((x, .26, z), (x, .287, z), .048, '#F34829' if s > 0 else STEEL, sides=12)
        m.rod((x, .285, z), (x, .321, z), .033, SILVER, 'steel', sides=8)
        m.box((x, .321, z), (.037, .003, .009), INK)
        if s > 0:
            m.box((x, .321, z), (.009, .004, .037), INK)
        if not m.lod:
            m.rod((x, .291, z), (x, .301, z), .039, STEEL, 'steel', sides=12)
            for i in range(5):
                m.box((x, .265, -.018+.03*i), (.057, .009, .014), PETROL, bevel=.003)
            for offset in (-.042, .131):
                m.rod((x, .255, offset), (x, .268, offset), .01, SILVER, 'steel', sides=6)
            for i in range(5):
                m.box((.266*s, .127, .047*(i-2)), (.008, .105, .019), INK, rot=(14, 0, 0))


def _wheat(m):
    # The print follows the sloping face of the pouch, facing +Y and +Z.
    def print_patch(points, color, lift):
        m.face([(x, .202+.23*y+lift, -y) for x, y in points], color)

    for w, h, color, lift in ((.151, .117, GOLD, .001), (.142, .108, '#C63519', .002)):
        print_patch([(-w+.024, -h), (w-.024, -h), (w, -h+.024), (w, h-.024),
                     (w-.024, h), (-w+.024, h), (-w, h-.024), (-w, -h+.024)], color, lift)
    print_patch([(-.011, -.093), (.011, -.093), (.011, .04), (-.011, .04)], CREAM, .004)
    print_patch([(0, .019), (.021, .059), (0, .097), (-.021, .059)], CREAM, .005)
    for y in (-.059, .003):
        grain = [(.009, y), (.067, y+.013), (.109, y+.062), (.05, y+.052), (.009, y+.024)]
        print_patch(grain, CREAM, .005)
        print_patch([(-x, v) for x, v in reversed(grain)], CREAM, .005)


def meal(m):
    # Pillow pack, pinched into a folded gusset on each side. Sections run
    # from back to front; each coloured strip spans a crease in the foil.
    def section(z, base, top, width):
        side = [(.156, 0), (width-.041, .12), (width-.025, .415), (width, .5),
                (width-.023, .585), (width-.044, .89), (.156, 1)]
        loop = side + [(-x, v) for x, v in reversed(side)]
        return [(x, base+(top-base)*v, z) for x, v in loop]

    def seal(z):
        y = .099-.21*z
        return section(z, y-.008, y+.008, .249)

    rows = [seal(-.178)]
    for z in ((-.122, .122) if m.lod else (-.122, 0, .122)):
        rows.append(section(z, 0, .202-.23*z, .258 if z else .265))
    rows.append(seal(.178))
    shades = (RUST, '#D4401C', RUST, '#FF9036', '#B63318', '#F54B20', ORANGE)
    for a, b in zip(rows, rows[1:]):
        for i, color in enumerate((*shades, '#EF491D', *reversed(shades[1:]))):
            # Individual triangles catch the alternating highlights at the folds.
            m.face((a[i-1], a[i], b[i]), color)
            m.face((a[i-1], b[i], b[i-1]), color)
    _wheat(m)

    for s in (-1, 1):
        y = .099-.21*s*.178
        m.box((0, y, s*.19), (.524, .027, .043), GOLD, bevel=.005)
        m.box((0, y+.006, s*.21), (.54, .022, .018), SILVER, 'steel', bevel=.006)
        if not m.lod:
            # Pressed teeth across the heat seal and a turned-back foil lip.
            m.box((0, y+.016, s*.213), (.526, .008, .009), FROST, 'steel', bevel=.003)
            for i in range(-12, 13):
                x, z = i*.02, s*.19
                tooth = [(x+dx, y+.013, z+dz) for dx, dz in
                         ((-.007, .015), (.007, .015), (.007, -.015), (-.007, -.015))]
                m._shell([tooth, [(x, y+.018, z)]], CREAM, 'paint', caps=False)
