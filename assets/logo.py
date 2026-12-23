"""The Shobdo mark: a green square, its corners slightly rounded, with a white শ whose right knot is a red circle. ব্দ is only hinted at in
the foot of the stem: the point on the left is ব, the cut stroke on the right is দ.
Usage: python -X utf8 assets/logo.py   (needs shapely and Pillow; writes shobdo.svg and shobdo.ico)"""
import os
from PIL import Image, ImageDraw
from shapely import affinity
from shapely.geometry import Point, Polygon, box
from shapely.ops import unary_union

GREEN, RED = '#00704F', '#FF6F61'
LEFT, RIGHT, FOOT = 236, 314, 400   # the stem of শ
CORNER = 52                         # of the green square
GAP = 20                            # one gap everywhere: around the knot and in the foot
SLOPE = 90 / 71                     # one slant everywhere: the notch at the top and the cut in the foot

def path(shape):
    d = ''
    for p in getattr(shape, 'geoms', [shape]):
        for ring in (p.exterior, *p.interiors):
            d += 'M' + 'L'.join(f'{x:.1f} {y:.1f}' for x, y in ring.simplify(.1).coords[:-1]) + 'Z'
    return d

def disc(x, y, r): return Point(x, y).buffer(r, quad_segs=64)

def letter(px):
    y, r = 178, 50
    knot = LEFT - GAP - r
    notch = Polygon([(46, 0), (190, 0), (190, 90), (117, 90)]).difference(disc(190, 90, 90))
    left = unary_union([box(0, 0, LEFT, y), disc(60, y, 60)]).difference(unary_union([notch, disc(knot, y, r + GAP)]))
    parts = [left, box(LEFT, 0, FOOT, 78)]
    if px > 24:
        gap = GAP if px > 32 else 30                                # wider when small, or it closes up
        cut, end = LEFT + 30, RIGHT + 34 + (gap - GAP)
        parts.append(Polygon([(LEFT, 0), (RIGHT, 0), (RIGHT, FOOT - (RIGHT - cut) * SLOPE), (cut, FOOT), (LEFT, FOOT)]))
        parts.append(Polygon([(LEFT, FOOT - 116), (LEFT - 70, FOOT - 58), (LEFT, FOOT)]))
        parts.append(Polygon([(cut + gap, FOOT), (end, FOOT - (end - cut - gap) * SLOPE), (end, FOOT)]))
    else:                                                           # the smallest icons keep a plain stem
        parts.append(box(LEFT, 0, RIGHT, FOOT))
    place = lambda s: affinity.affine_transform(s, [.78, 0, 0, .78, 44, 44])     # an even margin all round
    return place(unary_union(parts)), place(disc(knot, y, r))

def svg(px):
    white, red = letter(px)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{px}" height="{px}" viewBox="0 0 400 400"><rect width="400" height="400" rx="{CORNER}" fill="{GREEN}"/>'
            f'<path d="{path(white)}" fill="#fff" fill-rule="evenodd"/><path d="{path(red)}" fill="{RED}"/></svg>')

def picture(px):
    """Drawn 16 times too large, then reduced, so that the edges are smooth."""
    k = 16 * px / 400
    image = Image.new('RGB', (16 * px, 16 * px), GREEN)
    draw = ImageDraw.Draw(image)
    white, red = letter(px)
    for shape, color in ((white, '#fff'), (red, RED)):
        for part in getattr(shape, 'geoms', [shape]):
            draw.polygon([(x * k, y * k) for x, y in part.exterior.coords], fill=color)
    mask = Image.new('L', image.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, 16 * px - 1, 16 * px - 1), CORNER * k, fill=255)
    small = image.resize((px, px), Image.LANCZOS)
    small.putalpha(mask.resize((px, px), Image.LANCZOS))
    return small

if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    open(f'{here}/shobdo.svg', 'w', encoding='utf8', newline='\n').write(svg(400))
    sizes = [256, 64, 48, 40, 32, 24, 20, 16]
    first, *rest = [picture(px) for px in sizes]
    first.save(f'{here}/shobdo.ico', sizes=[(px, px) for px in sizes], append_images=rest)
