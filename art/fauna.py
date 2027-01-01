"""Winter wildlife. Profiles and rig dimensions in cm; animals look along +Z."""

from math import acos, atan2, cos, degrees, hypot, pi, radians, sin, tau


_SIDES = ((1, 'Left'), (-1, 'Right'))
_INK = '#211F26'
_IVORY = '#FFF0D2'


def _m(values):
    return tuple(v*.01 for v in values)


def _ball(m, center, radii, color, rot=(0, 0, 0), sides=10, rings=6, mat='fabric'):
    m.ball(_m(center), _m(radii), color, mat, rot=rot, sides=sides, rings=rings)


def _loft(m, profile, color, sides=10, *, caps=True):
    m.loft([_m(row) for row in profile], color, 'fabric', sides=sides, caps=caps)


def _coat(m, profile, colors):
    """Cross sections (z, y, half-width, half-height), belly to saddle colors."""
    n = 8 if m.lod else 16
    circle = [(cos(tau*i/n), sin(tau*i/n)) for i in range(n)]
    rings = [[_m((w*x, y+h*v, z)) for x, v in circle] for z, y, w, h in profile]
    m.face(reversed(rings[0]), colors[1], 'fabric')
    for a, b in zip(rings, rings[1:]):
        for i, (_, v) in enumerate(circle):
            height = (circle[i-1][1]+v)*.5
            band = 0 if height < -.65 else 1 if height < 0 else 2 if height < .65 else 3
            m.face((a[i-1], a[i], b[i], b[i-1]), colors[band], 'fabric')
    m.face(rings[-1], colors[1], 'fabric')


def _ease(t):
    t = max(0, min(1, t))
    return t*t*(3-2*t)


def _blend(axis, *zones):
    def weights(point):
        v = point[axis]*100
        for a, b, center, span in zones:
            f = _ease(.5+(v-center)/span)
            if f < 1:
                return {a: 1-f, b: f}
        return {b: 1}
    return weights


def _leg(m, name, x, joints, profile, coat, boot, paw, claws=False):
    (y, z), (knee, bend), (heel, ankle) = joints
    width, back, reach = paw
    for s, side in _SIDES:
        upper = side+name
        lower, foot = upper+'Shin', upper+'Paw'
        m.joint(upper, 'Body', _m((s*x, y, z)))
        m.joint(lower, upper, _m((s*x, knee, bend)))
        m.joint(foot, lower, _m((s*x, heel, ankle)))
        m.bone = _blend(1, (foot, lower, heel, heel), (lower, upper, knee, .6*y),
                        (upper, 'Body', y+.08*y, .35*y))
        _loft(m, [(s*x, *row) for row in profile], coat, 12)
        m.bone = foot
        _loft(m, [(s*x, 0, ankle+(reach-back)*.5, width*.91, (reach+back)*.46),
                  (s*x, heel*.55, ankle+(reach-back)*.5, width, (reach+back)*.5),
                  (s*x, heel*1.12, ankle, width*.79, back),
                  (s*x, heel*1.35, ankle, width*.48, back*.54)], boot, 12)
        if not m.lod or claws:
            for i in (-1, 0, 1):
                toe = s*x+i*width*.56
                tip = ankle+reach*(1-.12*abs(i))
                if not m.lod:
                    _ball(m, (toe, heel*.38, tip-width*.26), (width*.37, heel*.37, width*.42),
                          boot, sides=8, rings=4)
                if claws:
                    m.rod(_m((toe, heel*.48, tip)), _m((toe, .45, tip+width*.47)),
                          width*.00155, '#E9CC98', 'fabric', end=0, sides=6)


def _plant(rot, joints, limb, fore, pitch, dy, dz, lift, reach, curl):
    """Solve the two links in the sagittal plane, keeping planted paws level."""
    lower, foot = limb+'Shin', limb+'Paw'
    _, y, z = joints[limb][1]
    _, ky, kz = joints[lower][1]
    _, hy, hz = joints[foot][1]
    _, by, bz = joints['Body'][1]
    c, s = cos(radians(pitch)), sin(radians(pitch))
    down = by+(y-by)*c-(z-bz)*s+dy-hy-lift
    along = bz+(y-by)*s+(z-bz)*c+dz-hz-reach
    a, b = hypot(y-ky, z-kz), hypot(ky-hy, kz-hz)
    joint = acos(max(-1, min(1, (down*down+along*along-a*a-b*b)/(2*a*b))))
    if fore:
        joint = -joint
    top = atan2(along, down)-atan2(b*sin(joint), a+b*cos(joint))
    upper = degrees(top-atan2(z-kz, y-ky))
    shin = degrees(top+joint-atan2(kz-hz, ky-hy))
    rot[limb] = (upper-pitch, 0, 0)
    rot[lower] = (shin-upper, 0, 0)
    rot[foot] = (curl-shin, 0, 0)


