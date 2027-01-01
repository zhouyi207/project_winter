"""Loose provisions, healing supplies and recovered workshop stock, grounded at Y=0."""

from math import cos, sin, tau

from basecamp import (FROST, GOLD, INK, OAK, ORANGE, PETROL, RUBBER, RUST, SILVER,
                      STEEL, _mark, _stripes, _trail)
from geometry import transform
from supplies import _spur, _veined_rock
from tools import ASH


IVORY = '#FFE6B9'
GREEN = '#199876'
MINT = '#64ECCA'
LEAF = '#8ACF43'
BLUE = '#2689C3'
RED = '#EE3C39'
COPPER = '#DF7539'


def bait(m):
    # A knucklebone with the marrow still wrapped in a meaty strip.
    m.rod((-.174, .069, 0), (.174, .069, 0), .045, IVORY, sides=12)
    for x in (-.176, .176):
        for z in (-.042, .042):
            m.ball((x, .069, z), (.063, .069, .061), IVORY, sides=9, rings=6)
    m.rod((-.114, .108, 0), (.108, .108, 0), .102, '#A82938', end=.091, sides=12)
    m.rod((-.088, .108, 0), (.064, .108, 0), .105, RED, end=.1, sides=12)
    for x in (-.063, .044):
        m.rod((x, .108, 0), (x+.017, .108, 0), .108, '#FFAB83', sides=12)


def _cross(m, x, y, z, size, color, *, top=False):
    for w, h in ((1, .31), (.31, 1)):
        m.box((x, y, z), (w*size, h*size, .004), color, rot=(-90 if top else 0, 0, 0))


def bandage(m):
    # Partial roll of clean gauze, red-edged selvage and a folded tail.
    m.box((.102, .009, 0), (.311, .018, .156), IVORY, 'fabric', bevel=.006)
    m.box((.212, .022, 0), (.08, .014, .157), FROST, 'fabric', bevel=.006)
    x, y = -.092, .134
    m.rod((x, y, -.079), (x, y, .079), .132, FROST, 'fabric', sides=20)
    m.box((x, .263, 0), (.102, .017, .102), RED, 'fabric', bevel=.008)
    _cross(m, x, .272, 0, .077, FROST, top=True)
    for s in (-1, 1):
        for z, radius, color in ((.08, .111, IVORY), (.082, .097, FROST), (.084, .043, RED)):
            m.rod((x, y, .075*s), (x, y, z*s), radius, color, 'fabric', sides=20)
        m.rod((x, y, .049*s), (x, y, .063*s), .134, RED, 'fabric', sides=20)
        _cross(m, x, y, .085*s, .06, FROST)
        if not m.lod:
            m.box((.145, .019, s*.056), (.104, .007, .014), RED, 'fabric')
            m.box((.216, .03, s*.056), (.077, .006, .014), RED, 'fabric')


def splint(m):
    for z in (-.078, .078):
        m.box((0, .052, z), (.535, .064, .108), ASH, 'wood', bevel=.016)
        m.box((0, .085, z), (.51, .016, .079), IVORY, 'fabric', bevel=.007)
        if not m.lod:
            for x in (-.219, .219):
                m.rod((x, .093, z), (x, .098, z), .016, OAK, 'wood', sides=8)
    for x in (-.13, .13):
        m.box((x, .052, 0), (.084, .104, .287), FROST, 'fabric', bevel=.01)
        m.box((x, .053, 0), (.024, .106, .29), RED, 'fabric', bevel=.004)
        m.box((x, .107, -.049), (.069, .015, .06), STEEL, 'steel', bevel=.004)
        m.box((x, .115, -.049), (.033, .003, .041), SILVER)


