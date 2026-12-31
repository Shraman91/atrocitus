"""Build the original Atrocitus mantle plates and RON clips with Pillow.

Each pose is assembled at source pixel resolution. The same silhouette
drives the material plates, so pivots and equipment edges stay aligned.
"""

from math import cos, pi, sin
from copy import copy
from pathlib import Path

from PIL import Image, ImageDraw


ROOT = Path(__file__).resolve().parents[1] / "assets" / "characters"
W, H, COLS = 48, 64, 12
MARGIN = 32
DIRECTIONS = ("south", "north", "east", "southeast")
CLIPS = {
    "idle": (4, 0.40, True, None),
    "walk": (6, 0.12, True, (1, "footfall")),
    "run": (6, 0.08, True, (1, "footfall")),
    "dodge": (5, 0.076, False, None),
    "strike": (4, 0.09, False, (2, "follow_through")),
    "guard": (1, 0.2, True, None),
    "parry": (2, 0.09, False, (0, "guard_raise")),
    "deflect": (2, 0.11, False, (0, "guard_flash")),
    "cast": (4, 0.14, False, (2, "catalyst_crest")),
    "hit": (2, 0.10, False, None),
    "death": (4, 0.15, False, (3, "cloth_settle")),
    "interact": (3, 0.16, False, (1, "hand_offer")),
}

# Dark edge, half-tone, local color, north-west edge light.
IRON = ("242633", "464c5d", "788795", "c2c8c3")
BRONZE = ("32232b", "63503a", "a27b51", "dbb678")
CRIMSON = ("3b1e30", "653040", "a54a55", "d5786f")
INK = ("242333", "35384a", "535b70", "858698")
LEATHER = ("362827", "664435", "9e6950", "c69673")
IVORY = ("463741", "80696a", "baa192", "ecd7a9")
VIOLET = ("30253c", "544268", "82699c", "af97bc")
TEAL = ("202d37", "30545a", "557d7e", "8fbcac")
HIDE = ("2e3229", "49513b", "747d58", "abb58a")
SALT = ("343343", "625d56", "a09b82", "d1c7a6")
GARNET = ("713743", "9d3945", "db6965", "ffc797")
ETHER = ("375663", "528c98", "83c9c7", "d8fff0")
VITRIOL = ("345546", "529a71", "9ed58e", "e0f9b7")

WARDROBES = {
    "knight": (IRON, CRIMSON, IVORY, BRONZE, 10),
    "assassin": (INK, VIOLET, IVORY, GARNET, 7),
    "mage": (VIOLET, TEAL, IVORY, ETHER, 8),
    "hunter": (LEATHER, HIDE, IVORY, BRONZE, 9),
    "alchemist": (TEAL, SALT, IVORY, VITRIOL, 8),
}


class Plate:
    def __init__(self, direction, tilt, drop, center=57, scale=1):
        self.clear()
        self.width = (1.0, 1.0, 0.64, 0.86)[direction]
        self.slant = (0, 0, 3, 2)[direction]
        self.turn = tilt * pi / 180
        self.drop = drop
        self.center = center
        self.scale = scale

    def clear(self):
        size = (W + 2 * MARGIN, H + 2 * MARGIN)
        self.color = Image.new("RGBA", size)
        self.glow = Image.new("RGBA", size)
        self.normal = Image.new("RGBA", size)
        self.paint = ImageDraw.Draw(self.color)
        self.light = ImageDraw.Draw(self.glow)
        self.relief = ImageDraw.Draw(self.normal)

    def xy(self, point):
        x, y = point
        x = x * self.width + self.slant * (60 - y) / 45
        dy = y - self.center
        return (round(MARGIN + 24 + self.scale * (x * cos(self.turn) - dy * sin(self.turn))),
                round(MARGIN + self.center + self.drop
                      + self.scale * (x * sin(self.turn) + dy * cos(self.turn))))

    def finish(self, equipment):
        silhouette = Image.alpha_composite(self.color, equipment.color)
        left, top, right, bottom = silhouette.getbbox()
        if right - left > W - 2 or bottom - top > H - 2:
            raise ValueError(f"pose exceeds the mantle plate: {right - left}×{bottom - top}")
        x = max(right - W + 1, min(MARGIN, left - 1))
        y = max(bottom - H + 1, min(MARGIN, top - 1))
        rect = (x, y, x + W, y + H)
        return tuple(image.crop(rect) for plate in (self, equipment)
                     for image in (plate.color, plate.glow, plate.normal))

    def facet(self, points, ramp, shade=2, glow=0):
        points = [self.xy(p) for p in points]
        self.paint.polygon(points, fill="#" + ramp[shade])
        self.light.polygon(points, fill=(glow, glow, glow, 255))
        nx, ny = ((113, 138), (124, 134), (131, 127), (110, 115))[shade]
        self.relief.polygon(points, fill=(nx, ny, 252, 255))

    def line(self, points, ramp, shade=3, width=1, glow=0):
        points = [self.xy(p) for p in points]
        self.paint.line(points, fill="#" + ramp[shade], width=width)
        self.light.line(points, fill=(glow, glow, glow, 255), width=width)
        self.relief.line(points, fill=(119, 118, 253, 255), width=width)

    def seam(self, points, ramp, width=1):
        self.line(points, ramp, 0, width + 1)
        self.line(points, ramp, 2, width)


