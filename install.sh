#!/bin/bash
# ceramickeys: build it, fetch the sound pack, and switch the sounds on.
#
#   ./install.sh            build, install, and start the sounds
#   ./install.sh --off      install without starting the sounds
#   ./install.sh --plugin   install for the bar, leaving the menu and switch alone
#
# It puts these in your home folder, and nothing anywhere else. No root.
#   ~/.local/bin/ceramickeys                   the command
#   ~/.local/share/ceramickeys/pack            the Ceramic Keys sound pack, as
#                                              its author publishes it
#   ~/.config/ceramickeys/config.toml          the settings, if there are none
#   ~/.config/systemd/user/ceramickeys.service the service
#   ~/.config/omarchy/extensions/omarchy-menu.jsonc
#                                              one row, Toggle > Typing sounds
set -euo pipefail
HERE=$(dirname "$(readlink -f "$0")")
CONFIG=${XDG_CONFIG_HOME:-$HOME/.config}
DATA=${XDG_DATA_HOME:-$HOME/.local/share}/ceramickeys
BIN=$HOME/.local/bin
# The pack is not kept in this repository: it is its author's. This is the
# commit of https://github.com/Psyda/CeramicKeys it was tried with.
PACK=https://github.com/Psyda/CeramicKeys.git
PACK_AT=ce5255759ae5ec0d1cc859444c0405b8d3ce33ae
pack=psyda
start=yes
menu=yes
case "${1:-}" in
  --plugin) start=no; menu=no ;;
  --porcelain) start=no; menu=no; pack=porcelain ;;
  --off) start=no ;;
  "") ;;
  *) echo "Usage: ./install.sh [--plugin | --porcelain | --off]" >&2; exit 2 ;;
esac

say() { printf 'ceramickeys: %s\n' "$*"; }

# The keyboards are read directly, which the "input" group may do.
if [[ " $(id -nG) " != *" input "* ]]; then
  say "you are not in the 'input' group, so the keyboards cannot be heard."
  say "Ask your administrator about keyboard access, then log out and back in."
  exit 1
fi

for tool in cargo git pkg-config; do
  if ! command -v "$tool" >/dev/null; then
    say "missing $tool. See the build requirements in README.md."
    exit 1
  fi
done

# A Cargo build inside a watched plugin folder can cause a shell reload on
# every compiler output. Leave the plugin checkout alone.
build=${CARGO_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/ceramickeys/target}
say "building"
cargo build --manifest-path "$HERE/Cargo.toml" --target-dir "$build" --release --locked --quiet

if [ ! -e "$DATA/pack" ] && [ ! -L "$DATA/pack" ]; then
  mkdir -p "$DATA"
  fresh=$(mktemp -d "$DATA/.download.XXXXXXXX")
  trap 'rm -rf -- "$fresh"' EXIT
  if [[ $pack = porcelain ]]; then
    say "installing Porcelain"
    mkdir -p "$fresh/pack/keyboardsounds"
    install -m644 "$HERE"/porcelain/*.wav "$fresh/pack/keyboardsounds/"
  else
    say "fetching Ceramic Keys from Psyda"
    timeout 90 git clone --quiet --no-checkout "$PACK" "$fresh/pack"
    git -C "$fresh/pack" checkout --quiet --detach "$PACK_AT"
    [ -n "$(find "$fresh/pack/keyboardsounds" -name '*.mp3' -print -quit)" ] || { say "the pack has no sounds in it"; exit 1; }
  fi
  mv -T "$fresh/pack" "$DATA/pack"
fi
if [ ! -d "$DATA/pack/keyboardsounds" ]; then
  say "there is already a pack folder without keyboardsounds. Move it aside and try again."
  exit 1
fi
say "sound pack ready"

mkdir -p "$BIN"
candidate=$(mktemp "$BIN/.ceramickeys.XXXXXXXX")
install -m755 "$build/release/ceramickeys" "$candidate"
mv -fT "$candidate" "$BIN/ceramickeys"

if [ ! -e "$CONFIG/ceramickeys/config.toml" ]; then
  "$BIN/ceramickeys" volume 18 >/dev/null
fi

install -Dm644 "$HERE/systemd/ceramickeys.service" "$CONFIG/systemd/user/ceramickeys.service"
systemctl --user daemon-reload

MENU=$CONFIG/omarchy/extensions/omarchy-menu.jsonc
if [ "$menu" = yes ] && [ -f "$MENU" ] && ! grep -q 'ceramickeys: begin' "$MENU"; then
  rows=$(printf '%s\n' \
    '  // ceramickeys: begin (added by its install.sh)' \
    '  "trigger.toggle.typing-sounds": {"icon":"󰌌","label":"Typing sounds","description":"Ceramic Keys on every key press","checked":"systemctl --user is-active --quiet ceramickeys.service","action":"ceramickeys toggle"},' \
    '  // ceramickeys: end')
  # Before the brace that ends the file, which is the last line with one.
  last=$(grep -n '^}' "$MENU" | tail -1 | cut -d: -f1)
  if [ -n "$last" ]; then
    { head -n "$((last - 1))" "$MENU"; printf '%s\n' "$rows"; tail -n "+$last" "$MENU"; } >"$MENU.new" && mv "$MENU.new" "$MENU"
    say "Omarchy's menu has a row for it: Trigger > Toggle > Typing sounds"
  fi
fi

if [ "$start" = yes ]; then
  systemctl --user enable --quiet ceramickeys.service
  systemctl --user restart ceramickeys.service
  say "on. ceramickeys off | toggle | volume 0-100 | status"
else
  say "installed. The current on or off setting is unchanged."
fi
