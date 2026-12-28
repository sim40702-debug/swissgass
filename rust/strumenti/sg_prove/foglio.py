# Affianca piu' immagini: foglio.py uscita colonne larghezza file...
import sys
from PIL import Image
u, c, l = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
im = [Image.open(x).convert("RGB") for x in sys.argv[4:]]
a = int(l * im[0].height / im[0].width)
m = Image.new("RGB", (l * c, a * ((len(im) + c - 1) // c)))
for k, i in enumerate(im):
    m.paste(i.resize((l, a), Image.LANCZOS), (k % c * l, k // c * a))
m.save(u, quality=90)