def weapon(p, job, hand, angle, charged, foreshorten=1):
    x, y = hand
    sx, sy = cos(angle), sin(angle)

    def local(along, side):
        along *= foreshorten
        return x + sx * along - sy * side, y + sy * along + sx * side

    def facet(shape, ramp, shade=2, glow=0):
        p.facet([local(*point) for point in shape], ramp, shade, glow)

    if job == "knight":
        facet([(-6, -1), (22, -2), (25, 0), (22, 3), (-6, 1)], IRON, 0)
        facet([(2, -1), (22, -1), (24, 0), (4, 0)], IRON, 3)
        facet([(3, 0), (24, 0), (21, 2), (3, 2)], IRON, 2)
        facet([(0, -5), (3, -4), (3, 4), (0, 5)], BRONZE, 3)
    elif job == "assassin":
        facet([(-3, -1), (9, -3), (15, -1), (10, 2), (1, 2)], IRON, 0)
        facet([(3, -2), (10, -2), (14, -1), (8, 0), (3, 1)], IRON, 3)
        facet([(-3, 0), (1, -1), (3, 1), (-3, 2)], BRONZE, 2)
    elif job == "mage":
        facet([(-14, -1), (20, -2), (23, 0), (20, 2), (-14, 1)], BRONZE, 2)
        facet([(17, 0), (20, -5), (26, -3), (28, 1), (24, 5), (20, 4)], TEAL, 0)
        facet([(19, 0), (23, -4), (26, 0), (23, 4)], ETHER, 2, 160)
        facet([(21, -1), (23, -3), (25, 0), (23, 2)], ETHER, 3,
              245 if charged else 190)
    elif job == "hunter":
        facet([(-5, 1), (-1, -3), (9, -4), (11, -1), (4, 2), (-5, 3)], LEATHER)
        facet([(3, -3), (11, -3), (17, -1), (21, 1), (7, 2), (4, 1)], IRON, 0)
        facet([(8, -2), (15, -1), (19, 1), (8, 1)], IRON, 3)
        facet([(-1, -4), (9, -4), (10, -2), (0, -1)], BRONZE, 3)
        p.line([local(1, -3), local(1, 3), local(-1, 3)], BRONZE, 3)
        p.line([local(4, -2), local(6, -1), local(6, 1)], LEATHER, 1)
    else:
        facet([(-6, -1), (7, -2), (10, -4), (15, -3), (17, 0),
               (14, 4), (9, 4), (7, 2), (-6, 1)], BRONZE, 1)
        facet([(7, -1), (10, -4), (14, -3), (15, -1), (13, 1), (7, 1)], BRONZE, 3)
        facet([(10, -2), (14, -1), (14, 1), (11, 2), (9, 0)], VITRIOL, 2,
              225 if charged else 130)


