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
echo "leave this alone" >"$work/unrelated"
ln -s "$work/unrelated" "$menu.new"
sounds=$XDG_DATA_HOME/ceramickeys/pack/keyboardsounds
mkdir -p "$sounds"
touch "$sounds/custom.wav"
player=$HOME/.local/bin/ceramickeys
unit=$XDG_CONFIG_HOME/systemd/user/ceramickeys.service
settings=$XDG_CONFIG_HOME/ceramickeys/config.toml
status=$XDG_RUNTIME_DIR/ceramickeys/status
receipt=$XDG_DATA_HOME/ceramickeys/player.sha256

refuse_changes() {
  if ./install.sh --plugin || ./uninstall.sh; then
    echo "changed an unverified installation" >&2
    exit 1
  fi
}

# No pre-existing binary, unrelated unit, or stale temporary link may be clobbered.
cp "$work/unrelated" "$player"
refuse_changes
cmp "$work/unrelated" "$player"
rm "$player"
mkdir -p "${unit%/*}"
ln -s "$work/unrelated" "$unit"
refuse_changes
test -L "$unit"
rm "$unit"
test ! -e "$settings"
./install.sh --plugin
test "$(cat "$menu")" = '{}'
ceramickeys panel | jq -e '.preview and .installed and (.running | not) and .volume == 18 and .devices == null' >/dev/null
if ceramickeys preview bogus; then exit 1; fi
ceramickeys toggle
ceramickeys volume 31
for path in "$player" "$unit" "$receipt"; do
  mv "$path" "$work/saved"
  cp "$work/unrelated" "$path"
  refuse_changes
  test -f "$HOME/active"
  cmp "$path" "$work/unrelated"
  mv "$work/saved" "$path"
done

# A timeout or a signal is a failure. Invalid inputs must return an ordinary error.
reject_input() {
  local code=0
  timeout 3 ceramickeys "$@" >"$work/out" 2>"$work/err" || code=$?
  test "$code" = 1
}
mkdir -p "${status%/*}"
mv "$settings" "$work/config"
for path in "$settings" "$status" "$sounds/test.mp3"; do
  case "$path" in
    "$settings") args=(panel); size=65537 ;;
    "$status") args=(status); size=65537 ;;
    *) args=(preview key); size=4194305 ;;
  esac
  mkfifo "$path"
  reject_input "${args[@]}"
  rm "$path"
  truncate -s "$size" "$path"
  reject_input "${args[@]}"
  rm "$path"
done
mv "$work/config" "$settings"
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
echo '{"change":true}' >"$menu"
./uninstall.sh
test "$(cat "$menu")" = '{"change":true}'
test "$(cat "$work/unrelated")" = "leave this alone"
test -L "$menu.new"
test ! -e "$receipt"
test ! -e "$unit"
test ! -e "$HOME/.local/bin/ceramickeys"
test -f "$sounds/custom.wav"
test -s "$XDG_CONFIG_HOME/ceramickeys/config.toml"
echo "Plugin checks passed."
