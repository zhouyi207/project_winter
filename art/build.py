"""Generate the collection and its Bevy catalog. No Blender or pip install required."""

import argparse
import json
from pathlib import Path
import re
import sys

import arsenal
import basecamp
import expedition
import fauna
import firecraft
import fishing
from geometry import Model
from gltf import Glb
import icons
import machines
import ranger
import supplies
from surfaces import FINISH, tiles
import tools
import transport
import venison
import wild

HERE = Path(__file__).resolve().parent
BUILDERS = {
    'ranger': ranger.build, 'lodge': basecamp.lodge, 'relay': basecamp.relay,
    'cache': basecamp.cache, 'crawler': transport.crawler, 'radio': transport.radio,
    'spruce': wild.spruce, 'pine': wild.pine, 'birch': wild.birch,
    'snag': wild.snag, 'outcrop': wild.outcrop,
    'basalt': wild.basalt, 'slate': wild.slate, 'quartz': wild.quartz,
    'sandstone': wild.sandstone, 'rubble': wild.rubble, 'stick': tools.stick,
    'wood': supplies.wood, 'stone': supplies.stone,
    'torch': firecraft.torch, 'campfire': firecraft.campfire,
    'axe': tools.axe, 'pickaxe': tools.pickaxe, 'shovel': tools.shovel,
    'knife': tools.knife, 'lantern': tools.lantern,
    'cell': supplies.cell, 'meal': supplies.meal,
    'fish': fishing.fish, 'grilled': fishing.grilled,
    'meat': venison.meat, 'steak': venison.steak,
    'bow': arsenal.bow, 'arrow': arsenal.arrow, 'crossbow': arsenal.crossbow,
    'pistol': arsenal.pistol, 'rifle': arsenal.rifle, 'shotgun': arsenal.shotgun,
    'ammo': arsenal.ammo, 'spear': arsenal.spear, 'trap': arsenal.trap,
    'alarm': arsenal.alarm, 'mine': arsenal.mine, 'smoke': arsenal.smoke,
    'flare': arsenal.flare, 'bait': expedition.bait, 'bandage': expedition.bandage,
    'splint': expedition.splint, 'antidote': expedition.antidote,
    'herb': expedition.herb, 'berry': expedition.berry, 'ore': expedition.ore,
    'scrap': expedition.scrap, 'metal': expedition.metal, 'wire': expedition.wire,
    'fuel': expedition.fuel, 'cloth': expedition.cloth, 'leather': expedition.leather,
    'handheld_radio': expedition.handheld_radio, 'timber': expedition.timber,
    'jerky': expedition.jerky, 'pack': expedition.pack, 'keycard': expedition.keycard,
    'wolf': fauna.wolf, 'bear': fauna.bear, 'rabbit': fauna.rabbit,
    'generator': machines.generator, 'transmitter': machines.transmitter,
    'airplane': machines.airplane, 'launch': machines.launch,
}


def compile_asset(recipe, emit, materials, symbols):
    key = recipe['id']
    builder = BUILDERS[recipe['shape']]
    variants = []
    for lod in (0, 1):
        model = Model(lod)
        builder(model, **recipe.get('args', {}))
        filename = f'{key}.glb' if not lod else f'{key}_far.glb'
        mesh = Glb(model, key)
        blob = mesh.encode()
        stats = mesh.stats
        if not 0 < stats['triangles'] <= recipe['budget']:
            raise ValueError(f"{filename}: {stats['triangles']} triangles, budget {recipe['budget']}")
        if model.joints and (not stats['blended'] or not model.clips):
            raise ValueError(f'{filename}: missing blended vertices or motions')
        motions = [dict(name=name, seconds=duration) for name, (duration, _, _) in model.clips.items()]
        if not lod:
            bind_pose, clips = model.joints, motions
            if symbols is not None and 'icon' in recipe:
                symbols.append(icons.draw(model, *recipe['icon']))
            for part in (model, *model.parts.values()):
                materials.update(part.surfaces)
        elif model.joints != bind_pose or motions != clips:
            raise ValueError(f'{filename}: LOD skeleton or animation mismatch')
        elif stats['triangles'] > variants[0]['triangles'] * .8:
            raise ValueError(f'{filename}: distant mesh must save at least 20%')
        variants.append(dict(file=filename, bytes=len(blob), **stats))
        emit(filename, blob)
    print(f"{key:12} {variants[0]['triangles']:6} -> {variants[1]['triangles']:5} tris  "
          f"{len(bind_pose):2} joints  {len(clips)} clips")
    return dict(id=key, name=recipe['name'], bones=len(bind_pose), clips=clips, lods=variants)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--recipes', type=Path, default=HERE / 'collection.json')
    output = HERE.parent / 'assets' / 'fieldkit'
    parser.add_argument('--output', type=Path, default=output)
    parser.add_argument('--symbols', type=Path, help='icon atlas path (automatic for the game collection)')
    parser.add_argument('--check', action='store_true', help='regenerate in memory and compare; write nothing')
    args = parser.parse_args()
    recipes = json.loads(args.recipes.read_text(encoding='utf8'))
    names = [recipe['id'] for recipe in recipes]
    if not names or len(set(names)) != len(names) or any(not re.fullmatch('[a-z][a-z0-9_-]*', n) for n in names):
        parser.error('recipes must have unique lowercase IDs using letters, numbers, hyphens or underscores')
    if args.symbols is None and args.output == output and args.recipes == HERE / 'collection.json':
        args.symbols = output.parent / 'ui' / 'symbols.png'

    def emit(filename, data):
        path = args.output / filename
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                sys.exit(f'Out of date: {path}')
        else:
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(data)

    materials = set()
    symbols = [] if args.symbols else None
    catalog = [compile_asset(recipe, emit, materials, symbols) for recipe in recipes]
    if symbols is not None:
        emit(args.symbols.resolve(), icons.atlas(symbols))
    for name in sorted(materials):
        if FINISH[name][2]:
            for suffix, image in zip(('albedo', 'normal'), tiles(name)):
                emit(f'textures/{name}_{suffix}.png', image)
    emit('catalog.json', (json.dumps(catalog, ensure_ascii=False, indent=2) + '\n').encode())


if __name__ == '__main__':
    main()