def antidote(m):
    m.loft([(0, 0, 0, .079, .079), (0, .024, 0, .098, .098), (0, .196, 0, .098, .098),
            (0, .233, 0, .053, .053), (0, .266, 0, .053, .053)], GREEN, 'glass', sides=16)
    m.rod((0, .051, 0), (0, .173, 0), .1, FROST, 'fabric', sides=16)
    m.box((0, .112, .095), (.093, .112, .015), FROST, bevel=.005)
    _cross(m, 0, .112, .104, .085, GREEN)
    m.rod((0, .232, 0), (0, .256, 0), .057, MINT, 'glass', sides=16)
    m.rod((0, .252, 0), (0, .309, 0), .069, GOLD, sides=16)
    m.rod((0, .307, 0), (0, .313, 0), .048, IVORY, sides=16)
    _cross(m, 0, .314, 0, .075, GREEN, top=True)
    if not m.lod:
        for i in range(12):
            a = tau*i/12
            x, z = .068*cos(a), .068*sin(a)
            m.rod((x, .265, z), (x, .301, z), .005, ORANGE, sides=5)


def _leaf(m, start, tip, width, color):
    # Lanceolate blade with a raised fold and two differently lit halves.
    x, y, z = start
    dx, dy, dz = (a-b for a, b in zip(tip, start))
    k = width/(dx*dx+dz*dz)**.5

    def point(t, rise, side=0):
        return x+t*dx+side*k*dz, y+t*dy+rise*width, z+t*dz-side*k*dx

    rib = point(.43, .73)
    for s in (-1, 1):
        a, b = point(.28, .14, s*.83), point(.59, .25, s)
        for tri in ((start, rib, a), (rib, b, a), (rib, tip, b)):
            face = tri[::s]
            m.face(face, color if s > 0 else GREEN)
            m.face(reversed(face), '#146D57')
    if not m.lod:
        m.rod(start, rib, .005, '#E6EB7C', end=.003, sides=5)
        m.rod(rib, tip, .003, '#E6EB7C', end=0, sides=5)


def herb(m):
    # A gathered fan of medicinal leaves. Leave the cut stems exposed below
    # the binding so the bundle reads as something picked, not another bush.
    root = (0, .089, .035)
    for i in (-1, 0, 1):
        cut = (.026*i, .0122, .141-.012*abs(i))
        m.rod(cut, root, .015, GREEN, end=.011, sides=8)
        m.rod(cut, (cut[0], .0112, cut[2]+.002), .012, LEAF, sides=8)
    m.rod((0, .038, .108), (0, .066, .068), .041, GOLD, 'fabric', end=.036, sides=10)
    if not m.lod:
        m.rod((0, .048, .094), (0, .056, .082), .041, IVORY, 'fabric', sides=10)
    for side in (-1, 1):
        for x, y, z, width, col in ((.071, .201, -.142, .055, LEAF),
                                    (.166, .106, -.065, .059, '#5BC94E'),
                                    (.163, .069, .078, .046, LEAF)):
            _leaf(m, root, (side*x, y+.017*side, z), width, col)
    _leaf(m, root, (.006, .128, -.171), .043, LEAF)

    # Six cupped, ivory petals around an amber centre.
    center = (-.012, .19, .001)
    m.rod(root, center, .015, GREEN, end=.021, sides=7)
    for i in range(6):
        at = transform(center, (0, 60*i+19, 0))
        base, a, b, c, d, fold = [at(p) for p in (
            (0, 0, 0), (.057, .016, .029), (.084, .038, .016),
            (.079, .036, -.017), (.057, .016, -.031), (.055, .032, 0))]
        for tri, color in [((base, a, fold), IVORY), ((a, b, fold), IVORY),
                           ((b, c, fold), FROST), ((c, d, fold), '#FFF8D9'),
                           ((d, base, fold), '#FFF8D9')]:
            m.face(tri, color)
            m.face(reversed(tri), '#E9B86C')
    m.ball((-.012, .22, .001), (.038, .035, .038), GOLD, sides=10, rings=5)
    if not m.lod:
        for i in range(6):
            a = i*tau/6
            m.ball((.028*cos(a)-.012, .242, .028*sin(a)), (.007, .009, .007),
                   '#F57F1C', sides=5, rings=3)


