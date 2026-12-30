"""Rebuild the native alpha masks and multi-resolution Windows icon from the SVG set.
Run with Python and Pillow. The SVG paths use absolute M, L, Q and C commands.
"""
import struct
from pathlib import Path
from xml.etree import ElementTree as ET
from PIL import Image,ImageDraw
p=Path(__file__).resolve().parent
def stroke(size,path,width):
    scale=size/24
    canvas=Image.new('L',(size,size))
    pen=ImageDraw.Draw(canvas)
    coords=iter(path.split())
    pt=lambda:(float(next(coords)),float(next(coords)))
    lerp=lambda a,b,t:tuple(x*(1-t)+y*t for x,y in zip(a,b))
    line=[]
    r=width*scale/2
    def flush():
        pts=[(round(x*scale),round(y*scale)) for x,y in line]
        pen.line(pts,255,round(r*2),joint='curve')
        for x,y in pts:
            pen.ellipse((x-r,y-r,x+r,y+r),fill=255)
    for cmd in coords:
        if cmd=='M':
            if line:flush()
            line=[pt()]
        elif cmd=='L':line.append(pt())
        else:
            controls=[line[-1]]+[pt() for _ in range({'Q':2,'C':3}[cmd])]
            for i in range(1,33):
                row=controls
                while len(row)>1:row=[lerp(a,b,i/32) for a,b in zip(row,row[1:])]
                line.append(row[0])
    flush()
    return canvas

for svg in p.glob('*.svg'):
    path=ET.parse(svg).getroot().find('{*}path')
    d=path.attrib['d']
    width=float(path.attrib['stroke-width'])
    if svg.stem=='swar':
        logo=d
    else:
        svg.with_suffix('.mask').write_bytes(stroke(576,d,width).resize((72,72),Image.Resampling.LANCZOS).tobytes())
frames=[]
img=Image.new('RGBA',(384,384))
for y in range(384):
    for x in range(384):
        t=min(1,(y+.6*x)/520)
        img.putpixel((x,y),tuple(round(a*(1-t)+b*t) for a,b in zip((85,201,255),(75,73,204)))+(255,))
mask=Image.new("L",img.size)
ImageDraw.Draw(mask).rounded_rectangle((8,8,376,376),radius=96,fill=255)
img.putalpha(mask)
img.paste((255,255,255,255),(0,0,384,384),stroke(384,logo,3.1))
for n in [16,20,24,32,36,40,48,54,64,72,96,128]:
    b=img.resize((n,n),Image.Resampling.LANCZOS).transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes('raw','BGRA')
    frames.append((n,struct.pack('<IiiHHIIiiII',40,n,n*2,1,32,0,len(b),0,0,0,0)+b+bytes(((n+31)//32)*4*n)))
index=struct.pack('<HHH',0,1,len(frames))
offset=6+len(frames)*16
for n,b in frames:
    index+=struct.pack('<BBBBHHII',n,n,0,0,1,32,len(b),offset)
    offset+=len(b)
(p.parent/'Swar.ico').write_bytes(index+b''.join(b for n,b in frames))
