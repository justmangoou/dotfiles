#!/usr/bin/env python3
"""Draw the profile-switch key icons and put them on the Switch Profile keys.

    python3 scripts/opendeck/icons.py            # rewrite opendeck/icons/*.svg and patch the profile JSON

Each Switch Profile key gets a flat tile: the destination's icon top-left and
its name bottom-left. The SVG is embedded in the profile file as a data URI so
the profiles stay portable. Re-run any time; it only touches Switch Profile keys.
"""

import base64
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parents[2] / "opendeck"
DEVICE_DIR = HERE / "sd-A00WA5281KASUM"
SWITCH = "com.amansprojects.starterpack.switchprofile"

# destination profile -> (label, accent colour, 24x24 stroke path)
ICONS = {
    "Default": ("Home", "#e6e8eb", "M3 11.5 12 4l9 7.5M5.5 10v10h5v-6h3v6h5V10"),
    "Engineering": (
        "Engineering",
        "#f5a524",
        "M8 8h8v8H8zM10 3.5v2.5M14 3.5v2.5M10 18v2.5M14 18v2.5M3.5 10h2.5M3.5 14h2.5M18 10h2.5M18 14h2.5",
    ),
    "Gaming": (
        "Gaming",
        "#a371f7",
        "M6.5 8h11a4.5 4.5 0 0 1 4.4 5.4l-.7 3.2a2.3 2.3 0 0 1-3.9 1.1L15.5 15h-7l-1.8 2.7a2.3 2.3 0 0 1-3.9-1.1l-.7-3.2A4.5 4.5 0 0 1 6.5 8zM7.5 10.5v3M6 12h3M16 11.2h.01M18 12.8h.01",
    ),
    "FreeCAD": (
        "FreeCAD",
        "#2dd4bf",
        "M12 3 20 7.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
    ),
    "OBS": (
        "OBS",
        "#ff7a59",
        "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
    ),
    "Squad": (
        "Squad",
        "#3ecf8e",
        "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 20v-1a5 5 0 0 1 10 0v1M16 11a2.5 2.5 0 1 0 0-5M17.5 14.3a4.5 4.5 0 0 1 3.5 4.7v1",
    ),
}

FONT = "Liberation Sans, DejaVu Sans, Helvetica, Arial, sans-serif"


def tile(label: str, colour: str, path: str) -> str:
    size = min(26, int(116 / (len(label) * 0.55)))
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">'
        '<rect width="144" height="144" rx="14" fill="#26282d"/>'
        f'<g transform="translate(14,14) scale(2.5)" fill="none" stroke="{colour}" stroke-width="1.7" '
        f'stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></g>'
        f'<text x="14" y="128" fill="#ffffff" font-size="{size}" font-weight="bold" '
        f'font-family="{FONT}" letter-spacing="-0.5">{label}</text></svg>\n'
    )


def main() -> None:
    svgs = {name: tile(*spec) for name, spec in ICONS.items()}
    (HERE / "icons").mkdir(exist_ok=True)
    for name, svg in svgs.items():
        (HERE / "icons" / f"{name}.svg").write_text(svg)

    patched = 0
    for file in sorted(DEVICE_DIR.glob("*.json")):
        profile = json.loads(file.read_text())
        changed = False
        for key in profile.get("keys", []) + profile.get("sliders", []):
            if not key or key["action"]["uuid"] != SWITCH:
                continue
            target = key["settings"].get("profile")
            if target not in svgs:
                continue
            uri = "data:image/svg+xml;base64," + base64.b64encode(svgs[target].encode()).decode()
            for state in key["states"]:
                # The image carries the name; stop OpenDeck drawing the old text over it.
                state.update(image=uri, text="", show=False)
            changed = True
            patched += 1
        if changed:
            file.write_text(json.dumps(profile, indent=2, ensure_ascii=False) + "\n")
    print(f"{len(svgs)} icons, {patched} keys patched")


if __name__ == "__main__":
    main()
