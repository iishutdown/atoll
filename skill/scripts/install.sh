#!/usr/bin/env bash
# Installs the Atoll extension for this user and switches it on (active from the next login).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); id=atoll@iishutdown.github.io; dest="$HOME/.local/share/gnome-shell/extensions/$id"
mkdir -p "$dest"; cp -r "$here/extension/$id/." "$dest/"
python3 - "$id" <<'P'
import sys
from gi.repository import Gio
s=Gio.Settings.new('org.gnome.shell'); l=s.get_strv('enabled-extensions')
if sys.argv[1] not in l: s.set_strv('enabled-extensions', l+[sys.argv[1]]); Gio.Settings.sync()
print('enabled:', s.get_strv('enabled-extensions'))
P
