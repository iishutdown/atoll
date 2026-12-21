#!/usr/bin/env bash
# A hidden GNOME Shell with its own settings, to try the island without touching the user's top bar.
#   test-shell.sh             start it and print how to use it
#   test-shell.sh shot F.png  picture of the top of its screen
#   test-shell.sh move X Y    move its mouse     test-shell.sh click N   press button N (1 left, 3 right)
#   test-shell.sh tp ...      atoll.py for it (tp reload loads your changes)
#   test-shell.sh quiet       stop showing the real conversations, until the next reload
#   test-shell.sh log | stop
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); B=/tmp/atoll-test-$(id -u); id=atoll@iishutdown.github.io
inside() { env XDG_RUNTIME_DIR="$B/rt" XDG_CONFIG_HOME="$B/cfg" XDG_DATA_HOME="$B/data" XDG_CACHE_HOME="$B/cache" DBUS_SESSION_BUS_ADDRESS="$(cat "$B/bus")" "$@"; }
js() { inside gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval "$1"; }
mouse() { js "const C = imports.gi.Clutter, T = () => imports.gi.GLib.get_monotonic_time(); const d = globalThis._mouse ??= C.get_default_backend().get_default_seat().create_virtual_device(C.InputDeviceType.POINTER_DEVICE); $1; 1" >/dev/null; }
case ${1:-start} in
start)
  [ -f "$B/pid" ] && kill -0 "$(cat "$B/pid")" 2>/dev/null && { echo "Already running; stop it first."; exit 1; }
  rm -rf "$B"; mkdir -p "$B"/{cfg,cache,data/gnome-shell/extensions,data/applications}; mkdir -m 700 "$B/rt"
  cp -r "$here/extension/$id" "$B/data/gnome-shell/extensions/"
  # a stand-in for Claude, so that clicks are written to $B/opened instead of opening the real app
  printf '#!/bin/bash\necho "$@" >> %s/opened\n' "$B" > "$B/claude"; chmod +x "$B/claude"
  printf '[Desktop Entry]\nName=Claude\nType=Application\nExec=%s/claude %%U\nIcon=claude-desktop\n' "$B" > "$B/data/applications/com.anthropic.Claude.desktop"
  export XDG_RUNTIME_DIR="$B/rt" XDG_CONFIG_HOME="$B/cfg" XDG_DATA_HOME="$B/data" XDG_CACHE_HOME="$B/cache" B id
  setsid env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS dbus-run-session -- bash -c 'echo "$DBUS_SESSION_BUS_ADDRESS" > "$B/bus"
    gsettings set org.gnome.shell enabled-extensions "[\"$id\"]"; gsettings set org.gnome.desktop.interface color-scheme prefer-dark
    exec env GNOME_SHELL_SESSION_MODE=ubuntu gnome-shell --headless --unsafe-mode --no-x11 --wayland-display atoll-test --virtual-monitor ${ATOLL_TEST_SCREEN:-1600x900}' > "$B/log" 2>&1 < /dev/null &
  echo $! > "$B/pid"
  for _ in $(seq 40); do sleep 0.5; [ -f "$B/rt/atoll/.island-status" ] && break; done
  js 'Main.overview.hide()' >/dev/null
  head -c 200 "$B/rt/atoll/.island-status"; echo; sed -n '3,8p' "$0"; echo "The island is at 800 15. Clicks on it are recorded in $B/opened." ;;
shot) inside gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot --method org.gnome.Shell.Screenshot.ScreenshotArea 400 0 800 400 false "$(realpath -m "$2")" ;;
move) mouse "d.notify_absolute_motion(T(), $2, $3)" ;;
click) mouse "d.notify_button(T(), $2, 1)"; sleep 0.08; mouse "d.notify_button(T(), $2, 0)" ;;
tp) shift; inside python3 "$here/scripts/atoll.py" "$@" ;;
quiet) pkill -f "watch-claude.py $B/rt" || true; sleep 0.3; rm -f "$B"/rt/atoll/claude-*.json ;;
log) grep -A8 -E "JS ERROR|Atoll" "$B/log" | tail -40 || true ;;
stop) kill -- -"$(ps -o pgid= "$(cat "$B/pid")" | tr -d ' ')"; rm -f "$B/pid" ;;
esac
