"""Build the silent README loop from the poster and real widget recording."""
from pathlib import Path
import subprocess
from PIL import Image

root = Path(__file__).resolve().parents[1]
cover = Image.open(root/'preview.png').convert('RGB').resize((1152,648),Image.Resampling.LANCZOS)
frames = [cover]
times = [2300]
with subprocess.Popen(['ffmpeg','-v','error','-ss','1.15','-i',root/'demo/widget.mkv',
                       '-t','5.25','-vf','fps=10,crop=632:618:44:52,scale=552:540',
                       '-pix_fmt','rgb24','-f','rawvideo','-'],stdout=subprocess.PIPE) as clip:
    while raw := clip.stdout.read(552*540*3):
        frame=cover.copy()
        frame.paste(Image.frombytes('RGB',(552,540),raw),(573,54))
        frames.append(frame)
        times.append(100)
    if clip.wait() or len(frames)<52:
        raise RuntimeError("short capture")
times[-1]=1250
frames[0].save(root/'docs/demo.webp',save_all=True,append_images=frames[1:],quality=92,method=4,duration=times,loop=0)
