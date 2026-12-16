#!/bin/bash
# Shared by install.sh and uninstall.sh.
CONFIG=${XDG_CONFIG_HOME:-$HOME/.config}
DATA=${XDG_DATA_HOME:-$HOME/.local/share}/ceramickeys
PLAYER=$HOME/.local/bin/ceramickeys
UNIT=$CONFIG/systemd/user/ceramickeys.service
RECEIPT=$DATA/player.sha256
readonly PACK=https://github.com/Psyda/CeramicKeys.git
readonly PACK_AT=ce5255759ae5ec0d1cc859444c0405b8d3ce33ae

say() { printf 'ceramickeys: %s\n' "$*"; }
refuse() { say "cannot verify $1. Move it aside before continuing." >&2; exit 1; }

check_files() {
  local path
  for path in "$PLAYER" "$UNIT" "$RECEIPT"; do
    if [[ -L $path || ( -e $path && ! -f $path ) ]]; then refuse "$path"; fi
  done
  if [[ -e $UNIT ]]; then
    cmp -s "$HERE/systemd/ceramickeys.service" "$UNIT" || refuse "$UNIT"
  fi
  if [[ -e $RECEIPT ]]; then
    [[ $(stat -c %s "$RECEIPT") == 65 ]] || refuse "$RECEIPT"
    grep -Eq '^[0-9a-f]{64}$' "$RECEIPT" || refuse "$RECEIPT"
  fi
  if [[ -e $PLAYER ]]; then
    [[ -f $RECEIPT ]] || refuse "$PLAYER"
    cmp -s "$RECEIPT" <(sha256sum <"$PLAYER" | cut -d' ' -f1) || refuse "$PLAYER"
  fi
}

lock_install() {
  mkdir -p "$DATA"
  exec 9<"$DATA"
  flock -n 9 || { say "another setup is in progress"; exit 1; }
  check_files
}

# Leave custom packs and any edits to the upstream checkout in place.
clean_upstream_pack() {
  local changes
  [[ -d $DATA/pack/.git && ! -L $DATA/pack ]] &&
    [[ $(git -C "$DATA/pack" remote get-url origin) == "$PACK" ]] &&
    [[ $(git -C "$DATA/pack" rev-parse HEAD) == "$PACK_AT" ]] &&
    changes=$(git -C "$DATA/pack" status --short --untracked-files=normal --ignored) &&
    [[ -z $changes ]]
}
