#!/bin/bash
set -euo pipefail
HERE=$(dirname "$(readlink -f "$0")")
# shellcheck source=managed.sh
source "$HERE/managed.sh"
lock_install
if [[ -e $UNIT ]]; then
  systemctl --user disable --now --quiet ceramickeys.service
  check_files
  rm -- "$UNIT"
  systemctl --user daemon-reload
fi
check_files
if [[ -f $PLAYER ]]; then rm -- "$PLAYER"; fi
if [[ -f $RECEIPT ]]; then rm -- "$RECEIPT"; fi
if clean_upstream_pack; then
  rm -rf -- "$DATA/pack"
fi
rmdir "$DATA" 2>/dev/null || true
if [[ ${1:-} == --purge ]]; then
  rm -f "$CONFIG/ceramickeys/config.toml"
  rmdir "$CONFIG/ceramickeys" 2>/dev/null || true
fi
say "taken out."
