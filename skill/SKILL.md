---
name: atoll
description: Use in every conversation on this PC (Linux or Windows), so the user can keep an eye on what Claude is doing from the Atoll island: when starting or running any task with progress to show (copies, downloads, builds, installs, tests, scripts), whenever the user must answer yes or no, pick one of a few options, or act, when the user asks to see progress, or when changing or adding an animation, icon or component of the Atoll island (in the GNOME top bar, or near the top of the screen on Windows).
---

# Atoll, the island at the top of the screen

A pill at the top center of the screen: in the GNOME top bar on Linux (the date and time sit on the left), and floating just below the top edge on Windows, where the user can drag it anywhere and it snaps back home like a magnet. Both behave the same and take the same commands. It is always there:

| State | What the user sees |
|---|---|
| Nothing running | A small pill with its icon. A green or red dot means a task ended while they were away. |
| A conversation is working | Its title, the current step and its checklist. **This is automatic**: no agent has to do anything. |
| A task you report | Title, animation and percentage, in place of the automatic entry for your conversation. |
| You need the user | It turns amber and opens with the instructions and buttons. |

Hovering makes it grow slightly, and staying on it opens the details. A click opens Claude at that conversation. A right-click chooses which running task is shown, the icon, and whether it sits in the bar or floats just below it, above all windows and in the size the user picked.

Atoll is how the user keeps an eye on what Claude is doing, and answers simple decisions (yes or no, pick one of these) without switching to the Claude app. Your part:

- Report every task that has something to show, however short: progress, steps, or what it is doing now.
- Put every yes or no, every pick-one question and every step the user must take on the island with `ask`, as well as in the chat, and act on the answer from either place.

`ATOLL="$HOME/.claude/skills/atoll/scripts/atoll"` (it finds Python 3 under any of its names, also in Git Bash on Windows)

| When | Command |
|---|---|
| Start, and every few seconds | `$ATOLL set ID --title "Copying your photos" --percent 42 --eta 900 --detail "790 of 1,870 files"` |
| Known steps, no percentage | `$ATOLL set ID --title "Setting up the app" --steps 2/6 --detail "Installing the database"` |
| Amount unknown | `set` without `--percent` and `--steps` |
| Finished and checked | `$ATOLL done ID --detail "27,391 photos copied"` |
| Failed or stopped | `$ATOLL fail ID --detail "The drive disconnected. Plug it back in."` |
| The user must act or choose | `$ATOLL ask ID --title "Photos copied" --detail "1. Unplug PHOTOS.\n2. Plug in the other drive." --button done="I've done it"` |
| Remove | `$ATOLL clear ID` |

- `ID` is one short name per task, such as `photo-copy`. Several tasks can run at once.
- `--title` says the task in the user's words, in under 30 characters so that it fits. `--detail` (newlines allowed) shows in the open card: what is happening now, how much is done, and anything the user must do or avoid.
- `--percent`, `--steps` and `--eta` (seconds) come from something measured, such as files or bytes done. Send them with every `set`: left out, they are cleared. The other fields keep their last value.
- Always end with `done` or `fail`, and `done` only after the check that proves it.

## Choosing the animation

Leave `--show` out for the normal choice: `bar` with a percentage, `steps` with steps, `wave` otherwise. Add `--show NAME` when another one tells the user more:

| Task | `--show` | `--data` (JSON) |
|---|---|---|
| Copy, backup, upload, download | `transfer` | `{"from":"Laptop","to":"PHOTOS"}` |
| Speed or temperature over time | `graph` | `{"values":[12,40,38],"unit":"MB/s"}`, the last 20 to 60 values each time |
| A growing total | `counter` | `{"value":1204,"unit":"photos"}` |
| The time left matters most | `countdown` | none, but needs `--eta` |
| Searching, checking, verifying | `scan` | |
| Building, writing code, scripts | `code` | |
| Waiting for a service | `dots` | |
| Little room | `ring` | |

To show the user what the island can do, run `python3 ~/.claude/skills/atoll/scripts/demo.py` in the background (`py -3` instead of `python3` on Windows): a 2 minute tour with made-up tasks.

`$ATOLL components` lists everything that exists now, including what other agents added. `$ATOLL play confetti` plays an overlay once; confetti already plays by itself on `done`.

## The resting icon

