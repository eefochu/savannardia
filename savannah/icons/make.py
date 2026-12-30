#!/usr/bin/env python3
"""Draws every icon of ours, and savannah.icon, the Icon Composer document beside this file.

  python3 savannah/icons/make.py          needs Xcode 27 (ictool, iconutil) and Pillow with numpy
  python3 savannah/icons/make.py --sheet  also build/icons-sheet.png, to look at

What it makes is committed, so building the app needs none of this. A colour is in LOOKS, a shape in scene().
"""
import io, json, pathlib, shutil, subprocess, sys, tempfile

import numpy as np
from PIL import Image, ImageChops, ImageCms, ImageDraw, ImageFilter

here = pathlib.Path(__file__).resolve().parent
root = here.parents[1]
source = here / "savannah.icon"
ICTOOL = "Applications/Icon Composer.app/Contents/Executables/ictool"

# Ardia's id: our name, then the plate, the dune behind, the dune in front and the sun, each from top to bottom.
# The first two are the document itself, in its light and its dark look.
LOOKS = {
    "default": ("Default", ("#ffeb94", "#ffb340"), ("#e8923a", "#c4642a"), ("#a04a1e", "#6a2a10"), ("#ff9a3c", "#f0502c")),
    "midnight": ("Night", ("#2a1c10", "#130c07"), ("#dc9550", "#a8622e"), ("#8a2c04", "#4a1402"), ("#ffe27a", "#ff9838")),
    "daylight": ("Noon", ("#fffaf0", "#fbe2ae"), ("#f3c98c", "#dfa565"), ("#c98a45", "#96592a"), ("#f7cf55", "#f0903c")),
    "plum": ("Dusk", ("#6f2a4c", "#ee8747"), ("#c2503f", "#8a2f38"), ("#7a2c4a", "#4c1a34"), ("#ffd884", "#ff6a42")),
    "ocean": ("Dawn", ("#ffdccb", "#f6a184"), ("#e88962", "#c8654f"), ("#8a4440", "#5c2a2e"), ("#fff3c0", "#ffc061")),
    "mono": ("Mono", ("#f5f2ed", "#cfcac2"), ("#b5b0a8", "#98938b"), ("#6c6862", "#4a4743"), ("#b0aba3", "#6c6862")),
    "noir": ("Ember", ("#30130c", "#120605"), ("#b8401f", "#7a2412"), ("#64200f", "#34100a"), ("#ffb84a", "#e2331f")),
}
# What a tinted or clear Mac icon gets instead: how light each part is, and how much shows through it.
PARTS = {"front": ("#6a6a6a", 0.2), "back": ("#a8a8a8", 0.3), "sun": ("#ffffff", 0.15)}
GRID = 24
SIDE = 1024


def rgb(colour):
    return tuple(int(colour[at : at + 2], 16) for at in (1, 3, 5))


def between(top, bottom, at):
    return tuple(round(a + (b - a) * at) for a, b in zip(rgb(top), rgb(bottom)))


# ---- the shapes, as the document places them


def scene():
    """The cells of each part on a grid of GRID to the plate. The dunes go on past its edge, for the mark, which has none."""
    front = dict(enumerate([19, 18, 17, 17, 17, 17, 17, 17, 18, 18, 18, 19, 19, 20, 20, 20, 21, 21, 21, 21, 21, 21, 21, 20, 20, 20, 19, 19, 20, 21, 22], -3))
    foot = {-3: 21, -2: 23, -1: 24, 0: 25, 1: 25, 22: 25, 23: 25, 24: 24, 25: 23, 26: 22, 27: 22}
    back = dict(enumerate([18, 18, 18, 17, 17, 17, 16, 16, 15, 14, 14, 13, 13, 12, 12, 12, 12, 13, 13, 13, 14, 15, 17], 4))
    ground = {(c, r) for c, top in front.items() for r in range(top, foot.get(c, 26))}
    return {
        "sun": {(c, r) for c in range(GRID) for r in range(GRID) if (c - 8.5) ** 2 + (r - 9.5) ** 2 <= 27},
        "back": {(c, r) for c, top in back.items() for r in range(top, front[c])},
        "front": ground,
    }


