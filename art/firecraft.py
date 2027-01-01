"""A pitch torch and a laid hearth. Light and flames belong to the active item."""

from math import cos, radians, sin

from basecamp import OAK, RUST
from geometry import transform


CHAR = '#302932'
SAP = '#F2B56B'


def _wrap(m, rows):
    # Each tilted edge is shared by adjacent folds. The narrow return under
    # the next strip gives the wound cloth a sawtooth profile in silhouette.
    circle = m._circle(16)
    prev = None
    for y, radius, tilt, color in rows:
        ring = [(radius*u, y+tilt*u, -radius*v) for u, v in circle]
        if prev is None:
            m.face(reversed(ring), color, 'fabric')
        else:
            m._shell([prev, ring], color, 'fabric', caps=False)
        prev = ring
    m.face(prev, color, 'fabric')


def torch(m):
    # Whittled staff, with one branch cut back just below the bindings.
    circle = m._circle(12)
    grain = ('#9D5832', '#CE8650', '#B96C38', '#93502E', '#D99857', '#B77442')
    rows = [[(x+r*u, y, -r*v) for u, v in circle] for x, y, r in (
        (0, 0, .023), (0, .013, .027), (0, .082, .022), (0, .26, .021),
        (-.006, .398, .023), (-.004, .462, .027), (0, .532, .026), (0, .607, .03))]
    for a, b in zip(rows, rows[1:]):
        for i in range(len(circle)):
            m.face((a[i-1], a[i], b[i], b[i-1]), grain[i % len(grain)], 'wood')
    m.face(reversed(rows[0]), SAP, 'wood')
    m.rod((-.009, .427, 0), (-.042, .462, .006), .021, OAK, 'wood', end=.013)
    m.rod((-.042, .462, .006), (-.045, .465, .006), .013, SAP, 'wood', end=.011)

    # Overlapping strips of hide, locked off at both ends with red cord.
    grip = [(.062, .023, 0, OAK), (.071, .03, 0, RUST), (.082, .03, .004, '#D5592B')]
    for i in range(6):
        y = .083+i*.028
        grip.extend([(y, .026, .005, '#382633'), (y+.024, .029, .005, '#674038')])
    grip.extend([(.255, .03, 0, RUST), (.265, .03, 0, '#D5592B'), (.27, .022, 0, OAK)])
    _wrap(m, grip)

    # A flared bundle of resin-soaked rags. Alternating bias cuts expose
    # amber folds underneath the dark, tarred outside of the roll.
    _wrap(m, [(.523, .026, 0, OAK), (.539, .038, 0, '#4D2A25'),
              (.574, .04, .003, '#80482D'), (.585, .052, .006, '#642728'),
              (.615, .06, .013, '#BE3920'), (.619, .055, .013, '#78251D'),
              (.639, .066, .014, '#FFAB3C'), (.644, .061, .014, '#9F421B'),
              (.678, .072, -.012, '#EA5820'), (.683, .066, -.012, '#88261B'),
              (.703, .073, -.013, '#FF9328'), (.706, .067, -.013, '#963119'),
              (.739, .076, .01, '#BA3821'), (.745, .07, .01, '#611F20'),
              (.758, .071, .008, '#80302A'), (.773, .063, -.003, CHAR),
              (.779, .051, -.003, '#514047')])
    for y in (.542, .554, .566):
        m.rod((0, y-.005, 0), (0, y+.005, 0), .043, '#E6A356', 'fabric', sides=12)
    # The knotted ends hang down on one side of the collar.
    m.ball((.031, .554, .029), (.019, .017, .016), '#AC582A', 'fabric', sides=8, rings=4)
    for x, y in ((.036, .481), (.06, .507)):
        m.rod((.03, .554, .03), (x, y, .039), .009, '#CF7130', 'fabric', end=.006, sides=6)

    # Uneven, spent splints protrude from the crown, not an emissive wick.
    for x, z, height, yaw in [(-.03, .011, .79, 25), (.01, .026, .795, -17),
                              (.031, -.012, .787, 38), (-.009, -.024, .8, -32)]:
        m.box((x, height-.021, z), (.032, .042, .03), CHAR, 'wood',
              bevel=.004, rot=(0, yaw, 0))


