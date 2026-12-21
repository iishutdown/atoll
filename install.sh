#!/usr/bin/env bash
# Installs Atoll for this user: the GNOME extension, the skill for Claude Code, and a short rule that makes
# Claude Code use it by default in every conversation. Run it again to update.
#   --no-rule   leave the rule out (and remove it if it is there)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); skill="$HOME/.claude/skills/atoll"; rule="$HOME/.claude/rules/atoll.md"
case ${1:-} in ''|--no-rule) ;; *) echo "Unknown option: $1 (there is only --no-rule)"; exit 2;; esac
command -v gnome-shell >/dev/null || { echo "Atoll needs GNOME Shell."; exit 1; }
python3 -c 'import gi' 2>/dev/null || { echo "Atoll needs Python's GObject bindings (Debian and Ubuntu: sudo apt install python3-gi)."; exit 1; }
v=$(gnome-shell --version | grep -oE '[0-9]+' | head -1)
grep -q "\"$v\"" "$here"/skill/extension/*/metadata.json || echo "Note: Atoll is tested on GNOME 50, you have $v. See 'Other GNOME versions' in the README."
mkdir -p "$skill"; cp -r "$here/skill/." "$skill/"
bash "$skill/scripts/install.sh"
if [ "${1:-}" = --no-rule ]; then rm -f "$rule"
else mkdir -p "$(dirname "$rule")"; cp "$here/rule.md" "$rule"; echo "Claude Code will use Atoll by default in new conversations: $rule"; fi
echo "Done. Log out and back in once to see Atoll. Then try: python3 ~/.claude/skills/atoll/scripts/demo.py"
