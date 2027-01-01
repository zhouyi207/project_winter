"""Field tools in metres, Y up, broad faces towards +Z. Hand tools pivot at the grip."""

from math import cos, sin, tau

from basecamp import (FROST, GOLD, INK, OAK, ORANGE, PETROL, RUBBER, RUST, SILVER, STEEL,
                      _mark, _stripes, _trail)
from geometry import transform


EDGE = '#DCEAEC'
FORGED = '#354F63'
ASH = '#CC8950'


def _pin(m, x, y, half, radius):
    """Flanged pin through both cheeks, inset hex socket on each end."""
    m.rod((x, y, -half), (x, y, half), radius, SILVER, 'steel')
    if not m.lod:
        for s in (-1, 1):
            m.rod((x, y, s*half), (x, y, s*(half+.001)), radius*.52, INK, 'steel', sides=6)


def _haft(m, height, offset, color):
    # Oval section locates the cutting edge even through a thick glove.
    m.loft([(-.014, -.113, 0, .033, .025), (0, -.033, 0, .028, .022),
            (0, .12, 0, .026, .021), (-.006, height*.53, 0, .024, .019),
            (offset, height-.105, 0, .031, .024), (offset, height, 0, .027, .02)],
           ASH, 'wood', sides=14)
    m.loft([(-.018, -.129, 0, .033, .026), (-.015, -.117, 0, .04, .03),
            (-.012, -.088, 0, .037, .029), (0, -.055, 0, .032, .025),
            (0, .106, 0, .031, .024), (0, .123, 0, .035, .027)], RUBBER, 'rubber')
    m.loft([(0, .119, 0, .036, .028), (0, .134, 0, .036, .028),
            (0, .144, 0, .03, .024)], color)
    m.loft([(-.017, -.123, 0, .039, .031), (-.015, -.108, 0, .042, .032)], color)
    _pin(m, -.013, -.094, .03, .009)
    if not m.lod:
        for i in range(9):
            y = -.052+i*.019
            m.loft([(0, y, 0, .033, .026), (0, y+.005, 0, .033, .026)], PETROL, 'rubber')
        for i in range(3):
            y = height-.241+i*.018
            x = -.006+(offset+.006)*(y-height*.53)/(height*.47-.105)
            m.loft([(x, y, 0, .031, .024), (x, y+.009, 0, .031, .024)], OAK, 'wood')
    _trail(m, [(-.013, -.095, .029), (-.052, -.147, .039), (-.087, -.184, .02),
               (-.103, -.182, 0), (-.085, -.142, -.024), (-.013, -.095, -.03)],
           .004, color, 'fabric')


def _forge(m, stations):
    """Chamfered cross sections along X. Each station sets the next facet's finish."""
    previous = None
    for x, low, high, half, color in stations:
        inset = (high-low)*.16
        ring = [(x, y, half*z) for y, z in [(low, -.56), (low+inset, -1), (high-inset, -1),
                (high, -.56), (high, .56), (high-inset, 1), (low+inset, 1), (low, .56)]]
        if previous is None:
            m.face(reversed(ring), color, 'steel')
        else:
            m._shell([previous, ring], color, 'steel', caps=False)
        previous = ring
    m.face(ring, color, 'steel')


def axe(m):
    _haft(m, .486, .012, ORANGE)
    # A squared hammer poll and a low beard, with a separate polished grind.
    _forge(m, [(-.105, .412, .484, .027, SILVER), (-.094, .406, .49, .032, STEEL),
               (-.048, .41, .489, .03, FORGED), (.047, .398, .493, .037, PETROL),
               (.097, .383, .5, .027, FORGED), (.149, .314, .518, .017, FORGED),
               (.174, .3, .522, .011, STEEL), (.206, .292, .526, .0012, EDGE)])
    m.box((.006, .448, 0), (.093, .099, .086), ORANGE, bevel=.009)
    m.box((.006, .499, 0), (.062, .009, .047), OAK, 'wood', bevel=.003)
    m.box((.006, .504, 0), (.043, .004, .008), SILVER, 'steel')
    m.loft([(.01, .329, 0, .033, .026), (.012, .35, 0, .036, .03),
            (.012, .414, 0, .038, .032)], PETROL, 'rubber')
    m.loft([(.011, .345, 0, .037, .031), (.011, .357, 0, .037, .031)], GOLD)
    _pin(m, .006, .377, .033, .0075)
    if not m.lod:
        for yaw, s in ((0, 1), (180, -1)):
            _mark(m, transform((.006, .455, s*.0435), (0, yaw, 0)), .066)
            _stripes(m, transform((-.015, .42, s*.0435), (0, yaw, 0)), 3, .009, .007)


