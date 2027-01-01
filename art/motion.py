"""Couriers: in-place motion, in metres, Y up, +Z forward. See actors/motion.rs."""

from functools import cache
import json
from math import acos, atan2, cos, degrees, hypot, pi, radians, sin, sqrt, tau
from pathlib import Path

from geometry import cross, sub, unit
from gltf import quaternion


SIDES = ((1, 'Left'), (-1, 'Right'))
REST = (0, 0, 0)
# One pair of steps per cycle. Contact is centred on 0 and 0.5 for all gaits.
STRIDES = {'Walk': 1.78, 'Run': 2.80, 'Haul': 1.40, 'Limp': 1.30}
PALM = (.015, -.082, .027)
IMPACT = 14/24


def ease(t):
    t = min(1., max(0., t))
    return t*t*(3-2*t)


def window(t, a, b, c, d):
    return ease((t-a)/(b-a))-ease((t-c)/(d-c))


def add(a, b):
    return tuple(x+y for x, y in zip(a, b))


def scale(v, k):
    return tuple(x*k for x in v)


def mix(a, b, k):
    return tuple(x+(y-x)*k for x, y in zip(a, b))


def mul(a, b):
    u, v = a[:3], b[:3]
    return (*add(add(scale(u, b[3]), scale(v, a[3])), cross(u, v)),
            a[3]*b[3]-sum(x*y for x, y in zip(u, v)))


def inv(q):
    return -q[0], -q[1], -q[2], q[3]


def rotate(q, v):
    w = cross(q[:3], v)
    return add(v, scale(add(scale(w, q[3]), cross(q[:3], w)), 2))


def arc(a, b):
    a, b = unit(a), unit(b)
    return unit((*cross(a, b), 1+sum(x*y for x, y in zip(a, b))))


def arm(rot, s, palm, wrist, pole=None):
    """Two-link reach from the tailored shoulder. Goals are in chest-relative world axes."""
    side = 'Left' if s > 0 else 'Right'
    body = mul(quaternion(rot['Spine']), quaternion(rot['Chest']))
    upper, lower = (.07*s, -.26, -.01), (.02*s, -.21, .06)
    shoulder = rotate(body, (.26*s, .11, 0))
    glove = (-s*PALM[0], *PALM[1:])
    v = sub(sub(palm, rotate(wrist, glove)), shoulder)
    ray = unit(v)
    # Keep a hint of bend at extension; the elbow must not flip sides at full reach.
    a2 = sum(x*x for x in upper)
    b2 = sum(x*x for x in lower)
    length = min(sqrt(a2)+sqrt(b2)-.002, max(.065, sqrt(sum(x*x for x in v))))
    along = (length*length+a2-b2)/(2*length)
    pole = pole or (s*.89, -.8, -.46)
    bend = unit(cross(cross(ray, pole), ray))
    elbow = add(scale(ray, along), scale(bend, sqrt(max(0, a2-along*along))))
    q = mul(arc(rotate(body, upper), elbow), body)
    fore = mul(arc(rotate(q, lower), sub(scale(ray, length), elbow)), q)
    rot[side+'UpperArm'] = mul(inv(body), q)
    rot[side+'Forearm'] = mul(inv(q), fore)
    rot[side+'Hand'] = mul(inv(fore), wrist)


def two_grips(rot, point, shaft, right, space):
    # Constrain the haft to the intersection of the two arms' reach spheres
    # BEFORE solving either elbow. Clamping hands separately lets one slide off.
    left = mul(shaft, quaternion((-128, -32, 0)))
    grip = rotate(shaft, (0, space, 0))
    body = mul(quaternion(rot['Spine']), quaternion(rot['Chest']))
    a = add(rotate(body, (-.26, .11, 0)), rotate(right, PALM))
    b = sub(add(rotate(body, (.26, .11, 0)), rotate(left, (-.015, -.082, .027))), grip)
    for _ in range(5):
        for center in (a, b):
            v = sub(point, center)
            length = hypot(*v)
            gap = length-.475
            point = add(point, scale(v, -.5*(gap+sqrt(gap*gap+.0001))/length))
    arm(rot, -1, point, right, (-1, -.48, -.44))
    arm(rot, 1, add(point, grip), left, (.89, -.75, -.48))


def trunk(lean, turn, bank, look=6, gaze=0, tilt=0):
    # The hood counter-rotates, so the gaze leads the hands and is steady in a stride.
    gaze_delta = look-lean, gaze-turn, tilt-bank
    return {'Hips': REST,
            'Spine': (lean*.56, turn*.43, bank*.52),
            'Chest': (lean*.44, turn*.57, bank*.48),
            'Neck': scale(gaze_delta, .58), 'Head': scale(gaze_delta, .42)}


