"""Seeded boreal woodland and coastal rock formations. World units are metres."""

from math import cos, sin, tau
from random import Random


_SNOW = ('#F4FAFF', '#D9EBFB', '#E7F4FF')


def _trunk(m, seed, bark, *, birch=False):
    # All species share the same waist (~30 cm radius at the strike). Cut
    # away the upper shaft with the foliage, never the point of impact.
    crown = m.part('Crown')
    rng = Random(seed)
    n = 8 if m.lod else 12
    rings = [(0, .425), (.53, .325), (1.68, .29), (2.55, .245)]
    radii = [rng.uniform(.96, 1.04) for _ in range(n)]
    loops = [[(r*k*sin(i*tau/n), y, r*k*cos(i*tau/n)) for i, k in enumerate(radii)]
             for y, r in rings]
    m.face(reversed(loops[0]), bark[0], 'wood')
    m.face(loops[-2], bark[0], 'wood')
    crown.face(loops[-1], bark[0], 'wood')
    for i in range(n):
        tone = rng.choice(bark)
        for part, lower, upper in zip((m, m, crown), loops, loops[1:]):
            part.face([lower[i-1], lower[i], upper[i], upper[i-1]], tone, 'wood')
        # Inset tapered slivers follow each facet: birch has dark transverse
        # lenticels, the conifers have long vertical fissures.
        for j in range(4 if birch else 2):
            if m.lod and (j % 2 or not birch):
                continue
            angle = (i-.5)*tau/n
            y = .64 + j*.44 + rng.uniform(-.14, .14) if birch else .85 + j*.97
            r = .325 - .034*(y-.53)
            w, h = (rng.uniform(.075, .132), rng.uniform(.018, .06)) if birch else (.024, rng.uniform(.18, .55))
            x, z = sin(angle), cos(angle)
            d = r*cos(tau/(2*n))*(radii[i-1]+radii[i])*.5+.008
            part = crown if y+h > rings[-2][0] else m
            part.face([(x*(d-.034*v)+z*u, y+v, z*(d-.034*v)-x*u)
                       for u, v in [(-w, -h*.6), (w*.38, -h), (w, h*.63), (-w*.15, h)]],
                      '#413B3B' if birch else bark[0], 'wood')
    for i in range(6):
        a = i*tau/6 + rng.uniform(-.23, .23)
        x, z = sin(a), cos(a)
        m.rod((.18*x, .46, .18*z), (.6*x, .07, .6*z),
              .145, bark[0], 'wood', end=.065, sides=6)
        m.ball((.38*x, .10, .38*z), (.32, rng.uniform(.15, .26), .29),
               rng.choice(_SNOW), 'snow', sides=7, rings=4)
    return crown


def _bough(m, origin, angle, length, width, sag, tint, snow):
    """A projecting spray of needles with a shorter, rounded cap of snow."""
    x, y, z = origin
    dx, dz = sin(angle), cos(angle)
    profile = [(0, .43), (.34, 1), (.70, .78), (1, .055)]
    if m.lod:
        profile = [(0, .58), (.49, 1), (1, .08)]
    for color, mat, section in (
        (tint, 'fabric', [(1, -.16), (.35, .24), (-.6, .15), (-1, -.12), (0, -.52)]),
        (snow, 'snow', [(.94, .01), (.71, .35), (.05, .59), (-.6, .45), (-.94, .08), (0, -.06)]),
    ):
        if not color:
            continue
        cap = mat == 'snow'
        if m.lod:
            section = [(.92, .05), (0, .56), (-.92, .05), (0, -.08)] if cap else [
                (1, -.14), (0, .22), (-1, -.14), (0, -.45)]
        loops = []
        for t, scale in profile:
            radius = width*scale
            d = length*t*(.87 if cap else 1)
            center = y - sag*(d/length)**1.65 + (.14*radius+.017 if cap else 0)
            loops.append([(x + dx*d + dz*u*radius, center + h*radius, z + dz*d - dx*u*radius)
                          for u, h in section])
        m._shell(loops, color, mat)