def stick(m):
    # A coppiced branch, pared straight at the grip but still crooked at its
    # heavy end. The long dark facets follow the grain through the bends.
    circle = m._circle(14)
    bark = ('#743B25', '#995534', '#AC6739', '#81472E', '#B97546', '#8C4D2B', '#663522')
    rows = []
    for x, y, z, r, slope in [
            (0, -.13, 0, .029, -.16), (0, -.114, 0, .034, 0),
            (0, -.08, 0, .027, 0), (0, .114, 0, .026, 0),
            (-.014, .24, .006, .034, 0), (-.023, .309, .007, .04, 0),
            (-.013, .347, .006, .035, 0), (.012, .47, 0, .047, 0),
            (.028, .524, -.003, .053, 0), (.023, .578, 0, .046, -.42)]:
        rows.append([(x+r*u, y+slope*r*u, z-.91*r*v) for u, v in circle])
    for i in range(len(circle)):
        color = bark[i % len(bark)]
        for a, b in zip(rows, rows[1:]):
            m.face((a[i-1], a[i], b[i], b[i-1]), color, 'wood')
    m.face(reversed(rows[0]), ASH, 'wood')
    m.face(rows[-1], '#FFCE87', 'wood')

    # Two lopped knots with exposed sapwood.
    for start, end, tip, radius in [
            ((-.018, .292, .005), (-.079, .349, .019), (-.083, .353, .02), .022),
            ((.016, .46, 0), (.082, .509, .008), (.087, .513, .009), .029)]:
        m.rod(start, end, radius*1.5, OAK, 'wood', end=radius)
        m.rod(end, tip, radius, '#F0B771', 'wood', end=radius*.85)

    m.rod((0, -.093, 0), (0, .124, 0), .031, PETROL, 'fabric', sides=12)
    for y in (-.097, .104):
        m.rod((0, y, 0), (0, y+.023, 0), .035, ORANGE, 'fabric', sides=12)
    if not m.lod:
        for i in range(7):
            y = -.072+i*.025
            m.loft([(0, y, 0, .034, .034), (0, y+.017, 0, .034, .034)],
                   '#4C6872', 'fabric')
        # Pale, long knife marks where bark was stripped off the high spots.
        for x, y, z, tilt in ((-.007, .199, .032, -6), (-.003, .406, .04, 10),
                              (.025, .515, .042, 4)):
            m.ball((x, y, z), (.014, .046, .005), ASH, 'wood', rot=(0, 0, -tilt), sides=8, rings=4)


def pickaxe(m):
    _haft(m, .757, 0, GOLD)
    # Broad adze to the left, long curved pick tapering to a diamond tip.
    _forge(m, [(-.318, .599, .605, .058, EDGE), (-.291, .612, .634, .054, SILVER),
               (-.238, .633, .672, .035, STEEL), (-.162, .661, .711, .023, FORGED),
               (-.085, .677, .736, .025, FORGED), (0, .676, .747, .036, STEEL),
               (.103, .677, .731, .024, FORGED), (.196, .652, .699, .021, FORGED),
               (.274, .606, .648, .016, STEEL), (.324, .56, .583, .009, SILVER),
               (.364, .517, .52, .0015, EDGE)])
    m.box((0, .704, 0), (.12, .092, .091), PETROL, bevel=.014)
    m.box((0, .752, 0), (.079, .015, .062), STEEL, 'steel', bevel=.005)
    m.box((0, .761, 0), (.059, .006, .031), OAK, 'wood', bevel=.002)
    for s in (-1, 1):
        m.box((s*.064, .703, 0), (.023, .078, .071), ORANGE, bevel=.005)
    _pin(m, 0, .706, .05, .019)
    m.loft([(0, .552, 0, .033, .027), (0, .575, 0, .036, .03),
            (0, .67, 0, .042, .036)], ORANGE)
    for y in (.556, .639):
        m.loft([(0, y, 0, .042, .036), (0, y+.012, 0, .042, .036)], FORGED, 'steel')
    if not m.lod:
        for s in (-1, 1):
            m.box((0, .605, .034*s), (.042, .04, .008), RUST, bevel=.004)
            _stripes(m, transform((0, .604, .039*s), (0, 90-90*s, 0)), 3, .009, .022, FROST)