def attach(rot, s, upper, fore, hand):
    side = 'Left' if s > 0 else 'Right'
    rot[side+'UpperArm'] = upper
    rot[side+'Forearm'] = fore
    rot[side+'Hand'] = hand


def plant(rot, side, x, y, z, pitch):
    # The boot rolls around its contacting crampon, not the ankle pivot.
    bank = atan2(x, y)
    down = sqrt(x*x+y*y)
    flex = acos(min(1., sqrt(down*down+z*z)/.805))
    upper = -atan2(z, down)-flex
    rot[side+'Thigh'] = (degrees(upper), 0, degrees(bank))
    rot[side+'Shin'] = (degrees(2*flex), 0, 0)
    a = upper+2*flex
    sa, ca, sb, cb = sin(a), cos(a), sin(bank), cos(bank)
    rot[side+'Foot'] = (degrees(pitch-atan2(sa*cb, ca)),
                        degrees(atan2(-sa*sb, sqrt(cb*cb+ca*ca*sb*sb))),
                        degrees(atan2(-ca*sb, cb)))


def stance(rot, x, y, z, stride=.065, spread=.022):
    for s, side in SIDES:
        plant(rot, side, s*spread-x, y-.125, s*stride-z, 0)
    return rot, (x, y-.93, z)


def toe_height(angle):
    # Contact rolls from the last tooth onto the rounded rubber cap.
    return max(.125*cos(angle)+.227*sin(angle), .078*cos(angle)+.25*sin(angle))


def kneel(rot, x, y, z, depth, step=.16, braced=False):
    """Open the forward knee to make room for the gloves; roll the rear boot onto its toe."""
    spread = .063
    stance(rot, x, y, z, step, spread)
    if not depth and not braced:
        return rot, (x, y-.93, z)
    # Repeated strikes keep the same foothold throughout. On single reaches
    # clear the snow first, shift the boot, then take weight on the new spot.
    swing = 1. if braced else ease(depth/.66)
    shift = ease(swing)
    v = (spread+.086*shift-x, .125+.068*sin(pi*swing)-y, step+.112*shift-z)
    axis = unit(v)
    pole = (.15+.76*depth, 0, 1)
    bend = unit(cross(cross(axis, pole), axis))
    knee = add(scale(v, .5), scale(bend, sqrt(.4025**2-.25*sum(k*k for k in v))))
    a, b = arc((0, -1, 0), knee), arc((0, -1, 0), sub(v, knee))
    front = a, mul(inv(a), b), mul(inv(b), quaternion((0, 17*shift, 0)))

    toe = radians(68*depth)
    # Ease into a supported knee, rather than driving the shin through the snow.
    initial = radians(rot['RightThigh'][0])
    limit = (y-.159)/.4025
    limit = .5*(limit+.923-sqrt((limit-.923)**2+.003))
    upper = initial+(-acos(limit)-initial)*ease((.66-y)/.21)
    height = y-.4025*cos(upper)
    lower = acos((height-toe_height(toe))/.4025)
    a = quaternion((degrees(upper), -30*depth, -4+3*depth))
    b = quaternion((degrees(lower), -17*depth, 0))
    back = a, mul(inv(a), b), quaternion((degrees(toe-lower), 0, 0))
    for side, angles in [('Left', front), ('Right', back)]:
        weight = 1. if braced and side == 'Left' else ease(depth/.34)
        for joint, target in zip(('Thigh', 'Shin', 'Foot'), angles):
            key = side+joint
            rot[key] = unit(mix(quaternion(rot[key]), target, weight))
    return rot, (x, y-.93, z)


@cache
def library():
    return json.loads(Path(__file__).with_name('kinemiq.json').read_text(encoding='utf8'))


def sample(name, t, loop=True):
    # Catmull-Rom on the reduced joint angles, then bake quaternion keys to the GLB.
    frames = library()[name]
    count = len(frames)-1
    u = t*count
    i = int(u)
    u -= i
    keys = [frames[n % count if loop else min(count, max(0, n))] for n in range(i-1, i+3)]
    return tuple(.05*(2*b + u*(c-a + u*(2*a-5*b+4*c-d + u*(3*(b-c)+d-a))))
                 for a, b, c, d in zip(*keys))