def _step(t, stride, support):
    # Match ground velocity on both ends of the swinging arc.
    v = (t+.5) % 1-.5
    if abs(v) <= support*.5:
        return 0, -stride*v, 0
    u = (t % 1-support*.5)/(1-support)
    swing = sin(pi*u)**2
    return stride*.106*swing, stride*(_ease(u)-u*(1-support)-support*.5), swing*(24-30*u)


def _motion(m, animal, stride, duration):
    hare, grizzly = animal == 'rabbit', animal == 'bear'
    joints = m.joints

    def pose(action, t):
        a = tau*t
        rot = {}
        if action == 'Idle':
            breath = sin(a)
            pitch = -1.25*breath
            dy, dz = stride*.006*breath, 0
            head = (2*sin(2*a), (15 if hare else 9)*breath, 3*sin(a))
            tail = (5*sin(2*a), 14*sin(a), 0)
            jaw = 2*(1-cos(2*a))
        elif action == 'Gait':
            if hare:
                pitch = -13*sin(a)
                dy = .093*sin(pi*_ease((t-.14)/.62))-.012
            else:
                pitch = 1.5*sin(2*a)+.5*sin(a)
                dy = -stride*(.019+.013*cos(2*a))
            dz = 0
            fold = (22 if hare else 9)+6*sin(2*a)
            head = (-.7*pitch+2*sin(2*a), 0, 3*sin(a))
            tail = (14+8*sin(2*a), 12*sin(a), 0)
            jaw = 7+3*sin(2*a)
        else:
            # A held crouch, then a fast drive. Frame 18/30 is contact.
            load = _ease(t/.36)-_ease((t-.39)/.21)
            hit = _ease((t-.39)/.21)-_ease((t-.6)/.4)
            spring = sin(pi*_ease((t-.36)/.42))
            fold = 26*(load+hit)
            pitch = (-10 if grizzly else 7)*load+(11 if grizzly else 7)*hit
            dy = stride*(-.066*load+(.18 if hare else .041)*spring-.036*hit)
            dz = stride*(-.078*load+.17*hit)
            head = (-8*load+(-13 if hare else 6)*hit, 10*load-6*hit, -6*hit)
            tail = (-9*load+25*hit, 7*hit, 0)
            jaw = 30*(_ease(t/.4)-_ease((t-.51)/.09))+5*hit
        rot.update(Body=(pitch, 0, 0), Head=head, Tail=tail)
        if not hare:
            rot['Jaw'] = (jaw, 0, 0)
        for s, side in _SIDES:
            if action == 'Idle':
                twitch = sin(pi*_ease((t-(.16 if s > 0 else .63))/.19))**2
                rot[side+'Ear'] = (-13*twitch, 23*s*twitch, -9*s*twitch)
            else:
                rot[side+'Ear'] = (-fold, 0, -s*fold*.32)
            for fore, leg in ((True, 'Fore'), (False, 'Hind')):
                lift = reach = curl = 0
                if action == 'Gait':
                    if hare:
                        phase = t+(.19+.026*s if fore else -.052)
                        lift, reach, curl = _step(phase, stride, .30)
                    else:
                        phase = t+(.5 if fore == (s > 0) else 0)
                        lift, reach, curl = _step(phase, stride, .51 if grizzly else .44)
                elif action == 'Strike':
                    if hare:
                        lift, reach = max(0, dy)+.04*spring, dz+(.07 if fore else -.07)*spring
                    elif fore:
                        if grizzly and s < 0:
                            lift = stride*(.34*load+.23*spring)
                            reach = stride*(.13*load+.50*hit)
                            curl = -32*load-18*spring
                        else:
                            lift, reach, curl = stride*.096*spring, stride*.24*hit, -18*spring
                _plant(rot, joints, side+leg, fore, pitch, dy, dz, lift, reach, curl)
        return rot, {'Body': (0, dy, dz)}

    for name, seconds, frames in [('Idle', 3.2, 48), ('Gait', duration, 32), ('Strike', 1, 30)]:
        m.clip(name, seconds, frames, lambda t, action=name: pose(action, t))