def berry(m):
    # Shouldered alpine berries with a recessed five-point calyx. The upper
    # facets stay scarlet against the snow, the bottoms shade to wine red.
    ring = m._circle(16 if m.lod else 10)
    for x, y, z, color in [(-.088, 0, -.032, '#DB1644'), (.082, 0, -.036, RED),
                           (.009, 0, .083, '#F31A42'), (-.021, .122, -.029, '#FF3541')]:
        rows = [[(x+u*r, y+h, z-v*r) for u, v in ring] for h, r in (
            (0, .031), (.036, .073), (.084, .089), (.135, .071), (.158, .038))]
        m.face(reversed(rows[0]), '#84183A', 'glass')
        for j, col in enumerate(('#9A1435', '#C2143B', color, '#FF5260')):
            a, b = rows[j], rows[j+1]
            for i in range(len(ring)):
                if not m.lod and j == 2 and i == 7:
                    m.face((a[i-1], a[i], b[i]), col, 'glass')
                    m.face((a[i-1], b[i], b[i-1]), '#FFC7AA', 'glass')
                else:
                    m.face((a[i-1], a[i], b[i], b[i-1]), col, 'glass')
        top = rows[-1]
        if m.lod:
            m.face(top, '#6C1939', 'glass')
        else:
            pit = (x, y+.148, z)
            for i in range(0, len(top), 2):
                a, p, b = top[i-1], top[i], top[i+1]
                notch = ((x+p[0])*.5, y+.155, (z+p[2])*.5)
                m.face((a, p, notch), color, 'glass')
                m.face((p, b, notch), color, 'glass')
                m.face((a, notch, pit), '#781934', 'glass')
                m.face((notch, b, pit), '#781934', 'glass')

    node = (-.006, .278, -.079)
    m.rod((.002, .118, -.068), node, .013, '#467432', end=.009, sides=6)
    for tip in ((-.168, .316, -.029), (.148, .32, -.117)):
        _leaf(m, node, tip, .054, LEAF)


def _crystal(m, base, tilt, radius, length):
    # Broad copper prism with a slashed crown, not a flat-ended gold peg.
    at = transform(base, tilt)
    ring = m._circle(6, 15)
    root = [at((radius*u*.81, 0, -radius*v*.81)) for u, v in ring]
    shoulder = [at((radius*u, length*(.7+.13*u), -radius*v)) for u, v in ring]
    tip = at((radius*.37, length, radius*.12))
    m.face(reversed(root), '#922E1B', 'steel')
    facets = ('#A93A19', COPPER, '#FF9F2C', '#BC461B', '#F3761F', COPPER)
    for i in range(len(ring)):
        m.face((root[i-1], root[i], shoulder[i], shoulder[i-1]), facets[i], 'steel')
        m.face((shoulder[i-1], shoulder[i], tip), (GOLD, '#FFE48A', '#FF9326')[i % 3], 'steel')


def ore(m):
    charcoal = ('#171D2B', '#262B3C', '#364051', '#4F5B69', '#707C87')
    _veined_rock(m, (.213, .204, .17), 21, charcoal, (GOLD, COPPER))
    _spur(m, .137, -.035, .104, .153, 27, charcoal)
    _spur(m, -.127, .067, .097, .128, -39, charcoal)

    # Interlocked growth along the exposed lode with a few smaller broken tips.
    _crystal(m, (-.04, .094, -.045), (-14, 12, 14), .077, .277)
    _crystal(m, (.027, .103, -.013), (-9, 0, -39), .065, .195)
    _crystal(m, (-.074, .077, .016), (19, 0, 55), .052, .157)
    _crystal(m, (.009, .074, .053), (35, 0, 2), .053, .143)
    if not m.lod:
        _crystal(m, (.131, .076, .004), (15, 7, -36), .032, .106)
        _crystal(m, (-.085, .063, .067), (35, 0, 31), .028, .093)