def outline(piece):
    """The corners round a part, going from edge to edge of its cells."""
    padded = np.pad(piece, 1)
    steps = {}
    for y, x in np.argwhere(padded):
        for (dy, dx), a, b in (((-1, 0), (x, y), (x + 1, y)), ((0, 1), (x + 1, y), (x + 1, y + 1)),
                               ((1, 0), (x + 1, y + 1), (x, y + 1)), ((0, -1), (x, y + 1), (x, y))):
            if not padded[y + dy, x + dx]:
                steps.setdefault((int(a[0]), int(a[1])), []).append((int(b[0]), int(b[1])))
    loops = []
    while steps:
        start = at = next(iter(steps))
        loop, came = [], None
        while True:
            options = steps[at]
            # Where two corners touch, keep to this piece's own side.
            to = options[0] if len(options) == 1 else max(options, key=lambda o: came[0] * (o[1] - at[1]) - came[1] * (o[0] - at[0]))
            options.remove(to)
            if not options:
                del steps[at]
            going = (to[0] - at[0], to[1] - at[1])
            if going != came:
                loop.append(at)
            came, at = going, to
            if at == start:
                break
        loops.append([(x - 1, y - 1) for x, y in loop])
    return loops


def path(loops):
    said = []
    for loop in loops:
        said.append(f"M{round(loop[0][0])} {round(loop[0][1])}")
        for a, b in zip(loop, loop[1:]):
            said.append(f"H{round(b[0])}" if a[1] == b[1] else f"V{round(b[1])}")
        said.append("Z")
    return "".join(said)


def shapes():
    """Each part as closed loops on the icon's square."""
    found = {}
    for part, cells in scene().items():
        grid = np.zeros((GRID + 8, GRID + 8), bool)
        for c, r in cells:
            grid[r + 4, c + 4] = True
        found[part] = [[((x - 4) * SIDE / GRID, (y - 4) * SIDE / GRID) for x, y in loop] for loop in outline(grid)]
    return found


def softened(loops, by=5):
    """The same loops with their corners a little round, which the glass's edge light likes."""
    said = []
    for loop in loops:
        corners = loop[:-1] if loop[0] == loop[-1] else loop
        for at, (x, y) in enumerate(corners):
            ends = []
            for nx, ny in (corners[at - 1], corners[(at + 1) % len(corners)]):
                far = abs(nx - x) + abs(ny - y)
                ends.append(f"{x + (nx - x) * by / far:.1f} {y + (ny - y) * by / far:.1f}")
            said.append(f"{'L' if at else 'M'}{ends[0]}Q{x:.1f} {y:.1f} {ends[1]}")
        said.append("Z")
    return "".join(said)


def ramp(colours):
    said = [",".join(f"{c / 255:.5f}" for c in rgb(colour)) for colour in colours]
    return {"linear-gradient": [f"srgb:{text},1.00000" for text in said],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}}}


def solid(grey):
    return {"solid": ramp((grey, grey))["linear-gradient"][0]}


def document(light, dark):
    """The Icon Composer document, in one look by day and another by night."""
    def fills(at, grey):
        return [{"value": ramp(LOOKS[light][at])}, {"appearance": "dark", "value": ramp(LOOKS[dark][at])},
                {"appearance": "tinted", "value": solid(grey)}]

    where = {"back": 2, "front": 3, "sun": 4}
    groups = [{"layers": [{"fill-specializations": fills(where[part], grey), "glass": True, "image-name": f"{part}.svg", "name": part}],
               "shadow": {"kind": "layer-color", "opacity": 0.5}, "specular": True,
               "translucency": {"enabled": True, "value": clear}} for part, (grey, clear) in PARTS.items()]
    return {"fill-specializations": fills(1, "#1c1c1c"), "groups": groups,
            "supported-platforms": {"circles": ["watchOS"], "squares": "shared"}}


def write_document(shape):
    shutil.rmtree(source, ignore_errors=True)
    (source / "Assets").mkdir(parents=True)
    for part, loops in shape.items():
        (source / "Assets" / f"{part}.svg").write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIDE} {SIDE}" width="{SIDE}" height="{SIDE}"><path d="{softened(loops)}"/></svg>\n')
    (source / "icon.json").write_text(json.dumps(document("default", "midnight"), indent=2) + "\n")


def drawn(loops, side, box=(0, 0, SIDE)):
    """Loops as a mask, `box` being the corner and side of what is seen."""
    scale = 4 * side / box[2]
    mask = Image.new("L", (side * 4, side * 4))
    for loop in loops:
        ImageDraw.Draw(mask).polygon([((x - box[0]) * scale, (y - box[1]) * scale) for x, y in loop], fill=255)
    return mask.resize((side, side), Image.BOX)


# ---- the two styles


