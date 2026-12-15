# Ceramic Keys for Omarchy

[![Ceramic Keys for Omarchy. Three glazed keycaps with C, K and a sound wave. Original by Psyda. Omarchy port by Andrew Parker Hunt.](preview.png)](https://raw.githubusercontent.com/ParkerrDev/omarchy-ceramic-keys/master/demo/ceramic-keys.mp4)

[Hear the 14-second demo](https://raw.githubusercontent.com/ParkerrDev/omarchy-ceramic-keys/master/demo/ceramic-keys.mp4) · [Install](#install) · [Keyboard access](#keyboard-access) · [Psyda’s original app](https://github.com/Psyda/CeramicKeys)

Give your keyboard its own volume and audio output. Keep music in your headphones and play the clicks through your laptop speakers.

[Psyda](https://github.com/Psyda) created Ceramic Keys, the original recordings and the rules for choosing a sound. [Andrew Parker Hunt](https://github.com/ParkerrDev) built the Wayland player and Omarchy widget. The demo uses **Porcelain**, a second set made for this plugin.

## Install

On Omarchy 4.6 with Quickshell and PipeWire, review the code and run

```sh
omarchy plugin add https://github.com/ParkerrDev/omarchy-ceramic-keys.git --enable
```

Click the keyboard icon in the bar. Press **A**, **Space** or **Enter** in the popup to try Porcelain. This uses `pw-play` on the default output and requires no keyboard access.

<img src="docs/setup.png" width="360" alt="Porcelain samples and the setup button"> <img src="docs/widget.png" width="410" alt="The installed player at 48 percent with Speakers selected">

### Hear clicks as you type

1. Check [keyboard access](#keyboard-access) and the build requirements below.
2. Click **Set up Ceramic Keys**. Choose Psyda’s original pack from GitHub or the bundled Porcelain pack. Confirm in the terminal. Setup keeps existing sounds and settings.
3. Reopen the popup and flip the switch. It controls playback now and at login. You can still audition samples while the switch is off.

Setup builds the player locally with Git, Rust (Cargo), a C toolchain, Clang, pkgconf and the ALSA, PipeWire and D-Bus headers. On Arch the relevant packages are `git`, `rust` or a configured `rustup`, `base-devel`, `clang`, `pkgconf`, `alsa-lib`, `pipewire`, `libpipewire` and `dbus`. The build may download Cargo dependencies. The player uses systemd user services, WirePlumber and `notify-send`.

## Controls

| Action | Result |
| --- | --- |
| Right-click the keyboard icon | Turn typing sounds on or off |
| Scroll over it | Adjust only the clicks in steps of 2% |
| Click a sample key | Hear the installed pack at the selected volume and output |
| Select System default | Follow the usual audio output |
| Refresh Sound output | Find newly connected devices |

The default volume is 18%. A held key sounds once. Space has its own samples. Shift, Enter, Backspace and the keypad Enter and plus keys share a deeper set. Other keys use the letter sounds. During typing the player avoids repeating a sample when another is available in the same group.

A Bluetooth device can add noticeable delay. Choose built-in speakers or wired headphones for quicker feedback. If an output disappears the player can fall back to the system default.

## Keyboard access

The optional service needs membership in the `input` group. Check with `id -nG`. Membership lets **other programs running as your user** read input devices too. Ask your administrator about that access before enabling it. Setup never changes group membership.

While running, the service receives physical keyboard presses across apps, including password fields. It immediately reduces each press to a sound group in [keys.rs](src/keys.rs). It keeps a total count and never logs the keys or typed text. The widget reads service and audio settings. The [systemd unit](systemd/ceramickeys.service) isolates the service from the network and mounts the home directory read-only. Switch it off to stop listening.

## Settings and updates

```sh
ceramickeys status
ceramickeys volume 30
ceramickeys output
ceramickeys output default
ceramickeys preview space
ceramickeys off
```

Use `~/.config/ceramickeys/config.toml` for tuning. The player reloads edits while running. Try a buffer of 128 or 256 if the audio crackles.

```toml
volume = 0.18
buffer = 64
stay_ready = 300

[samples."key12.mp3"]
pool = "letters"
volume = 0.8
```

Add MP3, WAV, Ogg or FLAC files under `~/.local/share/ceramickeys/pack/keyboardsounds/` and restart playback. New files default to the letter group. The available pools are `letters`, `space`, `big` and `off`.

To update the widget, run `omarchy plugin update io.github.parkerrdev.ceramickeys`. For a player update, run the setup script below and restart playback if it was on. This also adds sample previews to an older installation. To change packs, stop playback and move the existing pack folder somewhere safe before running setup.

```sh
~/.config/omarchy/plugins/io.github.parkerrdev.ceramickeys/setup
```

## Removal

If you also want to remove the player, run the first command before removing the widget. Removing just the widget leaves the service running if you had it on.

```sh
~/.config/omarchy/plugins/io.github.parkerrdev.ceramickeys/uninstall.sh
omarchy plugin remove io.github.parkerrdev.ceramickeys
```

The uninstaller keeps settings and user sounds. It removes an unchanged checkout of Psyda’s pack. Porcelain stays in the data directory. Pass `--purge` to the uninstaller to remove settings too.

## Credits and license

The Omarchy port, Porcelain and the [demo artwork and source](demo/) are [MIT licensed](LICENSE). Psyda’s [original Ceramic Keys](https://github.com/Psyda/CeramicKeys) is a separate project. Choosing that pack fetches [the pinned revision](https://github.com/Psyda/CeramicKeys/tree/ce5255759ae5ec0d1cc859444c0405b8d3ce33ae) from Psyda. The recordings remain under their author’s terms and are not included here.

Run `tests/check` for formatting, Clippy, Rust tests, QML lint, Omarchy validation and a setup and removal test in a disposable home. Tests also need jq, ShellCheck and Qt 6 development tools.