def scrap(m):
    # Bent corrugated sheet, punched mounting plate, salvaged toothed gear.
    for i in range(5):
        m.box((-.06, .066, -.127+i*.06), (.343, .018, .081), RUST if i%2 else COPPER,
              'steel', rot=((-1)**i*37, 0, 0))
    m.box((.056, .046, .012), (.284, .092, .316), STEEL, 'steel', bevel=.019, rot=(0, -15, 0))
    m.box((.172, .099, .033), (.046, .147, .297), SILVER, 'steel', bevel=.009, rot=(0, -15, -18))
    for z in (-.077, .035, .111):
        m.rod((.15, .088, z), (.15, .098, z), .026, INK, sides=8)
    x = -.071
    m.rod((x, .101, 0), (x, .158, 0), .127, STEEL, 'steel', sides=16)
    for i in range(8):
        a = tau*i/8
        m.box((x+.132*cos(a), .131, -.132*sin(a)), (.068, .057, .056), SILVER,
              'steel', bevel=.006, rot=(0, 45*i, 0))
    m.rod((x, .153, 0), (x, .18, 0), .077, SILVER, 'steel', sides=12)
    m.rod((x, .18, 0), (x, .183, 0), .045, INK, sides=8)


def metal(m):
    for x, y, z in ((-.014, 0, -.091), (.016, 0, .091), (0, .111, 0)):
        bottom = [(-.212, -.084), (.212, -.084), (.212, .084), (-.212, .084)]
        rings = [[(x+u*k, y+h, z-v*k) for u, v in bottom]
                 for h, k in ((0, .97), (.012, 1), (.098, .835), (.111, .775))]
        m._shell(rings, SILVER, 'steel')
        _mark(m, transform((x, y+.112, z), (-90, 0, 0)), .113, STEEL)
        if not m.lod:
            for s in (-1, 1):
                _stripes(m, transform((x+s*.111, y+.112, z), (-90, 0, 0)), 3, .018, .037, STEEL)


def wire(m):
    for y in (0, .197):
        m.rod((0, y, 0), (0, y+.024, 0), .157, PETROL, sides=18)
    m.rod((0, .023, 0), (0, .202, 0), .12, COPPER, 'steel', sides=16)
    m.rod((0, .219, 0), (0, .228, 0), .065, GOLD, sides=14)
    m.rod((0, .228, 0), (0, .23, 0), .04, INK, sides=12)
    count = 4 if m.lod else 9
    for i in range(count):
        y = .027+i*.169/count
        m.rod((0, y, 0), (0, y+.116/count, 0), .127, '#FF9750', 'steel', sides=16)
    _trail(m, [(.027, .102, .12), (.165, .075, .136), (.211, .016, .058), (.213, .014, -.09)],
           .012, COPPER, 'steel')


def fuel(m):
    m.box((0, .162, 0), (.319, .324, .169), RED, bevel=.033)
    m.box((0, .024, 0), (.322, .048, .172), RUST, bevel=.011)
    m.box((0, .259, 0), (.326, .056, .177), ORANGE, bevel=.01)
    for x in (-.05, .124):
        m.box((x, .347, 0), (.044, .091, .061), RED, bevel=.011)
    m.box((.037, .398, 0), (.218, .042, .061), RED, bevel=.012)
    m.rod((-.109, .301, 0), (-.134, .353, 0), .044, PETROL, sides=12)
    m.rod((-.132, .352, 0), (-.148, .384, 0), .054, GOLD, sides=12)
    for s in (-1, 1):
        for a in (-32, 32):
            m.box((0, .143, s*.085), (.253, .034, .018), RUST, bevel=.008, rot=(0, 0, a))
        m.rod((0, .143, s*.083), (0, .143, s*.101), .062, GOLD, sides=12)
        m.ball((0, .132, s*.101), (.031, .031, .006), PETROL, sides=9, rings=6)
        m.rod((0, .136, s*.102), (0, .188, s*.102), .027, PETROL, end=0, sides=5)


