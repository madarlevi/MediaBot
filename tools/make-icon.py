"""Original MediaBot icon: a small robot whose face is a clapperboard."""
from PIL import Image, ImageDraw
S=1024; im=Image.new("RGBA",(S,S),(0,0,0,0)); d=ImageDraw.Draw(im)
d.rounded_rectangle((40,40,984,984),200,fill=(38,52,63,255))
d.line((512,250,512,170),fill=(255,186,31,255),width=34); d.ellipse((462,96,562,196),fill=(255,186,31,255))
d.rounded_rectangle((170,250,854,400),50,fill=(236,240,242,255))
for i in range(5):
    x=190+i*150; d.polygon([(x+60,250),(x+135,250),(x+75,400),(x,400)],fill=(38,52,63,255))
d.rounded_rectangle((170,430,854,850),70,fill=(74,146,196,255))
for x in (350,674): d.ellipse((x-75,540,x+75,690),fill=(236,240,242,255)); d.ellipse((x-32,583,x+32,647),fill=(38,52,63,255))
d.rounded_rectangle((400,745,624,785),20,fill=(255,186,31,255))
im.resize((512, 512), Image.LANCZOS).save("assets/icon.png")
