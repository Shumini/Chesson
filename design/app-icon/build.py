"""Draw the app icon and write every file the installers and the phone apps need (FR-UI-11).

    python3 build.py    # needs `pnpm install` first, for the Tauri CLI

The icon is a close-up of the Chesson Regular white knight on the brand green. Its shapes come from the piece set's
own drawing, so run this again after a change to the knight. It writes:

- sources/*.svg: one drawing for each shape of icon, below
- apps/desktop/icons/Icon.icon: Apple's layered format, for macOS 26 and later and for iOS
- the other files in apps/desktop/icons: PNG, ICO, ICNS, iOS and Android, made by `tauri icon`
"""

import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ICONS = REPO / "apps/desktop/icons"
KNIGHT = REPO / "apps/ui/static/pieces/chesson-regular/ivory-walnut/white-knight.svg"

CANVAS = 1024
# The knight's scale and position on the canvas. Its neck ends at y = 76.3 in the piece and runs off the bottom edge.
SCALE, CENTRE_X, NECK_Y = 12.6, 47.5, 76.3
# Continues the neck below the piece's joint. Only Android shows it, when a launcher moves the layers.
NECK = "M36.6 75.8L68.6 75.8L66 104L30 104Z"
NECK_SHADE = "M59.3 75L68.9 75L66 104L56.5 104Z"

# Background top and bottom, light side, shaded side, far ear.
DEFAULT = ("#1f9a4c", "#0f6a31", "#f8f3e6", "#d8c8b2", "#c6b4a0")
DARK = ("#123d24", "#0a2113", "#efe8d8", "#bfae96", "#a89880")
# For the tinted and clear looks the system colours the background and reads the layers as greys.
TINTED = (None, None, "#ffffff", "#b8b8b8", "#9a9a9a")

# macOS before 26 shows the picture as it is: Apple's older template is an 824 px square with round corners.
OLD_MAC_SQUARE, CORNER = 824, 0.2237


def knight_paths():
    """The knight's far ear, head, head shade, eye and nostril, from the exported piece."""
    text = KNIGHT.read_text()
    paths = [d for d in re.findall(r'<path style="[^"]*" d="([^"]*)"', text)]
    if len(paths) != 14:
        raise SystemExit(f"{KNIGHT} has {len(paths)} paths, not 14: check which shapes this script picks")
    return paths[1], paths[3], paths[4], paths[12], paths[13]


def place(path, scale=1.0):
    """The path in canvas pixels, scaled about the canvas centre."""
    if set(re.findall(r"[A-Za-z]", path)) - set("MLCZ"):
        raise SystemExit("only absolute M, L, C and Z commands are supported")
    size = SCALE * scale
    x = CANVAS / 2 - CENTRE_X * size
    y = CANVAS / 2 + (CANVAS + 8 - CANVAS / 2) * scale - NECK_Y * size
    numbers = iter(re.findall(r"-?\d*\.?\d+", path))
    out = []
    for command, count in ((c, {"M": 2, "L": 2, "C": 6, "Z": 0}[c]) for c in re.findall(r"[MLCZ]", path)):
        points = [float(next(numbers)) for _ in range(count)]
        moved = [f"{p * size + (y if i % 2 else x):.1f}" for i, p in enumerate(points)]
        out.append(command + " ".join(moved))
    if next(numbers, None) is not None:
        raise SystemExit("the path repeats a command without its letter")
    return "".join(out)


def layers(scale=1.0):
    """Name and path of each layer, from back to front. The eye and nostril are holes."""
    ear, head, shade, eye, nostril = (place(p, scale) for p in knight_paths())
    return [("1-ear", ear, None), ("2-knight", head, eye + nostril), ("3-shade", shade, None)]


def svg_paths(colours, scale=1.0, neck=False):
    light, shade, ear = colours[2:]
    out = ""
    for (name, path, holes), fill in zip(layers(scale), (ear, light, shade)):
        out += f'<path fill="{fill}" fill-rule="evenodd" d="{path}{holes or ""}"/>'
    if neck:
        out += f'<path fill="{light}" d="{place(NECK, scale)}"/><path fill="{shade}" d="{place(NECK_SHADE, scale)}"/>'
    return out