def cloth(m):
    # Folded tartan blanket with the warp showing at the fringe.
    for i, col in enumerate(('#225992', BLUE, '#47AFD4')):
        m.box((.01*(i-1), .034+.062*i, 0), (.394, .068, .277), col, 'fabric', bevel=.026)
    for x in (-.12, .12):
        m.box((x, .098, 0), (.037, .196, .282), IVORY, 'fabric', bevel=.008)
        m.box((x, .099, 0), (.012, .198, .286), ORANGE, 'fabric')
    for z in (-.072, .072):
        m.box((.01, .192, z), (.369, .004, .037), '#86DDE6', 'fabric')
        if not m.lod:
            m.box((.01, .195, z), (.368, .002, .008), FROST, 'fabric')
    if not m.lod:
        for i in range(10):
            m.box((.211, .159, -.109+i*.024), (.048, .018, .013), IVORY, 'fabric', rot=(0, 0, -18))


def leather(m):
    # Two hides, one loosely furled with a contrasting suede lining.
    for i in range(2):
        y, z = .098+i*.039, -.071+i*.147
        for s in (-1, 1):
            x = s*.194
            for d, r, col in ((0, .092, OAK), (.002, .078, ASH), (.004, .066, '#A4552C'),
                              (.006, .049, IVORY), (.008, .035, OAK)):
                m.rod((x, y, z), (x+s*(.001+d), y, z), r, col, 'wood', sides=13)
        m.rod((-.194, y, z), (.194, y, z), .093, '#B96834' if i else OAK, 'fabric', sides=13)
        m.box((0, y+.083, z+.048), (.389, .021, .123), ASH, 'fabric', rot=(23, 0, 0))
        for x in (-.119, .119):
            m.rod((x, y, z), (x+.029, y, z), .098, GOLD, 'fabric', sides=16)
            m.box((x+.014, y+.093, z+.047), (.029, .009, .14), GOLD, 'fabric', rot=(23, 0, 0))
            if not m.lod:
                m.box((x+.014, y+.099, z+.049), (.056, .015, .046), OAK, bevel=.006, rot=(23, 0, 0))
                m.box((x+.014, y+.107, z+.052), (.031, .006, .025), IVORY, rot=(23, 0, 0))


def handheld_radio(m):
    # Shortwave receiver with analogue tuning, carry loop and extendible whip.
    m.box((0, .122, 0), (.342, .244, .147), PETROL, bevel=.024)
    m.box((0, .128, .059), (.329, .212, .054), GOLD, bevel=.016)
    for x in (-.116, .116):
        m.box((x, .27, -.023), (.025, .117, .041), STEEL, 'steel', bevel=.007)
    m.box((0, .322, -.023), (.26, .038, .052), RUBBER, 'rubber', bevel=.014)
    m.rod((-.149, .227, 0), (-.216, .436, 0), .012, SILVER, 'steel', end=.007)
    m.rod((-.214, .429, 0), (-.222, .452, 0), .013, ORANGE)
    m.rod((-.061, .126, .077), (-.061, .126, .098), .09, INK, sides=16)
    for i in range(-3, 4):
        m.box((-.061, .125+i*.022, .098), (.156-.016*abs(i), .011, .008), STEEL, 'steel', bevel=.003)
    m.box((.091, .163, .088), (.111, .082, .018), INK, bevel=.006)
    m.box((.091, .163, .098), (.092, .06, .006), MINT, 'glass')
    m.box((.074, .163, .102), (.008, .059, .003), RED)
    for x in (.064, .123):
        m.rod((x, .078, .08), (x, .078, .111), .027, PETROL, sides=12)
        m.box((x, .088, .112), (.006, .024, .004), FROST)
    if not m.lod:
        for i in range(5):
            m.box((.054+.018*i, .183, .102), (.004, .017, .002), INK)


def timber(m):
    for i in range(3):
        x, y = .022*(i-1), .036+i*.072
        m.box((x, y, 0), (.628, .072, .221), (ASH, '#E9A053', '#F7BE76')[i], 'wood', bevel=.009)
        for s in (-1, 1):
            m.box((x+s*.314, y, 0), (.003, .052, .197), IVORY, 'wood')
            if not m.lod:
                for j in (-1, 0, 1):
                    m.box((x+s*.316, y+.014*j, 0), (.002, .004, .19), ASH, 'wood')
    for x in (-.192, .192):
        m.box((x, .112, 0), (.043, .224, .232), STEEL, 'steel', bevel=.007)
        m.box((x, .224, .038), (.057, .013, .062), GOLD, bevel=.004)
    if not m.lod:
        for x, z in ((-.101, -.047), (.09, .052)):
            m.ball((x, .216, z), (.037, .002, .014), ASH, 'wood', sides=9, rings=4)


