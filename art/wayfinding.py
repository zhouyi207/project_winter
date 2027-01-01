"""Cut the menu's painted masks, insignia and Chinese lettering. Requires Pillow, NumPy and fontTools.
The title uses Ma Shan Zheng (OFL 1.1, google/fonts/ofl/mashanzheng) from target/atelier.
The two runtime fonts are static SC subsets from Noto CJK (assets/ui/OFL.txt).
"""
from pathlib import Path
from random import Random
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'assets/ui'
RNG = Random(43659)
NOISE = np.random.default_rng(7397)


def save(image, name):
    image.save(OUT / (name + '.png'), optimize=True)


def wordmark():
    label = Image.new('L', (1750, 520))
    font = ROOT / 'target/atelier/MaShanZheng-Regular.ttf'
    for glyph, (x, y, size, angle) in zip('冬日求生', [
        (20, 36, 479, 7), (478, 103, 382, 3), (773, 3, 476, 2), (1176, 34, 457, -4),
    ]):
        brush = ImageFont.truetype(str(font), size)
        letter = Image.new('L', (610, 610))
        ImageDraw.Draw(letter).text((300, 295), glyph, font=brush, fill=255, anchor='mm', stroke_width=3, stroke_fill=255)
        letter = letter.rotate(angle, resample=Image.Resampling.BICUBIC)
        letter = letter.crop(letter.getbbox())
        label.paste(255, (x, y), letter)
    # A distressed printing edge, not a grain overlay on the UI text.
    label = label.crop(label.getbbox())
    grit = np.asarray(label).astype('float32')
    grit *= 1 - np.clip((NOISE.random(grit.shape) - .933) * 13, 0, 1)
    label = Image.fromarray(grit.astype('uint8'))
    stamp = Image.new('RGBA', label.size, '#fff8df')
    stamp.putalpha(label)
    save(stamp.resize((1000, 282), Image.Resampling.LANCZOS), 'wordmark')