def ictool(document, rendition, side):
    developer = subprocess.run(["xcode-select", "-p"], capture_output=True, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        shutil.copytree(source, folder / "a.icon")
        (folder / "a.icon/icon.json").write_text(json.dumps(document))
        subprocess.run([pathlib.Path(developer).parent / ICTOOL, folder / "a.icon", "--export-image", "--output-file", folder / "a.png",
                        "--platform", "macOS", "--rendition", rendition, "--width", str(side), "--height", str(side), "--scale", "1"],
                       check=True, stdout=subprocess.DEVNULL)
        image = Image.open(folder / "a.png")
        image.load()
    # The app reads the numbers as sRGB, whatever the file says they are.
    profile = image.info.get("icc_profile")
    if profile:
        alpha = image.getchannel("A")
        flat = ImageCms.profileToProfile(image.convert("RGB"), ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile("sRGB"))
        flat.putalpha(alpha)
        image = flat
    clean = Image.new("RGBA", image.size)
    clean.paste(image)
    return clean


def glass(look, side):
    """Icon Composer's own drawing, in this look's colours."""
    if look == "midnight":
        return ictool(document("default", "midnight"), "Dark", side)
    return ictool(document(look, look), "Default", side)


def painted(look, shape, tile, side):
    """Flat colour in bands, as a small picture of whole pixels would have it."""
    _, plate, back, front, sun = LOOKS[look]
    image = Image.new("RGBA", (side, side))
    draw = ImageDraw.Draw(image)
    for band in range(6):
        draw.rectangle((0, side * band // 6, side, side * (band + 1) // 6), fill=between(*plate, band / 5))

    def lay(loops, colours, bands):
        ys = [y for loop in loops for _, y in loop]
        top, bottom = min(ys) * side / SIDE, min(max(ys), SIDE) * side / SIDE
        colour = Image.new("RGB", (side, side), between(*colours, 1))
        for band in range(bands):
            ImageDraw.Draw(colour).rectangle((0, top + (bottom - top) * band / bands, side, bottom), fill=between(*colours, band / max(1, bands - 1)))
        image.paste(colour, (0, 0), drawn(loops, side))

    lay(shape["sun"], sun, 5)
    lay(shape["back"], back, 4)
    lay(shape["front"], front, 3)
    image.putalpha(tile)
    return image


# ---- where they stand


def on_mac(face, side):
    """In the Mac's grid: 824 of 1024 points across, over a soft shadow."""
    small = face.resize((round(side * 412 / 512),) * 2, Image.LANCZOS)
    at = (side - small.width) // 2
    shade = Image.new("L", (side, side))
    shade.paste(small.getchannel("A"), (at, at + round(side * 3 / 512)))
    shade = shade.filter(ImageFilter.GaussianBlur(7 * side / 512)).point(lambda a: round(a * 0.3))
    out = Image.new("RGBA", (side, side))
    out.putalpha(shade)
    out.alpha_composite(small, (at, at))
    return out


def save(image, to):
    to = here / to
    to.parent.mkdir(parents=True, exist_ok=True)
    image.save(to, optimize=True)


def small(face, side):
    """Under 48 pixels the glass's hairlines are noise, so those come from further down in one step."""
    return face.resize((side, side), Image.LANCZOS if side >= 48 else Image.BOX)


def icns(face, to):
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder) / "a.iconset"
        folder.mkdir()
        for points, scale in ((16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2)):
            on_mac(face, points * scale).save(folder / f"icon_{points}x{points}{'@2x' if scale == 2 else ''}.png")
        subprocess.run(["iconutil", "-c", "icns", folder, "-o", here / to], check=True)


def reach(loops):
    ys = [round(y) for loop in loops for _, y in loop]
    return min(ys), max(ys)


def sun_mask(shape):
    """The visible sun in the 512-pixel app icon, with the nearer dunes cut out."""
    sun = drawn(shape["sun"], SIDE)
    dunes = drawn(shape["back"] + shape["front"], SIDE)
    visible = ImageChops.subtract(sun, dunes).resize((412, 412), Image.LANCZOS)
    mask = Image.new("L", (512, 512))
    mask.paste(visible, (50, 50))
    return mask


def main():
    shape = shapes()
    write_document(shape)
    save(sun_mask(shape), "sun-mask.png")
    faces = {look: glass(look, SIDE) for look in LOOKS}
    tile = faces["default"].getchannel("A")
    face = faces["default"]

    for look in LOOKS:
        if look != "default":
            save(on_mac(faces[look], 512), f"choices/{look}.png")
        save(on_mac(painted(look, shape, tile, SIDE), 512), f"choices/{look}-flat.png")
    save(on_mac(face, 512), "default.png")
    save(face.resize((512, 512), Image.LANCZOS), "tile.png")
    for side in (16, 24, 32, 48, 64, 128, 256, 512):
        save(small(face, side), f"hicolor/{side}x{side}/apps/savannardia.png")
    sides = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
    frames = [small(face, side) for side in sides]
    frames[-1].save(here / "savannah.ico", sizes=[(s, s) for s in sides], append_images=frames[:-1])
    icns(face, "AppIcon.icns")

    # The mark, without a plate: the dunes whole, as far as they reach.
    loops = [loop for part in shape.values() for loop in part]
    xs, ys = [x for loop in loops for x, _ in loop], [y for loop in loops for _, y in loop]
    across = max(xs) - min(xs)
    box = (min(xs), (min(ys) + max(ys) - across) / 2, across)
    said = "".join(f'pub const {key.upper()}: &str = "{path(shape[key])}";\n' for key in ("sun", "back", "front"))
    (root / "savannah/src/icon/shape.rs").write_text(
        "// Written by savannah/icons/make.py.\n\n" + said
        + f'/// The corner and the side of the square the whole mark stands in.\npub const MARK: [i32; 3] = [{round(box[0])}, {round(box[1])}, {round(box[2])}];\n'
        + "/// Where each part starts and ends, from the top.\n"
        + "".join(f"pub const {key.upper()}_REACH: [i32; 2] = [{reach(shape[key])[0]}, {reach(shape[key])[1]}];\n" for key in ("sun", "back", "front"))
        + "/// The plate, the dune behind, the dune in front and the sun, from top to bottom, by day and by night.\n"
        + "".join(f"pub const {name}: [[u32; 2]; 4] = [{', '.join('[' + ', '.join('0x' + c[1:] for c in pair) + ']' for pair in LOOKS[look][1:])}];\n"
                  for name, look in (("DAY", "default"), ("NIGHT", "midnight"))))
    # In one colour the dunes would run together, so there is a gap between them.
    gap = drawn([[(x, y - 1.4 * SIDE / GRID) for x, y in loop] for loop in shape["front"]], 64, box)
    mask = ImageChops.lighter(drawn(shape["sun"] + shape["front"], 64, box), ImageChops.subtract(drawn(shape["back"], 64, box), gap))
    mark = Image.new("RGBA", (64, 64))
    mark.putalpha(mask)
    save(mark, "new-tab.png")
    _, _, back, front, sun = LOOKS["default"]
    ramps = "".join(
        f'<linearGradient id="{key}" x1="0" y1="{top}" x2="0" y2="{foot}" gradientUnits="userSpaceOnUse">'
        f'<stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
        for key, (a, b), part in (("s", sun, "sun"), ("b", back, "back"), ("f", front, "front"))
        for top, foot in [reach(shape[part])])
    (here / "mark.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{round(box[0])} {round(box[1])} {round(across)} {round(across)}" width="1024" height="1024">'
        f'<defs>{ramps}</defs><path d="{path(shape["sun"])}" fill="url(#s)"/><path d="{path(shape["back"])}" fill="url(#b)"/><path d="{path(shape["front"])}" fill="url(#f)"/></svg>\n')

    if "--sheet" in sys.argv:
        sheet()


def sheet():
    sizes, looks = (512, 128, 32, 16), [l + f for f in ("", "-flat") for l in LOOKS]
    page = Image.new("RGBA", (len(LOOKS) * 330 + 20, 2 * 520 + 700), "#8a8a8a")
    draw = ImageDraw.Draw(page)
    for at, look in enumerate(looks):
        image = Image.open(here / (f"choices/{look}.png" if look != "default" else "default.png")).convert("RGBA")
        x, y = 10 + at % 7 * 330, at // 7 * 520
        draw.text((x + 6, y + 4), LOOKS[look.removesuffix("-flat")][0] + (" painted" if "flat" in look else ""), fill="white", font_size=22)
        page.alpha_composite(image.resize((320, 320), Image.LANCZOS), (x, y + 24))
        for side, dx in ((128, 0), (32, 150), (16, 200)):
            page.alpha_composite(image.resize((side, side), Image.LANCZOS), (x + dx, y + 360))
    y, x = 1050, 10
    page.alpha_composite(Image.open(here / "tile.png"), (x, y))
    x += 530
    for side in (256, 128, 64, 48, 32, 24, 16):
        page.alpha_composite(Image.open(here / f"hicolor/{side}x{side}/apps/savannardia.png"), (x, y))
        x += side + 16
    x = 560
    for side in (32, 24, 16):
        image = Image.open(here / f"hicolor/{side}x{side}/apps/savannardia.png").resize((side * 6, side * 6), Image.NEAREST)
        page.alpha_composite(image, (x, y + 280))
        x += side * 6 + 16
    mark = Image.open(here / "new-tab.png")
    page.alpha_composite(mark.resize((256, 256)), (x + 20, y + 280))
    page.alpha_composite(mark.resize((16, 16), Image.LANCZOS), (x + 300, y + 280))
    to = root / "build/icons-sheet.png"
    to.parent.mkdir(exist_ok=True)
    page.save(to)
    print(to)


main()
