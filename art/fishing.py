"""Trout lying on one flank, snout along +X and dorsal fin towards -Z."""


# X, spine offset in Z, half thickness and half width. The gill cover
# stands proud of the shoulder, then the head tapers to a blunt lip.
SECTIONS = (
    (-.235, -.008, .019, .033), (-.192, -.005, .026, .044),
    (-.111, .001, .047, .078), (-.020, .005, .062, .105),
    (.080, .003, .068, .116), (.165, 0, .063, .106),
    (.191, 0, .066, .103), (.250, -.002, .052, .084),
    (.307, -.001, .034, .055), (.350, .004, .016, .023),
)
# Normalized width and height, from the dark back to the pale belly.
PROFILE = ((-1, 0), (-.78, .62), (-.43, .90), (-.08, 1),
           (.22, .975), (.58, .815), (.84, .545), (1, 0))


def _between(rows, key):
    for a, b in zip(rows, rows[1:]):
        if key <= b[0]:
            t = (key-a[0])/(b[0]-a[0])
            return tuple(u+(v-u)*t for u, v in zip(a[1:], b[1:]))


def _trout(m, cooked):
    scale, shift = (.78, .050) if cooked else (1, 0)
    colors = (('#713323', '#AA4622', '#DD6B21', '#FF9A25', '#FFC451', '#FFE699', '#DA802D')
              if cooked else
              ('#123E66', '#106C9B', '#13ABCF', '#59E7EB', '#A7F4E8', '#FFF7D8', '#79BCC6'))
    rays = (('#7B3020', '#C7571D', '#ED822B', '#FFBF48') if cooked else
            ('#9E3540', '#EF5445', '#FF8055', '#FFC27A'))

    def at(x, y, z):
        return shift+x*scale, (.068+y)*scale, z*scale

    sections = SECTIONS if not m.lod else SECTIONS[::2] + SECTIONS[-1:]
    previous = None
    for x, z, h, w in sections:
        flank = [at(x, h*v, z+w*u) for u, v in PROFILE]
        loop = flank + [at(x, -h*v, z+w*u) for u, v in PROFILE[-2:0:-1]]
        if previous is None:
            m.face(reversed(loop), colors[1])
        else:
            for i, color in enumerate(colors + colors[::-1]):
                j = (i+1) % len(loop)
                m.face((previous[i], previous[j], loop[j], loop[i]), color)
        previous = loop
    m.face(previous, rays[0])

    # Fan folds share a knife edge. The broad roots are embedded in the spine.
    def fin(x, z, points):
        top, bottom = at(x, .019, z), at(x, -.019, z)
        edge = [at(u, .005*(i % 2), v) for i, (u, v) in enumerate(points)]
        for i, (a, b) in enumerate(zip(edge, edge[1:])):
            m.face((top, a, b), rays[(3, 2, 1, 0, 1, 2)[i % 6]])
            m.face((bottom, b, a), rays[1])

    fin(-.219, -.007, [(-.222, -.036), (-.333, -.118), (-.350, -.110),
                       (-.322, -.046), (-.308, -.009), (-.321, .027),
                       (-.347, .091), (-.331, .100), (-.222, .026)])
    fin(.008, -.083, [(.077, -.101), (.018, -.160), (-.032, -.164),
                      (-.065, -.150), (-.042, -.113), (-.048, -.088)])
    fin(-.148, -.043, [(-.121, -.059), (-.166, -.084), (-.185, -.081), (-.174, -.042)])
    fin(.008, .092, [(-.044, .096), (-.068, .150), (-.033, .151), (.045, .101)])
    fin(-.130, .056, [(-.172, .047), (-.198, .096), (-.174, .098), (-.103, .066)])

    # Surface coordinates let the fin, gill and markings follow the facets.
    def skin(x, u, lift=.002):
        z, h, w = _between(sections, x)
        v, = _between(PROFILE, u)
        return at(x, h*v+lift, z+w*u)

    def stripe(path, width, color, lift=.002):
        prev = None
        for x, u, taper in path:
            row = skin(x, u, lift), skin(x+width*taper, u, lift)
            if prev:
                m.face((prev[0], *row, prev[1]), color)
            prev = row

    gill = [(.218, -.65, .1), (.190, -.43, .8), (.177, -.08, 1),
            (.178, .22, 1), (.193, .58, .7), (.213, .74, .1)]
    stripe(gill, .012, colors[0])
    if not m.lod:
        stripe(gill, .004, colors[5], .003)
        jaw = skin(.307, .37), skin(.307, .20)
        m.face((skin(.275, .20), *jaw), rays[0])
        m.face((jaw[1], jaw[0], skin(.350, .28), skin(.350, .08)), rays[0])

    if cooked:
        # Three diagonal scores with a caramelized lip and exposed flesh.
        for x in (-.123, -.032, .059):
            cut = [(x, -.68, .1), (x+.012, -.43, .8), (x+.028, -.08, 1),
                   (x+.043, .22, .9), (x+.059, .58, .1)]
            stripe(cut, .033, '#652A20')
            if not m.lod:
                stripe(cut, .012, '#FFF1A1', .004)
    else:
        for i, (x, u, size) in enumerate([
                (-.161, -.26, .010), (-.102, -.51, .009), (-.071, -.14, .013),
                (-.017, -.50, .014), (.024, -.23, .010), (.077, -.53, .012),
                (.116, -.20, .014), (.149, -.45, .008), (-.128, .09, .008),
                (-.050, -.58, .007), (-.021, .057, .009), (.065, .018, .008),
                (.046, -.68, .007), (.107, -.60, .006), (.149, .04, .008)]):
            if m.lod and i >= 8:
                break
            m.face((skin(x-size, u), skin(x, u+.10), skin(x+size, u), skin(x, u-.10)),
                   colors[0] if i < 12 else '#E2FFFF')

    # Swept pectoral fin, tucked against the visible flank.
    root = skin(.151, .29, .007)
    edge = [skin(x, u, .006) for x, u in
            ((.128, .20), (.072, .32), (.039, .60), (.064, .67), (.129, .52))]
    for i, (a, b) in enumerate(zip(edge, edge[1:])):
        m.face((root, a, b), rays[(0, 1, 2, 3)[i]])

    # A dark pupil in a gold ring, angled with the taper of the head.
    def eye(x, u, lift, radius, color):
        m.ball(skin(x, u, lift), (radius*scale, radius*.46*scale, radius*scale),
               color, rot=(-9, 0, -17), sides=10, rings=4)

    eye(.270, -.24, .001, .026, '#FFDE7C')
    eye(.271, -.24, .008, .019, '#192235')
    if not m.lod:
        eye(.266, -.32, .016, .006, '#FFFFFF')


def fish(m):
    _trout(m, False)


def grilled(m):
    _trout(m, True)
    # Only the exposed sections of the whittled skewer, with two cord turns.
    def stick(start, end, r, tip, color, mat='wood'):
        m.rod((start, .053, 0), (end, .053, 0), r, color, mat, end=tip, sides=8)

    stick(-.397, -.369, .014, .021, '#FFBE6A')
    stick(-.369, -.122, .021, .010, '#A8532B')
    for x in (-.345, -.323):
        stick(x, x+.014, .023, .023, '#FFCE79', 'fabric')
    stick(.313, .397, .014, 0, '#EC9D46')
