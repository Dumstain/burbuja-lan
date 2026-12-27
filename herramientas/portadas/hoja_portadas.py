"""Las portadas juntas, a 300 y a 96 px de ancho, sobre el blanco de la aplicación. Python suelto, con Pillow.

    python hoja_portadas.py CARPETA        toma las que haya en CARPETA y deja CARPETA/hoja.jpg
Cada imagen es un diseño nuestro y lleva su propio nombre; debajo dice en la casilla de qué juego se usa."""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

# (archivos posibles, nombre de la imagen, casilla donde va)
TODAS = [(('jardin-de-pilares',), 'El jardín de pilares', 'casilla de Minecraft'), (('pantano-de-los-faroles',), 'El pantano de los faroles', 'casilla de Left 4 Dead 2'),
         (('warcraft-iii', 'valle'), '', 'casilla de Warcraft III'), (('blur', 'avenida'), '', 'casilla de Blur')]


def letra(tam):
    for n in ('segoeui.ttf', 'DejaVuSans.ttf'):
        try: return ImageFont.truetype(n, tam)
        except OSError: pass
    return ImageFont.load_default(tam)


d = Path(sys.argv[1]); hay = [(next(d / f'{n}.png' for n in ns if (d / f'{n}.png').exists()), t, c) for ns, t, c in TODAS if any((d / f'{n}.png').exists() for n in ns)]
hoja = Image.new('RGB', (40 + 340 * len(hay), 780), '#fbfeff'); p = ImageDraw.Draw(hoja); g, m, s = letra(18), letra(15), letra(11)
for i, (r, titulo, casilla) in enumerate(hay):
    x = 40 + 340 * i; im = Image.open(r).convert('RGB')
    hoja.paste(im.resize((300, 450), Image.LANCZOS), (x, 40)); p.text((x, 500), titulo or casilla, '#12323c', g); p.text((x, 526), casilla if titulo else '', '#54707a', m)
    hoja.paste(im.resize((96, 144), Image.LANCZOS), (x, 575)); p.text((x, 725), titulo or casilla, '#12323c', s)
hoja.save(d / 'hoja.jpg', quality=93, subsampling=0); print('hoja.jpg:', ', '.join(r.name for r, *_ in hay))
