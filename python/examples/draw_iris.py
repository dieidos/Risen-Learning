"""Draw an iris from its four measures, as an SVG file. Pure Python, no dependency, nothing downloaded.

An iris has three falls (the sepals, hanging outward and down) and three standards (the petals, rising). Each one is
drawn to scale: its length along its curved midline is the measure's length, its broadest width is the measure's
width. Every flower of one sheet shares one scale, and the sheet carries a 5 cm ruler.

Each call draws the flower it is given, any of Fisher's 150 or a new one from four measures of your own. The
measures shape more than the sizes: slender falls droop further, broad standards open wider and cup inward. A seed
drawn from the four measures adds a little organic variation (a few degrees of tilt, the ruffle of each fall, the
grass, the fireflies), so two flowers never look alike, and the same flower is always drawn the same way.

From the Python SDK's folder:
    python examples/draw_iris.py real 50                  # Fisher's flower no. 50 (rank 0 to 149)
    python examples/draw_iris.py real 0 50 100            # several real flowers side by side
    python examples/draw_iris.py created 6.1 2.8 4.7 1.2  # a new flower, drawn as a sketch
    python examples/draw_iris.py created --sepal-of 100 --petal-of 0
    python examples/draw_iris.py created 6.1 2.8 4.7 1.2 --answer versicolor

A real flower is drawn in its species' colour. A created flower is drawn as a pencil sketch; with `--answer`, in the
colour of the answer you give it (a species, or "silent", greyed), and its caption says the answer was given by
hand: it is never presented as the school's.

The SVG holds only numbers, fixed colours and fixed captions: no input text, no script, no link, no remote font.
It is written to the path given (`-o`), or into the current folder, and never over an existing file.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import math
import random
import sys
from pathlib import Path
from xml.sax.saxutils import escape

# The fingerprint check lives in iris_data (IRIS_ALTERED). Imported from the Python SDK's folder, as the tests and
# hello_dts_iris.py do; run as a script, the script's own folder is first on the path.
try:
    from . import iris_data
except ImportError:
    import iris_data

# --- fixed palette -------------------------------------------------------------------------------------------------

# dieidos.io's colours: the night background, the logo's violet and
# lavender, its glow, and its data colours (yellow, blue, green).
PAPER, CARD, INK, MUTED, RULE = "#0d1117", "#111520", "#f0f2f5", "#8b95a8", "#232a38"
SIGNAL, BEARD = "#f0f2f5", "#ffd966"
STEM, STEM_DEEP = "#a9d18e", "#5f7f4d"

# Each state: (light, blade, deep). Species are the school's Actions 1, 2, 3.
TONES = {
    "setosa": ("#cfafe7", "#8c6aa8", "#4a3260"),
    "versicolor": ("#c8d6f0", "#8faadc", "#3f5684"),
    "virginica": ("#eba39a", "#c0392b", "#6b1a12"),
    "silent": ("#5d6678", "#3d4454", "#8b95a8"),
    "ink": ("#111520", "#111520", "#cfd5df"),
}
STEM_GREY, STEM_GREY_DEEP, BEARD_GREY, SIGNAL_GREY = "#3d4454", "#2a303c", "#6b7385", "#6b7385"
DUSK, MOTE, MIST = "#1b1733", "#fff6d5", "#8c6aa8"     # the sky's low violet, a firefly's core, the ground mist
PALETTE = {PAPER, CARD, INK, MUTED, RULE, SIGNAL, BEARD, STEM, STEM_DEEP, STEM_GREY, STEM_GREY_DEEP, BEARD_GREY,
           SIGNAL_GREY, DUSK, MOTE, MIST} | {c for tones in TONES.values() for c in tones}
SPECIES = ("setosa", "versicolor", "virginica")          # Actions 1, 2, 3
ATTRIBUTION = ("Data: R. A. Fisher (1936), Iris, UCI Machine Learning Repository, "
               "doi:10.24432/C56C76, CC BY 4.0. Drawn to scale.")
SERIF = "Inter, system-ui, 'Segoe UI', sans-serif"
SANS = "Inter, system-ui, 'Segoe UI', sans-serif"

MIN_CM, MAX_CM = 0.1, 12.0
MAX_FLOWERS = 12   # one sheet holds twelve flowers at most


class DrawingRefused(ValueError):
    """An input is refused before anything is drawn: `code` names why."""

    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code


# --- geometry, in centimetres, y pointing up -----------------------------------------------------------------------

FALL_PEAK, STANDARD_PEAK = 0.62, 0.58


def fall_profile(t: float, haft=0.16, round_=2.1, ruffle=0.045, waves=2.5, phase=0.0) -> float:
    """Half-width of a fall along its midline, 1 at its broadest: a narrow haft, a round blade, a ruffled edge.
    The ruffle only ever narrows the edge, so the broadest width stays the measured one."""
    if t <= FALL_PEAK:
        return haft + (1 - haft) * math.sin(t / FALL_PEAK * math.pi / 2) ** 1.4
    u = (t - FALL_PEAK) / (1 - FALL_PEAK)
    wave = (1 - math.cos(2 * math.pi * waves * u + phase * u)) / 2
    return max(0.0, 1 - u ** round_) ** 0.5 * (1 - ruffle * wave)


def standard_profile(t: float, claw=0.12, point=0.75) -> float:
    """Half-width of a standard: a slim claw, a spoon-shaped blade, a soft point."""
    if t <= STANDARD_PEAK:
        return claw + (1 - claw) * math.sin(t / STANDARD_PEAK * math.pi / 2) ** 1.2
    u = (t - STANDARD_PEAK) / (1 - STANDARD_PEAK)
    return math.cos(u * math.pi / 2) ** point


def samples(peak: float, n: int = 34) -> list[float]:
    """Positions along a midline, denser at the tip, the broadest point included."""
    ts = {round(math.sin(i / n * math.pi / 2), 6) for i in range(n + 1)} | {peak}
    return sorted(ts)


class Organ:
    """One fall or standard: a midline turning evenly from `heading` by `turn` (degrees), `length` long."""

    def __init__(self, length, width, heading, turn, offset, profile, peak):
        self.length, self.width, self.profile, self.peak = length, width, profile, peak
        self.h0, self.k = math.radians(heading), math.radians(turn)
        self.base = (offset * math.cos(self.h0), offset * math.sin(self.h0))
        self.detail = 34

    def heading(self, t):
        return self.h0 + self.k * t

    def point(self, t):
        bx, by = self.base
        if abs(self.k) < 1e-9:
            return bx + self.length * t * math.cos(self.h0), by + self.length * t * math.sin(self.h0)
        r, h = self.length / self.k, self.heading(t)
        return bx + r * (math.sin(h) - math.sin(self.h0)), by - r * (math.cos(h) - math.cos(self.h0))

    def half_width(self, t):
        return self.width / 2 * self.profile(t)

    def side(self, t, frac):
        """The point `frac` of the half-width away from the midline (-1 right edge, +1 left edge)."""
        x, y = self.point(t)
        h = self.heading(t)
        w = self.half_width(t) * frac
        return x - math.sin(h) * w, y + math.cos(h) * w

    def outline(self):
        ts = samples(self.peak, self.detail)
        left = [self.side(t, 1) for t in ts]
        right = [self.side(t, -1) for t in reversed(ts[:-1])]
        return left + right

    def broadest(self):
        """The organ's broadest width, as drawn (the test of scale)."""
        return max(2 * self.half_width(t) for t in samples(self.peak))


