#!/usr/bin/env python3
"""Copy OpenDeck profiles between this folder and the live OpenDeck config.

    python3 scripts/opendeck/sync.py export      # live -> repo
    python3 scripts/opendeck/sync.py install    # repo -> live (OpenDeck must be closed)

OpenDeck's own settings travel as settings.json, and the clip plugin's (buffer length,
quality, codec) as oaclip.json. Plugin logins are never copied.
"""

import base64
import json
import pathlib
import shutil
import subprocess
import sys
import time

import icons  # same folder as this script

REPO = icons.DEVICE_DIR
OPENDECK = pathlib.Path.home() / ".config/opendeck"
LIVE = OPENDECK / "profiles" / REPO.name
SETTINGS_REPO = icons.HERE / "settings.json"
SETTINGS_LIVE = OPENDECK / "settings.json"
CLIP_REPO = icons.HERE / "oaclip.json"
CLIP_LIVE = pathlib.Path.home() / ".config/oaclip/config.json"
# Ships with OpenDeck.
BUNDLED = {"opendeck", "com.amansprojects.starterpack.sdPlugin"}
MIME = {".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg"}


def instances(profile: dict):
    """Every action instance, including those inside multi-actions."""
    todo = [k for section in ("keys", "sliders", "infobars") for k in profile.get(section, []) if k]
    while todo:
        item = todo.pop()
        todo.extend(item.get("children") or [])
        yield item


def embed_images(profile: dict, name: str) -> None:
    """OpenDeck keeps key images as files beside the profile, under names like `0.svg`.
    Put their contents into the profile, so it works on a machine without those files."""
    for item in instances(profile):
        folder = OPENDECK / "images" / REPO.name / name / item["context"]
        for index, state in enumerate(item["states"]):
            for field in ("image", "image_override"):
                value = state.get(field)
                if not value or not value[0].isdigit():
                    continue
                file = folder / value
                if file.is_file() and file.suffix in MIME:
                    data = base64.b64encode(file.read_bytes()).decode()
                    state[field] = f"data:{MIME[file.suffix]};base64,{data}"
                else:
                    defaults = item["action"]["states"]
                    state[field] = defaults[min(index, len(defaults) - 1)]["image"]


def export() -> None:
    REPO.mkdir(exist_ok=True)
    live = sorted(LIVE.glob("*.json"))
    if not live:
        sys.exit(f"no profiles in {LIVE}")
    for file in live:
        profile = json.loads(file.read_text())
        embed_images(profile, file.stem)
        (REPO / file.name).write_text(json.dumps(profile, indent=2, ensure_ascii=False) + "\n")
    # A profile deleted in OpenDeck goes from here too.
    for file in REPO.glob("*.json"):
        if not (LIVE / file.name).exists():
            file.unlink()
    if SETTINGS_LIVE.is_file():
        shutil.copy(SETTINGS_LIVE, SETTINGS_REPO)
    if CLIP_LIVE.is_file():
        shutil.copy(CLIP_LIVE, CLIP_REPO)
    icons.main()


def install() -> None:
    if subprocess.run(["pgrep", "-x", "opendeck"], capture_output=True).returncode == 0:
        sys.exit("quit OpenDeck first, or it overwrites the profiles when it exits")

    # OpenDeck deletes every key whose plugin is missing, so refuse rather than lose them.
    needed = {
        item["action"]["plugin"]
        for file in REPO.glob("*.json")
        for item in instances(json.loads(file.read_text()))
    }
    missing = sorted(p for p in needed - BUNDLED if not (OPENDECK / "plugins" / p).is_dir())
    if missing:
        sys.exit(
            "Profiles NOT installed. These plugins are missing:\n  "
            + "\n  ".join(missing)
            + "\nOpen OpenDeck, add them under Plugins, quit it, then run this again."
        )

    if any(LIVE.glob("*.json")):
        backup = OPENDECK / "profile-backups" / time.strftime("%Y%m%d-%H%M%S")
        shutil.copytree(LIVE, backup)
        print(f"old profiles saved to {backup}")
    LIVE.mkdir(parents=True, exist_ok=True)
    for file in REPO.glob("*.json"):
        shutil.copy(file, LIVE / file.name)
    if SETTINGS_REPO.is_file() and not SETTINGS_LIVE.exists():
        shutil.copy(SETTINGS_REPO, SETTINGS_LIVE)
    if CLIP_REPO.is_file() and not CLIP_LIVE.exists():
        CLIP_LIVE.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(CLIP_REPO, CLIP_LIVE)
    print("profiles installed")


if __name__ == "__main__":
    command = sys.argv[1:]
    if command == ["export"]:
        export()
    elif command == ["install"]:
        install()
    else:
        sys.exit(__doc__)
