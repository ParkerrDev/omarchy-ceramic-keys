#!/bin/bash
# Use a scratch home, a stub user manager and no session bus. No keyboards,
# speakers, service or live settings are needed by these checks.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
repo=$PWD
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_CACHE_HOME="$work/cache"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
export PATH="$HOME/.local/bin:$PATH"
unset DBUS_SESSION_BUS_ADDRESS DISPLAY WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE
mkdir -p "$HOME/.local/bin" "$XDG_CONFIG_HOME/omarchy/extensions" "$XDG_RUNTIME_DIR"
cat >"$HOME/.local/bin/systemctl" <<'STUB'
#!/bin/bash
test "$1" = --user || exit 1
case "$2" in
  daemon-reload) exit 0 ;;
  is-active) test -f "$HOME/active" || exit 3 ;;
  enable) touch "$HOME/active" ;;
  disable) rm -f "$HOME/active" ;;
  *) exit 1 ;;
esac
STUB
chmod +x "$HOME/.local/bin/systemctl"
ln -s /usr/bin/true "$HOME/.local/bin/notify-send"
printf '#!/bin/bash\necho users\n' >"$HOME/.local/bin/id"
chmod +x "$HOME/.local/bin/id"

if ./setup </dev/null || ./install.sh --plugin; then exit 1; fi
test ! -e "$HOME/.local/bin/ceramickeys"
printf '#!/bin/bash\necho users input\n' >"$HOME/.local/bin/id"
menu=$XDG_CONFIG_HOME/omarchy/extensions/omarchy-menu.jsonc
echo '{}' >"$menu"
sounds=$XDG_DATA_HOME/ceramickeys/pack/keyboardsounds
./install.sh --porcelain
test "$(find "$sounds" -type f -name '*.wav' | wc -l)" = 13
ceramickeys panel | jq -e '.preview and .installed and (.running | not)' >/dev/null
if ceramickeys preview bogus; then exit 1; fi
cmp porcelain/porcelain-space1.wav "$sounds/porcelain-space1.wav"
touch "$sounds/custom.wav"
./install.sh --plugin
test "$(cat "$menu")" = '{}'
ceramickeys panel | jq -e '.installed and (.running | not) and .volume == 18 and .devices == null' >/dev/null
ceramickeys toggle
ceramickeys volume 31
if ceramickeys volume 101; then exit 1; fi
ceramickeys panel | jq -e '.running and .volume == 31 and .output == "" and (has("keys") | not)' >/dev/null
./install.sh --plugin
ceramickeys panel | jq -e '.running and .volume == 31' >/dev/null
ceramickeys output default
ceramickeys toggle
test ! -e "$HOME/active"
if command -v omarchy-plugin-validate >/dev/null; then
  omarchy-plugin-validate "$repo"
fi
if command -v quickshell >/dev/null && test -d /usr/share/omarchy/shell/Commons; then
  mkdir "$work/qml"
  ln -s /usr/share/omarchy/shell/{Commons,Ui} "$work/qml/"
  ln -s "$repo/ui" "$work/qml/ui"
  cp tests/model.qml "$work/qml/shell.qml"
  QT_QPA_PLATFORM=offscreen timeout 8 quickshell -n -p "$work/qml" >"$work/log" 2>&1 || { tail -16 "$work/log"; exit 1; }
  grep -q 'MODEL PASSED' "$work/log" || { cat "$work/log"; exit 1; }
fi
./uninstall.sh
test ! -e "$HOME/.local/bin/ceramickeys"
test -f "$sounds/custom.wav"
test -s "$XDG_CONFIG_HOME/ceramickeys/config.toml"
echo "Plugin checks passed."