def spruce(m, seed):
    """Deep blue-green spire with heavy skirts of snow."""
    crown = _trunk(m, seed, ('#583631', '#764435', '#8C5640', '#714236'))
    rng = Random(seed)
    crown.loft([(0, 2.43, 0, .232, .232), (0, 4.9, 0, .12, .12), (.02, 6.9, 0, .025, .025)],
               '#754638', 'wood', sides=9)
    for i in range(9):
        count = 9-i//2
        for j in range(count):
            angle = (j+rng.uniform(-.15, .15))*tau/count + i*2.4
            span = (1.62-.158*i)*rng.uniform(.88, 1.08)
            root = (0, 3.58+.393*i+rng.uniform(-.09, .09), 0)
            sag = span*rng.uniform(.29, .44)
            width = span*rng.uniform(.36, .49)
            tint = rng.choice(('#185256', '#1D434E', '#2D6662', '#19434A'))
            snow = rng.choice(_SNOW)
            _bough(crown, root, angle, span, width, sag, tint, snow)
            if not m.lod:
                for side in (-1, 1):
                    _bough(crown, root, angle+.23*side, span*.84, width*.50, sag*1.12, tint, None)
                if i < 4 and j % 3 == 0:
                    pos = sin(angle)*span*.71, root[1]-sag*.62-width*.47, cos(angle)*span*.71
                    crown.ball(pos, (.052, .11, .052), '#995539', 'wood', sides=6, rings=4)
    crown.loft([(0, 6.46, 0, .26, .24), (.03, 6.85, 0, .15, .14), (.06, 7.16, 0, 0, 0)],
               _SNOW[0], 'snow', sides=8)


def _limb(m, start, tip, width, end, color, snow=False):
    m.rod(start, tip, width, color, 'wood', end=end, sides=6 if width < .07 else 8)
    if snow:
        a = start[0], start[1]+width*.85, start[2]
        b = tip[0], tip[1]+end*.9, tip[2]
        m.rod(a, b, width*.79, _SNOW[2], 'snow', end=end*.83, sides=7)


def pine(m, seed):
    """An open, wind-swept crown. Flat fans sit at the ends of russet limbs."""
    crown = _trunk(m, seed, ('#693729', '#99482D', '#B45D35', '#934A33'))
    rng = Random(seed)
    spine = [(0, 2.42, 0), (.17, 3.25, -.09), (.04, 4.03, .06),
             (.44, 4.73, .10), (.79, 5.28, -.05)]
    for i, (a, b) in enumerate(zip(spine, spine[1:])):
        _limb(crown, a, b, .235-.044*i, .195-.044*i, '#B76239')
    for i in range(12):
        level = i//3
        root = spine[level]
        angle = 2.4*i + .4
        dx, dz = sin(angle), cos(angle)
        reach = rng.uniform(1.01, 1.36)-level*.125
        fork = root[0]+dx*reach*.56, root[1]+.54, root[2]+dz*reach*.56
        tip = root[0]+dx*reach, root[1]+rng.uniform(.71, 1.05), root[2]+dz*reach
        _limb(crown, root, fork, .119, .075, '#78422F')
        _limb(crown, fork, tip, .083, .03, '#864B31', True)
        for j in range(7):
            a = angle+(j-3)*.85
            length = rng.uniform(.55, .86)
            tint = rng.choice(('#215347', '#35705A', '#37684E', '#447954'))
            _bough(crown, tip, a, length, length*.56, rng.uniform(-.06, .19),
                   tint, rng.choice(_SNOW) if j % 3 else None)
        _bough(crown, tip, angle+.35, .44, .46, -.2, '#356850', _SNOW[0])


def birch(m, seed):
    """Paper bark, a forked leader and fine dark twigs on snow-lined limbs."""
    crown = _trunk(m, seed, ('#B5AC9E', '#EBE5D4', '#FAF2D9', '#DFD9CB'), birch=True)
    rng = Random(seed)
    for i in range(5):
        a = i*2.4+.23
        dx, dz = sin(a), cos(a)
        height = rng.uniform(4.95, 5.7) if i else 6.42
        extent = rng.uniform(.86, 1.22) if i else .34
        joint = (0, 2.4, 0)
        for j in range(4):
            f = (j+1)/4
            b = a+rng.uniform(-.18, .18)
            r = extent*f**.76
            tip = sin(b)*r, 2.4+(height-2.4)*f, cos(b)*r
            color = ('#DFDACC', '#C8C1AC', '#867B6D', '#584F49')[j]
            _limb(crown, joint, tip, .148-.032*j, .122-.032*j, color)
            if j:
                for side in (-1, 1):
                    k = a+side*rng.uniform(.58, 1.47)
                    x, z = sin(k), cos(k)
                    length = rng.uniform(.46, .94)
                    elbow = joint[0]+length*x, joint[1]+rng.uniform(.29, .58), joint[2]+length*z
                    _limb(crown, joint, elbow, .062, .036, '#65584F', True)
                    if not m.lod:
                        crown.ball(elbow, (.076, .072, .08), _SNOW[0], 'snow', sides=6, rings=4)
                    for d in (-1, 1):
                        twig = (elbow[0]+.34*x+.24*dx*d, elbow[1]+.39+.19*d, elbow[2]+.34*z+.24*dz*d)
                        _limb(crown, elbow, twig, .035, .014, '#514745', d == -1)
                        if not m.lod:
                            end = twig[0]+.22*x, twig[1]+.32*d, twig[2]+.22*z
                            _limb(crown, twig, end, .016, .006, '#574038')
                            if d < 0 and i % 2:
                                crown.ball(end, (.025, .095, .025), '#AD6F36', 'wood', sides=5, rings=3)
            joint = tip