def clamp(v, lo=0.0, hi=1.0):
    return min(hi, max(lo, v))


def seed_of(cm) -> random.Random:
    """A fixed seed drawn from the four measures: the same flower always gets the same drawing."""
    key = ",".join(f"{v:.2f}" for v in cm).encode("ascii")
    return random.Random(hashlib.sha256(key).digest())


def flower(cm):
    """The six organs of one flower, back to front: three standards, then three falls.

    The measures shape more than the sizes. Slender falls (long for their width) droop further and end rounder;
    broad standards open wider and cup inward, slim ones stand straight with a finer point. A seed drawn from the
    measures then turns each organ by a few degrees and sets its ruffle, so no two flowers are drawn alike, and
    one flower is always drawn the same way.
    """
    sl, sw, pl, pw = cm
    rng = seed_of(cm)
    jit = lambda a: rng.uniform(-a, a)

    slender = clamp((sl / sw - 1.3) / 1.6)            # 0 broad (setosa-like) .. 1 slender
    droop = 58 + 34 * slender                         # how far a side fall turns down, in degrees
    lift = 178 - 14 * slender                         # where it leaves the heart
    fall_shape = {"haft": 0.13 + 0.07 * (1 - slender), "round_": 1.8 + 0.7 * slender}

    open_ = clamp(pw / pl / 0.45)                     # 0 slim standards .. 1 broad
    spread = 18 + 22 * open_
    cup = 8 + 26 * open_
    std_shape = {"claw": 0.1 + 0.06 * open_, "point": 0.95 - 0.35 * open_}

    def fall(heading, turn, offset):
        shape = dict(fall_shape, ruffle=rng.uniform(0.03, 0.075), waves=rng.uniform(2.0, 3.4),
                     phase=rng.uniform(-1.5, 1.5))
        return Organ(sl, sw, heading + jit(4), turn * rng.uniform(0.9, 1.1), offset,
                     functools.partial(fall_profile, **shape), FALL_PEAK)

    def standard(heading, turn, offset):
        return Organ(pl, pw, heading + jit(3.5), turn + jit(5), offset,
                     functools.partial(standard_profile, **std_shape), STANDARD_PEAK)

    standards = [standard(90 + spread, -cup, 0.16), standard(90 - spread, cup, 0.16), standard(90, jit(6), 0.18)]
    falls = [fall(lift, droop, 0.22), fall(180 - lift, -droop, 0.22), fall(268, 7 * rng.choice((-1, 1)), 0.24)]
    return standards, falls