def shovel(m):
    # D grip, two-piece alloy shaft, twist lock and push-button detents.
    for side in (-1, 1):
        _trail(m, [(side*.019, -.083, 0), (side*.092, -.038, 0), (side*.098, .038, 0)],
               .015, ORANGE, 'paint')
    m.rod((-.105, .035, 0), (.105, .035, 0), .02, PETROL)
    m.rod((-.077, .035, 0), (.077, .035, 0), .023, RUBBER, 'rubber')
    for y0, y1, r, color, mat in [(-.516, -.285, .021, SILVER, 'steel'),
                                 (-.295, -.075, .024, FORGED, 'steel'),
                                 (-.126, -.061, .028, ORANGE, 'paint'),
                                 (-.318, -.268, .031, PETROL, 'rubber'),
                                 (-.301, -.285, .032, GOLD, 'paint')]:
        m.rod((0, y0, 0), (0, y1, 0), r, color, mat)
    if not m.lod:
        for i in range(4):
            m.rod((0, -.345-.023*i, .02), (0, -.345-.023*i, .022), .004, INK)
        for i in range(-4, 5):
            m.rod((i*.015, .035, 0), (i*.015+.005, .035, 0), .024, PETROL, 'rubber')
    # Pressed channels and swept wings are part of the curved scoop, not decals.
    profile = [(-1, .06), (-.82, .017), (-.59, 0), (-.48, .013), (-.39, 0),
               (0, -.006), (.39, 0), (.48, .013), (.59, 0), (.82, .017), (1, .06)]
    if m.lod:
        profile = [profile[i] for i in (0, 2, 5, 8, 10)]
    rows = [(-.791, .147, .045, .04), (-.764, .17, .029, .32), (-.61, .172, -.014, 1),
            (-.533, .148, -.027, .85), (-.5, .095, -.026, .36)]
    for i in range(1, len(profile)):
        sections = []
        for y, w, z, flare in rows:
            a, b = [(x*w, y, z+h*flare) for x, h in profile[i-1:i+1]]
            sections.append([a, b, (b[0], y, b[2]-.008), (a[0], y, a[2]-.008)])
        m._shell(sections[:2], EDGE, 'steel')
        m._shell(sections[1:], ORANGE if i not in (1, len(profile)-1) else RUST, 'paint')
    m.loft([(0, -.671, .001, .022, .009), (0, -.556, -.007, .042, .032),
            (0, -.482, 0, .032, .031), (0, -.454, 0, .028, .026)], PETROL)
    _pin(m, 0, -.51, .032, .009)
    if not m.lod:
        _mark(m, transform((0, -.582, .024), (0, 0, 0)), .055)
        for s in (-1, 1):
            for i in range(3):
                x = s*(.043+i*.042)
                m.rod((x, -.775, .036), (x, -.775, .042), .004, STEEL, 'steel')


