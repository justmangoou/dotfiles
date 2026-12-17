# dotfiles

## Layout

| Path | What it holds |
| :--- | :--- |
| `home/` | Files linked into `$HOME`, at the same relative paths |
| `crates/` | Stream Deck plugins (Rust, with Svelte settings pages) |
| `opendeck/` | OpenDeck profiles, settings and key icons |
| `scripts/` | The functions `dot` loads, and Python helpers for OpenDeck |
| `games/` | Game configs, copied by hand |
| `dot` | The one command: configs, agent skills and plugins |

## Setup

```bash
curl -fsSL https://raw.githubusercontent.com/justmangoou/dotfiles/main/dot | bash -s -- install --backup
```

This clones into `~/.dotfiles`, links `home/` into `$HOME` and installs the agent
skills (`--skip-skills` skips those). `--backup` renames existing configs to `*.bak`;
without it, nothing is linked if a file is in the way.

## Working with configs

Run `./dot help` for every command. The Fish function `dotfiles` runs `dot` from anywhere.

```fish
dotfiles add ~/.config/niri       # start tracking a file or folder
dotfiles status                   # unlinked, differing and new files, then git status
dotfiles link                     # after a pull that brought new files
dotfiles diff                     # any other command is git
```

- **Editing a tracked config:** edit it where it is. It is a link, so the change is
  already in the repository; commit it.
- **An app replaced the link with a real file** (`status` says `differs`):
  `dotfiles add <path>` takes the live copy, then review it with `dotfiles diff`.
- **Keeping the repo copy instead:** move the live file away and run `dotfiles link`.
- `add` refuses files that look like they hold a secret. That check is a safety net,
  not a guarantee, and this repository is public.

## Theme

Noctalia colors every app from one palette,
`home/.config/noctalia/palettes/Catppuccin-Teal.json` (Catppuccin, teal accent).
`cfg/theme.toml` picks the palette and lists the apps. After editing either:

```bash
noctalia msg templates-apply
```

## Stream Deck (OpenDeck)

CachyOS / Arch. From the clone:

```bash
cd ~/.dotfiles && ./dot setup
```

`./dot setup` installs the programs, builds the plugins and puts the profiles back.
The first time it stops before the profiles and lists the other OpenDeck plugins they
use: open OpenDeck, add those under Plugins, quit it and run `./dot setup` again. Replug
the Stream Deck if OpenDeck does not see it.

Set up again by hand: the Discord login in its plugin, the OBS websocket password (see
[opendeck](opendeck/README.md)), and your videos. Before leaving a machine, run
`./dot profiles-export`, then commit and push.

Building: `deno install`, then `./dot check`, `./dot build all` or `./dot build <name>`.

### Plugins

| Name                                    | Description                                                                       |
| :-------------------------------------- | :-------------------------------------------------------------------------------- |
| [Clip](crates/oa-clip)                     | Instant replay and recording with GPU Screen Recorder (Linux)                     |
| [Macro](crates/oa-macro)                   | A macro plugin for OpenAction                                                     |
| [Limusic](crates/oa-limusic)                 | Control [Limusic](https://github.com/SimoHypers/limusic) over MPRIS (Linux)      |

## Agent skills

`dot skills` manages skills shared by tools that read `~/.agents/skills` and Claude
Code (`~/.claude/skills`). Community sources are tracked in `home/.agents/skills.tsv`.
Skills you write live in `home/.agents/skills/<name>/` and are linked by `dot link`,
like any other config.

```bash
./dot skills add vercel-labs/agent-skills --skill frontend-design --skill skill-creator
./dot skills remove vercel-labs/agent-skills
./dot skills add https://skills.sh/p/<pack-id>
./dot skills install     # on another device, after cloning or pulling
./dot skills update      # only when you decide to
./dot skills list
```

`add` changes files in this repository, so commit and push before moving to another
device. The script uses the official `skills` CLI with copying enabled and disables
its optional telemetry.

For safety, `remove` only removes sources that were added with explicit skill names.
A source added without names means "all skills"; use `npx skills remove -g` to choose
those removals, then delete its line.

## Fan control (CoolerControl)

`etc/coolercontrol/` is a copy of the fan settings. The password, API tokens and TLS
files are deliberately left out. The copies are not linked, so repeat the first command
after changing fans.

```bash
cp /etc/coolercontrol/{config.toml,config-ui.json,modes.json,alerts.json,overrides.toml,calibrations.json} etc/coolercontrol/   # save
sudo systemctl stop coolercontrold                  # restore
sudo install -m644 etc/coolercontrol/* /etc/coolercontrol/
sudo systemctl start coolercontrold
```

## osu!

`home/.config/pipewire/client.conf.d/osu-latency.conf` gives osu!lazer a 128-sample
buffer (about 2.7 ms), leaving other audio untouched. If the sound crackles, change
`128` to `256`.

The tablet area (OpenTabletDriver) is tracked too. Never add osu!'s `game.ini`: it can
hold your login token, and this repository is public.
