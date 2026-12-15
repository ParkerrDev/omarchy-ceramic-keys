#!/bin/bash
# ceramickeys: take it out again. Your settings stay unless you say --purge.
set -euo pipefail
CONFIG=${XDG_CONFIG_HOME:-$HOME/.config}
DATA=${XDG_DATA_HOME:-$HOME/.local/share}/ceramickeys
say() { printf 'ceramickeys: %s\n' "$*"; }

systemctl --user disable --now --quiet ceramickeys.service 2>/dev/null || true
rm -f "$CONFIG/systemd/user/ceramickeys.service" "$HOME/.local/bin/ceramickeys"
systemctl --user daemon-reload
MENU=$CONFIG/omarchy/extensions/omarchy-menu.jsonc
if [ -f "$MENU" ] && grep -q 'ceramickeys: begin' "$MENU"; then
  sed '/ceramickeys: begin/,/ceramickeys: end/d' "$MENU" >"$MENU.new" && mv "$MENU.new" "$MENU"
fi
# Only the pack install.sh fetched: a folder that is a clone of it.
if [ -d "$DATA/pack/.git" ] && [ ! -L "$DATA/pack" ] &&
  [ "$(git -C "$DATA/pack" remote get-url origin)" = "https://github.com/Psyda/CeramicKeys.git" ] &&
  [ "$(git -C "$DATA/pack" rev-parse HEAD)" = "ce5255759ae5ec0d1cc859444c0405b8d3ce33ae" ] &&
  changes=$(git -C "$DATA/pack" status --porcelain --untracked-files=normal --ignored) &&
  [ -z "$changes" ]; then
  rm -rf -- "$DATA/pack"
  rmdir "$DATA" 2>/dev/null || true
fi
if [ "${1:-}" = --purge ]; then
  rm -f "$CONFIG/ceramickeys/config.toml"
  rmdir "$CONFIG/ceramickeys" 2>/dev/null || true
fi
say "taken out."
