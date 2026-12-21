# Atoll

**A living island in the middle of your GNOME top bar, or at the top of your Windows screen.** It lets you keep an eye on what your coding agent is doing, and answer its yes-or-no and pick-one questions without switching windows.

![Atoll growing from a small pill into a copy with progress, opening its details, and asking for something](docs/atoll.gif)

- **Always there.** A small pill when nothing runs. It grows when work starts, and shrinks back when it ends.
- **Follows Claude Code by itself.** The conversation's title, the current step and its checklist appear without any setup.
- **Progress for anything.** Copies, backups, downloads, builds: one command from any script.
- **Asks when it needs you.** Yes or no, one of a few options, or a step to take: it turns amber, opens with buttons, and gives your click back to Claude or the script.
- **Feels alive.** Spring motion, hover, click, right-click to choose between running tasks.
- **Made to be extended.** An animation is one small file. Coding agents can write new ones and load them live.

## Install

The easiest way is the [latest release](https://github.com/iishutdown/atoll/releases/latest):

- **Windows:** download `Atoll-windows.zip`, unzip it, and double-click **Install Atoll.cmd**. You need Python 3 (`winget install Python.Python.3.12`).
- **Linux:** download `atoll-linux.tar.gz`, unpack it, and run `./install.sh` inside. Then log out and back in once.

Or from the source. On Linux, you need GNOME 50 with Python 3 and its GObject bindings (already there on Ubuntu 26.04).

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

### On Windows

Windows has no top bar, so there the island floats at the top center of the screen, a little below the edge, above every window. Hold the left button on it and drag it anywhere. Bring it back near the top center and it snaps into place, like a magnet. Right-click it to change its size, or to send it back home.

You need Python 3 (`winget install Python.Python.3.12`). In PowerShell:

```powershell
git clone https://github.com/iishutdown/atoll.git
cd atoll
powershell -ExecutionPolicy Bypass -File install.ps1
```

It builds the island if Rust is installed, or else downloads it from the latest release. It starts with Windows. `install.ps1` again updates it, and `uninstall.ps1` removes it. The commands below are the same on both systems; on Windows, run them from Git Bash, which is what Claude Code uses, or with `py -3` in place of `python3`.

Limits on Windows: games in exclusive fullscreen can cover the island, as they cover every window.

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
ATOLL="$HOME/.claude/skills/atoll/scripts/atoll"   # any system with Python 3

$ATOLL set backup --title "Backing up photos" --percent 42 --eta 900 --detail "790 of 1,870 files"
$ATOLL set backup --percent 60 --show transfer --data '{"from":"Laptop","to":"USB drive"}'
$ATOLL done backup --detail "1,870 photos copied"

# Waits for a click and prints the button's key
answer=$($ATOLL ask swap --title "Photos copied" --detail "Unplug the drive." --button done="I've done it")
```

`$ATOLL --help` lists every command, and `$ATOLL components` every animation:

![The animations: bar, steps, ring, transfer, graph, counter, countdown, scan, code, dots and wave](docs/animations.gif)

## With coding agents

The installer adds a [skill](skill/SKILL.md) to `~/.claude/skills`, so you can keep an eye on what Claude Code is doing, and answer its simple decisions (yes or no, pick one of these) from the island without switching to the Claude app. It also adds a [short rule](rule.md) as `~/.claude/rules/atoll.md`, which makes Claude Code do this by default in every new conversation on this computer, on Linux and Windows. To leave the rule out, install with `./install.sh --no-rule` (on Windows, `install.ps1 -NoRule`); Claude then decides from the skill's description. Other agents can use the same commands.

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
