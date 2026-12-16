# Ceramic Keys film

[Play the 12-second demo](ceramic-keys.mp4). Every click comes from the Ceramic Keys player running Psyda’s pack at 18% volume, with a 256-frame buffer and the system default output.

The widget runs in an isolated Omarchy test bar. The two outputs are virtual PipeWire sinks. A test service manager handles the switch. Clicking **A**, **Space** and **Enter** runs the player’s normal preview command.

For the two animated lines, [typing.rs](typing.rs) sends timed letter, space and enter events to the player. This exercises the same sample picker and mixer used during typing without reading a keyboard. Both takes were recorded from the virtual output at 48 kHz. The edit applies a single gain to the whole film and draws the waveform from the resulting audio.

## Rebuild

The [cap model](caps.py), render and silent [widget footage](widget.mkv) are included. Rebuild the artwork and loop from the repository root with Blender 5.3, Python 3, Pillow, FFmpeg, URW C059 and JetBrainsMono Nerd Font. The font paths match Arch Linux.

```sh
blender -b -t 4 --factory-startup -P demo/caps.py -- "$PWD/demo/wide.png"
python demo/poster.py
python -B demo/loop.py
```

For the film, install NumPy and record two stereo WAV files using the output monitor of a private PipeWire session. Use the settings above and the original pack downloaded by setup. Keep raw audio outside the repository.

1. Record seven seconds for the widget take. Click A, Space, Enter, A and Space at 2.52, 3.21, 3.94, 4.66 and 5.28 seconds to match the footage.
2. In a disposable copy of the repository, append `demo/typing.rs` to `src/main.rs` and build with `cargo test --locked --bin ceramickeys --no-run`. Start a second monitor recording and run the resulting test executable with `--exact demo_typing`. Leave at least half a second of silence at the end.
3. Run `python -B demo/film.py /path/to/widget.wav /path/to/typing.wav` to export the MP4.