def bounds(points):
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    return min(xs), min(ys), max(xs), max(ys)


def flower_bounds(cm):
    standards, falls = flower(cm)
    pts = [p for o in standards + falls for p in o.outline()]
    return bounds(pts)


# --- SVG writing ---------------------------------------------------------------------------------------------------

def n(v: float) -> str:
    """A number as the SVG holds it."""
    s = f"{v:.1f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def smooth_path(pts) -> str:
    """A closed Catmull-Rom curve through the points, written as cubic Béziers."""
    m = len(pts)
    d = [f"M{n(pts[0][0])},{n(pts[0][1])}"]
    for i in range(m):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[(i + 1) % m], pts[(i + 2) % m]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        d.append(f"C{n(c1[0])},{n(c1[1])} {n(c2[0])},{n(c2[1])} {n(p2[0])},{n(p2[1])}")
    return "".join(d) + "Z"


def open_path(pts) -> str:
    return "M" + " L".join(f"{n(x)},{n(y)}" for x, y in pts)


class Canvas:
    def __init__(self):
        self.defs, self.body, self.ids, self.filters = [], [], 0, {}

    def filter(self, name: str, k: float) -> str:
        """The plate's shared filters, sized to its scale: `paint` wobbles an edge as a brush would, `bloom` and
        `soft` blur a glow. Defined once per plate."""
        if name not in self.filters:
            fid = f"f{name}"
            if name == "paint":
                self.defs.append(
                    f'<filter id="{fid}" x="-5%" y="-5%" width="110%" height="110%">'
                    f'<feTurbulence type="fractalNoise" baseFrequency="{1 / (0.9 * k):.4f}" numOctaves="2" seed="7"/>'
                    f'<feDisplacementMap in="SourceGraphic" scale="{n(max(0.6, 0.09 * k))}" xChannelSelector="R" '
                    f'yChannelSelector="G"/></filter>')
            else:
                sd = {"bloom": 0.42, "wash": 0.16}.get(name, 0.1) * k
                self.defs.append(f'<filter id="{fid}" x="-60%" y="-60%" width="220%" height="220%">'
                                 f'<feGaussianBlur stdDeviation="{n(max(0.5, sd))}"/></filter>')
            self.filters[name] = fid
        return f"url(#{self.filters[name]})"

    def new_id(self) -> str:
        self.ids += 1
        return f"g{self.ids}"

    def add(self, s: str):
        self.body.append(s)

    def text(self, x, y, s, size, colour=INK, family=SERIF, anchor="middle", italic=False, weight=None,
             spacing=None):
        style = ' font-style="italic"' if italic else ""
        style += f' font-weight="{weight}"' if weight else ""
        style += f' letter-spacing="{spacing}"' if spacing else ""
        self.add(f'<text x="{n(x)}" y="{n(y)}" font-family="{family}" font-size="{n(size)}" fill="{colour}" '
                 f'text-anchor="{anchor}"{style}>{escape(s)}</text>')

    def svg(self, w, h) -> str:
        sky = self.stars(w, h)
        return ('<?xml version="1.0" encoding="UTF-8"?>\n'
                f'<svg xmlns="http://www.w3.org/2000/svg" width="{n(w)}" height="{n(h)}" '
                f'viewBox="0 0 {n(w)} {n(h)}">\n'
                f'<defs>\n{chr(10).join(self.defs)}\n</defs>\n'
                f'<rect width="{n(w)}" height="{n(h)}" fill="url(#sky)"/>\n'
                + sky + "\n".join(self.body) + "\n</svg>\n")

    def stars(self, w, h) -> str:
        """A night sky: the dieidos night fading to a low violet dusk, and a few stars, the same for one sheet size."""
        self.defs.append(f'<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{PAPER}"/>'
                         f'<stop offset="0.62" stop-color="{CARD}"/><stop offset="1" stop-color="{DUSK}"/>'
                         f'</linearGradient>')
        rng = random.Random(f"{w:.0f}x{h:.0f}")
        out = []
        for _ in range(int(w * h / 5200)):
            x, y, r = rng.uniform(0, w), rng.uniform(0, h * 0.92), rng.choice((0.4, 0.5, 0.6, 0.8, 1.1))
            out.append(f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}" fill="{INK}" '
                       f'fill-opacity="{rng.uniform(0.12, 0.6):.2f}"/>')
        for _ in range(max(2, int(w * h / 160000))):
            x, y, r = rng.uniform(0, w), rng.uniform(0, h * 0.6), rng.uniform(3, 6)
            out.append(f'<path d="M{n(x)},{n(y - r)} Q{n(x)},{n(y)} {n(x + r)},{n(y)} Q{n(x)},{n(y)} {n(x)},{n(y + r)} '
                       f'Q{n(x)},{n(y)} {n(x - r)},{n(y)} Q{n(x)},{n(y)} {n(x)},{n(y - r)}Z" fill="{MOTE}" '
                       f'fill-opacity="0.55"/>')
        return "\n".join(out) + "\n"


