# Ceramic Keys for Omarchy

Play keyboard clicks through your speakers while music stays in your headphones.

[Hear the 12-second demo](https://raw.githubusercontent.com/ParkerrDev/omarchy-ceramic-keys/master/demo/ceramic-keys.mp4) · [Keyboard access](#keyboard-access) · [Psyda’s original app](https://github.com/Psyda/CeramicKeys)

[![Ceramic Keys by Psyda, ported by Andrew Parker Hunt. Try A, Space and Enter at 18% volume on the system output.](docs/demo.webp)](https://raw.githubusercontent.com/ParkerrDev/omarchy-ceramic-keys/master/demo/ceramic-keys.mp4)

[Psyda](https://github.com/Psyda) created Ceramic Keys, the original recordings and the rules for choosing a sound. [Andrew Parker Hunt](https://github.com/ParkerrDev) built the Wayland player and Omarchy widget. The demo plays Psyda’s original sounds at 18% volume with a 256-frame buffer.

**Keyboard access is optional.** Joining the `input` group lets other programs running as your user read keystrokes. Review [keyboard access](#keyboard-access) before setup.

<details>
<summary><a name="install"></a><b>Install</b></summary>

On Omarchy 4.6 with Quickshell and PipeWire, review the code and run

```sh
omarchy plugin add https://github.com/ParkerrDev/omarchy-ceramic-keys.git --enable
```

Click the keyboard icon and choose **Try typing**. Press keys while the window has focus, or click **A**, **Space** and **Enter** in the popup. Escape closes the window. The test uses the default output at 18%. It saves no text and needs no keyboard permissions.

On the first try, Python 3 and curl fetch one pinned archive from Psyda’s repository. The plugin checks the SHA-256 digest of the 22 active recordings, caches only those MP3s and plays them with PipeWire’s `pw-play`. Later tries work offline. Adding the widget downloads no sounds and starts no service.

**To play across apps**, check [keyboard access](#keyboard-access) and the build requirements below. Choose **Set up system-wide sounds** and confirm in the terminal. Setup keeps existing sounds and settings. Reopen the popup and flip the switch to hear clicks as you type. The switch also controls playback at login.

<img src="docs/widget.png" width="410" alt="Typing sounds at 18 percent on the system default output">

Setup builds the player locally with Git, Rust (Cargo), a C toolchain, Clang, pkgconf and the ALSA, PipeWire and D-Bus headers. On Arch the relevant packages are `git`, `rust` or a configured `rustup`, `base-devel`, `clang`, `pkgconf`, `alsa-lib`, `pipewire`, `libpipewire` and `dbus`. The build may download Cargo dependencies. The player uses systemd user services, WirePlumber and `notify-send`. Setup uses `flock` from util-linux.

</details>

<details>
<summary><a name="controls"></a><b>Controls</b></summary>

| Action | Result |
| --- | --- |
| Right-click the keyboard icon | Turn typing sounds on or off |
| Scroll over it | Adjust only the clicks in steps of 2% |
| Click a sample key | Hear the installed pack at the selected volume and output |
| Select System default | Follow the usual audio output |
| Refresh Sound output | Find newly connected devices |

The default volume is 18%. A held key sounds once. Space has its own samples. Shift, Enter, Backspace and the keypad Enter and plus keys share a deeper set. Other keys use the letter sounds. During typing the player avoids repeating a sample when another is available in the same group.

A Bluetooth device can add noticeable delay. Choose built-in speakers or wired headphones for quicker feedback. If an output disappears the player can fall back to the system default.

</details>

<details>
<summary><a name="keyboard-access"></a><b>Keyboard access</b></summary>

The optional service needs membership in the `input` group. Check with `id -nG`. Membership lets **other programs running as your user** read input devices too. Ask your administrator about that access before enabling it. Setup never changes group membership.

While running, the service receives physical keyboard presses across apps, including password fields. It immediately reduces each press to a sound group in [keys.rs](src/keys.rs). It keeps a total count and never logs the keys or typed text. The widget reads service and audio settings. The [systemd unit](systemd/ceramickeys.service) isolates the service from the network and mounts the home directory read-only. Switch it off to stop listening.

</details>

<details>
<summary><a name="settings-and-updates"></a><b>Settings and updates</b></summary>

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
buffer = 256
stay_ready = 300

[samples."key12.mp3"]
pool = "letters"
volume = 0.8
```

Add MP3, WAV, Ogg or FLAC files under `~/.local/share/ceramickeys/pack/keyboardsounds/` and restart playback. New files default to the letter group. The available pools are `letters`, `space`, `big` and `off`. The player limits each input file to 4 MiB and holds up to 32 MiB of decoded samples. Settings and status files are limited to 64 KiB each.

To update the widget, run `omarchy plugin update io.github.parkerrdev.ceramickeys`. For a player update, run the setup script below and restart playback if it was on. Setup and removal check the player against its saved SHA-256 hash and compare the service file to the one in this repository. If an older install has no hash, stop playback and move the old `~/.local/bin/ceramickeys` aside before setup. Keep the original until you have tested the update.

```sh
~/.config/omarchy/plugins/io.github.parkerrdev.ceramickeys/setup
```

</details>

<details>
<summary><a name="removal"></a><b>Removal</b></summary>

For the widget alone, run only the second command. If you installed the system-wide player and want to remove it, run the first command before removing the widget. Removing just the widget leaves the service running if you had it on.

```sh
~/.config/omarchy/plugins/io.github.parkerrdev.ceramickeys/uninstall.sh
omarchy plugin remove io.github.parkerrdev.ceramickeys
```

You can delete the preview cache in `$XDG_CACHE_HOME/ceramickeys/` (normally `~/.cache/ceramickeys/`) at any time. The uninstaller keeps settings and user sounds. It removes an unchanged checkout of Psyda’s pack. Pass `--purge` to the uninstaller to remove settings too.

</details>

<details>
<summary><a name="credits-and-license"></a><b>Credits and license</b></summary>

The Omarchy port, [demo artwork and source code](demo/) use the [MIT license](LICENSE). Setup fetches the sound pack directly from [Psyda’s Ceramic Keys](https://github.com/Psyda/CeramicKeys/tree/ce5255759ae5ec0d1cc859444c0405b8d3ce33ae). Psyda retains the rights to the recordings you hear in the demo. The plugin ships without sample files.

Run `tests/check` for offline preview integrity tests, formatting, Clippy, Rust tests, QML lint, Omarchy validation and a setup and removal test in a disposable home. Tests also need jq, ShellCheck and Qt 6 development tools.

</details>