def snag(m, seed):
    """A storm-split snag with exposed heartwood and broken, snow-capped limbs."""
    crown = _trunk(m, seed, ('#523B38', '#745748', '#705348', '#8C6A4E'))
    rng = Random(seed)
    crown.loft([(0, 2.43, 0, .238, .23), (-.08, 3.08, .015, .22, .21),
                (-.02, 3.79, 0, .19, .18)], '#806049', 'wood', sides=10)
    for i in range(9):
        a = i*tau/9
        x, z = sin(a), cos(a)
        height = rng.uniform(3.91, 4.43)
        crown.loft([(-.02+.117*x, 3.67, .11*z, .081, .08),
                    (-.02+.13*x, 3.87, .124*z, .064, .056),
                    (.15*x, height, .14*z, 0, 0)],
                   '#E0A45B' if i % 3 else '#AB673D', 'wood', sides=5)
    crown.ball((-.02, 3.83, 0), (.187, .095, .17), _SNOW[0], 'snow', sides=8, rings=4)
    for i in range(6):
        angle = .9+2.4*i
        dx, dz = sin(angle), cos(angle)
        y = 2.47+.19*i
        span = rng.uniform(.43, .71) if i % 2 else rng.uniform(.88, 1.19)
        elbow = span*.61*dx, y+.38, span*.61*dz
        end = span*dx, y+.53, span*dz
        _limb(crown, (-.05, y, 0), elbow, .136, .084, '#694633', True)
        _limb(crown, elbow, end, .091, .064, '#6C523C', True)
        crown.rod(end, (end[0]+.036*dx, end[1]+.016, end[2]+.036*dz),
                  .065, '#F0B563', 'wood', sides=8)
        if not i % 2:
            _limb(crown, elbow, (elbow[0]+.18*dz, y+.82, elbow[2]-.18*dx), .065, .031, '#574033')


# Viewed from a steep angle, snow over the whole crown reads as another drift.
# The quarry stone is instead split into dark, asymmetric blocks. Only the lee
# corner holds snow. The upper plane and broken edge stay visible at both LODs.
_GRANITE = ('#25313C', '#364859', '#4E6375', '#6C8291', '#96A5AB')
_BASALT = ('#242733', '#373947', '#4B4D5D', '#676D7B', '#9698A1')
_SHALE = ('#1F343B', '#314B51', '#486568', '#658182', '#93ABA4')
_SAND = ('#382D30', '#543F3B', '#7D5A4C', '#A0795F', '#C19B73')
_GNEISS = ('#2E2935', '#443E4B', '#645969', '#857B88', '#ABA1A3')

# Winding: Y up. A broken corner and a long face keep the outline directional.
_BLOCK = [(-.91,.53), (-.23,1), (.66,.69), (1,.13), (.72,-.77), (-.2,-1), (-.98,-.49)]
_FLAKE = [(-.93,.36), (-.4,.96), (.71,.74), (1,-.31), (.36,-1), (-.8,-.56)]


def _band(m, lower, upper, tones, mat='stone'):
    for i, tone in enumerate(tones):
        m.face((lower[i-1], lower[i], upper[i], upper[i-1]), tone, mat)