def step(t, action, s):
    run = action == 'Run'
    stride = STRIDES[action]
    support = .24 if run else .50 if action == 'Walk' else .59
    if action == 'Limp':
        support -= .065*s
    half = support*.5
    roll, heel = (33, 8) if run else (23, 12)
    t = (t+.5) % 1 - .5
    if abs(t) <= half:
        z = -t*stride
        lift = 0
        pitch = roll*ease((t/half-.32)/.68) - heel*ease((-t/half-.44)/.56)
    else:
        # Cubic travel meets the velocity of the ground on both sides of swing.
        u = (t % 1-half)/(1-support)
        z = stride*(support*(ease(u)-.5) + (1-support)*u*(1-u)*(2*u-1))
        swing = sin(pi*u)**2
        # Fold the swing knee a little longer before heel strike. An early
        # straight leg would pull the hips back down in the middle of flight.
        lead = sin(pi*u**3)**2
        z -= (.11 if run else .089)*lead
        lift = swing*(.208+.10*cos(pi*u) if run else .084+.034*cos(pi*u))
        lift += (.072 if run else .04)*lead
        if action == 'Limp' and s > 0:
            lift *= .48
        pitch = roll-(roll+heel)*ease(u)+(17 if run else 9)*swing
    pitch = radians(pitch)
    pivot = .227 if pitch > 0 else -.117
    y = lift+.125*cos(pitch)+pivot*sin(pitch)
    z += pivot*(1-cos(pitch))+.125*sin(pitch)
    return y, z, pitch


def travel(action, t):
    a = tau*t
    c, w = cos(a), sin(a)
    run, limp, heavy = action == 'Run', action == 'Limp', action == 'Haul'
    feet = [step(t if s > 0 else t+.5, action, s) for s, _ in SIDES]
    x = (.021 if run else .046)*c
    y = .789+.081*w*w if run else .902-.079*w*w
    if limp:
        x, y = x-.032, y-.044*(1+c)
    elif heavy:
        y -= .048
    # Limit the pelvis smoothly against both leg lengths; never lock a knee on contact.
    for fy, fz, _ in feet:
        limit = fy+sqrt(max(0., .802**2-x*x-fz*fz))
        y = .5*(y+limit-sqrt((y-limit)**2+.00022))
    # Quaternius contacts are offset from ours. Reduce the broad shoulder sweeps
    # to clear the pack straps while keeping the original lead/follow timing.
    src = sample('Run_jog_forwards', (t+.116) % 1) if run else sample('Walk_forwards', (t+.218) % 1)
    lean, turn, bank, nod = src[:4]
    if run:
        lean, turn, bank = 15+(lean-28)*.41, turn*.44, bank*.15+1.3*c
    elif heavy:
        lean, turn, bank = -6+1.6*sin(2*a), turn*.25, 3*c
    elif limp:
        lean, turn, bank = lean+6+3*c, turn*.72, bank+5.5*c-4
    else:
        bank += 1.7*c
    rot = trunk(lean, turn, bank, (7 if run else 4)+.6*(nod-(21 if run else 15))+1.2*sin(2*a-.7),
                .1*turn, .27*bank)
    for i, (s, side) in enumerate(SIDES):
        fy, fz, pitch = feet[i]
        plant(rot, side, -x, y-fy, fz, pitch)
        if heavy:
            hold_motor(rot, s, .008*sin(2*a-.8))
            continue
        u, v, b, ex, ey, ez = src[4+i*6:10+i*6]
        if run:
            upper = (1.57*(u-10)+13-11*s*w, v-10*s, .30*b+3*s)
            elbow = (ex-9-10*s*w-4*s*cos(a-.4), ey*.4-9*s, ez*.46)
        else:
            upper = (1.45*u+7, v-5*s, b*.75+4*s)
            elbow = (ex+4+2*s*cos(a), ey-7*s, ez*.53)
        if limp and s > 0:
            upper = (-12+4*w, -17, 5)
            elbow = (-71+6*c, -27, -12)
        attach(rot, s, upper, elbow, (3+5*s*sin(a-.7), -2*s, -4*s))
    # Lagged inertia of the loaded pack and its much lighter radio whip.
    load = 1. if run else .56
    rot['Pack'] = (-.7+2.7*load*sin(2*a-.75), -turn*.18, -2.6*load*sin(a-.66))
    rot['Whip'] = (-5*load*sin(2*a-1.6), 0, 8*load*cos(a-.8))
    return rot, (x, y-.93, 0)