def _head(m, body, head, ear, tail, jaw=None):
    m.joint('Body', None, _m((0, *body)))
    m.joint('Head', 'Body', _m((0, *head)))
    for s, side in _SIDES:
        m.joint(side+'Ear', 'Head', _m((s*ear[0], *ear[1:])))
    m.joint('Tail', 'Body', _m((0, *tail)))
    if jaw:
        m.joint('Jaw', 'Head', _m((0, *jaw)))


def _eyes(m, center, size, yaw, iris, brow):
    x, y, z = center
    for s, _ in _SIDES:
        def spot(out, up, radii, color, mat='glass'):
            p = s*(x+size*out*sin(radians(yaw))), y+size*up, z+size*out*cos(radians(yaw))
            _ball(m, p, tuple(size*r for r in radii), color, (0, yaw*s, 14*s), 10, 6, mat)
        spot(0, 0, (1.36, 1.1, .62), brow, 'fabric')
        spot(.33, 0, (.88, .86, .54), iris)
        if iris != _INK:
            spot(.71, 0, (.43, .65, .26), _INK)
        if not m.lod:
            spot(.88, .28, (.17, .17, .11), _IVORY)


def _mouth(m, center, width, length, depth, fur):
    y, z = center
    m.bone = 'Jaw'
    _ball(m, (0, y-depth*.59, z), (width, depth, length), fur)
    _ball(m, (0, y, z+.5), (width*1.04, depth*.57, length), _INK)
    _ball(m, (0, y+depth*.32, z+length*.16), (width*.67, depth*.36, length*.76), '#AF5250')
    m.bone = 'Head'
    for s, _ in _SIDES:
        m.rod(_m((s*width*.69, y+depth*.87, z+length*.54)),
              _m((s*width*.68, y-depth*1.05, z+length*.65)), depth*.0044,
              _IVORY, 'fabric', end=0, sides=7)


def wolf(m):
    slate, smoke, silver, bib = '#536275', '#344052', '#99A9AF', '#F3E7CE'
    _head(m, (56, -15), (70, 39), (9, 84, 44), (62, -71), (68, 54))
    m.bone = _blend(2, ('Body', 'Head', 37, 31))
    _coat(m, [(-82, 55, 7, 10), (-71, 56, 16, 17), (-57, 55, 20, 21),
              (-36, 57, 17, 17), (-21, 56, 17, 18), (3, 55, 21, 24),
              (19, 56, 22, 26), (32, 60, 20, 24), (44, 70, 14, 15)],
          (bib, silver, slate, smoke))
    _loft(m, [(0, 32, 24, 0, 0), (0, 47, 29, 13, 9), (0, 64, 36, 17, 12),
              (0, 78, 37, 12, 8)], bib)
    for s, _ in _SIDES:
        for x, y, z, color in [(17, 63, 24, slate), (16, 67, 37, silver), (14, 69, 47, bib)]:
            _loft(m, [(s*(x+8), y-17, z-12, 0, 0), (s*x, y-2, z, 6, 10),
                      (s*(x-3), y+10, z+2, 5, 8), (s*(x-7), y+15, z, 0, 0)], color, 8)
    m.bone = 'Tail'
    _coat(m, [(-131, 18, 1, 2), (-126, 22, 5, 7), (-116, 29, 10, 14),
              (-102, 40, 12, 17), (-90, 52, 10, 13), (-76, 61, 8, 11), (-66, 62, 5, 7)],
          (silver, silver, slate, smoke))
    _ball(m, (0, 24, -124), (7, 7.5, 13), smoke, (-34, 0, 0), 8, 5)
    m.bone = 'Head'
    _coat(m, [(31, 74, 10, 11), (43, 75, 18, 17), (52, 75, 17, 15),
              (61, 74, 12, 11), (66, 72, 8.5, 7), (78, 71, 6, 5)],
          (bib, bib, slate, smoke))
    _ball(m, (0, 70, 71), (8, 4.9, 10), bib)
    _ball(m, (0, 73, 79.5), (5.7, 3.7, 3.5), _INK, mat='glass')
    for s, side in _SIDES:
        _ball(m, (s*10, 80.8, 60), (5.8, 1.7, 2.6), silver, (0, 39*s, 20*s), 8, 4)
        _loft(m, [(s*22, 63, 41, 0, 0), (s*15, 71, 50, 5.5, 8),
                  (s*11, 76, 52, 4.5, 8)], bib, 8)
        m.bone = side+'Ear'
        _loft(m, [(9*s, 81, 44, 8, 6), (10*s, 89, 44, 6.9, 4.7),
                  (15*s, 104, 41, 0, 0)], smoke, 8)
        _loft(m, [(10*s, 86, 48.4, 4, 1.5), (11*s, 90, 48, 4, 1.3),
                  (14.4*s, 101, 42.7, 0, 0)], '#C58E7A', 6)
        m.bone = 'Head'
    _eyes(m, (10.2, 77.8, 62), 2.65, 43, '#FFB427', _INK)
    _mouth(m, (66, 68), 6.5, 11.4, 3, silver)
    _leg(m, 'Fore', 13, ((60, 20), (35, 9), (8, 23)),
         [(4, 23, 4, 5), (12, 21, 4.3, 5), (24, 19, 5, 6), (35, 14, 7, 8),
          (50, 17, 9, 12), (60, 20, 9, 13), (71, 17, 4, 8)], silver, bib, (6, 5, 11))
    _leg(m, 'Hind', 12, ((56, -57), (33, -44), (8, -62)),
         [(4, -62, 4, 5), (10, -63, 4.4, 5), (18, -65, 5.3, 6), (28, -51, 7, 9),
          (36, -48, 9, 13), (51, -57, 11, 18), (62, -58, 9, 14), (71, -59, 4, 7)],
         slate, silver, (6, 5, 11))
    _motion(m, 'wolf', 1.32, .58)


