"""The patrol's winter weapons and deployables. Grip at (0,0,0), aim along +Z."""

from math import cos, sin, tau

from basecamp import (FROST, GOLD, INK, OAK, ORANGE, PETROL, RUBBER, RUST, SILVER,
                      STEEL, _mark, _stripes, _trail)
from geometry import transform
from tools import ASH, EDGE, FORGED


BRASS = '#E6A13F'
BLUE = '#288CC6'
RED = '#EB3828'
MINT = '#56EBC8'


def _grip(m):
    m.loft([(0, -.106, -.023, .035, .05), (0, -.092, -.02, .032, .048),
            (0, .054, .013, .03, .039), (0, .087, .02, .033, .053)], OAK, 'wood')
    m.box((0, -.11, -.023), (.072, .023, .106), RUBBER, 'rubber', bevel=.009)
    for s in (-1, 1):
        rot = (13, 0, 0)
        m.box((s*.027, -.011, -.002), (.012, .138, .055), ASH, 'wood', bevel=.005, rot=rot)
        for y in (-.054, .035):
            m.rod((0, y, y*.216), (s*.035, y, y*.216), .007, GOLD, 'steel', sides=8)
        if not m.lod:
            for i in range(4):
                y = -.03+i*.013
                m.box((s*.033, y, y*.216), (.002, .005, .045), OAK, rot=rot)
    _trail(m, [(0, -.005, .034), (0, -.005, .09), (0, .012, .11), (0, .068, .11)],
           .007, FORGED, 'steel')
    m.rod((0, .064, .06), (0, .017, .073), .009, GOLD, 'steel')


def _blade(m, z, length, width, color, at):
    # Four bevels meet at the raised centre rib; bright cutting edge on each side.
    loops = [[(0, -w*.36, pos), (w, 0, pos), (0, w*.36, pos), (-w, 0, pos)]
             for pos, w in ((z, width*.55), (z+length*.2, width))]
    loops.append([(0, 0, z+length)])
    m._shell([[at(p) for p in loop] for loop in loops], color, 'steel')
    for s in (-1, 1):
        a, b = loops[1][s], loops[2][0]
        for i in (0, 2):
            c = tuple(x*.68+y*.33 for x, y in zip(a, loops[1][i]))
            triangle = [a, (c[0], c[1], a[2]), b]
            if (s == 1) != (i == 2):
                triangle.reverse()
            m.face(map(at, triangle), EDGE, 'steel')


def _shaft(m, start, end, color, at, yaw, size=1):
    def section(a, b, r, shade, mat='paint'):
        m.rod(at((0, 0, a)), at((0, 0, b)), r, shade, mat)

    section(start, end-.066*size, .012*size, ASH, 'wood')
    section(end-.108*size, end-.06*size, .017*size, PETROL)
    section(end-.092*size, end-.077*size, .018*size, GOLD)
    _blade(m, end-.073*size, .073*size, .036*size, STEEL, at)
    for x, y in ((.008, .073), (.073, .008)):
        m.box(at((0, 0, start+.078*size)), (x*size, y*size, .112*size), color, bevel=.003, rot=(0, yaw, 0))
        if not m.lod:
            m.box(at((0, 0, start+.052*size)), (x*size+.001, y*size+.001, .024*size), FROST, rot=(0, yaw, 0))
    section(start, start+.023*size, .016*size, GOLD)


def arrow(m):
    # Rest the fletching on the ground, rather than burying the head in it.
    for z, yaw, feather in [(-.065, 95, ORANGE), (.065, 87, BLUE)]:
        y = .0365 if m.lod else .037
        _shaft(m, -.34, .34, feather, transform((0, y, z), (0, yaw, 0)), yaw)


def bow(m):
    # Laminated recurve: forward-swept nocks, pale backing and bright horn tips.
    m.rod((0, -.13, 0), (0, .13, 0), .036, PETROL, 'rubber')
    if not m.lod:
        for y in range(-9, 10, 3):
            m.rod((0, y*.01, 0), (0, y*.01+.012, 0), .037, STEEL, 'fabric')
    for s in (-1, 1):
        limbs = [(.105, 0, .038), (.21, .026, .044), (.34, -.001, .035),
                 (.49, -.077, .028), (.616, -.169, .019), (.69, -.172, .014), (.748, -.133, .01)]
        for i, ((y, z, w), (yy, zz, ww)) in enumerate(zip(limbs, limbs[1:])):
            p, q = (0, s*y, z), (0, s*yy, zz)
            m.rod(p, q, w, ORANGE if i in (0, 4) else OAK, 'wood', end=ww, sides=8)
            if not m.lod:
                m.rod((0, s*y, z+w*.8), (0, s*yy, zz+ww*.8), w*.44, ASH, 'wood', end=ww*.44)
        m.rod((0, .111*s, 0), (0, .146*s, .012), .043, GOLD)
        m.rod((0, .705*s, -.162), (0, .754*s, -.129), .019, GOLD, end=.01)
        cord = m.part('CordA' if s < 0 else 'CordB')
        cord.rod((0, .73*s, -.15), (.044, 0, -.404), .012, FROST, 'fabric', sides=5)
    _shaft(m.part('Nocked'), -.404, .509, ORANGE, transform((.044, 0, 0), (0, 0, 0)), 0, 1.62)