def svg(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{CANVAS}" height="{CANVAS}" viewBox="0 0 {CANVAS} {CANVAS}">{body}</svg>\n'


def background(colours, corner=0.0):
    top, bottom = colours[:2]
    return (
        f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="{top}"/>'
        f'<stop offset="1" stop-color="{bottom}"/></linearGradient>'
        f'<clipPath id="c"><rect width="{CANVAS}" height="{CANVAS}" rx="{CANVAS * corner:.0f}"/></clipPath></defs>',
        f'<rect width="{CANVAS}" height="{CANVAS}" fill="url(#g)"/>',
    )


def write_sources(folder):
    """One SVG for each shape: full square, round corners, old macOS, and Android's three layers."""
    folder.mkdir(exist_ok=True)
    defs, square = background(DEFAULT)
    (folder / "square.svg").write_text(svg(defs + square + svg_paths(DEFAULT)))
    defs, square = background(DEFAULT, CORNER)
    rounded = f'<g clip-path="url(#c)">{square}{svg_paths(DEFAULT)}</g>'
    (folder / "rounded.svg").write_text(svg(defs + rounded))
    margin, scale = (CANVAS - OLD_MAC_SQUARE) / 2, OLD_MAC_SQUARE / CANVAS
    old_mac = f'{defs}<g transform="translate({margin:.0f} {margin:.0f}) scale({scale:.5f})">{rounded}</g>'
    (folder / "old-mac.svg").write_text(svg(old_mac))
    # A launcher shows the middle two thirds of Android's layers.
    defs, square = background(DEFAULT)
    (folder / "android-background.svg").write_text(svg(defs + square))
    (folder / "android-foreground.svg").write_text(svg(svg_paths(DEFAULT, 2 / 3, neck=True)))
    (folder / "android-monochrome.svg").write_text(svg(svg_paths(TINTED, 2 / 3, neck=True)))


def srgb(colour):
    parts = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return "srgb:" + ",".join(f"{p:.5f}" for p in (*parts, 1))


def write_icon_composer(folder):
    """Apple's Icon Composer file. No glass effects: the art direction rules them out, and the approved icon is flat."""
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "Assets").mkdir(parents=True)

    def gradient(colours):
        return {
            "linear-gradient": [srgb(colours[0]), srgb(colours[1])],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}},
        }

    drawn = []
    for (name, path, holes), index in zip(layers(), (4, 2, 3)):
        body = f'<path fill="{DEFAULT[index]}" fill-rule="evenodd" d="{path}{holes or ""}"/>'
        (folder / "Assets" / f"{name}.svg").write_text(svg(body))
        drawn.append(
            {
                "fill-specializations": [
                    {"value": {"solid": srgb(DEFAULT[index])}},
                    {"appearance": "dark", "value": {"solid": srgb(DARK[index])}},
                    {"appearance": "tinted", "value": {"solid": srgb(TINTED[index])}},
                ],
                "glass": False,
                "image-name": f"{name}.svg",
                "name": name,
            }
        )
    icon = {
        "fill-specializations": [
            {"value": gradient(DEFAULT)},
            {"appearance": "dark", "value": gradient(DARK)},
        ],
        "groups": [
            {
                # Icon Composer lists the front layer first.
                "layers": drawn[::-1],
                "shadow": {"kind": "none", "opacity": 0},
                "specular": False,
                "translucency": {"enabled": False, "value": 0},
            }
        ],
        "supported-platforms": {"squares": "shared"},
    }
    (folder / "icon.json").write_text(json.dumps(icon, indent="\t") + "\n")


def tauri_icon(source, out):
    """Run `tauri icon` into its own folder, so that each kind of file can come from its own drawing."""
    out.mkdir()
    subprocess.run(["pnpm", "tauri", "icon", str(source), "--output", str(out)], cwd=REPO, check=True)


def write_icons():
    sources = HERE / "sources"
    with tempfile.TemporaryDirectory() as folder:
        made = Path(folder)
        tauri_icon(sources / "rounded.svg", made / "rounded")
        tauri_icon(sources / "old-mac.svg", made / "old-mac")
        tauri_icon(sources / "square.svg", made / "square")
        manifest = {
            "default": "square.svg",
            "android_bg": "android-background.svg",
            "android_fg": "android-foreground.svg",
            "android_monochrome": "android-monochrome.svg",
        }
        (sources / "android.json").write_text(json.dumps(manifest, indent="\t") + "\n")
        tauri_icon(sources / "android.json", made / "android")

        for old in ICONS.iterdir():
            shutil.rmtree(old) if old.is_dir() else old.unlink()
        for file in (made / "rounded").iterdir():
            if file.is_file() and file.suffix != ".icns":
                shutil.copyfile(file, ICONS / file.name)
        shutil.copyfile(made / "old-mac" / "icon.icns", ICONS / "icon.icns")
        shutil.copytree(made / "square" / "ios", ICONS / "ios")
        shutil.copytree(made / "android" / "android", ICONS / "android")
        # Launchers before Android 8 show one flat picture, which `tauri icon` would crop too closely from the layers.
        for folder in ICONS.glob("android/mipmap-*dpi"):
            for file in ("ic_launcher.png", "ic_launcher_round.png"):
                shutil.copyfile(made / "square" / "android" / folder.name / file, folder / file)
    write_icon_composer(ICONS / "Icon.icon")


if __name__ == "__main__":
    write_sources(HERE / "sources")
    write_icons()
    print("wrote", ICONS.relative_to(REPO))