def sparkle(x, y, r, colour=MOTE, opacity=0.9) -> str:
    """A four-pointed glint."""
    q = r * 0.18
    return (f'<path d="M{n(x)},{n(y - r)} Q{n(x + q)},{n(y - q)} {n(x + r)},{n(y)} Q{n(x + q)},{n(y + q)} '
            f'{n(x)},{n(y + r)} Q{n(x - q)},{n(y + q)} {n(x - r)},{n(y)} Q{n(x - q)},{n(y - q)} {n(x)},{n(y - r)}Z" '
            f'fill="{colour}" fill-opacity="{opacity:g}"/>')


def draw_flower(cv: Canvas, cm, state, cx, cy, k, stem_to, detail=34):
    """One flower, its heart at (cx, cy), `k` pixels to the centimetre, its stem down to the depth `stem_to` (cm).

    Drawn as a night meadow scene: a mist on the ground, grass, a bowed stem and its sword leaf, a bloom of light
    behind the petals, the petals washed in translucent layers with a lit rim, and fireflies. A species glows; the
    silence is a grey ghost without light; a flower without an answer is a pencil sketch. Every chance in the scene
    comes from the seed of the four measures, so the same flower is always the same scene.
    """
    light, blade, deep = TONES[state]
    grey = state == "silent"
    ink = state == "ink"
    alive = not grey and not ink
    to = lambda p: (cx + k * p[0], cy - k * p[1])
    line = max(0.6, 0.028 * k)
    standards, falls = flower(cm)
    for o in standards + falls:
        o.detail = detail
    rng = random.Random(hashlib.sha256(b"scene:" + ",".join(f"{v:.2f}" for v in cm).encode("ascii")).digest())
    paint = cv.filter("paint", k)
    stem_c, stem_d = (STEM_GREY, STEM_GREY_DEEP) if grey else (STEM, STEM_DEEP)
    ground = -stem_to

    # the mist on the ground, and the glow behind the flower
    gx, gy = to((0, ground + 0.2))
    if not ink:
        cv.add(f'<ellipse cx="{n(gx)}" cy="{n(gy)}" rx="{n(3.6 * k)}" ry="{n(0.55 * k)}" '
               f'fill="{MIST if alive else MUTED}" '
               f'fill-opacity="{0.28 if alive else 0.12}" filter="{cv.filter("bloom", k)}"/>')
    if alive:
        gid = cv.new_id()
        hx, hy = to((0, 0.4))
        r = k * max(cm[0], cm[2]) * 1.35
        cv.defs.append(f'<radialGradient id="{gid}" gradientUnits="userSpaceOnUse" cx="{n(hx)}" cy="{n(hy)}" '
                       f'r="{n(r)}"><stop offset="0" stop-color="{blade}" stop-opacity="0.28"/>'
                       f'<stop offset="0.55" stop-color="{blade}" stop-opacity="0.08"/>'
                       f'<stop offset="1" stop-color="{blade}" stop-opacity="0"/></radialGradient>')
        cv.add(f'<circle cx="{n(hx)}" cy="{n(hy)}" r="{n(r)}" fill="url(#{gid})"/>')

    # grass, behind the stem
    blades = []
    for _ in range(rng.randint(10, 16)):
        x = rng.uniform(-3.2, 3.2)
        g = Organ(rng.uniform(1.0, 3.6) * (1 - abs(x) / 5.5), rng.uniform(0.12, 0.24),
                  90 + rng.uniform(-22, 22) - 6 * x,
                  rng.uniform(-38, 38), 0.0, standard_profile, STANDARD_PEAK)
        g.base, g.detail = (x, ground), 10
        blades.append((g, rng.uniform(0.35, 0.85)))
    for g, op in blades:
        pts = [to(p) for p in g.outline()]
        if ink:
            cv.add(f'<path d="{smooth_path(pts)}" fill="none" stroke="{deep}" stroke-width="{n(line * 0.7)}" '
                   f'stroke-opacity="0.5" filter="{paint}"/>')
        else:
            cv.add(f'<path d="{smooth_path(pts)}" fill="{stem_c if op > 0.6 else stem_d}" fill-opacity="{op:.2f}"/>')

    # the stem, bowed by the seed, and its sword leaf
    bow = rng.uniform(-0.45, 0.45)
    stem = [to((bow * math.sin(t * math.pi), -0.1 - (stem_to - 0.1) * t)) for t in (i / 16 for i in range(17))]
    if ink:
        cv.add(f'<path d="{open_path(stem)}" fill="none" stroke="{deep}" stroke-width="{n(line * 1.1)}" '
               f'stroke-linecap="round" filter="{paint}"/>')
    else:
        cv.add(f'<path d="{open_path(stem)}" fill="none" stroke="{stem_d}" stroke-width="{n(0.32 * k)}" '
               f'stroke-linecap="round"/>')
        cv.add(f'<path d="{open_path(stem)}" fill="none" stroke="{stem_c}" stroke-width="{n(0.17 * k)}" '
               f'stroke-linecap="round" stroke-opacity="0.9"/>')
    side = rng.choice((-1, 1))
    leaf = Organ(stem_to * rng.uniform(0.5, 0.7), rng.uniform(0.38, 0.55), 90 + side * rng.uniform(8, 18),
                 side * rng.uniform(14, 30), 0.0, standard_profile, STANDARD_PEAK)
    leaf.base, leaf.detail = (side * 0.1, ground), detail
    pts = [to(p) for p in leaf.outline()]
    if ink:
        cv.add(f'<path d="{smooth_path(pts)}" fill="none" stroke="{deep}" stroke-width="{n(line)}" filter="{paint}"/>')
    else:
        gid = cv.new_id()
        (x1, y1), (x2, y2) = to(leaf.point(0)), to(leaf.point(1))
        cv.defs.append(f'<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{n(x1)}" y1="{n(y1)}" '
                       f'x2="{n(x2)}" y2="{n(y2)}"><stop offset="0" stop-color="{stem_d}"/>'
                       f'<stop offset="1" stop-color="{stem_c}"/></linearGradient>')
        cv.add(f'<path d="{smooth_path(pts)}" fill="url(#{gid})" fill-opacity="0.92"/>')

    # the bloom: the flower's own shape, blurred into light
    organs = [(o, "standard") for o in standards] + [(o, "fall") for o in falls]
    if alive:
        shapes = "".join(f'<path d="{smooth_path([to(p) for p in o.outline()])}"/>' for o, _ in organs)
        cv.add(f'<g fill="{light}" fill-opacity="0.38" filter="{cv.filter("bloom", k)}">{shapes}</g>')

    def wash(o: Organ, frac: float, upto: float):
        ts = [t for t in samples(o.peak, max(10, detail // 2)) if t <= upto]
        return [to(o.side(t, frac)) for t in ts] + [to(o.side(t, -frac)) for t in reversed(ts)]

    def organ(o: Organ, kind: str):
        pts = [to(p) for p in o.outline()]
        if ink:
            cv.add(f'<path d="{smooth_path(pts)}" fill="none" stroke="{deep}" stroke-width="{n(line)}" '
                   f'stroke-opacity="0.9" stroke-linejoin="round"/>')
        else:
            gid = cv.new_id()
            (x1, y1), (x2, y2) = to(o.point(0)), to(o.point(1))
            if kind == "fall":
                stops = [(0, SIGNAL_GREY if grey else SIGNAL), (0.24, light), (0.6, blade), (1, deep)]
            else:
                stops = [(0, light), (0.5, blade), (0.92, light)]
            stop_s = "".join(f'<stop offset="{o_:g}" stop-color="{c}"/>' for o_, c in stops)
            cv.defs.append(f'<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{n(x1)}" y1="{n(y1)}" '
                           f'x2="{n(x2)}" y2="{n(y2)}">{stop_s}</linearGradient>')
            cv.add(f'<path d="{smooth_path(pts)}" fill="url(#{gid})" fill-opacity="{0.72 if grey else 0.9}"/>')
            # a lighter wash inside, as watercolour pools, and the rim caught by the light
            blur = cv.filter("wash", k)
            cv.add(f'<path d="{smooth_path(wash(o, 0.55, 0.9))}" fill="{light}" fill-opacity="0.28" filter="{blur}"/>')
            cv.add(f'<path d="{smooth_path(wash(o, 0.25, 0.8))}" fill="{SIGNAL}" '
                   f'fill-opacity="{0.06 if grey else 0.16}" filter="{blur}"/>')
            cv.add(f'<path d="{smooth_path(pts)}" fill="none" stroke="{light}" stroke-width="{n(line * 1.2)}" '
                   f'stroke-opacity="{0.35 if grey else 0.7}" stroke-linejoin="round"/>')
        if kind == "fall":
            for frac in (-0.62, -0.38, -0.14, 0.14, 0.38, 0.62):
                reach = 0.5 - 0.14 * abs(frac)
                vein = [to(o.side(t, frac)) for t in (0.05 + (reach - 0.05) * i / 8 for i in range(9))]
                cv.add(f'<path d="{open_path(vein)}" fill="none" stroke="{deep}" '
                       f'stroke-width="{n(max(0.4, 0.02 * k))}" stroke-opacity="{0.6 if ink else 0.4}" '
                       f'stroke-linecap="round"/>')
            if not ink:
                beard = [to(o.point(t)) for t in (0.22 + 0.24 * i / 8 for i in range(9))]
                cv.add(f'<path d="{open_path(beard)}" fill="none" stroke="{BEARD_GREY if grey else BEARD}" '
                       f'stroke-width="{n(max(0.8, 0.11 * k))}" stroke-linecap="round" stroke-dasharray="'
                       f'{n(max(0.3, 0.035 * k))} {n(max(0.3, 0.03 * k))}"/>')
        else:
            mid = [to(o.point(t)) for t in (0.06 + 0.7 * i / 10 for i in range(11))]
            cv.add(f'<path d="{open_path(mid)}" fill="none" stroke="{SIGNAL if alive else deep}" '
                   f'stroke-width="{n(line * 0.8)}" stroke-opacity="{0.35 if alive else 0.3}" stroke-linecap="round"/>')

    cv.add(f'<g filter="{paint}">')
    for o, kind in organs:
        organ(o, kind)
    # the three style branches over the falls' hafts, then the heart
    for o in falls:
        branch = Organ(o.length * 0.28, o.width * 0.2, math.degrees(o.h0), math.degrees(o.k) * 0.3, 0.1,
                    standard_profile, STANDARD_PEAK)
        branch.detail = detail
        pts = [to(p) for p in branch.outline()]
        cv.add(f'<path d="{smooth_path(pts)}" fill="{CARD if ink else light}" fill-opacity="{1 if ink else 0.85}" '
               f'stroke="{deep}" stroke-width="{n(line * 0.8)}" stroke-opacity="0.5"/>')
    hx, hy = to((0, 0))
    cv.add(f'<circle cx="{n(hx)}" cy="{n(hy)}" r="{n(0.2 * k)}" fill="{CARD if ink else light}" stroke="{deep}" '
           f'stroke-width="{n(line * 0.8)}" stroke-opacity="0.5"/>')
    cv.add("</g>")

    # fireflies and glints, only around a flower drawn in a species' colour
    if alive:
        reach = max(cm[0], cm[2], 3.0)
        soft = cv.filter("soft", k)
        for _ in range(rng.randint(6, 13)):
            a, d = rng.uniform(0, 2 * math.pi), reach * rng.uniform(0.55, 1.3)
            x, y = to((d * math.cos(a), 0.6 + d * math.sin(a) * 0.85))
            r = k * rng.uniform(0.05, 0.1)
            cv.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r * 3.2)}" fill="{BEARD}" fill-opacity="0.45" '
                   f'filter="{soft}"/>')
            cv.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}" fill="{MOTE}"/>')
        for o in rng.sample(standards + falls, 2):
            x, y = to(o.point(rng.uniform(0.55, 0.85)))
            cv.add(sparkle(x, y, k * rng.uniform(0.16, 0.26), MOTE, 0.85))