def _block(m, rng, colors, pos, size, yaw, *, drift=(.08,-.08), pitch=(.15,-.08),
           narrow=.63, flake=False, snow=False, seam=False, beds=False):
    x, z = pos
    w, h, d = size
    cs, sn = cos(yaw), sin(yaw)
    outline = _FLAKE if flake else _BLOCK
    # Horizontal planes are skewed together so all painted marks lie flush.
    def point(u, v, t=1., lift=0.):
        return (x + w*(cs*u + sn*v + drift[0]*t),
                h*(t + u*pitch[0] + v*pitch[1]) + lift,
                z + d*(cs*v - sn*u + drift[1]*t))

    def ring(scale, t, lift=0.):
        return [point(u*scale, v*scale, t, lift) for u, v in outline]

    n = len(outline)
    base = ring(.87, -.22)
    m.face(reversed(base), colors[0], 'stone')
    tones = [colors[rng.choice((1, 1, 2, 2, 3))] for _ in outline]
    waist = ring(1, .32)
    _band(m, base, waist, [colors[0] if col == colors[1] else colors[1] for col in tones])
    if beds or not m.lod and h > .72:
        # A dark recessed joint with an overhanging lip, not stripes of paint.
        y = rng.uniform(.47,.67)
        upper = ring(.94, y)
        _band(m, waist, upper, tones)
        crack = ring(.87, y+.021)
        _band(m, upper, crack, [colors[0]]*n)
        waist = ring(.945, y+.07)
        _band(m, crack, waist, [colors[3] if beds else colors[1]]*n)
    shoulder = ring(.86, .84)
    _band(m, waist, shoulder, tones)
    top = ring(narrow, 1.)
    _band(m, shoulder, top, [colors[(2, 3, 4, 2, 3, 2, 4)[i]] for i in range(n)])
    m.face(top, colors[3], 'stone')

    def mark(color, coords, lift):
        m.face([point(u*narrow, v*narrow, lift=lift) for u, v in coords], color, 'stone')

    if seam:
        # Tapering forks cross the exposed top. Each strip is convex.
        mark(colors[0], [(-.79,-.58),(-.32,-.03),(-.18,-.09)], .007)
        mark(colors[0], [(-.33,-.04),(.28,.21),(.23,.04),(-.23,-.14)], .008)
        mark(colors[0], [(.13,.11),(.6,.69),(.28,.09)], .009)
        mark(colors[1], [(-.19,.04),(.51,-.54),(-.12,-.03)], .009)
        mark(colors[4], [(-.66,-.52),(-.17,-.09),(-.31,-.35)], .006)
    if snow:
        # A drift nestles into a single corner with a ragged leeward edge.
        patch = [(-.99,.45),(-.31,1.03),(.2,.86),(-.08,.51),(-.63,.04)]
        for i in range(len(patch)):
            def rim(j):
                u, v = patch[j]
                return point(u*narrow,v*narrow,lift=.016)
            m.face((rim(i-1),rim(i),point(-.39*narrow,.61*narrow,lift=.065*h+.025)),
                   _SNOW[i%3], 'snow')
    if not m.lod and h > .86:
        # Cut chips directly on a few broad faces. Their value changes
        # foreshorten with the same plane as the rock, even under a torch.
        for i in (0,2,4):
            a,b,c = waist[i-1],waist[i],shoulder[i]
            def chip(u,v):
                return tuple(q+u*(r-q)+v*(s-q) for q,r,s in zip(a,b,c))
            a0 = rng.uniform(.11,.37)
            edge = [chip(a0,.03),chip(a0+.21,.16),chip(a0+.11,.46)]
            edge = [(x+(x-pos[0])*.006, y, z+(z-pos[1])*.006) for x,y,z in edge]
            m.face(edge, colors[0], 'stone')


def _scree(m, seed, colors):
    # A few substantial fragments survive the 13 cm terrain inset. The
    # small pieces are deliberately omitted from the distant silhouette.
    rng = Random(seed + 70)
    for x,z,w,h,turn in [
        (-1.08,.46,.39,.47,1.4),(.47,1.02,.37,.51,.2),(.91,-.65,.42,.44,2.4),
        (.79,.76,.31,.35,-.6),(-.84,-.94,.33,.31,1.6)]:
        _block(m,rng,colors,(x,z),(w,h,w*.89),turn,flake=True)
    if not m.lod:
        for i in range(13):
            angle = tau*(i + rng.random()*.57)/13
            radius = rng.uniform(1.21,1.48)
            w = rng.uniform(.07,.17)
            x,z = radius*cos(angle),radius*sin(angle)
            m.loft([(x,.035,z,w,.73*w), (x,.16+w*.69,z,.74*w,.63*w),
                    (x-.21*w,.17+w,z,.38*w,.23*w)], rng.choice(colors[1:4]),
                   'stone',sides=5,phase=i*17)