def head(p, job, facing, y, armor, cloth, skin, metal):
    rear = facing == 1
    face = (0, 0, 5, 3)[facing]
    if job == "knight":
        p.facet([(-7, y + 4), (-6, y), (-2, y - 4), (4, y - 3),
                 (8, y + 2), (8, y + 10), (3, y + 14), (-5, y + 11)], armor, 0)
        p.facet([(-6, y + 4), (-4, y - 1), (1, y - 3), (5, y), (2, y + 7),
                 (-2, y + 11), (-5, y + 9)], armor, 2)
        p.line([(-5, y + 3), (-2, y - 1), (2, y - 2), (5, y)], armor, 3)
        if not rear:
            p.facet([(-3 + face, y + 5), (6 + face / 2, y + 3), (7, y + 6),
                     (4, y + 10), (-2 + face, y + 10)], armor, 1)
            p.line([(-2 + face, y + 6), (3 + face / 2, y + 5), (6, y + 5)], armor, 0, 2)
            p.line([(4, y + 8), (4, y + 10)], metal, 3)
        p.line([(-3, y - 4), (-6, y - 6), (-10, y - 4)], cloth, 3, 2)
    elif job in ("assassin", "mage"):
        crest = -4 if job == "assassin" else 1
        p.facet([(-10, y + 11), (-8, y + 1), (crest, y - 6), (5, y - 5),
                 (9, y + 3), (10, y + 11), (4, y + 15), (-7, y + 14)], armor, 0)
        p.facet([(-9, y + 10), (-6, y + 1), (crest, y - 5), (5, y - 4),
                 (7, y), (-1, y + 1), (-4, y + 10), (-1, y + 13)], armor)
        p.line([(-8, y + 9), (-5, y + 1), (crest, y - 4), (4, y - 3)], armor)
        if not rear:
            p.facet([(-3 + face, y + 3), (4 + face / 2, y + 2), (7, y + 5),
                     (5, y + 11), (-2 + face, y + 9)], INK, 0)
            p.line([(-2 + face, y + 6), (1 + face, y + 6), (5, y + 5)], skin, 2)
            p.facet([(-4, y + 9), (7, y + 8), (7, y + 12), (-1, y + 14)], cloth, 1)
        if job == "mage":
            p.line([(0, y - 4), (1, y), (0, y + 3)], metal, 3, glow=110)
    else:
        p.facet([(-7, y + 3), (-3, y - 3), (4, y - 2), (8, y + 2),
                 (8, y + 8), (5, y + 12), (-5, y + 12), (-7, y + 8)], cloth, 0)
        p.facet([(-6, y + 3), (-2, y - 2), (4, y - 1), (6, y + 3), (-5, y + 7)], cloth)
        if not rear:
            p.facet([(-4 + face, y + 6), (7, y + 5), (7, y + 10),
                     (4, y + 13), (-3 + face, y + 11)], skin)
        if job == "hunter":
            p.facet([(-11, y + 5), (-6, y + 3), (3, y + 3), (11, y + 6),
                     (7, y + 8), (-10, y + 8)], LEATHER, 1)
            p.line([(-10, y + 5), (-4, y + 5), (3, y + 4), (9, y + 6)], LEATHER, 3)
            p.facet([(-7, y + 3), (-11, y - 4), (-9, y - 7), (-5, y)], CRIMSON, 3)
        else:
            p.line([(-6, y + 5), (7, y + 5)], LEATHER, 0, 2)
            if not rear:
                p.line([(-3 + face, y + 5), (4 + face / 2, y + 4)], metal, 3, 2, 190)
                p.facet([(1 + face, y + 7), (7, y + 7), (9, y + 10),
                         (4, y + 13), (-2 + face, y + 10)], armor, 2)
                p.line([(5, y + 8), (7, y + 10), (5, y + 11)], BRONZE, 3)