def crossbow(m):
    _grip(m)
    m.box((0, .089, .104), (.102, .093, .66), OAK, 'wood', bevel=.024)
    m.box((0, .139, .145), (.088, .03, .588), STEEL, 'steel', bevel=.008)
    m.box((0, .081, .332), (.216, .106, .097), ORANGE, bevel=.013)
    for s in (-1, 1):
        x = .46*s
        m.rod((s*.085, .086, .335), (s*.276, .086, .297), .041, PETROL, end=.031)
        m.rod((s*.268, .086, .298), (x, .086, .162), .032, FORGED, end=.019)
        m.rod((x, .06, .162), (x, .138, .162), .043, GOLD, 'steel', sides=14)
        m.rod((x, .137, .162), (x, .148, .162), .02, INK)
        cord = m.part('CordA' if s < 0 else 'CordB')
        cord.rod((x, .124, .162), (0, .162, -.132), .011, FROST, 'fabric')
        if not m.lod:
            m.rod((x, .099, .162), (s*.1, .1, .327), .006, ORANGE, 'fabric')
            m.box((s*.045, .155, .21), (.012, .02, .42), SILVER, 'steel', bevel=.004)
    bolt = m.part('Nocked')
    bolt.rod((0, .166, -.132), (0, .166, .455), .015, GOLD, 'wood')
    bolt.box((0, .17, -.068), (.082, .012, .096), ORANGE, bevel=.005)
    bolt.rod((0, .166, .423), (0, .166, .534), .045, EDGE, 'steel', end=0, sides=4)


def _barrel(m, start, end, y, r):
    m.rod((0, y, start), (0, y, end), r, FORGED, 'steel', sides=14)
    m.rod((0, y, end-.058), (0, y, end+.001), r*1.13, SILVER, 'steel', sides=14)
    m.rod((0, y, end), (0, y, end+.002), r*.8, INK, sides=12)


def pistol(m):
    _grip(m)
    m.box((0, .076, .09), (.07, .052, .284), PETROL, bevel=.009)
    _barrel(m, .176, .275, .119, .028)
    slide = m.part('Slide')
    slide.box((0, .123, .095), (.084, .073, .32), STEEL, 'steel', bevel=.012)
    slide.box((0, .15, .095), (.076, .029, .32), SILVER, 'steel', bevel=.009)
    for z in (-.036, .227):
        slide.box((0, .17, z), (.027, .02, .03), ORANGE, bevel=.004)
    for s in (-1, 1):
        slide.box((s*.042, .117, .105), (.004, .021, .159), PETROL)
        if not m.lod:
            for i in range(5):
                slide.box((s*.042, .126, -.043+.014*i), (.005, .043, .007), FORGED, rot=(18, 0, 0))


def _stock(m, shade):
    _grip(m)
    m.box((0, .101, .044), (.092, .103, .29), FORGED, 'steel', bevel=.016)
    m.box((0, .081, -.152), (.078, .082, .179), shade, 'wood', bevel=.022, rot=(-11, 0, 0))
    m.box((0, .037, -.304), (.1, .149, .214), shade, 'wood', bevel=.029, rot=(-7, 0, 0))
    m.box((0, .027, -.411), (.105, .159, .03), RUBBER, 'rubber', bevel=.009)
    m.box((0, .038, -.363), (.102, .156, .032), GOLD, 'fabric', rot=(-7, 0, 0))
    for s in (-1, 1):
        m.rod((0, .103, 0), (s*.048, .103, 0), .014, SILVER, 'steel')
        if not m.lod:
            _stripes(m, transform((s*.047, .11, .116), (0, s*90, 0)), 4, .021, .035)