def rest(action, t):
    a = t*tau
    c, w = cos(a), sin(a)
    if action == 'Cold':
        tremor = (sin(a*13)+.6*sin(a*19))*window(t, .06, .26, .46, .67)
        rot = trunk(14+2*c+tremor, 4*w, -2+c, 21+5*w+2*tremor, -6-6*c, -3)
        for s, _ in SIDES:
            arm(rot, s, (-s*.141, .004+s*.056+.012*tremor, .239+.02*s),
                quaternion((-80, -s*60, 0)))
        return stance(rot, .029*c, .846+.007*w+.005*tremor, -.042)
    if action == 'Winded':
        breath = sin(2*a-.4)
        rot = trunk(30+3*breath, 4*c, 3*w, 40+6*breath, 3*w)
        for s, _ in SIDES:
            arm(rot, s, (.199*s, -.421-.014*breath, .16), quaternion((-12, -s*20, 0)))
        return stance(rot, .026*w, .767+.014*breath, -.083, .09, .068)
    if action == 'Caught':
        tug = window(t, .06, .29, .34, .62)+.58*window(t, .6, .72, .76, .96)
        rot = trunk(39-21*tug, 13+3*c, -6, 52-14*tug, 12)
        for s, _ in SIDES:
            attach(rot, s, (-28+22*tug, -12*s, (12+tug*22)*s), (-28-12*tug, -14*s, 0), (0, 0, -4*s))
        return stance(rot, -.057, .695+.116*tug, -.07-.067*tug, .16, .053)
    src = sample('Idle_relaxed', t)
    scan = window(t, .08, .24, .35, .51)-.73*window(t, .57, .73, .84, .99)
    rot = trunk(src[0]+1.1, src[1]*.46+3*w, src[2]+2.5*c, 4+.66*(src[3]-14)+sin(2*a),
                14*scan+2*w, 2*c)
    for i, (s, _) in enumerate(SIDES):
        u, v, b, ex, ey, ez = src[4+i*6:10+i*6]
        attach(rot, s, (u-6+1.3*s*w, v-6*s, b*.42+2.5*s), (ex+2, ey-6*s, ez*.45), (3, -3*s, -5*s))
    return stance(rot, .029*c, .898+.005*sin(2*a-.4), -.023, .071, .014)


def captured(action, t):
    if action == 'Punch':
        # Retiming puts the apex on the authoritative contact tick, not the source timestamp.
        wind = window(t, .01, .26, .30, .50)
        phase = (.093*ease(t/.315)+.155*ease((t-.315)/(IMPACT-.315))
                 +.264*ease((t-IMPACT)/.09)+.488*ease((t-IMPACT-.09)/(.91-IMPACT)))
        src = sample('Punch_cross_right_2', phase, False)
        src = mix(src, sample('Punch_cross_right_2', 0, False), ease((t-.87)/.13))
        drive = window(t, .31, IMPACT, .60, .91)
        rot = trunk(9+src[0]+4*wind, src[1]*.83-14*wind, src[2]-6*wind, 8+.35*(src[3]-28), 0, -4*drive)
        x, y, z = -.032+.069*drive-.031*wind, .843-.037*drive-.052*wind, -.044+.134*drive-.059*wind
    elif action == 'Flinch':
        phase = max(0, (t-.14)/.86)
        weight = window(t, 0, .14, .80, 1)
        src = mix(sample('Idle_relaxed', 0), sample('Hit_to_the_chest', phase, False), weight)
        recoil = window(t, 0, .17, .23, .89)
        rot = trunk(*src[:3], 6+.78*(src[3]-14), 7*recoil, 8*recoil)
        x, y, z = -.036*recoil, .871-.081*recoil, -.088*recoil
    else:
        src = sample('Action_pick_up_from_a_table', t)
        reach = window(t, .02, .34, .58, 1.)
        rot = trunk(src[0]*.7+5, src[1]*.58, src[2]*.38, src[3], -8*reach)
        x, y, z = .034*reach, .883-.115*reach, -.042+.056*reach
    for i, (s, _) in enumerate(SIDES):
        u, v, b, ex, ey, ez = src[4+i*6:10+i*6]
        if action == 'Punch':
            u += 12*wind-6*drive if s < 0 else -11*wind
            b *= .70
        attach(rot, s, (u, v, b), (ex, ey, ez), (2, -4*s, -7*s))
    return stance(rot, x, y, z, .136, .046)