def actor(job, facing, clip, step):
    armor, cloth, skin, metal, shoulder = WARDROBES[job]
    gait = clip in ("walk", "run")
    stride = round(sin(step * pi / 3) * (8 if clip == "run" else 5)) if gait else 0
    rise = (0, -2, -1, 0)[step] if clip == "idle" else -abs(stride) // 4
    if clip == "death":
        tilt, drop = [(10, 1), (31, 6), (56, 13), (75, 19)][step]
    elif clip == "dodge":
        tilt, drop = [(-8, 1), (22, 3), (38, 9), (21, 6), (7, 2)][step]
    elif clip == "hit":
        tilt, drop = [(-12, 4), (-6, 1)][step]
    elif clip == "strike":
        tilt, drop = [(-6, 1), (-11, 2), (11, 4), (4, 2)][step]
    else:
        tilt, drop = (7 if clip == "run" else 0), 0
    if clip == "death":
        p = Plate(facing, tilt, drop + (0, 2, 4, 3)[step], center=34,
                  scale=(1, 0.93, 0.80, 0.73)[step])
    elif clip == "dodge":
        p = Plate(facing, tilt, drop + 2, center=39, scale=(0.97, 0.86, 0.70, 0.81, 0.92)[step])
    else:
        p = Plate(facing, tilt, drop)
    if clip in ("dodge", "death"):
        p.width *= 0.89
    rear = facing == 1
    mid = rise + (3 if clip == "guard" else 0)
    cape_width = {"knight": 13, "assassin": 9, "mage": 14, "hunter": 9, "alchemist": 10}[job]
    cape_end = {"knight": 55, "assassin": 53, "mage": 57, "hunter": 43, "alchemist": 49}[job]
    cloth_swing = stride // 2 + (step - 1 if clip == "idle" else 0)
    if facing == 2:
        cloth_swing -= 4
    hem = cloth_swing - cape_width
    p.facet([(-shoulder, 25 + mid), (5, 22 + mid), (11, 33 + mid),
             (cape_width + cloth_swing, cape_end - 3), (1 + cloth_swing, cape_end),
             (hem + 3, cape_end - 2), (hem, cape_end)], cloth, 0)
    p.facet([(-shoulder + 2, 26 + mid), (2, 25 + mid), (-2 + cloth_swing, cape_end - 3),
             (hem + 2, cape_end - 2)], cloth, 2 if rear else 1)
    p.line([(-shoulder + 2, 27 + mid), (hem + 5, cape_end - 4),
            (cloth_swing, cape_end - 2)], cloth, 3 if rear else 2)
    p.line([(3, 26 + mid), (5 + cloth_swing, cape_end - 4),
            (cape_width + cloth_swing - 1, cape_end - 4)], cloth, 1)

    for side in (-1, 1):
        foot = side * 5 + stride * side * (1 if facing > 1 else 0.4)
        y = 59 - max(0, stride * side) // 2
        knee = (foot + side * 4) * 0.5
        p.facet([(side * 5 - 4, 40 + mid), (side * 5 + 4, 40 + mid), (knee + 4, 50),
                 (foot + 4, y - 2), (foot + 5, y), (foot - 4, y), (foot - 4, y - 6),
                 (knee - 4, 49)], INK, 0)
        p.facet([(side * 5 - 3, 41 + mid), (side * 5 + 2, 41 + mid),
                 (knee + 1, 50), (foot + 2, y - 4), (foot - 3, y - 4), (knee - 2, 50)], armor)
        p.line([(knee - 2, 49), (knee + 2, 49), (foot + 1, y - 3)], armor, 3)
        p.line([(foot - 3, y - 1), (foot + 4, y - 1)], LEATHER, 2)

    p.facet([(-shoulder - 1, 26 + mid), (-5, 23 + mid), (5, 23 + mid),
             (shoulder + 1, 26 + mid), (8, 40 + mid), (10, 45 + mid),
             (-9, 45 + mid), (-7, 36 + mid)], armor, 0)
    p.facet([(-shoulder, 27 + mid), (-4, 24 + mid), (5, 25 + mid), (6, 32 + mid),
             (2, 41 + mid), (-6, 41 + mid), (-7, 35 + mid)], armor)
    p.facet([(5, 26 + mid), (shoulder - 1, 27 + mid), (7, 40 + mid),
             (4, 42 + mid), (1, 37 + mid)], armor, 1)
    p.line([(-shoulder, 27 + mid), (-5, 25 + mid), (4, 25 + mid)], armor)
    p.seam([(-7, 41 + mid), (0, 42 + mid), (8, 41 + mid)], LEATHER, 2)

    if job == "knight":
        for y in (31, 35, 38):
            p.line([(-7, y + mid), (-2, y + mid + 1), (6, y + mid)], armor, 1)
            p.line([(-6, y + mid + 1), (-2, y + mid + 2), (4, y + mid + 1)], armor, 2)
        p.facet([(-1, 29 + mid), (1, 27 + mid), (3, 29 + mid), (1, 34 + mid)], BRONZE)
    elif job == "mage":
        p.facet([(-7, 37), (5, 39), (12, 56), (4, 55), (0, 58), (-6, 55), (-11, 55)], armor, 1)
        p.line([(-6, 43), (-8, 52), (-5, 53), (-1, 51), (0, 55)], cloth)
        p.line([(-2, 28 + mid), (0, 31 + mid), (3, 28 + mid),
                (4, 34 + mid), (1, 37 + mid), (-2, 34 + mid), (-2, 28 + mid)], metal, 2, glow=55)
    else:
        p.seam([(-7, 25 + mid), (-4, 33 + mid), (7, 41 + mid)],
               LEATHER if job != "assassin" else cloth, 2)
        p.facet([(-1, 40 + mid), (3, 40 + mid), (3, 44 + mid), (-1, 44 + mid)], BRONZE)
        if job == "hunter":
            p.seam([(6, 26 + mid), (3, 33 + mid), (-4, 40 + mid)], HIDE)
            p.line([(-10, 26 + mid), (-9, 16 + mid)], BRONZE, 3, 2)
            p.line([(-13, 23 + mid), (-13, 18 + mid)], IVORY, 2)
        if job == "alchemist":
            for x in (-7, -3, 5):
                p.facet([(x, 43 + mid), (x + 2, 43 + mid), (x + 3, 49 + mid),
                         (x, 50 + mid), (x - 1, 48 + mid)], metal, 1, 100)
                p.line([(x, 46 + mid), (x, 48 + mid)], metal, 3, glow=185)

    if rear:
        # Broad back-facing cloth with a separate lit ridge along each fold.
        p.facet([(-shoulder + 2, 26 + mid), (-5, 23 + mid), (5, 23 + mid),
                 (shoulder - 1, 26 + mid), (6 + cloth_swing, cape_end - 1),
                 (cloth_swing, cape_end), (hem + 4, cape_end - 2)], cloth, 1)
        p.facet([(-6, 26 + mid), (-2, 25 + mid), (-2 + cloth_swing, cape_end - 2),
                 (hem + 6, cape_end - 3)], cloth)
        p.line([(-8, 27 + mid), (-6 + cloth_swing, cape_end - 4)], cloth, 3)
        p.line([(3, 26 + mid), (3 + cloth_swing, cape_end - 3)], cloth, 0)
        p.line([(-3, 31 + mid), (0, 28 + mid), (3, 31 + mid), (0, 34 + mid),
                (-3, 31 + mid)], metal, 2)

    lifted = {
        "strike": [(10, 31), (8, 27), (14, 33), (12, 38)],
        "cast": [(10, 35), (12, 31), (12, 27), (10, 33)],
        "guard": [(7, 31)],
        "parry": [(11, 29), (12, 32)],
        "deflect": [(13, 28), (11, 35)],
        "interact": [(9, 37), (15, 34), (11, 36)],
    }
    hand = lifted[clip][step] if clip in lifted else (shoulder + 2, 39 + mid + stride // 3)
    hand_other = (-shoulder - 1, 39 + mid - stride // 3)
    if clip in ("guard", "deflect", "parry"):
        hand_other = (-5, 34 + mid)
    for side, (x, y) in ((-1, hand_other), (1, hand)):
        s = side * shoulder
        p.facet([(s - 4, 26 + mid), (s + 4, 26 + mid), (s + 5, 31 + mid),
                 (x + 3, y + 1), (x - 2, y + 3), (s - 3, 34 + mid)], armor, 0)
        p.facet([(s - 3, 26 + mid), (s + 3, 27 + mid), (s + 3, 31 + mid),
                 (s, 34 + mid), (s - 4, 31 + mid)], armor)
        p.line([(s - 3, 28 + mid), (s - 1, 26 + mid), (s + 2, 27 + mid)], armor)
        p.line([(s - 1, 32 + mid), (x - 1, y)], cloth if job == "mage" else armor, 2, 2)
        p.facet([(x - 2, y - 1), (x + 2, y - 2), (x + 3, y + 1),
                 (x + 1, y + 3), (x - 2, y + 2)], skin if job != "knight" else armor)

    head(p, job, facing, 13 + mid, armor, cloth, skin, metal)
    body = p
    p = copy(body)
    p.clear()
    if job == "knight":
        shield_x, shield_y = hand_other
        p.facet([(shield_x - 6, shield_y - 7), (shield_x + 4, shield_y - 8),
                 (shield_x + 8, shield_y - 4), (shield_x + 6, shield_y + 6),
                 (shield_x + 1, shield_y + 11), (shield_x - 5, shield_y + 7)], BRONZE, 2)
        p.facet([(shield_x - 4, shield_y - 5), (shield_x + 3, shield_y - 6),
                 (shield_x + 6, shield_y - 3), (shield_x + 4, shield_y + 5),
                 (shield_x + 1, shield_y + 8), (shield_x - 3, shield_y + 5)], IRON, 1)
        p.line([(shield_x - 4, shield_y - 5), (shield_x + 3, shield_y - 6)], BRONZE)
        p.line([(shield_x, shield_y - 3), (shield_x + 2, shield_y),
                (shield_x, shield_y + 3), (shield_x - 2, shield_y),
                (shield_x, shield_y - 3)], BRONZE, 3)
    elif job in ("assassin", "hunter") and clip != "interact":
        weapon(p, job, hand_other, (-1.86 if facing > 1 else 1.80), False, 0.69)
    elif job == "alchemist":
        x, y = hand_other
        p.facet([(x - 2, y - 2), (x + 1, y - 3), (x + 2, y), (x + 3, y + 3),
                 (x, y + 6), (x - 3, y + 4)], VITRIOL, 1, 80)
        p.line([(x - 2, y + 1), (x - 2, y + 3), (x, y + 4)], VITRIOL, 3, glow=160)
    if clip != "interact":
        angle = {"knight": 1.27, "assassin": 0.90, "mage": -1.48,
                 "hunter": 0.85, "alchemist": 0.48}[job]
        if clip == "strike":
            angle = (-2.12, -1.23, 1.00, 1.48)[step]
        if clip == "cast":
            angle = (-1.55, -1.7, -1.29, -0.87)[step]
        if clip in ("guard", "parry", "deflect"):
            angle = -1.22
        if clip == "dodge":
            angle = -1.7 + step * 0.28
        if clip == "death":
            angle -= step * 0.42
        if job == "knight" and (clip == "idle" or gait):
            angle = -1.33
        if job == "mage" and clip in ("strike", "cast", "parry", "deflect", "guard"):
            angle = {
                "strike": (-2.22, -2.01, -1.24, -1.36),
                "cast": (-1.55, -1.82, -1.02, -1.13),
                "parry": (-1.3, -1.5),
                "deflect": (-1.16, -1.5),
                "guard": (-1.42,),
            }[clip][step]
        if job == "alchemist" and (clip == "idle" or gait):
            angle = -0.70
        foreshorten = 0.72 if job == "mage" and clip in lifted else 1
        weapon(p, job, hand, angle, clip in ("cast", "deflect"), foreshorten)
    return body.finish(p)


def build(job):
    count = sum(info[0] for info in CLIPS.values()) * len(DIRECTIONS)
    size = (W * COLS, H * ((count + COLS - 1) // COLS))
    names = ("albedo", "emissive", "normal", "equipment", "equipment_emissive", "equipment_normal")
    sheets = [Image.new("RGBA", size) for _ in names]
    index = 0
    metadata = []
    for facing, direction in enumerate(DIRECTIONS):
        for clip, (length, duration, looping, event) in CLIPS.items():
            frames = list(range(index, index + length))
            for step in range(length):
                try:
                    plates = actor(job, facing, clip, step)
                except ValueError as error:
                    raise ValueError(f"{job}/{direction}_{clip} frame {step}: {error}") from error
                for sheet, plate in zip(sheets, plates):
                    sheet.paste(plate, (index % COLS * W, index // COLS * H))
                index += 1
            event_ron = f'[(frame: {event[0]}, name: "{event[1]}")]' if event else "[]"
            metadata.append(f'        (name: "{direction}_{clip}", frames: {frames}, '
                            f'frame_duration: {duration}, looping: {str(looping).lower()}, '
                            f'events: {event_ron}),')
    folder = ROOT / job
    folder.mkdir(parents=True, exist_ok=True)
    for plate, name in zip(sheets, names):
        plate.save(folder / f"{name}.png", optimize=True)
    (folder / "mantle.ron").write_text(
        f'(id: "{job}", image: "characters/{job}/albedo.png",\n'
        f'    frame_width: {W}, frame_height: {H}, columns: {COLS}, pivot: (24.0, 60.0),\n'
        f'    emissive_mask: Some("characters/{job}/emissive.png"),\n'
        f'    normal_map: Some("characters/{job}/normal.png"),\n'
        f'    equipment_layers: [(id: "starting_kit", image: "characters/{job}/equipment.png",\n'
        f'        emissive_mask: Some("characters/{job}/equipment_emissive.png"),\n'
        f'        normal_map: Some("characters/{job}/equipment_normal.png"))],\n'
        '    clips: [\n' + '\n'.join(metadata) + '\n    ],\n)\n',
        encoding="utf-8",
        newline="\n",
    )


if __name__ == "__main__":
    for mantle in WARDROBES:
        build(mantle)
