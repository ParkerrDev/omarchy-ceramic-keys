"""Cut the real player and widget monitor recordings at normal speed."""
import sys
import subprocess as sp
from tempfile import TemporaryDirectory
from pathlib import Path
import wave
from bisect import bisect_right
import numpy as np
from PIL import Image, ImageDraw
from poster import font, mono, base, ink, blue, paper, mark

fps=30
rate=48000
w=1080
source=base/'widget.mkv'
n=rate//fps
intro=84
panel=180
finish=96
count=intro+panel+finish
mix=np.zeros((count*n,2),np.float32)
def decode(path):
    return np.frombuffer(sp.check_output(['ffmpeg','-v','error','-i',path,'-f','f32le','-ar','48000','-ac','2','-']),'<f4').reshape(-1,2)

# Both card lines come from a single performance of typing.rs.
# Align each line on its first transient to remove recorder startup latency.
name='Ceramic Keys'
ticks=[2,7,10,14,17,22,26,32,39,43,47,53]
sample='hello omarchy\n'
ending=[intro+panel+x for x in (4,8,11,14,17,21,29,34,37,41,46,50,54,62)]
offset=18
widget,typing=map(decode,sys.argv[1:])
mix[intro*n:(intro+panel)*n]=widget[offset*n:(offset+panel)*n]
hits=np.flatnonzero(np.max(np.abs(typing),axis=1)>.001)
starts=hits[np.r_[True,np.diff(hits)>rate*.8]]
if len(starts)!=2:
    raise ValueError("Expected two lines of typing with a pause between them")
for first,tick in zip(starts,(ticks[0],ending[0]),strict=True):
    take=typing[first-96:first+int(rate*2.55)]
    at=tick*n-96
    mix[at:at+len(take)]=take
# One mastering gain leaves the relative levels of every click intact.
mix*=.88/np.max(np.abs(mix))
levels=np.max(np.abs(mix.reshape(-1,960,2)),axis=(1,2))
back=Image.open(base/'wide.png').convert('RGB').crop((1060,0,2400,1340)).resize((1080,1080),Image.Resampling.LANCZOS)
title=font(116)
italic=font(116,'Italic')
tag=mono(32)
sub=mono(35)
endfont=font(118)
def waveform(d,t,y,color):
    for k in range(90):
        place=round(t*50/fps)-89+k
        strength=levels[place] if 0<=place<len(levels) else 0
        half=round(2+45*strength**.65)
        x=95+k*10
        d.rounded_rectangle((x,y-half,x+5,y+half),radius=3,fill=color)
def draw(f,stream):
    if f<intro:
        im=back.copy()
        d=ImageDraw.Draw(im)
        typed=name[:bisect_right(ticks,f)]
        x=round((1080-title.getlength("Ceramic ")-italic.getlength("Keys"))/2)
        for word,face in [(typed[:8],title),(typed[8:],italic)]:
            d.text((x,162),word,fill=ink,font=face,anchor='ls')
            x+=face.getlength(word)
        if f<61:
            d.rectangle((x+7,74,x+12,177),fill=blue)
        mark(d,197,977,7,blue)
        d.text((286,977),'TYPING SOUNDS FOR OMARCHY',font=sub,fill=ink,anchor='lm')
    elif f<intro+panel:
        raw=stream.read(720*720*3)
        card=Image.frombytes('RGB',(720,720),raw).resize((900,900),Image.Resampling.LANCZOS)
        im=Image.new("RGB",(w,w),card.getpixel((2,890)))
        im.paste(card,(90,0))
        d=ImageDraw.Draw(im)
        d.rectangle((0,0,89,59),fill=card.getpixel((2,1)))
        d.rectangle((990,0,w,59),fill=card.getpixel((2,1)))
        waveform(d,f,927,'#9cc9ff')
        caption="Psyda’s original sounds"
        d.text((540,1010),caption,font=mono(43),fill=paper,anchor='mm')
    else:
        im=Image.new('RGB',(w,w),ink)
        d=ImageDraw.Draw(im)
        mark(d,476,194,14,paper)
        text=sample[:bisect_right(ending,f)].strip('\n')
        x=round((1080-endfont.getlength("hello omarchy"))/2)
        d.text((x,446),text,font=endfont,fill=paper,anchor='ls')
        if f<ending[-1]:
            x+=endfont.getlength(text)+8
            d.rectangle((x,363,x+5,457),fill='#add2ff')
        waveform(d,f,582,'#add2ff')
        d.text((540,778),'Ceramic Keys by Psyda',font=font(62),fill=paper,anchor='mm')
        d.text((540,862),'Omarchy port by Andrew Parker Hunt',font=sub,fill='#c4dcff',anchor='mm')
    return im

with TemporaryDirectory() as folder:
    audio=Path(folder)/'track.wav'
    with wave.open(str(audio),'wb') as wav:
        wav.setparams((2,2,rate,0,'NONE',''))
        wav.writeframes((mix*32767).astype('<i2').tobytes())
    read=sp.Popen(['ffmpeg','-v','error','-ss',str(offset/fps),'-i',source,'-frames:v',str(panel),
        '-an','-pix_fmt','rgb24','-f','rawvideo','-'],stdout=sp.PIPE)
    write=sp.Popen(['ffmpeg','-y','-v','error','-f','rawvideo','-s','1080x1080','-pix_fmt','rgb24',
        '-r','30','-i','-','-i',audio,'-c:v','libx264','-threads','3','-crf','15','-pix_fmt','yuv420p',
        '-c:a','aac','-b:a','192k','-movflags','+faststart',base/'ceramic-keys.mp4'],stdin=sp.PIPE)
    for f in range(count):
        write.stdin.write(draw(f,read.stdout).tobytes())
    write.stdin.close()
    assert read.wait()==0 and write.wait()==0