# --- plates --------------------------------------------------------------------------------------------------------

REFERENCE = [7.9, 4.4, 6.9, 2.5]       # the largest of Fisher's measures: every plate is at least this big


def fmt_cm(cm) -> str:
    return f"sepal {cm[0]:.1f} × {cm[1]:.1f} cm · petal {cm[2]:.1f} × {cm[3]:.1f} cm"


def plate(items, *, title, subtitle="") -> str:
    """Lay flowers out side by side on one sheet, all at one scale.

    items: dicts with `cm` (4 measures), `state` (a species, "silent" or "ink") and `lines` (caption: (text, style)).
    """
    boxes = [flower_bounds(REFERENCE)] + [flower_bounds(it["cm"]) for it in items]
    x0 = min(b[0] for b in boxes)
    x1 = max(b[2] for b in boxes)
    y0 = min(b[1] for b in boxes)
    y1 = max(b[3] for b in boxes)
    stem_to = -y0 + 2.8
    fw, fh = (x1 - x0), (y1 + stem_to)

    k = 34.0 if len(items) == 1 else 22.0
    columns = min(len(items), 4)
    rows = math.ceil(len(items) / columns)
    pad, margin, head, foot = 26, 56, 128, 96
    cap_h = 104 if len(items) == 1 else 92
    cell_w, cell_h = fw * k + 2 * pad, fh * k + 2 * pad + cap_h
    width = max(columns * cell_w + 2 * margin, 760)
    height = head + rows * cell_h + foot
    left = (width - columns * cell_w) / 2

    cv = Canvas()
    cv.text(width / 2, 64, title, 30, INK, SERIF)
    if subtitle:
        cv.text(width / 2, 94, subtitle, 15, MUTED, SERIF, italic=True)

    for i, it in enumerate(items):
        r, c = divmod(i, columns)
        gx, gy = left + c * cell_w, head + r * cell_h
        cx = gx + pad + (-x0) * k
        cy = gy + pad + y1 * k
        draw_flower(cv, it["cm"], it["state"], cx, cy, k, stem_to)
        ty = gy + pad + fh * k + 34
        for text, style in it["lines"]:
            if style == "name":
                cv.text(gx + cell_w / 2, ty, text, 21, INK, SERIF, italic=True)
                ty += 24
            elif style == "answer":
                st = it["state"]
                cv.text(gx + cell_w / 2, ty, text, 14.5, MUTED if st in ("silent", "ink") else TONES[st][0], SERIF,
                        italic=st == "silent")
                ty += 21
            else:
                cv.text(gx + cell_w / 2, ty, text, 12, MUTED, SANS)
                ty += 18

    # ruler: 5 cm at the sheet's scale, then the attribution
    y = head + rows * cell_h
    rx, ry = margin, y + 34
    cv.add(f'<line x1="{n(rx)}" y1="{n(ry)}" x2="{n(rx + 5 * k)}" y2="{n(ry)}" stroke="{INK}" stroke-width="1"/>')
    for c in range(6):
        cv.add(f'<line x1="{n(rx + c * k)}" y1="{n(ry)}" x2="{n(rx + c * k)}" y2="{n(ry - (7 if c in (0, 5) else 4))}" '
               f'stroke="{INK}" stroke-width="1"/>')
    cv.text(rx + 5 * k + 10, ry + 4, "5 cm", 11.5, MUTED, SANS, anchor="start")
    cv.add(f'<line x1="{n(margin)}" y1="{n(y + 58)}" x2="{n(width - margin)}" y2="{n(y + 58)}" stroke="{RULE}" '
           f'stroke-width="0.8"/>')
    cv.text(width / 2, y + 80, ATTRIBUTION, 11, MUTED, SANS)
    return cv.svg(width, height)