def cartography():
    w, h = 1024, 640
    # Scuffed dark stock. The actual map lives on the map page, not behind type.
    fiber = NOISE.normal(0,2.85,(h,w)) + NOISE.normal(0,.75,(h,1))
    ink = np.array([23,37,43],dtype='float32') + fiber[...,None]
    surface = Image.fromarray(np.uint8(np.clip(ink,0,255))).convert('RGBA')
    mask = Image.new('L',(w,h),255)
    d = ImageDraw.Draw(mask)
    for j in range(4):
        for _ in range(360):
            x = RNG.randrange(w if j%2==0 else h)
            cut = RNG.choices([1,2,3,5],[50,20,5,1])[0]
            span = RNG.randint(1,12)
            box = [(x,0,x+span,cut),(w-cut,x,w,x+span),(x,h-cut,x+span,h),(0,x,cut,x+span)]
            d.rectangle(box[j],RNG.randrange(0,195))
    surface.putalpha(mask)
    save(surface,'slate')
    for name,w,h,edge in [('key',352,96,4), ('swipe',736,134,30)]:
        mask = Image.new('L', (w,h)); d = ImageDraw.Draw(mask)
        d.polygon([(0,h-1), (0,edge//2), (edge,0), (w-1,0), (w-1,h-edge//2), (w-edge,h-1)], 255)
        if name == 'swipe':
            for i in range(h):
                d.line((0,i, round((h-i)/7+RNG.triangular(0,15,2)),i),0)
                d.line((w-1,i,w-round(i/5 + RNG.triangular(0,61,3)),i),0)
            for _ in range(75):
                i=RNG.choice([0, h-1]);j=RNG.randrange(w)
                d.line((j,i,j+RNG.randrange(72),i+RNG.randrange(-3,4)),RNG.randrange(125))
        else:
            for _ in range(172):
                x0 = RNG.randrange(w)
                y0 = RNG.choice([0,h-1])
                d.line((x0,y0,x0+RNG.randrange(18),y0+RNG.randint(-3,3)),RNG.randrange(75,168))
        values = 251 + NOISE.normal(0,6,(h,w)) + NOISE.normal(0,1.6,(h,1))
        tile=Image.fromarray(np.uint8(np.clip(values,0,255))).convert('RGBA')
        tile.putalpha(mask)
        save(tile,name)
    # Leave clear margins so the flurries tile seamlessly.
    flurry = Image.new('L',(768,768)); d=ImageDraw.Draw(flurry)
    for i in range(208):
        x,y = RNG.randrange(8,760), RNG.randrange(8,760)
        r = RNG.choices([.65,1,1.4,1.85,2.65], weights=[26,34,25,11,4])[0]
        d.ellipse((x-r,y-r,x+r,y+r), RNG.randrange(60,206))
    snow = Image.new('RGBA',flurry.size,'white'); snow.putalpha(flurry.filter(ImageFilter.GaussianBlur(.64)))
    save(snow,'flurry')


def symbols():
    # Draw at four times the atlas resolution. The 48-unit grid is shared by every mark.
    sheet = Image.new('RGBA', (96*8,96))
    for index in range(8):
        icon = Image.new('L',(384,384)); d=ImageDraw.Draw(icon)
        def path(*pts,thick=3.2,solid=False):
            coords=[(round(8*x),round(8*y)) for x,y in pts]
            if solid: d.polygon(coords,255)
            else: d.line(coords,255,round(thick*8),joint='curve')
        def arc(x,y,r,start=0,end=360,thick=3.2,fill=False):
            box=tuple(round(t*8) for t in (x-r,y-r,x+r,y+r))
            if fill: d.ellipse(box,255)
            else: d.arc(box,start,end,255,round(thick*8))
        match index:
            case 0: # Northern meridian
                arc(24,24,20,205,253,2.2);arc(24,24,20,287,337,2.2)
                arc(24,24,20,39,142,2.2)
                path((4,32),(20,10),(26,19),(31,14),(45,33),(32,27),(27,28),(20,18),(16,26),solid=True)
                path((24,0),(25.6,5),(30,6),(25.6,7),(24,12),(22.4,7),(18,6),(22.4,5),solid=True)
                path((16,33),(24,28),(33,36),(24,33),(17,38),solid=True)
            case 1: # Expedition members
                arc(19,15,9);arc(32,16,8,275,87);arc(19,40,15,180,360)
                path((32,27),(39,30),(43,40))
            case 2: # Supply case
                path((16,13),(16,7),(32,7),(32,13));path((5,14),(43,14),(43,39),(5,39),(5,14))
                path((5,23),(21,23),(21,29),(27,29),(27,23),(43,23))
            case 3: # Exchange ticket
                path((4,11),(44,11),(44,20),(40,23),(40,25),(44,28),(44,37),(4,37),(4,28),(8,25),(8,23),(4,20),(4,11))
                path((30,12),(30,18));path((30,21),(30,27));path((30,30),(30,36));path((14,24),(19,18),(24,24),(19,30),solid=True)
            case 4: # Departure
                path((6,24),(41,24));path((27,10),(41,24),(27,38))
            case 5: # Player
                arc(24,14,10); arc(24,43,18,180,360);path((6,43),(42,43))
            case 6: # Tuning sliders
                for y,x in [(11,31),(24,17),(37,27)]:
                    path((5,y),(x-4,y));arc(x,y,5.5);path((x+4,y),(43,y))
            case 7: # Power
                arc(24,26,18,295,605,3.8);path((24,3),(24,24),thick=4)
        stamp = Image.new('RGBA',(96,96),'white');stamp.putalpha(icon.resize((96,96),Image.Resampling.LANCZOS))
        sheet.paste(stamp,(96*index,0))
    save(sheet, 'wayfinding')


def fonts():
    from fontTools import subset
    from fontTools.ttLib import TTFont
    from fontTools.varLib.instancer import instantiateVariableFont
    chars = set(range(32,127)) | {0xa0, 0x2026, 0x00d7, 0x00b7, 0x2013}
    for folder, glob in [('src','*.rs'), ('crates','*.rs'), ('assets/config','*.ron'),
                         ('examples','*.rs'), ('art','collection.json')]:
        for path in (ROOT / folder).rglob(glob):
            chars.update(ord(c) for c in path.read_text() if ord(c) > 127)
    for style,weight,name in [('Sans',540,'Fieldkit'), ('Serif',820,'Ridgeline')]:
        path = Path('/usr/share/fonts') / f'google-noto-{style.lower()}-cjk-vf-fonts/Noto{style}CJK-VF.ttc'
        font=TTFont(path,fontNumber=2,recalcTimestamp=False)
        options=subset.Options()
        options.name_IDs += [13,14]
        builder=subset.Subsetter(options=options)
        builder.populate(unicodes=chars)
        builder.subset(font)
        instantiateVariableFont(font,{'wght':weight},inplace=True)
        font.save(OUT / (name + '.ttf'))


if __name__ == '__main__':
    if 'fonts' in sys.argv:
        fonts()
    else:
        wordmark()
        cartography()
        symbols()
