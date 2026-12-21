#!/usr/bin/env bash
# Installs Atoll for this user: the GNOME extension, and the skill for Claude Code. Run it again to update.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); skill="$HOME/.claude/skills/atoll"
command -v gnome-shell >/dev/null || { echo "Atoll needs GNOME Shell."; exit 1; }
python3 -c 'import gi' 2>/dev/null || { echo "Atoll needs Python's GObject bindings (Debian and Ubuntu: sudo apt install python3-gi)."; exit 1; }
v=$(gnome-shell --version | grep -oE '[0-9]+' | head -1)
grep -q "\"$v\"" "$here"/skill/extension/*/metadata.json || echo "Note: Atoll is tested on GNOME 50, you have $v. See 'Other GNOME versions' in the README."
mkdir -p "$skill"; cp -r "$here/skill/." "$skill/"
bash "$skill/scripts/install.sh"
echo "Done. Log out and back in once to see Atoll. Then try: python3 ~/.claude/skills/atoll/scripts/demo.py"