def _hearth_stones(m):
    # A broken octagon on a flat foot, with the top sheared across the grain.
    outline = [(-1, -.27), (-.64, -.84), (.21, -1), (.94, -.6),
               (1, .24), (.52, .88), (-.33, .96), (-.92, .51)]
    slate = ('#566779', '#374858', '#707C87', '#4A5667', '#606A74')
    for i, (yaw, twist, reach, width, depth, height) in enumerate([
            (0, 8, .282, .088, .068, .083), (32, -9, .274, .079, .077, .104),
            (64, 13, .283, .088, .061, .074), (98, -6, .277, .091, .071, .091),
            (132, 6, .285, .087, .064, .112), (165, -15, .274, .078, .076, .081),
            (196, 5, .28, .084, .071, .098), (228, 17, .279, .081, .068, .07),
            (261, -7, .277, .088, .073, .101), (294, 9, .282, .092, .062, .085),
            (328, -12, .275, .079, .073, .095)]):
        a = radians(yaw)
        at = transform((reach*sin(a), 0, reach*cos(a)), (0, yaw+twist, 0))
        slope = .15 if i % 2 else -.12
        rows = [(0, .8, 0, 0), (.34, 1, 0, 0), (.74, .93, .04, slope), (1, .62, -.09, slope)]
        if m.lod:
            rows = [rows[0], (.52, 1, 0, 0), rows[-1]]
        loops = [[at((width*(r*u+shift), height*(y+tilt*u), -depth*r*v))
                  for u, v in outline] for y, r, shift, tilt in rows]
        m._shell(loops, slate[i % len(slate)], 'stone')


def _billet(m, pos, yaw, half, radius):
    # A split flat on the underside; pine bark at the ends gives way to a
    # scorched waist over the fire bed. Offset the burn across the facets.
    at = transform(pos, (0, yaw, 0))
    section = [(-.81, -.59), (-.16, -.99), (.58, -.82), (.96, -.24),
               (.85, .53), (.22, .97), (-.56, .81), (-.81, .45)]
    bark = ('#D48C4A', '#773F2B', '#A15730', '#C3753F', '#8E482A', '#AD6031', '#70351F', '#B96734')
    rows = []
    for f in (-1, -.46, .46, 1):
        rows.append([at((half*f if abs(f) == 1 else half*f+(.016 if i % 3 else -.014),
                         radius*u, radius*v)) for i, (u, v) in enumerate(section)])
    for j, (a, b) in enumerate(zip(rows, rows[1:])):
        for i, color in enumerate(bark):
            if j == 1:
                color = CHAR if i % 3 else '#513431'
            m.face((a[i-1], a[i], b[i], b[i-1]), color, 'wood')

    for side, outer in ((-1, rows[0][::-1]), (1, rows[-1])):
        if not m.lod:
            for scale, color in ((.86, OAK), (.6, '#FFD291'), (.47, '#C5733C')):
                inner = [at((side*half, radius*u*scale, radius*v*scale))
                         for u, v in section[::side]]
                m._shell([outer, inner], color, 'wood', caps=False)
                outer = inner
        m.face(outer, SAP, 'wood')
        # Radial seasoning check running in from the rough cut.
        check = [(.83, -.24), (.09, .06), (.73, -.36)]
        m.face([at((side*(half+.0006), radius*u, radius*v)) for u, v in check[::side]],
               '#6E3724', 'wood')


def campfire(m):
    _hearth_stones(m)
    m.loft([(0, 0, 0, .23, .23), (0, .012, 0, .237, .237), (0, .025, 0, .19, .19)],
           '#443F46', 'stone', sides=20)
    for i in range(17):
        if m.lod and i % 2:
            continue
        a = radians(i*137)
        r = (.18, .157, .195, .12)[i % 4]
        x, z = r*cos(a), r*sin(a)
        m.rod((x, .014, z), (x+.006, .033+.007*(i % 3), z-.004), .032,
              (CHAR, '#654038', '#242433', '#746462')[i % 4], 'wood', end=.021, sides=5)

    # Two courses laid across one another, leaving a central air channel.
    _billet(m, (-.012, .057, -.079), -8, .187, .042)
    _billet(m, (.009, .057, .081), 4, .193, .042)
    _billet(m, (-.073, .127, .004), 82, .183, .04)
    _billet(m, (.074, .127, -.012), 96, .19, .04)
    for i, (x, y, z, yaw, half) in enumerate([
            (0, .045, -.018, 4, .141), (0, .047, .015, -5, .16),
            (-.008, .172, -.033, 27, .139), (.01, .172, .049, 12, .122),
            (0, .186, .012, -31, .135)]):
        at = transform((x, y, z), (0, yaw, 0))
        m.rod(at((-half, 0, 0)), at((half, 0, 0)), .01,
              ('#C47539', SAP, '#E39A50')[i % 3], 'wood', end=.006, sides=5)
