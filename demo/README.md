# Ceramic Keys film

[Play the demo](ceramic-keys.mp4). The middle shot is the Omarchy widget running at normal speed in a test bar. Its two outputs are virtual PipeWire sinks. The player, volume changes and sample clicks are real. A test service manager handles the switch so the desktop never has to listen to a keyboard for the recording.

The title and closing line are typeset animations scored with the same Porcelain samples. The waveform uses peaks from the audio track. The film contains no recordings from Psyda’s sound pack.

## Rebuild

Run from the repository root with Python 3, Pillow, NumPy, FFmpeg, Blender 5.3, URW C059 and JetBrainsMono Nerd Font. The type paths match Arch Linux. The original render and the lossless audio in the screen capture are included, so only the last three commands are needed to change the typography or edit.

```sh
python demo/sounds.py
blender -b -t 4 --factory-startup -P demo/caps.py -- "$PWD/demo/wide.png"
python demo/poster.py
python -B demo/film.py
python -B demo/loop.py
```

[The cap model](caps.py) uses a rounded skirt and a dished top. [Porcelain](sounds.py) synthesizes contact, bottoming out and rebound with a seeded noise source and six damped resonances.
