"""Rebuild the report fonts from the desktop app's font packages.

    CI=true pnpm --dir desktop install
    uv run --no-project --with 'fonttools[woff]' python src/reports/fonts/build.py

Each face is a static Latin subset. resvg cannot vary a variable font, and
Fulgur's WOFF2 decoder only reads tables stored without a transform.
"""

import tempfile
from pathlib import Path

from fontTools import merge, subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.woff2 import WOFF2FlavorData
from fontTools.varLib import instancer

HERE = Path(__file__).resolve().parent
PACKAGES = HERE.parents[2] / "desktop/node_modules/@fontsource-variable"
# Package, embedded family, output name, weight drawn, weight declared.
FACES = [
    ("inter", "Token Use Sans", "sans-regular", 460, 400),
    ("inter", "Token Use Sans", "sans-bold", 660, 700),
    ("jetbrains-mono", "Token Use Mono", "mono", 570, 500),
]
CHARACTERS = {
    *range(0x20, 0x180),  # Latin, Latin-1 and Latin Extended-A
    *range(0x20A0, 0x20C1),  # Currency symbols
    *map(ord, "ƒ–—‘’“”•…′↑↓−™"),
}

for package, family, name, weight, declared in FACES:
    with tempfile.TemporaryDirectory() as scratch:
        parts = []
        for script in ("latin", "latin-ext"):
            source = PACKAGES / package / f"files/{package}-{script}-wght-normal.woff2"
            font = instancer.instantiateVariableFont(TTFont(source), {"wght": weight})
            font.flavor = None
            parts.append(f"{scratch}/{script}.ttf")
            font.save(parts[-1])
        font = merge.Merger().merge(parts)
    options = subset.Options()
    options.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl", "tnum"]
    options.hinting = False
    options.notdef_outline = True
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=CHARACTERS)
    subsetter.subset(font)
    bold = declared == 700
    style = "Bold" if bold else "Regular"
    names = {1: family, 2: style, 3: f"{family} {style}", 4: f"{family} {style}"}
    names[6] = f"{family.replace(' ', '')}-{style}"
    for record in list(font["name"].names):
        if value := names.get(record.nameID):
            ids = record.platformID, record.platEncID, record.langID
            font["name"].setName(value, record.nameID, *ids)
    font["OS/2"].usWeightClass = declared
    font["OS/2"].fsSelection = (font["OS/2"].fsSelection & ~0x61) | (0x20 if bold else 0x40)
    font["head"].macStyle = int(bold)
    font["head"].modified = font["head"].created
    font.recalcTimestamp = False
    font.flavor = "woff2"
    font.flavorData = WOFF2FlavorData(transformedTables=())
    font.save(HERE / f"{name}.woff2")
    print(name, len(font.getBestCmap()), (HERE / f"{name}.woff2").stat().st_size)