def strike(action, t):
    # Load, drive, brief arrest at contact, then a smaller rebound. The right
    # mitten and the implement are one rigid grip (drops::carried).
    drive = ease((t-.31)/(IMPACT-.31))
    load = ease(t/.31)-drive
    hit = drive-ease((t-.625)/.375)
    recoil = sin(pi*ease((t-IMPACT)/.18))
    low = action in ('Mine', 'Dig')
    thrust = action == 'Thrust'
    lean = 12-19*load+(37 if low else 12)*hit
    turn = -6-24*load+(40 if action == 'Bash' else 25)*hit
    if thrust:
        # The rear leg drives the hips before the spear arm extends.
        push = window(t, .24, .515, .59, .93)
        lean, turn = 9-8*load+12*push, -10-17*load+28*push
        cock, contact = (-.44, -.025, -.12), (-.16, .031, .589)
        angle, yaw = 19-13*load-21*hit, 3+9*load
    elif action == 'Slash':
        follow = window(t, .46, .68, .71, .97)
        lean, turn = 8+6*load+7*hit, -8-26*load+26*hit+25*follow
        cock, contact = (-.59, .26, .056), (.051+.137*follow, .07-.14*follow, .52-.063*follow)
        angle, yaw = 22+25*load-34*hit, 4-50*load+16*hit+35*follow
    elif action == 'Bash':
        cock, contact = (-.572, .248, .079), (.125, -.064, .51)
        angle, yaw = 26+31*load-43*hit, 7-62*load+30*hit
    elif low:
        # Pry and cast snow to the side; the pick rebounds along the cut.
        dig = action == 'Dig'
        scoop = window(t, .61, .79, .81, 1) if dig else 0
        turn = -5-18*load+12*hit-17*scoop
        cock, contact = (-.175, .333, .348), (-.02-.154*scoop, -.312+.083*scoop, .38)
        angle = 14+75*load-(70 if dig else 46)*hit+21*scoop
        yaw = 10-19*load+3*hit-30*scoop
    else:
        cock, contact = (-.408, .482, .083), (-.074, -.169, .514)
        angle, yaw = 20+92*load-48*hit, 8-25*load+7*hit
    rot = trunk(lean, turn, -2-6*load+6*hit, (24 if low else 7)+10*hit, turn*.17)
    rot['Pack'] = (-4*load+6*recoil, -turn*.14, -3*hit)
    rot['Whip'] = (17*recoil-8*hit, 0, 7*load)
    ready = (-.122, -.17, .343) if low else (-.32, -.21, .32)
    point = mix(mix(ready, cock, load), contact, hit)
    shaft = quaternion((90-angle-(4 if thrust else 11)*recoil, yaw, -8*load if low else 0))
    wrist = mul(shaft, inv(quaternion((degrees(2.13), degrees(-.34), 0))))
    x, z = -.017-.044*load+.062*hit, -.048-.055*load+.075*hit
    if low:
        two_grips(rot, point, shaft, wrist, .18 if dig else .20)
        return kneel(rot, x, .743+.05*load-(.376 if dig else .286)*hit, z, hit, braced=True)
    arm(rot, -1, point, wrist, (-1, -.38, -.43))
    if thrust:
        arm(rot, 1, (.206, .057-.09*hit, .362-.16*hit), quaternion((-89, -41, 12)))
        return stance(rot, x, .792+.03*push-.044*load, -.077-.046*load+.21*push, .21, .085)
    if action == 'Slash':
        arm(rot, 1, (.173+.13*follow, .119-.043*hit, .282), quaternion((-119, -48, -5)))
        return stance(rot, x+.042*follow, .836-.046*hit, z, .134, .074)
    attach(rot, 1, (-23-17*load+48*hit, -16, 13+13*hit), (-44-19*load+12*hit, -19, -2), (5, 0, -7))
    return stance(rot, x, .81+.05*load-.087*hit, z, .164, .061)


def hold_motor(rot, s, heave):
    arm(rot, s, (.447*s, -.157+heave, .429), quaternion((-78, -s*16, 0)))


