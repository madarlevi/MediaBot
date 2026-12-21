"""Contact sheet: python sheet.py out.png crop(x,y,w,h|-) img..."""
import sys
from PIL import Image
o,c,*f=sys.argv[1:]; ims=[Image.open(x) for x in f]
if c!="-": x,y,w,h=map(int,c.split(",")); ims=[i.crop((x,y,x+w,y+h)) for i in ims]
s=min(1,960/ims[0].width); w,h=int(ims[0].width*s),int(ims[0].height*s); W=Image.new("RGB",(w*2,h*((len(ims)+1)//2)))
for k,i in enumerate(ims): W.paste(i.resize((w,h)),(k%2*w,k//2*h))
W.save(o)