def outcrop(m, seed):
    rng = Random(seed)
    _block(m,rng,_GRANITE,(-.38,-.24),(.98,1.74,.91),.23,drift=(.22,-.08),
           pitch=(.12,-.25),snow=True,seam=True)
    _block(m,rng,_GRANITE,(.64,.06),(.69,1.27,.78),-.38,
           pitch=(-.25,-.2),drift=(.19,-.08),seam=True)
    _block(m,rng,_GRANITE,(-.28,.69),(.67,.93,.56),.11,
           pitch=(.13,-.31),drift=(-.12,.19),flake=True)
    _scree(m,seed,_GRANITE)


def basalt(m, seed):
    rng = Random(seed)
    # A shattered central column, two standing neighbours and shorter steps.
    for i,(x,z,w,h) in enumerate([
        (-.2,-.1,.62,1.87),(.49,-.48,.54,1.45),(-.87,-.36,.49,1.31),
        (.71,.35,.51,1.08),(-.54,.53,.49,.96),(.09,.76,.45,.68)]):
        _block(m,rng,_BASALT,(x,z),(w,h,w*.93),.15*i,flake=True,narrow=.77,
               drift=(-.14,.04),pitch=(.16,-.1),snow=i in (1,4),seam=i<3)
    _scree(m,seed,_BASALT)


def slate(m, seed):
    rng = Random(seed)
    # Wide tilted plates. Break up the parallel silhouette at each end.
    for i,(x,z,w,d,h) in enumerate([
        (-.99,.06,.36,.74,.72),(-.64,-.18,.38,.91,1.28),
        (-.18,.03,.43,1.11,1.62),(.27,-.14,.38,.87,1.21),(.72,.18,.39,.74,.76)]):
        _block(m,rng,_SHALE,(x,z),(w,h,d),.12*i,drift=(.68,-.13),
               pitch=(.12,-.31),narrow=.58,flake=True,snow=i==1,seam=i in (2,3))
    _scree(m,seed,_SHALE)


def quartz(m, seed):
    rng = Random(seed)
    _block(m,rng,_GNEISS,(-.23,.09),(.99,1.36,.98),-.12,drift=(-.17,-.12),
           pitch=(-.26,-.12), seam=True, snow=True)
    _block(m,rng,_GNEISS,(.66,-.14),(.63,1.07,.79),.42,drift=(.08,.21),
           pitch=(.32,-.07),flake=True)
    _block(m,rng,_GNEISS,(.14,.64),(.62,.71,.63),.06,flake=True)
    # Just one translucent-looking milky vein, not a white hedgehog of spikes.
    facets = ('#718794','#C9D7D5','#92AEB7','#E2E7D8','#8BA4AC','#9EBBC4')
    for x,z,w,h,dx in [(.22,-.32,.23,1.87,.13),(.41,-.22,.17,1.65,.19),
                        (.09,.09,.2,1.5,-.04),(.29,.33,.14,1.26,.15)]:
        outline = [(w*sin(tau*i/6),w*cos(tau*i/6)) for i in range(6)]
        base = [(x+u,.42,z+v) for u,v in outline]
        shoulder = [(x+dx+u,h-w*1.07-.19*v,z+v-.14) for u,v in outline]
        _band(m,base,shoulder,facets,'glass')
        for i in range(6):
            m.face((shoulder[i-1],shoulder[i],(x+1.27*dx,h,z-.17)),facets[(i+1)%6],'glass')
    _scree(m,seed,_GNEISS)


def sandstone(m, seed):
    rng = Random(seed)
    _block(m,rng,_SAND,(.18,-.37),(1.04,1.52,.96),-.36,
           drift=(-.11,-.08), pitch=(.22,-.22), beds=True, snow=True, seam=True)
    _block(m,rng,_SAND,(-.68,.19),(.74,1.18,.76),.84,drift=(-.08,.09),
           pitch=(.17,.12), beds=True, seam=True)
    _block(m,rng,_SAND,(.48,.52),(.81,.79,.62),-.19,
           pitch=(.22,-.32),beds=True,flake=True)
    _scree(m,seed,_SAND)


def rubble(m):
    rng = Random(47)
    for x,z,w,h,angle in [(-.43,-.19,.75,.52,.6),(.51,.04,.66,.38,1.4),
                           (.05,.53,.58,.32,-.18),(.12,-.66,.46,.43,.7)]:
        _block(m,rng,_GRANITE,(x,z),(w,h,w*.91),angle,narrow=.4,flake=True)
    _scree(m,47,_GRANITE)
