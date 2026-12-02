#!/usr/bin/env bash
# Claude Code status line: saves the session info for FakeLock's usage pill, prints the model name
# The usage file goes next to this script (FakeLock's agents\ folder), wherever the project lives.
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
input=$(cat)
printf '%s' "$input" > "$dir/claude-usage.json"
model=$(printf '%s' "$input" | grep -o '"display_name":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "${model:-Claude}"
