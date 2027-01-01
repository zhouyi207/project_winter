"""A haunch cut resting on its broad side, with a tapered strip of fat."""


# Outside and lean edge (X, Z). The wider end carries the thickest fat cap.
PROFILE = (
    (.290, -.048, .252, -.048), (.281, -.092, .241, -.081),
    (.245, -.132, .211, -.111), (.184, -.145, .169, -.121),
    (.093, -.134, .082, -.111), (.035, -.126, .026, -.103),
    (-.030, -.145, -.038, -.120), (-.106, -.177, -.105, -.143),
    (-.177, -.171, -.166, -.135), (-.238, -.138, -.212, -.107),
    (-.279, -.081, -.245, -.065), (-.290, 0, -.252, 0),
    (-.267, .092, -.231, .073), (-.218, .150, -.190, .112),
    (-.145, .179, -.126, .130), (-.063, .170, -.061, .117),
    (.009, .133, .006, .086), (.058, .096, .046, .052),
    (.125, .072, .114, .036), (.203, .055, .194, .020),
    (.258, .015, .232, -.011),
)


def _cut(m, cooked):
    scale = .97 if cooked else 1
    base, side, seam, bevel, fat, edge, center = (
        ('#49202A', '#772F1E', '#AE4720', '#E67728', '#FFB545', '#A43F1D', '#D66B28')
        if cooked else
        ('#802035', '#B51D34', '#F48D76', '#FFCCA1', '#FFF0CB', '#CE223B', '#F43A43'))

    # The cut slopes gently down to the narrower tip. The lower seam dips
    # under the thick part of the fat, leaving red visible on the other side.
    def at(x, z, h):
        return x*scale, h*(1-.35*x-.23*z)*scale, z*scale

    def band(t, h, size=1):
        return [at((x+t*(u-x))*size, (z+t*(v-z))*size, h) for x, z, u, v in PROFILE]

    floor = band(0, 0, .92)
    waist = [at(x, z, .074-.12*z) for x, z, _, _ in PROFILE]
    rim = band(.4, .124)
    lean = band(1, .130)
    # Both ends are fans to retain the inward bend at the waist.
    m._shell([[(0, 0, 0)], floor], base, 'paint', caps=False)
    if m.lod:
        m._shell([floor, waist], side, 'paint', caps=False)
        m._shell([waist, rim], bevel, 'paint', caps=False)
    else:
        lip = band(0, .019, .995)
        shoulder = band(0, .105, .985)
        m._shell([floor, lip], base, 'paint', caps=False)
        m._shell([lip, waist], side, 'paint', caps=False)
        m._shell([waist, shoulder], seam, 'paint', caps=False)
        m._shell([shoulder, rim], bevel, 'paint', caps=False)
    m._shell([rim, lean], fat, 'paint', caps=False)
    if not m.lod:
        inner = band(1.28, .130)
        m._shell([lean, inner], edge, 'paint', caps=False)
        lean = inner
    m._shell([lean, [at(0, 0, .130)]], center, 'paint', caps=False)

    def streak(color, points, height=.132):
        m.face([at(x, z, height) for x, z in points], color)

    if cooked:
        # Parallel sears, each with a dark core and a lip of caramelized juice.
        marks = ((-.169, -.002, .072), (-.074, -.012, .093),
                 (.021, -.031, .069), (.125, -.047, .060))

        def sear(width, offset, color, height):
            for x, z, length in marks:
                streak(color, [(x+offset+t*length*.63+w*width, z+t*length)
                               for t, w in ((-1, 0), (-.59, -1), (.59, -1),
                                            (1, 0), (.59, 1), (-.59, 1))], height)

        sear(.024, 0, '#55211D', .132)
        if not m.lod:
            sear(.031, -.008, '#FFA431', .131)
            sear(.011, .006, '#351622', .133)
    else:
        # A branching ribbon of connective tissue separates the two muscles.
        m.face([at(-.038, -.120, .130), at(-.026, -.055, .132), at(.010, -.058, .132)], fat)
        streak(fat, [(-.026, -.055), (.007, .002), (.038, -.007), (.010, -.058)])
        m.face([at(.007, .002, .132), at(.006, .086, .130),
                at(.046, .052, .130), at(.038, -.007, .132)], fat)
        streak('#FFD4AE', [(.007, .002), (-.067, .026), (-.024, .028), (.007, .024)])
        streak('#FFB99D', [(-.204, .032), (-.148, .079), (-.082, .086), (-.137, .057)])
        streak('#FFB99D', [(.056, -.058), (.100, -.024), (.182, -.008), (.121, -.042)])
        if not m.lod:
            streak('#FF8C80', [(-.174, -.094), (-.111, -.055), (-.040, -.023), (-.101, -.073)])
            streak('#FFDAC2', [(-.220, -.040), (-.203, -.001), (-.173, .009), (-.190, -.020)])
            streak('#FFA38D', [(.106, -.088), (.166, -.050), (.217, -.035), (.171, -.069)])


def meat(m):
    _cut(m, False)


def steak(m):
    _cut(m, True)