def jerky(m):
    for i in range(4):
        z = (i-1.5)*.071
        base = .039 if i%2 else .032
        at = transform((0, base, z), (0, i*3-4, 0))
        rows = [[at((x, h+base*k*u, .041*k*v)) for u, v in
                 ((-1, -.72), (0, -1), (.77, -.86), (1, 0), (.56, 1), (-1, .83))]
                for x, h, k in [(-.187, .02, .71), (-.066, 0, 1), (.081, .012, .92), (.179, 0, .62)]]
        m._shell(rows, ('#953821', '#BE5934', '#832724', '#BF452A')[i], 'paint')
        if not m.lod:
            for j in range(3):
                p = at((-.137+j*.084, base-.008+j*.004, -.005))
                q = at((-.073+j*.084, base+.005+j*.005, .002))
                m.rod(p, q, .005, '#FFA465', end=.002, sides=5)
    for x in (-.086, .092):
        m.box((x, .051, 0), (.027, .102, .312), '#F1B465', 'fabric', bevel=.01)


def pack(m):
    m.box((0, .261, 0), (.401, .522, .25), GREEN, 'fabric', bevel=.061)
    m.box((0, .065, 0), (.414, .13, .266), PETROL, 'fabric', bevel=.034)
    m.box((0, .211, .142), (.33, .195, .109), '#22866D', 'fabric', bevel=.023)
    m.box((0, .287, .182), (.346, .044, .043), PETROL, 'fabric', bevel=.009)
    m.box((0, .414, .125), (.385, .157, .085), '#39B68B', 'fabric', bevel=.033)
    _mark(m, transform((0, .413, .168), (0, 0, 0)), .125)
    m.rod((-.235, .54, 0), (.235, .54, 0), .083, ORANGE, 'fabric', sides=14)
    for s in (-1, 1):
        x = s*.126
        m.box((s*.22, .197, -.016), (.106, .238, .164), '#247F70', 'fabric', bevel=.028)
        m.box((x, .256, .17), (.038, .293, .024), INK, 'fabric', bevel=.007)
        m.box((x, .33, .187), (.067, .064, .025), GOLD, bevel=.009)
        m.box((x, .33, .2), (.032, .022, .004), INK)
        m.rod((x-.018, .54, 0), (x+.018, .54, 0), .086, PETROL, 'fabric', sides=14)
        m.rod((s*.235, .54, 0), (s*.237, .54, 0), .057, GOLD, 'fabric', sides=14)
        if not m.lod:
            _trail(m, [(x, .433, -.117), (x, .352, -.197), (x, .214, -.211),
                       (x, .098, -.131)], .029, PETROL, 'fabric')
            m.box((s*.223, .273, -.017), (.112, .04, .167), GOLD, 'fabric', bevel=.009)


def keycard(m):
    m.box((0, .014, 0), (.352, .028, .225), FROST, bevel=.012)
    m.box((0, .028, -.065), (.348, .004, .057), BLUE)
    m.box((-.102, .031, .029), (.104, .006, .105), PETROL, bevel=.002)
    _mark(m, transform((-.102, .035, .029), (-90, 0, 0)), .086, GOLD)
    m.box((.111, .033, .046), (.078, .008, .069), GOLD, bevel=.003)
    for i in range(3):
        m.box((.02, .032, .01+.023*i), (.073, .005, .009), STEEL)
    m.box((.101, .032, -.064), (.097, .006, .025), INK, bevel=.003)
    if not m.lod:
        for i in (-1, 1):
            m.box((.111, .038, .046+.012*i), (.071, .002, .004), OAK)
            m.box((.111+.012*i, .038, .046), (.004, .002, .061), OAK)
        _stripes(m, transform((-.094, .031, -.065), (-90, 0, 0)), 4, .023, .036, FROST)