def bear(m):
    chestnut, cinnamon, cocoa, tan = '#803F26', '#AC6033', '#492A25', '#DA9C5E'
    _head(m, (85, -18), (104, 59), (20, 131, 73), (100, -108), (102, 86))
    m.bone = _blend(2, ('Body', 'Head', 60, 41))
    _coat(m, [(-120, 84, 12, 17), (-108, 84, 35, 34), (-84, 82, 46, 45),
              (-56, 82, 45, 44), (-27, 83, 41, 43), (-3, 86, 45, 50),
              (20, 93, 49, 54), (40, 92, 46, 50), (58, 92, 36, 40), (75, 102, 23, 24)],
          (cocoa, chestnut, chestnut, cinnamon))
    _loft(m, [(0, 60, 56, 0, 0), (0, 81, 58, 25, 11), (0, 103, 59, 32, 17),
              (0, 120, 53, 24, 13)], cocoa, 12)
    m.bone = 'Tail'
    _ball(m, (0, 100, -114), (9, 9, 10), chestnut)
    m.bone = 'Head'
    _coat(m, [(53, 106, 19, 20), (69, 108, 31, 30), (82, 109, 30, 28),
              (96, 107, 23, 22), (104, 104, 15, 13)], (cocoa, chestnut, chestnut, cinnamon))
    for s, side in _SIDES:
        _ball(m, (s*17, 119, 97), (8, 3, 3.5), cinnamon, (0, 38*s, 19*s), 8, 5)
        _loft(m, [(s*34, 82, 44, 0, 0), (s*27, 98, 65, 9, 12),
                  (s*23, 113, 71, 9, 15), (s*19, 124, 67, 0, 0)], '#713824')
        m.bone = side+'Ear'
        _ball(m, (s*23, 135, 73), (10.4, 11.5, 6.7), chestnut, (0, 24*s, 0))
        _ball(m, (s*24.5, 135.8, 77), (6.6, 7.7, 3), cocoa, (0, 24*s, 0))
        m.bone = 'Head'
    _eyes(m, (16, 114.6, 99.6), 3.8, 39, '#E79738', cocoa)
    _coat(m, [(91, 104, 13, 14), (102, 104, 16, 13), (114, 103, 14, 10),
              (120, 104, 9, 6)], (tan, tan, tan, '#BE7946'))
    _ball(m, (0, 109, 118), (10, 6.3, 5.1), '#372A28', mat='glass')
    if not m.lod:
        for s, _ in _SIDES:
            _ball(m, (4*s, 109.8, 122.2), (2.3, 1.6, 1), _INK, (0, 13*s, 22*s), 8, 4)
    _mouth(m, (95, 104), 12.5, 15, 5.8, '#B77344')
    _leg(m, 'Fore', 28, ((88, 34), (48, 16), (12, 38)),
         [(6, 38, 11, 13), (19, 36, 12, 14), (33, 32, 14, 17), (49, 22, 17, 21),
          (71, 30, 21, 25), (88, 34, 22, 26), (107, 32, 19, 22), (124, 26, 9, 14)],
         chestnut, cocoa, (14, 12, 22), claws=True)
    _leg(m, 'Hind', 27, ((84, -82), (47, -63), (12, -85)),
         [(6, -85, 11, 13), (23, -88, 13, 16), (38, -77, 17, 20), (49, -72, 19, 23),
          (70, -79, 22, 28), (86, -83, 21, 27), (105, -84, 14, 21), (114, -82, 8, 13)],
         chestnut, cocoa, (14, 14, 22), claws=True)
    _motion(m, 'bear', 1.8, .8)