# --- inputs --------------------------------------------------------------------------------------------------------

def fisher_rows():
    return iris_data.measures()


def check_rank(rank: int, rows) -> int:
    if not isinstance(rank, int) or not 0 <= rank < len(rows):
        raise DrawingRefused("RANK_OUT_OF_RANGE", f"a rank is 0 to {len(rows) - 1}")
    return rank


def check_cm(cm) -> list[float]:
    out = []
    for v in cm:
        v = float(v)
        if not math.isfinite(v) or not MIN_CM <= v <= MAX_CM:
            raise DrawingRefused("MEASURE_OUT_OF_RANGE", f"each measure is {MIN_CM} to {MAX_CM} cm")
        out.append(round(v, 2))
    if len(out) != 4:
        raise DrawingRefused("FOUR_MEASURES", "sepal length, sepal width, petal length, petal width")
    return out


def check_answer(answer):
    if answer is None or answer in SPECIES or answer == "silent":
        return answer
    raise DrawingRefused("ANSWER_UNKNOWN", "an answer is setosa, versicolor, virginica or silent")


def real_items(ranks, rows):
    if len(ranks) > MAX_FLOWERS:
        raise DrawingRefused("TOO_MANY_FLOWERS", f"a sheet holds {MAX_FLOWERS} flowers at most")
    items = []
    for r in ranks:
        cm, action = rows[check_rank(r, rows)]
        sp = SPECIES[action - 1]
        items.append({"cm": cm, "state": sp, "lines": [(f"Iris {sp}", "name"), (f"Fisher no. {r}", "answer"),
                                                       (fmt_cm(cm), "measures")]})
    return items