def knife(m):
    # The ridge travels towards the tip; the two grinds catch different light.
    rings = []
    for y, back, ridge, edge, d in [(.068, -.021, -.006, .019, .005),
                                    (.091, -.023, -.009, .025, .0055),
                                    (.189, -.023, -.009, .023, .005),
                                    (.222, -.019, -.01, .013, .0035),
                                    (.252, -.018, -.017, -.0155, .0005)]:
        rings.append([(x, y, d*z) for x, z in [(back, .74), (ridge, 1), (edge, .1),
                                                 (edge, -.1), (ridge, -1), (back, -.74)]])
    m.face(reversed(rings[0]), FORGED, 'steel')
    for a, b in zip(rings, rings[1:]):
        for i, c in enumerate((STEEL, FORGED, SILVER, EDGE, SILVER, FORGED)):
            m.face((a[i-1], a[i], b[i], b[i-1]), c, 'steel')
    m.face(rings[-1], EDGE, 'steel')
    m.box((0, .066, 0), (.082, .016, .036), PETROL, bevel=.005)
    m.box((0, .076, 0), (.054, .008, .028), GOLD, bevel=.002)
    m.loft([(-.005, -.091, 0, .023, .016), (0, -.073, 0, .022, .015),
            (0, -.014, 0, .024, .018), (0, .036, 0, .02, .016),
            (0, .063, 0, .025, .018)], RUBBER, 'rubber')
    for s in (-1, 1):
        m.box((-.003, -.01, s*.015), (.028, .121, .01), ORANGE, bevel=.004)
        if not m.lod:
            for i in range(-3, 4):
                m.box((-.003, -.011+.009*i, .0203*s), (.023, .003, .001), RUST, rot=(0, 0, 23))
    for y in (.036, -.056):
        _pin(m, -.003, y, .022, .0058)
    m.box((-.005, -.089, 0), (.049, .018, .034), FORGED, 'steel', bevel=.005)
    _pin(m, -.007, -.089, .018, .006)
    if not m.lod:
        for i in range(7):
            m.box((-.023, .105+i*.007, 0), (.005, .003, .008), STEEL, 'steel')
    _trail(m, [(-.007, -.089, .018), (.008, -.114, .008), (.036, -.141, .004),
               (.045, -.132, -.006), (.025, -.109, -.01), (-.007, -.089, -.018)], .003, GOLD, 'fabric')


def lantern(m):
    # Enamel storm lantern, luminous diffuser and a folding wire bail.
    def lathe(rows, color, mat='paint'):
        m.loft([(0, y, 0, r, r) for y, r in rows], color, mat, sides=20)

    lathe([(0, .097), (.009, .104), (.021, .104)], RUBBER, 'rubber')
    lathe([(.019, .103), (.032, .103), (.074, .092), (.083, .08)], ORANGE)
    lathe([(.079, .078), (.096, .079), (.102, .066)], PETROL)
    lathe([(.1, .061), (.119, .073), (.182, .071), (.208, .058), (.23, .057)], '#FFF0AB', 'light')
    lathe([(.225, .064), (.236, .087), (.245, .087)], INK)
    lathe([(.243, .09), (.253, .09), (.273, .061), (.304, .057)], ORANGE)
    lathe([(.3, .058), (.311, .061), (.317, .05)], PETROL)
    for s in (-1, 1):
        _trail(m, [(.074*s, .055, 0), (.108*s, .093, 0), (.108*s, .22, 0),
                   (.062*s, .264, 0)], .012, PETROL, 'paint')
        _pin(m, s*.105, .215, .015, .0125)
    for i in range(8):
        a = tau*i/8
        x, z = .078*cos(a), .078*sin(a)
        m.rod((x, .095, z), (x, .236, z), .0032, STEEL, 'steel', sides=6)
    for y in (.115, .198):
        lathe([(y, .079), (y+.005, .079)], FORGED, 'steel')
    for z, radius, color in [(.095, .025, PETROL), (.108, .018, GOLD), (.114, .013, RUBBER)]:
        m.rod((0, .052, z-.012), (0, .052, z), radius, color)
    m.box((.003, .056, .115), (.003, .012, .002), FROST, rot=(0, 0, -28))
    bail = [(-.105, .215, .012), (-.123, .296, .012), (-.112, .353, .012),
            (-.056, .39, .012), (.056, .39, .012), (.112, .353, .012),
            (.123, .296, .012), (.105, .215, .012)]
    _trail(m, bail, .005, STEEL, 'steel')
    m.rod(bail[3], bail[4], .012, RUBBER, 'rubber')
    if not m.lod:
        for i in range(16):
            a = i*tau/16
            m.box((.059*sin(a), .286, .059*cos(a)), (.012, .014, .004), INK,
                  rot=(0, 360*i/16, 0), bevel=.001)
        for s in (-1, 1):
            m.rod((s*.045, .39, .012), (s*.056, .39, .012), .013, GOLD)