def work(action, t):
    a = tau*t
    c, w = cos(a), sin(a)
    if action == 'Carry':
        rot = trunk(-6+1.6*w, 1.8*c, 1.2*w, 13+2*w, 3*c)
        for s, _ in SIDES:
            hold_motor(rot, s, .009*sin(a-.72))
        return stance(rot, .018*c, .832+.009*w, -.056, .106, .063)
    if action == 'Lift':
        # First half: lower with empty hands, grip, then lift. End exactly
        # at Carry's first pose; the return half sets the motor back down.
        u = min(t, 1-t)*2
        depth = window(u, .01, .38, .48, .98)
        grip = ease((u-.05)/.29)
        rot = trunk(-6+72*depth, 1.8, 0, 13+39*depth, 3)
        for s, _ in SIDES:
            target = (s*(.312+.135*grip), -.157-.009*sin(.72)-.189*depth, .429-.084*depth)
            arm(rot, s, target, quaternion((-78+44*depth, -s*16, 0)))
        return kneel(rot, .018-.033*depth, .832-.456*depth, -.056+.09*depth, depth, step=.106)
    if action in ('Gather', 'Place', 'Rescue'):
        aid = action == 'Rescue'
        place = action == 'Place'
        reach = window(t, 0, .49, .60, 1) if place else window(t, .013, .325, .68, .99)
        press = sin(3*a-.6)*reach if aid else 0
        lean = 10+reach*((61 if aid else 66)+2*w)+press*6
        rot = trunk(lean, (3 if aid else 8)*c, -3*w, 9+42*reach, 8*w)
        for s, _ in SIDES:
            if not aid and s > 0:
                attach(rot, s, (4+21*reach, -9, 9+21*reach), (-27-15*reach, -12, 2), (1, 0, -5))
            else:
                dz = .410+.011*w if aid else .335+(-.042*c if place else .068*sin(a-1.1))
                contact = (.066*s if aid else -.088, -.396-.017*press if aid else -.47, dz)
                arm(rot, s, mix((s*.294, -.233, .24), contact, reach), quaternion((-48+42*reach, -s*25, 0)))
        return kneel(rot, .009*w-.045*reach, .827-(.463 if aid else .49)*reach-.02*press, -.056+.111*reach, reach)
    if action == 'Lever':
        pull = window(t, .27, .55, .75, .98)
        rot = trunk(19-27*pull, -8+18*pull, 3*w, -11+33*pull, 0)
        for s, _ in SIDES:
            arm(rot, s, (.084*s, .311-.554*pull, .416-.076*pull), quaternion((-91+36*pull, -s*18, 0)))
        return stance(rot, -.032+.062*pull, .851-.116*pull, -.015-.128*pull, .145, .063)
    if action == 'Pour':
        tilt = window(t, .12, .38, .76, .97)
        rot = trunk(12+16*tilt, -14+10*tilt, 3+5*tilt, 24+12*tilt)
        for s, _ in SIDES:
            arm(rot, s, (s*.157, -.206+.21*tilt-s*.118*tilt, .38+.06*tilt),
                quaternion((-75, -s*18, -47*tilt)))
        return stance(rot, -.053+.09*tilt, .82-.049*tilt, -.085+.081*tilt, .135, .046)
    # A stationary glove braces the machine while the other ratchets a fitting.
    stroke = sin(2*a-.6)
    rot = trunk(27-3*sin(2*a), 5*c-3, 3*w, 35+4*w, -6, -3+2*c)
    arm(rot, 1, (.115+.048*cos(2*a), -.121+.072*stroke, .4), quaternion((-64, -20, 52*cos(2*a))))
    arm(rot, -1, (-.153, -.103+.011*w, .437), quaternion((-63, 15, -12)))
    return stance(rot, .024*c, .748+.014*sin(2*a), -.091+.011*w, .109, .034)


def gesture(action, t):
    a = tau*t
    c, w = cos(a), sin(a)
    reach = window(t, 0, .28, .76, 1)
    if action == 'Signal':
        rot = trunk(-3+w, 5+2*w, 4+2*c, -7+2*c, 7*w, -4-3*c)
        attach(rot, 1, (-18+5*c, 4, 15+reach*(99+11*w)), (-12, 4, 17+reach*(25+21*sin(2*a-.46))),
               (-6, 1, 9+23*sin(2*a-.94)))
        attach(rot, -1, (4+w, 5, -4), (-13+3*w, 5, 2), (-2, 3, 4))
        return stance(rot, -.039+.012*w, .899+.009*c, -.014)
    if action == 'Radio':
        rot = trunk(8+2*c, 4*w, 2*w, 16+2*c, -26, 10)
        arm(rot, -1, (-.174, .11+.008*w, .254), quaternion((-111, 24, 6)))
        attach(rot, 1, (6+3*w, -5, 6), (-18+3*c, -6, -2), (0, -3, -6))
        return stance(rot, .022*c, .875+.007*w, -.025)
    if action == 'Board':
        rot = trunk(14+8*w, 11*c, -4*w, -16+9*w, 5*c)
        for s, side in SIDES:
            arm(rot, s, (.196*s, .265+.23*s*w, .38), quaternion((-122, -s*14, 0)))
            k = max(0, -s*w)**2
            plant(rot, side, -.025*c, .694+.025*sin(2*a)-.29*k, .045+.235*k, .17*k)
        return rot, (.025*c, -.111+.025*sin(2*a), 0)
    eat = action == 'Eat'
    rot = trunk(8+reach*(-11 if eat else 15), -8*reach, 4*w,
                6+reach*(-15 if eat else 39)+3*c, 5*w, -3*c)
    for s, _ in SIDES:
        if eat:
            target = (s*.071, .33+.024*w-.052*s, .273+.024*c)
        else:
            target = (.061+.089*s, -.116+s*.044, .321+.055*sin(3*a))
        arm(rot, s, mix((.316*s, -.295, .209), target, reach),
            quaternion((-52-reach*(70 if eat else 20), -s*32, 13*s*sin(3*a))))
    return stance(rot, .02*c, .863+.012*w, -.03)


