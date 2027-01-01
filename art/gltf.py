"""glTF 2.0 binary writer for the art model. One indexed primitive per finish."""

from functools import cache
import json
from math import cos, dist, isclose, radians, sin
from struct import pack, Struct

from geometry import cross, sub, unit
from surfaces import FINISH, tiles


@cache
def linear(color):
    rgb = bytes.fromhex(color.removeprefix('#'))
    if len(rgb) != 3:
        raise ValueError(f'Expected sRGB hex, got {color}')
    return tuple(v/12.92 if v <= .04045 else ((v+.055)/1.055)**2.4 for v in (c/255 for c in rgb))


def quaternion(rot):
    x, y, z = (radians(a)/2 for a in rot)
    sx, sy, sz = sin(x), sin(y), sin(z)
    cx, cy, cz = cos(x), cos(y), cos(z)
    return (sx*cy*cz - cx*sy*sz, cx*sy*cz + sx*cy*sz,
            cx*cy*sz - sx*sy*cz, cx*cy*cz + sx*sy*sz)


def basis(normal):
    # Project each face along its dominant axis so repeated tiles stay in metres.
    major = max(range(3), key=lambda i: abs(normal[i]))
    u, v = ((2, 1), (0, 2), (0, 1))[major]
    down = 1 if v == 2 else -1
    tangent = unit(cross((0, 0, 1) if v == 2 else (0, -1, 0), normal))
    sign = 1 if tangent[u] >= 0 else -1
    return u, v, down, (*[sign*t for t in tangent], sign)


def bounds(points):
    return [list(map(min, zip(*points))), list(map(max, zip(*points)))]


