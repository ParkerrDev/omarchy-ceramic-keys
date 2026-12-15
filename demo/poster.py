"""Typeset the marketplace artwork over the original Cycles render."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

base=Path(__file__).resolve().parent
blue='#0d3476'
ink='#102353'
paper='#f1f5ff'
def font(size, style='Roman'):
    return ImageFont.truetype('/usr/share/fonts/gsfonts/C059-'+style+'.otf',size)
def mono(size):
    return ImageFont.truetype('/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf',size)
def mark(d,x,y,u,fill):
    for i,h in enumerate([2,5,8,4,2]):
        a=x+i*2*u
        d.rounded_rectangle([a,y-h*u/2,a+u,y+h*u/2],radius=u/2,fill=fill)
if __name__=='__main__':
    im=Image.open(base/'wide.png').convert('RGB')
    d=ImageDraw.Draw(im)
    mark(d,176,266,10,blue)
    d.text((300,266),'TYPING SOUNDS FOR OMARCHY',font=mono(41),fill=blue,anchor='lm')
    d.text((154,654),'Ceramic',font=font(246),fill=ink,anchor='ls')
    d.text((154,892),'Keys',font=font(246,'Italic'),fill=ink,anchor='ls')
    d.text((178,1110),'Original by Psyda',font=mono(40),fill=ink,anchor='ls')
    d.text((178,1171),'Omarchy port by Andrew Parker Hunt',font=mono(40),fill=ink,anchor='ls')
    im.save(base.parent/'preview.png',optimize=True)
