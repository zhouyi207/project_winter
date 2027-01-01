"""Cut the title print and handbook plates. Run with Python, Pillow and NumPy."""
from math import cos, hypot, pi, sin
from pathlib import Path
from random import Random

import numpy as np
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[1] / 'assets/ui'
INK, DARK, PINE = '#14262d', '#203a43', '#345464'
BLUE, ICE, FROST = '#618492', '#9eb7b8', '#d2d8c7'
PAPER, SUN, RED, RUST = '#f4e8c9', '#ed793c', '#bc4726', '#792f23'


class Print:
    """Coordinates are in the 1280 x 800 stage, with bleed beyond the trim."""
    def __init__(self, seed, cover=False):
        self.r = Random(seed)
        self.size = (2240, 1200) if cover else (768, 384)
        self.origin = (480, 200) if cover else (0, -80)
        self.k = 2 if cover else 1.8
        self.image = Image.new('RGB', tuple(round(t * (2 if cover else 3)) for t in self.size), ICE)
        self.draw = ImageDraw.Draw(self.image)

    def xy(self, p):
        return tuple(round((a + b) * self.k) for a, b in zip(p, self.origin))

    def shape(self, color, *points):
        self.draw.polygon([self.xy(p) for p in points], color)

    def pen(self, color, width, *points):
        self.draw.line([self.xy(p) for p in points], color, max(1, round(width * self.k)), joint='curve')

    def disc(self, x, y, r, color):
        self.draw.ellipse([self.xy((x-r, y-r)), self.xy((x+r, y+r))], color)

    def cut(self, a, b, rough=.075, stop=3):
        """Subdivide a chisel stroke without changing either endpoint."""
        dx, dy = b[0]-a[0], b[1]-a[1]
        if hypot(dx, dy) < stop:
            return [a, b]
        t = self.r.uniform(.39, .61)
        v = self.r.uniform(-rough, rough)
        m = (a[0] + t*dx + v*dy, a[1] + t*dy - v*dx)
        return self.cut(a, m, rough, stop)[:-1] + self.cut(m, b, rough, stop)

    def horizon(self, color, line, rough=.04):
        points = [p for a, b in zip(line, line[1:]) for p in self.cut(a, b, rough)[:-1]]
        self.shape(color, *points, line[-1], (line[-1][0], 1040), (line[0][0], 1040))

    def sky(self, x, y, radius, blue=False):
        if blue:
            self.horizon(DARK, [(-500, -300), (1800, -300)])
            self.horizon(PINE, [(-500, 415), (365, 280), (980, 332), (1800, 213)])
        else:
            self.horizon(FROST, [(-500, 134), (184, 169), (820, -39), (1300, 5), (1840, -52)], .02)
            self.horizon('#e6dec1', [(-500, 165), (210, 236), (736, 118), (1530, 58), (1810, 14)], .023)
        self.disc(x, y, radius, PAPER if blue else SUN)
        for _ in range(78):
            px, py = self.r.uniform(0, 1510), self.r.uniform(12, 308)
            w = self.r.uniform(50, 360)
            color = self.r.choice([BLUE, PINE]) if blue else self.r.choice([FROST, PAPER])
            if abs(x-px) < radius and abs(y-py) < radius*.73:
                continue
            self.shape(color, (px-w, py+6), (px, py-self.r.uniform(.6, 5)), (px+w*.5, py-6), (px+30, py))
        for _ in range(5):
            px, py = x - 150 + self.r.uniform(-120, 40), y + self.r.uniform(-60, 27)
            self.pen(DARK, 1.6, (px-7, py-2), (px, py+1.2), (px+5, py-3))

    def peak(self, x, y, w, h, face, shade, lit):
        # Wind-scoured snow on one side of a broken ridge; climbing bands of
        # bare rock on the other. The facets all follow the same fold.
        left = self.cut((x-w*.62, y+h), (x, y), .13)
        right = self.cut((x, y), (x+w*.57, y+h), .102)
        ridge = self.cut((x, y), (x-w*.12, y+h), .155)
        self.shape(face, *left, *ridge)
        self.shape(shade, *ridge[::-1], *right)
        for side, slope, color in [(-1, left[::-1], lit), (1, right, face)]:
            for _ in range(45):
                t = self.r.random()**1.4
                a = slope[int(t*(len(slope)-1))]
                if a[1] > y+h*.93:
                    continue
                b = (a[0]-side*self.r.uniform(-.06,.094)*w, a[1]+h*self.r.uniform(.025,.47))
                tail = (a[0]+side*w*self.r.uniform(.012,.078), a[1]+h*.10)
                self.shape(color, *self.cut(a, b, .11), *self.cut(b, tail, .135))
                self.pen(color, 1.6, (a[0]+5, a[1]+3), (b[0]+4, b[1]))
        for _ in range(75):
            i = self.r.randrange(len(ridge)-1)
            a = ridge[i]
            end = (a[0] + self.r.uniform(.015, .13)*w, a[1]+h*self.r.uniform(.16, .32))
            self.shape(shade, *self.cut(a, end, .068), (a[0]+w*.055, a[1]+h*.22))
            self.pen(lit, self.r.uniform(.5, 2.6), *self.cut(a, (a[0]-w*.091, a[1]+h*.21), .105))

    def spruce(self, x, y, h, color, snow=None):
        r = self.r
        width = h*r.uniform(.105, .19)
        lean = r.uniform(-.047, .047)*h
        self.shape(color, (x-h*.012, y+2), (x+lean, y-h), (x+h*.013, y+2))
        count = min(46, int(6 + h/9))
        for i in range(count):
            v = i/count
            top = y-h+h*v*.87
            mid = x+lean*(1-v)
            for side in (-1, 1):
                reach = side*width*(.11+.96*v)*r.uniform(.65, 1.15)
                drop = min(.32, .10+.95/count+v*.1)*h*r.uniform(.51, 1.)
                tx, ty = mid+reach, top+drop
                # Broken tips read as needles even when printed very small.
                pts = [(mid, top), (mid+reach*.34, top+drop*.55), (tx,ty)]
                for n in range(5, 0, -1):
                    t = n*.17
                    py = top+drop*(.74+.26*t)
                    pts.extend([(mid+reach*t, py), (mid+reach*(t+.04), py+drop*r.uniform(.12,.54))])
                self.shape(color, *pts, (mid-side*.8, top+drop*.62))
                if snow and r.random() > (.28 if side>0 else .79):
                    self.shape(snow, (mid,top+drop*.16), (tx,ty),
                               (mid+reach*.7, ty-drop*.075), (mid+reach*.3, top+drop*.64))

    def forest(self, line, height, color, snow=None):
        self.horizon(color, line, .019)
        for (x,y),(u,v) in zip(line,line[1:]):
            while x < u:
                h = self.r.uniform(.33, 1.18)*height
                self.spruce(x, y+5, h, color, snow)
                step = self.r.uniform(.052,.24)*height
                y += (v-y)*step/(u-x)
                x += step

    def drift(self, color, n, x, y, w, h):
        for _ in range(n):
            a, b = x+self.r.random()*w, y+self.r.random()*h
            dx = self.r.uniform(3, 57)
            self.shape(color, (a-dx,b+dx*.107), (a,b-self.r.uniform(.3, 4)), (a+dx*.29,b-2))

    def station(self, x, y, k):
        def poly(color, *pts):
            self.shape(color, *((x+a*k,y+b*k) for a,b in pts))

        def stroke(color, weight, *pts):
            self.pen(color, k*weight, *((x+a*k,y+b*k) for a,b in pts))

        poly(BLUE, (-153,0), (121,-20), (278,-13), (29,20), (-244,29))
        # Weathered red planks, with the long side in deep shadow.
        poly(INK, (-132,2), (-132,-85), (-47,-145), (115,-101), (115,-4))
        poly(RED, (-127,-3), (-127,-87), (-49,-149), (29,-85), (29,-4))
        poly(RUST, (29,-6), (29,-95), (109,-101), (109,-9))
        for i in range(15):
            a = -122+i*10
            stroke(RUST, self.r.uniform(.6,2.5), (a,-85), (a,-6))
        for i in range(9):
            stroke(INK, 1.7, (35+i*9,-90), (35+i*9,-7))
        for a in [-130, -112, 20, 30, 111]:
            stroke(INK, 5, (a,-91), (a,-5))
        # Roof and chimney. The registration of the snow cap is offset a little.
        poly(INK, (-157,-68), (-53,-167), (48,-164), (140,-94), (36,-72), (-50,-142))
        poly(ICE, (-53,-168), (50,-166), (141,-102), (39,-82))
        poly(PAPER, (-160,-80), (-57,-177), (55,-177), (145,-111), (113,-103), (38,-94), (-51,-160))
        poly(FROST, (1,-158), (54,-161), (136,-111), (67,-111))
        poly(INK, (39,-171), (39,-205), (63,-205), (63,-151))
        stroke(PAPER, 5, (36,-206), (66,-206))
        stroke(ICE, 2, (45,-169), (45,-204))
        for a in [-109,-29,46,83]:
            wy = -63 if a<0 else -71
            width = 30 if a<0 else 19
            poly(INK,(a-5,wy-4),(a+width+4,wy-5),(a+width+4,wy+29),(a-5,wy+31))
            poly('#ffbc51',(a,wy),(a+width,wy-1),(a+width,wy+23),(a,wy+24))
            stroke('#ffdf89', 6, (a+2,wy+19),(a+width,wy+17))
            stroke(RUST,2,(a+width*.5,wy),(a+width*.5,wy+24))
            stroke(INK,2,(a,wy+10),(a+width,wy+10))
            stroke(FROST,3,(a-5,wy+31),(a+width+4,wy+30))
        poly(INK,(-75,-2),(-75,-74),(-37,-74),(-37,-2))
        poly(RUST,(-70,-7),(-69,-68),(-42,-68),(-42,-7))
        poly(SUN,(-66,-61),(-47,-61),(-47,-41),(-66,-41))
        stroke(PAPER, 3, (-54,-79), (-54,-88))
        stroke(INK,6,(-99,-102),(-3,-102))
        for x0 in [-80, -37]:
            stroke(INK,4,(x0,-107),(x0,-14))
        stroke(PAPER, 6, (-101,-106),(-5,-106))
        for i in range(4):
            a, b = -90-i*3, -13+i*6
            stroke(INK, 5, (a,b),(-26+i*3,b))
            stroke(PAPER, 2, (a,b-3),(-26+i*3,b-3))
        # A windsock and two taut guy wires.
        stroke(INK, 3, (-106,-134),(-106,-216))
        poly(RED,(-105,-213),(-151,-207),(-171,-194),(-112,-201))
        stroke(PAPER, 5, (-132,-210),(-129,-204))
        stroke(PAPER, 1, (-129,-202),(-108,-205))

    def mast(self, x, y, h):
        w = h*.086
        for side in [-1,1]:
            self.pen(INK, 2.8, (x+w*side,y), (x+side*3,y-h))
            self.pen(DARK, 1.05, (x,y-h*.86), (x+side*h*.5,y+12))
        for i in range(11):
            v = i/11
            span = w*(1-v)+2
            yy = y-h*v
            self.pen(INK,2, (x-span,yy),(x+span,yy),(x-span+w/11,yy-h/11))
            self.pen(INK,1, (x-span,yy),(x+span-w/11,yy-h/11))
        self.pen(INK,2.5, (x,y-h*.83), (x,y-h*1.1))
        for j in range(3):
            yy = y-h*(.8+j*.065)
            self.pen(INK, 3, (x-w*1.13,yy),(x+w*1.1,yy))
        self.disc(x,y-h*1.1,4, RED)

    def trail(self, x, y):
        for i in range(36):
            t = (i/35)**1.55
            a = x-325*t+54*sin(t*2*pi)+(-1)**i*(3+10*t)
            b = y+354*t
            self.pen(PINE if i>23 else BLUE, 1.3+5*t, (a,b), (a-1.5-9*t, b+1.2+4*t))
            if i>10:
                self.pen(PAPER, 1.8, (a-1,b+3), (a-2-8*t,b+4+4*t))

    def sheet(self, seed):
        # Fibers, small ink skips and a common paper tooth; no texture over type.
        image = self.image.resize(self.size, Image.Resampling.LANCZOS)
        w,h = self.size
        rand = np.random.default_rng(seed)
        rgb = np.array(image)
        y,x = np.ogrid[0:h,0:w]
        def noise(step):
            samples = rand.standard_normal((h//step, w//step),dtype=np.float32)
            return np.asarray(Image.fromarray(samples).resize((w,h),Image.Resampling.BICUBIC))
        jitter = noise(4)*.63 + noise(2)*.31
        rgb = rgb[np.clip(np.rint(y+jitter).astype('int32'),0,h-1),
                  np.clip(np.rint(x+.57*noise(4)).astype('int32'),0,w-1)].astype('float32')
        tooth = noise(1)
        fleck = noise(2)+noise(6)*.45
        grain = 4.4*tooth + 4*fleck + noise(25)*2.2
        grain += np.maximum(0, tooth+fleck-2.45)**1.4*32
        rgb += grain[:,:,None]
        return Image.fromarray(np.clip(rgb,0,255).astype('uint8'))


def panorama():
    p = Print(7397,True)
    p.sky(958, 161, 104)
    p.peak(1252, 67, 854, 386, FROST, BLUE, PAPER)
    p.peak(453, 111, 723, 378, ICE, BLUE, PAPER)
    p.peak(715, 95, 666, 346, ICE, PINE, PAPER)
    p.peak(1460, 242, 687, 226, BLUE, PINE, ICE)
    p.horizon(ICE, [(-510,345),(514,366),(795,384),(1280,316),(1800,291)],.042)
    p.forest([(-510,364),(380,286),(785,429),(1254,356),(1780,222)],56,BLUE)
    p.horizon(FROST,[(-510,412),(604,401),(901,437),(1765,325)],.026)
    p.drift(ICE,133,577,416,754,86)
    p.forest([(302,412),(537,413),(771,481),(1216,441),(1810,187)],89,PINE,BLUE)
    p.horizon(ICE,[(-510,394),(415,462),(639,514),(1160,457),(1800,282)],.012)
    p.mast(1098,468,267)
    for x,y,h in [(1193,445,165),(1172,461,133),(811,478,109),(792,475,147),(765,473,84)]:
        p.spruce(x,y,h,DARK,ICE)
    p.horizon(PAPER,[(-510,440),(355,530),(605,560),(987,473),(1150,456),(1800,415)],.016)
    p.shape(ICE,(850,494),(1100,467),(1710,408),(1720,852),(168,835),(464,644), (890,576),(754,556),(1268,492))
    p.shape(FROST,(703,587),(958,550),(871,540),(1180,504),(970,565),(1330,540), (1095,583),(974,593),(693,692),(568,684))
    p.drift(BLUE,65,511,584,831,90)
    p.drift(PAPER,105,514,529,825,119)
    p.station(969,490,1.08)
    p.trail(910,506)
    # Telegraph line descending towards the door.
    posts = [(1180,529,147),(1101,512,103),(1059,504,75)]
    for (x,y,h),(u,v,j) in zip(posts,posts[1:]):
        p.pen(INK,1.4,*[(x+(u-x)*t/24, y-h+(v-j-y+h)*t/24+9*sin(pi*t/24)) for t in range(25)])
    for x,y,h in posts:
        p.pen(DARK, h*.044,(x-3,y),(x,y-h-5))
        p.pen(DARK, h*.035,(x-h*.083,y-h),(x+h*.08,y-h))
    # Ink left bank reserves four hundred pixels for the carved title and index.
    p.forest([(-510,275),(265,87),(404,313),(615,494),(672,563),(702,698)],145,DARK,BLUE)
    for x,y,h in [(1244,521,312),(1305,619,548),(1397,601,347),(1154,605,119),(1192,603,166)]:
        p.spruce(x,y,h,INK,BLUE)
    p.forest([(-510,223),(-5,-70),(225,-18),(346,273),(410,497),(619,626)],133,INK)
    p.spruce(431, 603, 385, INK, PINE)
    p.spruce(546, 613, 277, INK, PINE)
    p.spruce(595, 627, 153, INK, PINE)
    p.horizon(INK,[(-510,302),(84,439),(399,537),(592,614),(674,676),(766,709),(991,651),(1300,588),(1800,482)],.04)
    p.drift(PINE,84,352,632,295,77)
    p.drift(DARK,67,897,675,333,62)
    p.forest([(1016,655),(1140,633),(1250,579),(1811,580)],88,INK,PINE)
    # A resting hiker and a blaze cut into a leaning trail pole.
    traveller(p,765,636,.96)
    p.pen(INK,8,(642,672),(632,538))
    p.shape(RED,(608,548),(672,544),(686,552),(676,560),(609,562))
    p.pen(PAPER,3,(608,547),(671,543))
    p.pen(PAPER,2,(647,553),(673,551))
    p.pen(PAPER,2,(669,548),(677,551),(669,556))
    # Keep the outer bleed painted rather than reflecting or stretching the trim.
    p.spruce(1493, 641, 748, INK,PINE)
    p.spruce(1590, 593, 498, INK,DARK)
    p.horizon(INK,[(-520,-240),(319,-232),(332,35),(392,245),(400,478),(484,592)],.04)
    p.spruce(357,462,657,INK)
    p.spruce(382,430,440,INK)
    return p.sheet(31417)


def traveller(p,x,y,k):
    def patch(c,*pts):
        p.shape(c,*[(x+a*k,y+b*k) for a,b in pts])
    def line(c,w,*pts):
        p.pen(c,k*w,*[(x+a*k,y+b*k) for a,b in pts])
    patch(PINE,(-29,4),(9,-1),(23,3),(-43,12),(-107,21))
    patch(INK,(-18,-61),(15,-57),(22,-4),(32,0),(32,5),(11,5),(0,-38),(-8,3),(-28,5),(-25,-5),(-19,-9))
    patch(DARK,(-11,-45),(-5,-43),(-13,-5),(-19,-8))
    line(INK,3,(34,-55),(44,8))
    patch(RED,(-26,-91),(-15,-109),(15,-110),(29,-95),(39,-61),(31,-58),(20,-77),(24,-46),(-23,-41),(-29,-62),(-36,-70))
    patch(SUN,(10,-107),(28,-96),(33,-75),(20,-84),(18,-60),(10,-64))
    patch(RUST,(-19,-104),(-18,-123),(-8,-136),(8,-136),(18,-123),(13,-102))
    patch(SUN,(-16,-121),(-7,-136),(11,-133),(18,-120),(9,-124),(-5,-129))
    patch(INK,(-26,-102),(-13,-107),(9,-105),(16,-97),(17,-53),(9,-47),(-25,-53),(-30,-66))
    patch(PINE,(-23,-99),(-13,-103),(8,-100),(9,-90),(-23,-90))
    patch(DARK,(-21,-87),(9,-88),(10,-60),(-25,-61))
    for a in [-14,6]:
        line(ICE,2,(a,-103),(a-2,-80))
    line(SUN,3,(-23,-64),(7,-64))
    line(INK,7,(34,-64),(36,-56))


def vignette(slot):
    p = Print(801+slot)
    night = slot in (3,4)
    p.sky(811 if slot!=2 else 455, 228, 101, night)
    p.peak(272, 151, 820, 439, BLUE if night else ICE, PINE, ICE if night else PAPER)
    p.peak(1082, 198, 1013, 381, PINE if night else BLUE, DARK, ICE if night else PAPER)
    p.forest([(-24,371),(503,511),(864,481),(1305,353)],77,PINE)
    p.horizon(BLUE if night else ICE,[(-20,453),(446,529),(940,466),(1305,457)],.028)
    p.drift(ICE if night else PAPER,275,0,511,1280,200)
    if slot == 0:
        p.forest([(-30,568),(434,451),(900,509),(1305,481)],148,DARK,BLUE)
        p.horizon(PAPER,[(-10,626),(471,592),(913,574),(1310,474)])
        p.station(724,580,1.93)
        p.trail(620,613)
    elif slot == 1:
        p.station(467,541,.85)
        p.mast(695,560,392)
        for j in range(3):
            p.spruce(1006+j*82,603,161+j*78,DARK,FROST)
        p.horizon(DARK,[(-25,647),(537,683),(1083,612),(1320,499)])
    elif slot == 2:
        p.horizon(BLUE,[(-20,503),(1300,503)],.001)
        p.drift(ICE,297,0,510,1280,208)
        p.shape(DARK,(297,440),(821,459),(1039,405),(957,574),(355,576))
        p.shape(RED,(299,430),(821,447),(1039,396),(965,548),(361,549))
        p.shape(INK,(298,437),(1030,399),(1011,424),(315,458))
        p.shape(PAPER,(451,432),(470,368),(559,363),(573,303),(754,299),(744,369),(801,365),(866,417))
        p.shape(DARK,(561,358),(575,313),(749,311),(742,349))
        p.pen(INK,11,(552,304),(764,299))
        for a in [607,653,700]:
            p.pen(PAPER,7,(a,304),(a,360))
        p.pen(INK,7,(644,297),(644,207))
        p.pen(INK,4,(605,238),(678,238))
        p.shape(RED,(644,208),(703,221),(644,227))
        p.pen(PAPER,6,(345,515),(875,512),(987,478))
        p.drift(RUST,46,379,578,537,35)
        p.shape(FROST,(-50,600),(151,587),(592,628),(333,657),(145,646),(2,670))
    elif slot == 3:
        p.peak(627,109,755,464, BLUE, DARK, FROST)
        p.forest([(-25,385),(227,563),(763,646),(1301,465)],146, INK,BLUE)
    elif slot == 4:
        p.forest([(-25,418),(579,475),(917,465),(1301,361)],286,DARK,BLUE)
        p.horizon(BLUE,[(-25,493),(800,454),(1310,538)])
        p.shape('#c49867',(221,591),(622,508),(1112,577),(706,615))
        for i in range(13):
            a = 2*pi*i/13
            p.disc(659+110*cos(a),553+26*sin(a),16,INK)
        for n in range(14):
            x = p.r.randrange(605,713)
            p.shape(p.r.choice([SUN,RED,'#ffb43f']),(x-19,551),(x+p.r.uniform(-28,20),p.r.uniform(319,492)),(x+27,546))
        p.shape(PAPER,(612,546),(652,449),(674,504),(693,481),(709,541))
        for _ in range(27):
            p.disc(p.r.uniform(518,751),p.r.uniform(217,452),p.r.uniform(1.5,4), SUN)
        for x in [42,201,1087,1228]:
            p.spruce(x,584,p.r.uniform(350,701),INK,PINE)
    else:
        p.horizon(FROST,[(-50,672),(539,565),(914,607),(1309,491)])
        p.trail(546,458)
        traveller(p,752,607,2.68)
    return p.sheet(5419+slot)


if __name__ == '__main__':
    panorama().save(OUT / 'northlight.png')
    atlas = Image.new('RGB',(1536,1152))
    for i in range(6):
        atlas.paste(vignette(i), (i%2*768, i//2*384))
    atlas.save(OUT / 'passages.png')
