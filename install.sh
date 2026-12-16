#!/bin/bash
# Install the player under the current user's home directory.
set -euo pipefail
HERE=$(dirname "$(readlink -f "$0")")
# shellcheck source=managed.sh
source "$HERE/managed.sh"
start=yes
case "${1:-}" in
  --plugin|--off) start=no ;;
  "") ;;
  *) echo "Usage: ./install.sh [--plugin | --off]" >&2; exit 2 ;;
esac

if [[ " $(id -nG) " != *" input "* ]]; then
  say "the player needs keyboard access through the 'input' group."
  say "Ask your administrator about keyboard access, then log out and back in."
  exit 1
fi
for tool in cargo git pkg-config flock; do
  if ! command -v "$tool" >/dev/null; then
    say "missing $tool. See the build requirements in README.md."
    exit 1
  fi
done
lock_install

# Keep compiler output outside the shell's watched plugin directory.
build=${CARGO_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/ceramickeys/target}
say "building"
cargo build --manifest-path "$HERE/Cargo.toml" --target-dir "$build" --release --locked --quiet

stage=$(mktemp -d "$DATA/.install.XXXXXXXX")
scratch=()
cleanup() {
  rm -rf -- "$stage"
  for path in "${scratch[@]}"; do rm -f -- "$path"; done
}
trap cleanup EXIT
if [[ ! -e $DATA/pack && ! -L $DATA/pack ]]; then
  say "fetching Ceramic Keys from Psyda"
  timeout 90 git clone --quiet --no-checkout "$PACK" "$stage/pack"
  git -C "$stage/pack" checkout --quiet --detach "$PACK_AT"
  test -s "$stage/pack/keyboardsounds/key01.mp3" || { say "the pack has no sounds in it"; exit 1; }
  mv -nT "$stage/pack" "$DATA/pack"
fi
if [[ ! -d $DATA/pack/keyboardsounds ]]; then
  say "there is already a pack folder without keyboardsounds. Move it aside and try again."
  exit 1
fi

mkdir -p "${PLAYER%/*}" "${UNIT%/*}" "$CONFIG/ceramickeys"
player=$(mktemp "$PLAYER.XXXXXXXX")
scratch+=("$player")
cat "$build/release/ceramickeys" >"$player"
chmod 755 "$player"
sha256sum <"$player" | cut -d' ' -f1 >"$stage/receipt"
unit=$(mktemp "$UNIT.XXXXXXXX")
scratch+=("$unit")
cat "$HERE/systemd/ceramickeys.service" >"$unit"
chmod 644 "$unit"
check_files
if [[ ! -e $UNIT ]]; then ln -T "$unit" "$UNIT"; fi
if [[ -e $PLAYER ]]; then
  mv -T "$player" "$PLAYER"
else
  ln -T "$player" "$PLAYER"
fi
mv -T "$stage/receipt" "$RECEIPT"
settings=$CONFIG/ceramickeys/config.toml
if [[ ! -e $settings && ! -L $settings ]]; then
  defaults=$(mktemp "$settings.XXXXXXXX")
  scratch+=("$defaults")
  printf 'volume = 0.18\n' >"$defaults"
  ln -T "$defaults" "$settings"
fi
systemctl --user daemon-reload
if [[ $start == yes ]]; then
  systemctl --user enable --quiet ceramickeys.service
  systemctl --user restart ceramickeys.service
  say "on. ceramickeys off | toggle | volume 0-100 | status"
else
  say "installed. The current on or off setting is unchanged."
fi