When the user wants their own icon, run `$ATOLL icon /path/to/picture.svg` (PNG, SVG or JPEG, up to 4 MB; Atoll keeps a copy). `$ATOLL icon --choose` opens the desktop's file chooser, `$ATOLL icon palm` goes back to a drawn icon, and `$ATOLL icon` shows the current one. An SVG named `*-symbolic.svg` takes the island's colours. To make a new drawn icon that moves, add a component with `kind: 'icon'` instead (see below).

## When the user has to answer or do something

Use `ask` every time you wait on the user: a yes or no ("Shall I install the update?"), a choice between a few options, a step they must take, or a task that finished and the next step is theirs. It blocks until they answer, so run it in the background. It prints the `key` of the clicked button, `auto` if the `--until` command succeeded, or `timeout`/`cleared` with exit code 1.

```bash
# Closes by itself as soon as the new drive is really there
answer=$($ATOLL ask swap-drive --title "Photos copied" \
  --detail "1. Unplug PHOTOS. It is safe to remove.
2. Plug in the other drive." \
  --button later=Later --until "test -e /dev/disk/by-label/USB")

# A decision: yes or no, or one of a few options
answer=$($ATOLL ask theme --title "Which theme?" --detail "For the new settings page." \
  --button dark=Dark --button light=Light --button both="Both, with a switch")
```

- Title: what happened or what is needed, in a few words. Detail: the steps, one per line, numbered when there are several, starting with the verb.
- Use `--until` when the computer can detect that the step is done. On Windows it runs in `cmd.exe`, so write it for that, such as `--until "if exist E:\ (exit 0) else (exit 1)"`. Otherwise give a button such as `done="I've done it"`. Use at most three buttons with short labels, the main or recommended one first; the island adds "Hide" itself. For a yes or no, use `--button yes=Yes --button no=No`, or labels that name the action.
- Check that an action is safe before asking for it: eject a drive first, then ask the user to unplug it.
- Say the same thing in the chat, because the user may answer there instead. If they do, `$ATOLL clear ID` the question.
- A click answers only the question on the island. Deleting, formatting, spending money, sending something or logging out needs the user's yes in the chat, and Claude's own permission prompts stay where they are.

## Pattern

Have the script that does the work report its own progress. For a command you can't change, run a feeder beside it:

```bash
ATOLL="$HOME/.claude/skills/atoll/scripts/atoll"
# (rsync's own progress output is buffered when piped, so count the files instead)
rsync -a "$SRC/" "$DST/" & job=$!
total=$(find "$SRC" -type f | wc -l)
while kill -0 $job 2>/dev/null; do
  n=$(find "$DST" -type f | wc -l)
  $ATOLL set copy --title "Copying files" --percent $((100 * n / total)) --detail "$n of $total files" \
    --show transfer --data '{"from":"Laptop","to":"PHOTOS"}'
  sleep 3
done
wait $job && $ATOLL done copy --detail "$total files copied" || $ATOLL fail copy --detail "The copy stopped with an error"
```

## Adding an animation, or changing the island

When no component shows the information well, make one. Read [references/extending.md](references/extending.md): one small file with one `draw` function, a preview picture to check it, and `$ATOLL reload` to load it live. Then add its row to the table above, so that the next agent uses it.

## Setup and limits

- Linux: `bash ~/.claude/skills/atoll/scripts/install.sh` installs the GNOME extension (once per PC). GNOME loads it at the next login. Never log the user out to load it. Until then a tray icon stands in, and `ask` shows a desktop notification with the same buttons.
- Windows: the island is `~/.claude/skills/atoll/bin/atoll-island.exe`, installed by `install.ps1` from the repository, and it starts with Windows. Any `$ATOLL` command starts it when it isn't running. If it is missing, ask the user to run `install.ps1` again.
- It shows conversations that run on this PC. Cloud conversations do not appear.
- If the island is missing on Linux, run `gnome-extensions info atoll@iishutdown.github.io`, then read `$XDG_RUNTIME_DIR/atoll/.island-status` for the loading error. On Windows the same status file is `%LOCALAPPDATA%\atoll\run\.island-status`.
- After a GNOME upgrade, add the new version to `shell-version` in `extension/atoll@iishutdown.github.io/metadata.json` and run the installer again.
- Leave the user's other extensions alone: never change the `enabled-extensions` list except through the installer, which only adds this one.