def created_item(cm, answer, subtitle=None):
    cm = check_cm(cm)
    answer = check_answer(answer)
    if answer is None:
        lines, state = [("A created iris", "name"), ("drawn as a sketch, no answer given", "answer")], "ink"
    elif answer == "silent":
        lines, state = [("A created iris", "name"), ("answer given by hand: silent", "answer")], "silent"
    else:
        lines, state = [("A created iris", "name"), (f"answer given by hand: Iris {answer}", "answer")], answer
    if subtitle:
        lines.insert(1, (subtitle, "measures"))
    return {"cm": cm, "state": state, "lines": lines + [(fmt_cm(cm), "measures")]}


def draw(args) -> tuple[str, str]:
    """The SVG text and its default file name, from parsed arguments."""
    rows = fisher_rows()
    if args.way == "real":
        items = real_items(args.ranks, rows)
        title = "Fisher's iris" if len(items) == 1 else "Fisher's irises"
        name = "iris-real-" + "-".join(str(r) for r in args.ranks) + ".svg"
        return plate(items, title=title, subtitle="drawn to scale from four measures"), name
    if args.way == "created":
        if args.sepal_of is not None or args.petal_of is not None:
            if args.measures or args.sepal_of is None or args.petal_of is None:
                raise DrawingRefused("ONE_WAY_IN", "give four measures, or both --sepal-of and --petal-of")
            s, p = check_rank(args.sepal_of, rows), check_rank(args.petal_of, rows)
            cm, sub = rows[s][0][:2] + rows[p][0][2:], f"sepal of no. {s}, petal of no. {p}"
            name = f"iris-created-sepal-{s}-petal-{p}.svg"
        else:
            if len(args.measures) != 4:
                raise DrawingRefused("FOUR_MEASURES", "sepal length, sepal width, petal length, petal width")
            cm, sub = args.measures, None
            name = "iris-created-" + "-".join(n(v) for v in check_cm(cm)) + ".svg"
        item = created_item(cm, args.answer, sub)
        return plate([item], title="A created iris", subtitle="drawn to scale from four measures"), name
    raise DrawingRefused("WAY_UNKNOWN", "a way in is real or created")


