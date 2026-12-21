#!/usr/bin/env bash
# Removes the extension, the skill, the rule for Claude Code and the settings of Atoll. Your other extensions are not touched.
set -euo pipefail
id=atoll@iishutdown.github.io
gnome-extensions disable "$id" 2>/dev/null || true
rm -rf "$HOME/.local/share/gnome-shell/extensions/$id" "$HOME/.claude/skills/atoll" "$HOME/.claude/rules/atoll.md" "$HOME/.config/atoll.json" "$HOME/.local/share/atoll"
echo "Atoll is removed."