def rifle(m):
    _stock(m, ASH)
    _barrel(m, .156, .797, .121, .024)
    m.box((0, .083, .319), (.082, .086, .28), ASH, 'wood', bevel=.019)
    m.box((0, .099, .457), (.086, .098, .043), PETROL, bevel=.012)
    m.box((0, .001, .156), (.068, .129, .085), STEEL, 'steel', bevel=.007, rot=(-14, 0, 0))
    for z in (-.015, .148):
        m.box((0, .173, z), (.044, .062, .038), STEEL, 'steel', bevel=.007)
    m.rod((0, .217, -.124), (0, .217, .261), .031, PETROL, 'steel')
    for sign, z in ((-1, -.067), (1, .205)):
        m.rod((0, .217, z), (0, .217, z+.051*sign), .034, PETROL, end=.05)
        m.rod((0, .217, z+.049*sign), (0, .217, z+.096*sign), .051, STEEL, 'steel')
        m.rod((0, .217, z+.094*sign), (0, .217, z+.099*sign), .042, MINT, 'glass')
        m.rod((0, .217, z+.063*sign), (0, .217, z+.077*sign), .053, GOLD)
    bolt = m.part('Slide')
    bolt.rod((0, .101, .064), (.094, .042, .064), .012, SILVER, 'steel')
    bolt.ball((.094, .042, .064), (.023,)*3, RUBBER, 'rubber', sides=8, rings=5)


def shotgun(m):
    _stock(m, '#AD4C24')
    _barrel(m, .18, .638, .136, .036)
    _barrel(m, .18, .548, .067, .026)
    pump = m.part('Slide')
    pump.box((0, .06, .313), (.104, .088, .198), ORANGE, 'wood', bevel=.021)
    m.box((0, .174, .595), (.018, .023, .036), GOLD, bevel=.005)
    for i in range(4):
        z = -.245-i*.038
        m.rod((.053, .027, z), (.053, .109, z), .017, RED)
        m.rod((.053, .104, z), (.053, .126, z), .018, BRASS, 'steel')
    if not m.lod:
        for i in range(6):
            pump.box((0, .057, .24+i*.029), (.109, .091, .012), RUST, 'wood', bevel=.005)


def ammo(m):
    # Waxed card sleeve and five exposed brass cartridges.
    m.box((0, .07, 0), (.365, .14, .143), PETROL, bevel=.016)
    m.box((0, .071, 0), (.37, .087, .147), ORANGE, bevel=.007)
    _stripes(m, transform((0, .071, .074), (0, 0, 0)), 5, .04, .052, FROST)
    for x in (-.14, -.07, 0, .07, .14):
        m.rod((x, .136, 0), (x, .207, 0), .032, BRASS, 'steel', sides=12)
        m.rod((x, .201, 0), (x, .233, 0), .032, GOLD, 'steel', end=.021)
        m.rod((x, .233, 0), (x, .293, 0), .021, '#D76D34', 'steel', end=.005)
        if not m.lod:
            m.rod((x, .179, 0), (x, .188, 0), .033, '#FFE496', 'steel')


def spear(m):
    m.rod((0, 0, -.47), (0, 0, .896), .024, ASH, 'wood', end=.02, sides=12)
    for z in (-.396, 0, .74):
        m.rod((0, 0, z-.076), (0, 0, z+.076), .029, PETROL, 'fabric')
        for s in (-1, 1):
            m.rod((0, 0, z+s*.06), (0, 0, z+s*.084), .031, ORANGE, 'fabric')
    m.rod((0, 0, .791), (0, 0, .909), .035, STEEL, 'steel', end=.044)
    m.rod((0, 0, .862), (0, 0, .894), .047, GOLD)
    _blade(m, .883, .314, .09, STEEL, transform((0, 0, 0), (0, 0, 0)))
    for z, length in ((.82, .24), (.86, .166)):
        m.box((0, -.065, z-.084), (.013, .052, length), RED, 'fabric', rot=(-31, 0, 0), bevel=.005)
    if not m.lod:
        for i in range(6):
            z = .676+.021*i
            m.rod((0, 0, z), (0, 0, z+.014), .032, ASH, 'fabric')


