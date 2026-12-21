# Extending Atoll

Edit only the files in the skill, under `~/.claude/skills/atoll/extension/atoll@iishutdown.github.io/`. `$ATOLL reload` copies them to GNOME and loads them live.

| File | Holds |
|---|---|
| `components/NAME.js` | One animation or icon each. The file name is the name used with `--show`. |
| `lib.js` | Colours (`c`) and drawing helpers (`k`) |
| `island.js`, `island.css` | The shape, hover, click, menu, card, and which task is shown |
| `pick_icon.py` | Sets the resting icon to a drawn one or to a picture file (`$ATOLL icon`, and the menu's "Choose a picture…") |
| `watch-claude.py` | Notices what each conversation is doing and picks its words and animation (`describe`) |
| `extension.js` | Loader. The only file that needs a new login after a change, so avoid changing it. |

## A new component

Save this as `components/battery.js` and change the drawing:

```js
export const meta = {about: 'A battery filling up. For charging.', width: 44, card: 40};

export function draw(cr, {w, h, t, p, data, color, c, k}) {
    const H = Math.min(h - 6, 24), y = (h - H) / 2, W = Math.min(w - 5, 2 * H);
    k.pill(cr, 0, y, W, H, 4);
    k.paint(cr, c.track);
    cr.fill();
    k.pill(cr, 2, y + 2, (W - 4) * (p ?? 0.5), H - 4, 3);
    k.paint(cr, color, 0.8 + 0.2 * Math.sin(t * 3));
    cr.fill();
}
```

`meta`:
- `about` (required): what it shows, when to use it, and its `--data`. `$ATOLL components` prints it. Write it on one line in single quotes.
- `width`: its width in the pill, 20 to 90. `card`: its height in the open card, 10 to 50, where it is 348 wide. Without `card` it stays in the pill only.
- `kind`: `'visual'` (default), `'icon'` (20 by 20, appears in the right-click menu) or `'overlay'` (drawn once over the whole island for `seconds`, started with `$ATOLL play NAME`).

`draw(cr, info)` runs about 60 times a second. `cr` is a [Cairo](https://gjs-docs.gnome.org/cairo10/) context (`moveTo`, `lineTo`, `arc`, `rectangle`, `fill`, `stroke`, `clip`). `info` holds:

| Name | Meaning |
|---|---|
| `w`, `h` | Size to fill. The same function draws the pill (h about 26) and the card, so scale to `h`. |
| `t` | Seconds since it appeared. Make motion from `t`, such as `Math.sin(t * 3)` or `(t * 0.5) % 1`. |
| `p` | Progress from 0 to 1, already smoothed, or `null` when unknown. Handle `null`. |
| `data` | The `--data` object, `{}` when none. Handle missing fields. |
| `task`, `now` | The whole task (`eta_seconds`, `started`, `updated`, `steps`), and the time in seconds |
| `state`, `color` | `running`, `done`, `failed`, `action` or `idle`, and the matching colour |
| `energy` | 0 at rest to 1 at work. Icons multiply their motion by it, so that they stand still when idle. |
| `memory` | An empty object kept between frames, for smoothing values |
| `c` | `clay` (main), `blush`, `ivory` (text), `dim`, `track` (empty parts), `pill` (background), `green`, `red`, `amber`, `blue` |
| `k` | `paint(cr, hex, alpha)`, `pill(cr, x, y, w, h, r)`, `dot(cr, x, y, r)`, `text(cr, string, x, middleY, size, {bold, align})`, `mix(a, b, u)`, `clamp`, `smooth(u)`, `outBack(u)`, `noise(i)` |

Keep it calm: use `c` colours, slow periods (1 to 3 seconds), and no flashing. No file, network or timer calls inside `draw`.

## Check it, load it, record it

```bash
S=~/.claude/skills/atoll; ATOLL="python3 $S/scripts/atoll.py"
gjs -m $S/scripts/preview.js battery /tmp/battery.png '{"percent":40}'   # moments of the animation, pill and card
$ATOLL reload                                                               # prints what loaded, or the error
$ATOLL set demo --title "Trying battery" --percent 40 --show battery && sleep 8; $ATOLL clear demo
```

On Windows there is no `gjs`: `~/.claude/skills/atoll/bin/atoll-island.exe --preview OUT_DIR` saves pictures of the island in its usual states instead. The Windows island runs these same `.js` files in its own JavaScript engine, with the same `cr` calls (paths, `arc`, `curveTo`, `fill`, `stroke`, `clip`, `save`/`restore`, `translate`/`scale`/`rotate`, text), so one component works on both.

1. Look at the preview picture, and also run it with `{"percent":null}`.
2. `reload` must print the name among "Loaded". A component that throws is switched off until the next reload, and the normal bar shows instead.
3. Add a row to "Choosing the animation" in `SKILL.md`.

A change to `island.js` can break the whole island. Try it first in a hidden desktop: `bash $S/scripts/test-shell.sh` starts a separate GNOME Shell with its own settings and prints how to drive it and take pictures. It does not touch the user's top bar.
