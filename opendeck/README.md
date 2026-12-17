# OpenDeck profiles

A copy of the Stream Deck Plus profiles (`sd-A00WA5281KASUM/*.json`) so the setup can be
restored or moved to another machine.

```bash
./dot profiles-export   # live OpenDeck profiles -> this folder, icons redrawn
./dot profiles-install  # this folder -> live OpenDeck (quit OpenDeck first)
python3 scripts/opendeck/icons.py   # just redraw the Switch Profile key icons
```

Export writes each key's image into the profile itself, and keeps the clip plugin's
settings as `oaclip.json`. Install refuses to run while a plugin that a profile uses is
missing, because OpenDeck deletes such keys when it loads the profile.

`icons/` holds the profile-switch key icons (Home, Engineering, OBS, Gaming, FreeCAD,
Squad). `icons.py` embeds them into the Switch Profile keys as data URIs and hides
OpenDeck's text label, since the name is part of the image. To add a profile, add a line to
`ICONS` in `icons.py`.

## OBS profile

`OBS.json` is reached from Default (key 1) and returns there with key 0. It uses the
[OBS Tools](https://github.com/FeloDeck/obs-tools) OpenDeck plugin, which talks to OBS's built-in
websocket and shows live state on the keys:

| Slot | Action |
| --- | --- |
| Key 1 / 2 | Recording / Streaming toggle (shows the running time) |
| Key 3 / 4 | Last scene / Next scene |
| Key 5 / 6 | Mute `Mic/Aux` / `Desktop Audio` |
| Key 7 | Virtual camera |
| Dial 1 | Scene picker (turn to pick, press to switch) |
| Dial 2 / 3 | Volume of `Mic/Aux` / `Desktop Audio` with a level meter, press to mute |
| Dial 4 | Profile switcher: press goes Home, turn for Engineering / Gaming |

Set up once: start OBS, enable Tools -> WebSocket Server Settings, then in OpenDeck open any OBS
key's settings and click "Read port and password from OBS". The audio source names are OBS's
defaults; change them by editing the keys in OpenDeck.

Things that are specific to this machine and would need editing on another one:

- the device folder name (`sd-A00WA5281KASUM`) and the `device` setting in Switch Profile keys,
- the PipeWire sink names in the Output Device keys,
- the programs the Gaming and Engineering keys launch (steam, kicad and so on).

The selected profile is not saved here; it is state, not setup.