class Glb:
    def __init__(self, model, name):
        self.data = bytearray()
        self.g = {
            'asset': {'version': '2.0', 'generator': 'Snowfield Forge'},
            'scene': 0, 'scenes': [{'nodes': [0]}], 'nodes': [{'name': name, 'mesh': 0}],
            'meshes': [{'name': name, 'primitives': []}], 'materials': [],
            'bufferViews': [], 'accessors': [],
        }
        self.stats = dict(vertices=0, triangles=0, blended=0, primitives=0)
        self.joints = {bone: i for i, bone in enumerate(model.joints)}
        if self.joints:
            self.skeleton(model)
        finishes = {}
        for key, part in [(name, model), *model.parts.items()]:
            if part is not model:
                self.g['nodes'][0].setdefault('children', []).append(len(self.g['nodes']))
                self.g['nodes'].append(dict(name=key, mesh=len(self.g['meshes'])))
                self.g['meshes'].append(dict(name=key, primitives=[]))
            for mat, faces in part.surfaces.items():
                if mat not in finishes:
                    finishes[mat] = len(finishes), self.finish(mat, model.lod)
                self.primitive(faces, *finishes[mat])
        self.stats['bounds'] = bounds([point for mesh in self.g['meshes']
                                       for prim in mesh['primitives'] for point in self.position_bounds(prim)])

    def position_bounds(self, primitive):
        points = self.g['accessors'][primitive['attributes']['POSITION']]
        return points['min'], points['max']

    def view(self, data, target=None):
        self.data.extend(bytes(-len(self.data) % 4))
        view = dict(buffer=0, byteOffset=len(self.data), byteLength=len(data))
        if target:
            view['target'] = target
        self.data.extend(data)
        self.g['bufferViews'].append(view)
        return len(self.g['bufferViews'])-1

    def accessor(self, rows, kind, fmt='f', target=None, limits=False):
        components = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
        types = {'B': 5121, 'H': 5123, 'I': 5125, 'f': 5126}
        codec = Struct(f'<{components[kind]}{fmt}')
        raw = bytearray(codec.size * len(rows))
        for i, row in enumerate(rows):
            codec.pack_into(raw, i*codec.size, *row)
        info = dict(bufferView=self.view(raw, target), componentType=types[fmt], count=len(rows), type=kind)
        if limits:
            info['min'], info['max'] = bounds(list(codec.iter_unpack(raw)))
        self.g['accessors'].append(info)
        return len(self.g['accessors'])-1

    def texture(self, name, blob):
        images = self.g.setdefault('images', [])
        index = len(images)
        images.append(dict(name=name, bufferView=self.view(blob), mimeType='image/png'))
        self.g.setdefault('textures', []).append(dict(source=index))
        return {'index': index}

    def finish(self, mat, lod):
        metallic, roughness, tile = FINISH[mat]
        pbr = dict(metallicFactor=metallic, roughnessFactor=roughness)
        material = dict(name=mat, pbrMetallicRoughness=pbr)
        if tile and not lod:
            albedo, normal = tiles(mat)
            pbr['baseColorTexture'] = self.texture(mat, albedo)
            material['normalTexture'] = self.texture(mat + '_normal', normal)
        if mat == 'light':
            material['emissiveFactor'] = [1, .51, .15]
        self.g['materials'].append(material)
        return 0 if lod else tile

    def weights(self, bone, point):
        if isinstance(bone, str):
            return (self.joints[bone], 0, 0, 0), (1, 0, 0, 0)
        weights = bone(point)
        if (not 1 <= len(weights) <= 4 or min(weights.values()) < 0
                or not isclose(sum(weights.values()), 1, abs_tol=1e-6)):
            raise ValueError(f'Invalid weights {weights} at {point}')
        pairs = [(self.joints[b], w) for b, w in weights.items() if w > 0]
        if len(pairs) > 1:
            self.stats['blended'] += 1
        pairs += [(0, 0)] * (4-len(pairs))
        return tuple(zip(*pairs))

    def primitive(self, faces, material, tile):
        vertices, indices = {}, []
        attributes = {'POSITION': [], 'NORMAL': [], 'COLOR_0': []}
        if tile:
            attributes.update(TEXCOORD_0=[], TANGENT=[])
        if self.joints:
            attributes.update(JOINTS_0=[], WEIGHTS_0=[])
        for points, color, bone in faces:
            normal = unit(cross(sub(points[1], points[0]), sub(points[2], points[0])))
            if tile:
                u, v, down, tangent = basis(normal)
            corners = []
            for p in points:
                key = tuple(p), normal, color, bone
                if key not in vertices:
                    vertices[key] = len(vertices)
                    attributes['POSITION'].append(p)
                    attributes['NORMAL'].append(normal)
                    attributes['COLOR_0'].append(linear(color))
                    if tile:
                        attributes['TEXCOORD_0'].append((p[u]/tile, down*p[v]/tile))
                        attributes['TANGENT'].append(tangent)
                    if self.joints:
                        joints, weights = self.weights(bone, p)
                        attributes['JOINTS_0'].append(joints)
                        attributes['WEIGHTS_0'].append(weights)
                corners.append(vertices[key])
            for i in range(2, len(corners)):
                indices.extend(((corners[0],), (corners[i-1],), (corners[i],)))
        attrs = {key: self.accessor(rows, f'VEC{len(rows[0])}', 'B' if key == 'JOINTS_0' else 'f',
                                    target=34962, limits=key == 'POSITION') for key, rows in attributes.items()}
        idx = self.accessor(indices, 'SCALAR', 'H' if len(vertices) < 65535 else 'I', target=34963)
        primitives = self.g['meshes'][-1]['primitives']
        primitives.append(dict(attributes=attrs, indices=idx, material=material))
        self.stats['primitives'] += 1
        self.stats['vertices'] += len(vertices)
        self.stats['triangles'] += len(indices)//3

    def skeleton(self, model):
        # Independent roots: the skinned mesh must not inherit the armature transform.
        self.g['scenes'][0]['nodes'].append(1)
        nodes = self.g['nodes']
        nodes[0]['skin'] = 0
        inverse = []
        for name, (parent, pos) in model.joints.items():
            t = pos
            if parent is not None:
                t = sub(pos, model.joints[parent][1])
                nodes[self.joints[parent]+1].setdefault('children', []).append(len(nodes))
            nodes.append(dict(name=name, translation=t))
            x, y, z = pos
            inverse.append((1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1))
        self.g['skins'] = [dict(joints=list(range(1, len(nodes))), skeleton=1,
                                inverseBindMatrices=self.accessor(inverse, 'MAT4'))]
        for name, (seconds, frames, pose) in model.clips.items():
            times = self.accessor([(i*seconds/frames,) for i in range(frames+1)], 'SCALAR', limits=True)
            animation = dict(name=name, channels=[], samplers=[])
            samples = [pose(i/frames) for i in range(frames+1)]
            for component, path in enumerate(('rotation', 'translation')):
                keys = samples[0][component].keys()
                if any(sample[component].keys() != keys for sample in samples):
                    raise ValueError(f'{name}: changing channel set')
                for joint in sorted(keys):
                    node = self.joints[joint]+1
                    values = [sample[component][joint] for sample in samples]
                    if path == 'rotation':
                        # IK already produces unit quaternions; avoid an Euler round trip at the poles.
                        track = [v if len(v) == 4 else quaternion(v) for v in values]
                    else:
                        rest = nodes[node]['translation']
                        track = [tuple(a+b for a, b in zip(rest, v)) for v in values]
                    if dist(track[0], track[-1]) > 1e-5:
                        raise ValueError(f'{name}/{joint}: discontinuous loop')
                    output = self.accessor(track, 'VEC4' if path == 'rotation' else 'VEC3')
                    animation['channels'].append(dict(sampler=len(animation['samplers']),
                                                      target=dict(node=node, path=path)))
                    animation['samplers'].append(dict(input=times, output=output, interpolation='LINEAR'))
            self.g.setdefault('animations', []).append(animation)

    def encode(self):
        self.g['buffers'] = [dict(byteLength=len(self.data))]
        self.data.extend(bytes(-len(self.data) % 4))
        meta = json.dumps(self.g, separators=(',', ':'), allow_nan=False).encode()
        meta += b' ' * (-len(meta) % 4)
        header = pack('<4sIII4s', b'glTF', 2, 28+len(meta)+len(self.data), len(meta), b'JSON')
        return b''.join((header, meta, pack('<I4s', len(self.data), b'BIN\0'), self.data))