def write_new(path: Path, svg: str) -> Path:
    """Write the SVG to a path that does not exist yet; an existing file is never replaced."""
    path = Path(path)
    if path.suffix.lower() != ".svg":
        raise DrawingRefused("NOT_SVG", "the file name ends in .svg")
    try:
        with open(path, "x", encoding="utf-8", newline="\n") as f:
            f.write(svg)
    except FileExistsError:
        raise DrawingRefused("FILE_EXISTS", f"{path.name} already exists: nothing is written") from None
    return path


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="draw_iris.py",
        description="Draw an iris to scale from its four measures, as an SVG file (never over an existing file).",
        epilog="Data: R. A. Fisher (1936), UCI, doi:10.24432/C56C76, CC BY 4.0.")
    sub = p.add_subparsers(dest="way", required=True)
    r = sub.add_parser("real", help="one or more of Fisher's flowers, by rank (0 to 149)")
    r.add_argument("ranks", type=int, nargs="+")
    c = sub.add_parser("created",
                       help="a created flower: four measures in cm, or the sepal of one and petal of another")
    c.add_argument("measures", type=float, nargs="*", help="sepal length, sepal width, petal length, petal width")
    c.add_argument("--sepal-of", type=int)
    c.add_argument("--petal-of", type=int)
    c.add_argument("--answer", help="an answer you give by hand: setosa, versicolor, virginica or silent")
    for s in (r, c):
        s.add_argument("-o", "--out", type=Path, help="the SVG file to write (default: in the current folder)")
    return p


def main(argv=None) -> int:
    args = parser().parse_args(argv)
    try:
        svg, name = draw(args)
        out = write_new(args.out or Path.cwd() / name, svg)
    except (DrawingRefused, iris_data.IrisRefused) as e:
        print(e, file=sys.stderr)
        return 2
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
