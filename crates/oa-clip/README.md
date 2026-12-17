# OpenAction Clip

Replay buffer, instant clips and recording for
[GPU Screen Recorder](https://git.dec05eba.com/gpu-screen-recorder/about/) on
OpenDeck. The plugin starts and owns the recorder itself and talks to it over
its `-ipc` socket, so a clip can be any number of seconds and the key knows the
file it wrote. No `gsr-ui` overlay is needed.

### Actions

| Action | Key | Dial |
| :----- | :-- | :--- |
| Replay | Start / stop the buffer; shows its length, monitor, fps and memory | Turn: browse recent saves. Tap strip: open one |
| Save Replay | Save the last N seconds (or the whole buffer) | Turn: choose N. Press: save |
| Save Section | Press to mark, press again to save from the mark to now | Turn: move the mark 3 s per click (left = earlier). Tap strip: cancel it |
| Record | Start / stop a recording inside the replay | Press: start / stop |

A key's background colour is its state: grey off, blue ready, green on, red
recording, amber working. The big number is the one thing to read (the buffer
length, the save length, the time recorded).

Pausing a recording is not offered: gpu-screen-recorder 6.2.2 refuses
`toggle-pause` while recording inside a replay.

### Configuration

Optional, `~/.config/oaclip/config.json`:

```json
{
  "monitor": "DP-3",
  "fps": 60,
  "buffer_secs": 60,
  "audio": ["default_output|default_input"],
  "container": "mp4",
  "codec": "",
  "quality": "high",
  "bitrate_kbps": 0,
  "storage": "",
  "dir": "",
  "record_dir": "",
  "autostart": false
}
```

`audio` takes one entry per track; `a|b` mixes sources into one track. The default mixes desktop
audio and the default microphone. Use `gpu-screen-recorder --list-audio-devices` for names.

`quality` holds the picture steady, so the buffer's size follows what is on screen: at 1440p 60
fps a busy 10 minutes can be 2 GB. Set `bitrate_kbps` (for example `15000`) to cap it instead:
10 minutes at 15000 is about 1.1 GB, with a softer picture in fast scenes.

`storage` is where the replay buffer lives: empty or `ram` keeps it in memory (a 10 minute
buffer can take a few GB), `disk` keeps it in a `gsr-replay-*.gsr` folder beside your clips and
writes to the drive all the time.

Everything is optional. With no file the largest monitor is captured at 60 fps
into a 60 second buffer, and the buffer stays off until the Replay key is
pressed (`"autostart": true` starts it with the plugin). Directories are
absolute paths; `~` is not expanded.

### Checking it

```bash
oaclip --selftest                          # drives the real recorder against your config
cargo run -p oaclip -- --dump-render DIR   # debug build: every key / strip state as SVG
```

Use `OACLIP_CONFIG=/path/to/config.json` and `OACLIP_SOCKET=/path/to.sock` to
run the self-test against scratch folders.

### Credits

- Glyph paths, wording and the dial / tap behaviour are ported from
  [gpu-screen-recorder-opendeck](https://github.com/NyleGarcia/gpu-screen-recorder-opendeck)
  by NyleGarcia, MIT licensed. Copyright (c) 2026 Zedwil. The licence text is in
  [`assets/LICENSE-gpu-screen-recorder-opendeck`](assets/LICENSE-gpu-screen-recorder-opendeck)
  and ships with the plugin. The action icons in `assets/icons` are theirs.
- The renderer began as a Rust port of their `render.py` (layouts, glyph paths
  and wording). The visual style (flat state-coloured tiles) is this plugin's own.
- [GPU Screen Recorder](https://git.dec05eba.com/gpu-screen-recorder/about/)