def fish(action, t):
    a = t*tau
    w = sin(a)
    tug = window(t, .09, .39, .57, .96) if action == 'Reel' else .047*sin(2*a)
    rot = trunk(19-31*tug+2*w, -7+11*tug, 4*sin(a-.3), 28-21*tug+4*w, -4)
    grip = (-.113, -.165+.269*tug+.016*w, .387-.118*tug)
    arm(rot, -1, grip, quaternion((-72-48*tug-3*w, 6, 0)))
    arm(rot, 1, add(grip, (.118, -.051+.042*sin(3*a), .04*cos(3*a))), quaternion((-67, -36, 5)))
    return stance(rot, -.029+.036*tug, .759+.085*tug+.008*w, -.065-.052*tug, .147, .044)


def warm(t):
    a = tau*t
    cup = window(t, .30, .54, .70, 1.)
    rub = cup*sin(6*a)
    rot = trunk(21-12*cup+2*sin(a), 4*cos(a), 0, 25+6*cup+2*sin(2*a), -3*cos(a))
    for s, _ in SIDES:
        palm = (.155*s-.093*s*cup, -.082+.292*cup+.034*s*rub, .448-.153*cup+.031*sin(a+s))
        arm(rot, s, palm, quaternion((-92-31*cup, -18*s, s*(37-29*cup+8*sin(2*a)))))
    return stance(rot, .015*cos(a), .786+.06*cup+.009*sin(a), -.061, .085, .035)


def sit(t):
    # Entry and exit bracket a loopable seated breath; the player loops only the middle.
    seconds = t*5.6
    depth = ease(min(seconds, 5.6-seconds)/.8)
    a = tau*min(1., max(0., (seconds-.8)/4))
    rot = trunk(6+depth*(5+3*sin(a))+23*sin(pi*depth), 5*cos(a)*depth, 6*depth,
                5+5*sin(a)+12*sin(pi*depth), -12*sin(a), 2*cos(a))
    attach(rot, 1, (-40*depth+3*sin(a), -13, 4), (-12-43*depth, -13, -4), (18*depth, -7, 5))
    attach(rot, -1, (14*depth, 5, -4), (-12, 3, 0), (-18*depth, 0, 5))
    y, z = .9-.707*depth, -.018-.24*depth
    for s, side in SIDES:
        pitch = radians(-13*depth)
        heel = .125*cos(pitch)-.117*sin(pitch)
        reach = .055*s*(1-depth)+depth*(.38+.075*s)
        plant(rot, side, s*.038, y-heel, reach-z, pitch)
    return rot, (0, y-.93, z)


def sleep(t):
    # Rest on the side rather than on top of the pack. The bunk faces north.
    w = sin(t*tau)
    rot = {'Hips': (-90, 0, 90), 'Spine': (7+w, -3, -19), 'Chest': (3+.6*w, 4, -4),
           'Neck': (-4, 9, 29), 'Head': (-6, 5+2*w, 19), 'Pack': (0, -5, 3)}
    for s, side in SIDES:
        attach(rot, s, (-73-14*s, -4*s, 9-9*s), (-68-17*s+2*w, -9*s, -6*s), (-4, 0, -5*s))
        rot[side+'Thigh'] = (-32-12*s, 0, 2*s)
        rot[side+'Shin'] = (52+13*s, 0, 0)
        rot[side+'Foot'] = (9, 8*s, 0)
    return rot, (0, -.617, .03)


