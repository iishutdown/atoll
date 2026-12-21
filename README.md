# Atoll

**A living island in the middle of your GNOME top bar.** It shows what your coding agent is doing, how far a long task is, and when something needs you.

![Atoll growing from a small pill into a copy with progress, opening its details, and asking for something](docs/atoll.gif)

- **Always there.** A small pill when nothing runs. It grows when work starts, and shrinks back when it ends.
- **Follows Claude Code by itself.** The conversation's title, the current step and its checklist appear without any setup.
- **Progress for anything.** Copies, backups, downloads, builds: one command from any script.
- **Asks when it needs you.** It turns amber, opens with the steps, and gives your click back to the script.
- **Feels alive.** Spring motion, hover, click, right-click to choose between running tasks.
- **Made to be extended.** An animation is one small file. Coding agents can write new ones and load them live.

## Install

You need GNOME 50 with Python 3 and its GObject bindings (already there on Ubuntu 26.04).

```bash
git clone https://github.com/iishutdown/atoll.git
cd atoll
./install.sh
```

Log out and back in once. Then take the two-minute tour, with made-up tasks:

```bash
python3 ~/.claude/skills/atoll/scripts/demo.py
```

`./install.sh` again updates it, and `./uninstall.sh` removes it. The date and time move to the left of the top bar while Atoll is on. Your other extensions are left alone.

## Using it

| Do this | To |
|---|---|
| Hover | See it grow a little. Stay on it to open the details. |
| Click | Open the Claude desktop app at the conversation shown |
| Right-click | Choose which running task to show, change the icon or the position, or clear finished tasks |

A green or red dot on the resting pill means a task ended while you were away.

### Floating below the top bar

Right-click the island and tick **Float below the top bar**. It then hangs right under the bar and stays above every window, also fullscreen ones, and notifications appear below it. The **Size** slider under the tick makes it smaller or larger, from 75% to 250%.

Hold the left button on the floating island and drag it to put it anywhere on the screen. Let go near the middle of the bar, or pick **Back to the middle** in the menu, to put it back. Untick it to put the island back inside the bar.

### Your own icon

Right-click the island and pick **Choose a picture…**, or give the file from a terminal:

```bash
python3 ~/.claude/skills/atoll/scripts/atoll.py icon ~/Pictures/logo.svg   # PNG, SVG or JPEG, up to 4 MB
python3 ~/.claude/skills/atoll/scripts/atoll.py icon palm                  # back to a drawn icon
```

Atoll keeps its own copy, in `~/.local/share/atoll/icons`, so you can move or delete the original. It is shown 20 pixels high and breathes gently while a task runs. A square picture with a transparent background looks best. Name an SVG `something-symbolic.svg` to have it take the island's colours, such as amber when it's your turn. The menu keeps **Your picture** next to the drawn icons, so you can switch back and forth.

## From your own scripts

```bash
ATOLL="python3 $HOME/.claude/skills/atoll/scripts/atoll.py"

$ATOLL set backup --title "Backing up photos" --percent 42 --eta 900 --detail "790 of 1,870 files"
$ATOLL set backup --percent 60 --show transfer --data '{"from":"Laptop","to":"USB drive"}'
$ATOLL done backup --detail "1,870 photos copied"

# Waits for a click and prints the button's key
answer=$($ATOLL ask swap --title "Photos copied" --detail "Unplug the drive." --button done="I've done it")
```

`$ATOLL --help` lists every command, and `$ATOLL components` every animation:

![The animations: bar, steps, ring, transfer, graph, counter, countdown, scan, code, dots and wave](docs/animations.gif)

## With coding agents

The installer adds a [skill](skill/SKILL.md) to `~/.claude/skills`, so Claude Code reports long tasks and asks you things through the island. Other agents can use the same commands.

To add an animation, ask your agent, or follow [Extending Atoll](skill/references/extending.md). One file with one `draw` function is enough:

```js
export const meta = {about: 'A pulsing dot.', width: 24};

export function draw(cr, {w, h, t, color, k}) {
    k.dot(cr, w / 2, h / 2, 5 + 2 * Math.sin(t * 3));
    k.paint(cr, color);
    cr.fill();
}
```

## Privacy

Everything stays on your computer, and Atoll makes no network connections. To know what Claude Code is doing, it reads these files, and never writes to them:

- `~/.claude/sessions`: which conversations run, and whether they are busy
- `~/.claude/projects`: the latest step of a busy conversation
- `~/.config/Claude/claude-code-sessions`: conversation titles, with the desktop app

These are internal files that may change in a Claude Code update. If that happens, the automatic part stops, and tasks reported by commands keep working.

## Limits

- Click-to-open needs the Claude desktop app for Linux. With Claude Code in a terminal, the island shows the activity, but a click does nothing.
- Only conversations on this computer appear, not cloud ones.

### Other GNOME versions

Atoll is only tested on GNOME 50. To try another version, add it to `shell-version` in `skill/extension/atoll@iishutdown.github.io/metadata.json` and install again. Reports are welcome.

## Working on it

`bash skill/scripts/test-shell.sh` starts a hidden GNOME Shell with its own settings, so you can move its mouse, click and take pictures without touching your desktop. After the first login, `atoll.py reload` loads changes live.

## License

[MIT](LICENSE). Atoll is an independent project. It is not made or endorsed by Anthropic or the GNOME Foundation. Claude is a trademark of Anthropic.