def rabbit(m):
    ash, pearl, milk, tip = '#A09185', '#D5C6B5', '#FFF4DE', '#473C40'
    _head(m, (23, -4), (31, 14), (5, 44, 19), (22, -34))
    m.bone = _blend(2, ('Body', 'Head', 14, 18))
    _coat(m, [(-39, 21, 5, 6), (-34, 22, 13, 14), (-24, 23, 16, 18),
              (-11, 22, 15, 17), (1, 21, 13, 14), (12, 22, 12, 14), (20, 30, 8, 10)],
          (milk, pearl, pearl, ash))
    _ball(m, (0, 23, 13), (11, 13, 8), milk)
    m.bone = 'Tail'
    _ball(m, (0, 24, -38), (6.7, 7.7, 6.5), milk)
    m.bone = 'Head'
    _coat(m, [(7, 34, 5, 5), (11, 36, 9, 10), (18, 37, 12, 12.5), (24, 37, 12.5, 12.6),
              (32, 35, 10, 10), (38, 33, 5.1, 5.2)], (milk, pearl, pearl, ash))
    for s, side in _SIDES:
        _ball(m, (4.1*s, 31.5, 35), (5, 4.5, 4.7), milk)
        m.bone = side+'Ear'
        _loft(m, [(s*5, 42, 19, 2.8, 3.3), (s*6, 50, 17, 4.1, 3),
                  (s*9, 61, 13, 5.4, 2.8), (s*10, 67, 11, 4.3, 2.1)], pearl)
        _loft(m, [(s*10, 67, 11, 4.3, 2.1), (s*10.6, 71, 10, 2.6, 1.7),
                  (s*11, 73, 9.5, 0, 0)], tip, caps=False)
        _loft(m, [(s*5.7, 48, 20, 0, 0), (s*7, 54, 18.1, 2.6, 1.2),
                  (s*9, 61, 15.4, 3.4, 1.1), (s*10.3, 68, 12.9, 0, 0)], '#E48F8A', 8)
        m.bone = 'Head'
    _eyes(m, (9.5, 38.3, 30.6), 3.05, 56, _INK, milk)
    _ball(m, (0, 34, 39.4), (2.4, 1.6, 1.4), '#B85F5B', sides=8, rings=4)
    _leg(m, 'Fore', 7, ((24, 11), (14, 5), (4, 15)),
         [(2, 15, 2.8, 3), (7, 13, 3.2, 3.5), (15, 7, 4, 4.6),
          (22, 11, 4.7, 6.2), (29, 10, 3.1, 4)], pearl, milk, (3.8, 3, 8))
    _leg(m, 'Hind', 10, ((25, -22), (14, -10), (5, -26)),
         [(2, -26, 3.5, 4), (6, -25, 5, 6), (10, -19, 6, 12), (16, -17, 8, 15),
          (24, -20, 8.5, 15), (31, -22, 6.6, 12), (36, -22, 3, 6)],
         pearl, milk, (5.5, 5, 18))
    _motion(m, 'rabbit', .83, .47)