def down(t):
    # Buckle at the knees, catch the fall with one forearm, then settle prone.
    # The reverse recovery uses the same support points, not a rotated standing mesh.
    clock = t*4.8
    u = min(1., min(clock, 4.8-clock)/.8)
    breath = sin(tau*min(1., max(0., (clock-.8)/3.2)))
    buckle = ease(u/.50)
    fall = ease((u-.32)/.54)
    catch = sin(pi*ease((u-.69)/.31))
    rot = trunk(8+20*buckle-29*fall-6*catch+1.7*breath, 12*buckle-8*fall, -9*buckle+6*fall,
                6+29*buckle-37*fall, -56*fall, -8*fall)
    rot['Hips'] = (84*fall, 0, 0)
    reach = ease((u-.12)/.55)
    a = -14-29*buckle+122*ease((u-.32)/.55)
    # Transfer support to the knee shells before the torso rolls forward.
    low = .162+.4025*cos(radians(a-1.5*fall))
    h = .90-.362*buckle-.28*fall+.018*catch
    y = .5*(h+low+sqrt((h-low)**2+.000225))
    for s, side in SIDES:
        target = mix((.324*s, -.437, .104), (.37*s, -.163+.41*fall+.145*s*fall, .386-.158*fall), reach)
        arm(rot, s, target, quaternion((-17-77*reach-72*fall, -s*22*reach, s*9)), (s*.9, -.65, .26*fall-.34))
        # Solve in ground space, then remove the pelvis roll from the thigh.
        upper = a+1.5*s*fall
        toe = radians(79*ease((u-.21)/.56))
        knee = y-.4025*cos(radians(upper))
        lower = degrees(acos((knee-toe_height(toe))/.4025))
        thigh = quaternion((upper, -s*11*fall, s*2*(1-fall)))
        rot[side+'Thigh'] = mul(inv(quaternion(rot['Hips'])), thigh)
        rot[side+'Shin'] = (lower-upper, 0, 0)
        rot[side+'Foot'] = (degrees(toe)-lower, 0, 0)
    return rot, (.033*buckle, y-.93, -.084*buckle+.061*fall)


def pose(action, t):
    if action in STRIDES:
        rot, offset = travel(action, t)
    elif action in ('Idle', 'Cold', 'Winded', 'Caught'):
        rot, offset = rest(action, t)
    elif action in ('Punch', 'Flinch', 'Search'):
        rot, offset = captured(action, t)
    elif action in ('Chop', 'Bash', 'Mine', 'Dig', 'Slash', 'Thrust'):
        rot, offset = strike(action, t)
    elif action in ('Repair', 'Gather', 'Lift', 'Place', 'Rescue', 'Carry', 'Lever', 'Pour'):
        rot, offset = work(action, t)
    elif action in ('Signal', 'Radio', 'Board', 'Eat', 'Treat'):
        rot, offset = gesture(action, t)
    elif action in ('Fish', 'Reel'):
        rot, offset = fish(action, t)
    else:
        rot, offset = {'Warm': warm, 'Sit': sit, 'Sleep': sleep, 'Down': down}[action](t)
    rot.setdefault('Pack', REST)
    rot.setdefault('Whip', REST)
    translations = {'Hips': offset}
    for s, side in SIDES:
        q = rot[side+'Thigh']
        _, y, z = rotate(q if len(q) == 4 else quaternion(q), (0, -1, 0))
        lift = ease((atan2(z, -y)-.19)/1.24)
        rot[side+'Pouch'] = (-49*lift, 0, 15*s*lift)
        translations[side+'Pouch'] = (.026*s*lift, .052*lift, .014*lift)
    return rot, translations


# The first nine indices are also the original gallery order. Cadence in the
# game is distance-driven for gaits and simulation-driven for work and blows.
CLIPS = (
    ('Idle', 5.4, 108), ('Walk', .76, 64), ('Run', .56, 64), ('Repair', 2.4, 60),
    ('Signal', 1.65, 56), ('Chop', .8, 48), ('Sit', 5.6, 112), ('Warm', 3.6, 108),
    ('Sleep', 4.2, 52), ('Punch', .8, 48), ('Bash', .8, 48), ('Slash', .8, 48),
    ('Thrust', .8, 48), ('Dig', .8, 48), ('Mine', .8, 48), ('Search', 1.1, 42),
    ('Gather', 1.1, 44), ('Rescue', 2., 72), ('Lever', 1.2, 48), ('Radio', 2.5, 48),
    ('Pour', 2., 52), ('Lift', 1.7, 84), ('Carry', 3., 54), ('Haul', .96, 64),
    ('Fish', 2.6, 60), ('Reel', .82, 42), ('Down', 4.8, 120), ('Flinch', .4, 24),
    ('Eat', 1.12, 48), ('Treat', 1.36, 56), ('Place', .9, 44), ('Limp', .81, 64),
    ('Cold', 3.6, 144), ('Winded', 2.3, 60), ('Caught', 1.6, 64), ('Board', 1.4, 54),
)


def animate(model):
    for name, seconds, frames in CLIPS:
        model.clip(name, seconds, frames, lambda t, action=name: pose(action, t))