def trap(m):
    # Raised toothed jaws, exposed pressure plate and wound hinges.
    m.box((0, .024, 0), (.582, .048, .102), FORGED, 'steel', bevel=.013)
    m.rod((0, .046, 0), (0, .08, 0), .136, ORANGE, sides=14)
    _mark(m, transform((0, .081, 0), (-90, 0, 0)), .164)
    for s in (-1, 1):
        m.rod((.215*s, .069, 0), (.327*s, .069, 0), .065, PETROL, 'steel')
        for i in range(5 if not m.lod else 2):
            x = s*(.225+i*(.02 if not m.lod else .08))
            m.rod((x, .069, 0), (x+.009*s, .069, 0), .069, GOLD, 'steel')
        def at(t):
            return (.269*cos(t), .07+.115*sin(t), s*.223*sin(t))
        for i in range(8):
            a, b = at(tau*i/16), at(tau*(i+1)/16)
            m.rod(a, b, .033, STEEL, 'steel', sides=7)
            x, y, z = ((u+v)/2 for u, v in zip(a, b))
            m.rod((x, y, z), (x*.85, y+.093, z*.76), .044, EDGE, 'steel', end=0, sides=4)


def alarm(m):
    # Twin bells, amber pilot and red lanyard.
    m.box((0, .067, 0), (.34, .134, .22), ORANGE, bevel=.024)
    m.box((0, .025, 0), (.349, .05, .228), PETROL, 'rubber', bevel=.013)
    for s in (-1, 1):
        x = s*.11
        m.loft([(x, .128, 0, .105, .105), (x, .158, 0, .106, .106),
                (x, .221, 0, .08, .08), (x, .243, 0, .041, .041)], GOLD, 'steel', sides=16)
        m.rod((x, .239, 0), (x, .256, 0), .017, PETROL, 'steel')
    m.rod((0, .132, 0), (0, .252, 0), .011, STEEL, 'steel')
    m.box((0, .257, 0), (.078, .045, .046), RED, bevel=.011)
    m.box((0, .088, .111), (.216, .058, .009), INK, bevel=.003)
    _stripes(m, transform((0, .088, .116), (0, 0, 0)), 4, .041, .037)
    if not m.lod:
        _trail(m, [(.16, .07, 0), (.247, .031, .044), (.213, .009, .166),
                   (.107, .009, .161), (.112, .056, .099)], .008, RED, 'fabric')


def mine(m):
    m.loft([(0, 0, 0, .197, .197), (0, .032, 0, .235, .235),
            (0, .096, 0, .235, .235), (0, .137, 0, .174, .174)], PETROL, sides=16)
    for y, h, r, col in ((.046, .026, .238, GOLD), (.136, .013, .158, STEEL),
                         (.145, .026, .127, RED), (.17, .004, .089, RUST)):
        m.rod((0, y, 0), (0, y+h, 0), r, col, sides=16)
    for angle in (45, -45):
        m.box((0, .175, 0), (.125, .004, .026), FROST, rot=(0, angle, 0))
    if not m.lod:
        for i in range(8):
            x, z = .192*cos(i*tau/8), .192*sin(i*tau/8)
            m.rod((x, .116, z), (x, .135, z), .016, SILVER, 'steel', sides=6)


def smoke(m):
    for y, h, r, col in ((0, .033, .107, STEEL), (.032, .21, .099, BLUE),
                         (.23, .026, .107, SILVER), (.251, .05, .068, PETROL),
                         (.298, .018, .047, GOLD)):
        m.rod((0, y, 0), (0, y+h, 0), r, col, sides=16)
    for i in range(3):
        m.rod((0, .059+i*.051, 0), (0, .083+i*.051, 0), .101, FROST, sides=16)
    m.box((.045, .321, 0), (.18, .026, .066), STEEL, 'steel', bevel=.007)
    m.box((.128, .219, 0), (.023, .217, .064), STEEL, 'steel', bevel=.007, rot=(0, 0, 4))
    circle = [(-.108+.049*cos(i*tau/10), .287+.049*sin(i*tau/10), .036) for i in range(11)]
    for a, b in zip(circle, circle[1:]):
        m.rod(a, b, .009, GOLD, 'steel', sides=6)


def flare(m):
    for y, h, radius, color in ((0, .134, .054, PETROL), (.128, .276, .057, RED),
                                (.131, .036, .059, GOLD), (.337, .035, .059, FROST),
                                (.399, .042, .065, STEEL), (.435, .038, .058, ORANGE),
                                (.472, .008, .046, GOLD)):
        m.rod((0, y, 0), (0, y+h, 0), radius, color, sides=12)
    if not m.lod:
        for i in range(5):
            y = .011+.023*i
            m.rod((0, y, 0), (0, y+.012, 0), .056, STEEL, 'rubber')
        _mark(m, transform((0, .25, .058), (0, 0, 0)), .078)
    _trail(m, [(-.042, .037, 0), (-.132, .01, -.032), (-.148, .01, .064),
               (-.054, .034, .061), (0, .052, .046)], .009, ORANGE, 'fabric')
