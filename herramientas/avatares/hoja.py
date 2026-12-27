"""Hoja de comparación: los avatares en círculo sobre el azul de día y el de noche, a 160, 72 y 44 px, a color y en gris.

    python herramientas/avatares/hoja.py --salida salida/avatares [--pruebas] [nombres...]

Usa los maestros; con --pruebas, la prueba chica de los que aún no tienen maestro. Necesita Pillow.
"""
import argparse, os
from pathlib import Path
from PIL import Image, ImageDraw

DOCE = "gota hoja margarita planeta pez mariposa nube globo tortuga medusa rana catarina".split()
AZULES = {"dia": ((190, 232, 250), (78, 168, 224)), "noche": ((16, 42, 88), (6, 16, 42))}
LADOS = (160, 72, 44)


def redondo(foto, lado):
    """Reduce y recorta en círculo, con el borde suavizado."""
    m = Image.new('L', (lado * 4,) * 2); ImageDraw.Draw(m).ellipse((0, 0, lado * 4 - 1, lado * 4 - 1), fill=255)
    f = foto.resize((lado, lado), Image.LANCZOS).convert('RGBA'); f.putalpha(m.resize((lado, lado), Image.LANCZOS)); return f


def hoja(fotos, hueco=16):
    ancho = hueco + len(fotos) * (LADOS[0] + hueco); alto = hueco + sum(l + hueco for l in LADOS)
    total = Image.new('RGB', (ancho, alto * 4))
    for i, (arriba, abajo) in enumerate(AZULES.values()):
        for j in (0, 1):
            f = Image.new('RGB', (1, 2)); f.putpixel((0, 0), arriba); f.putpixel((0, 1), abajo); f = f.resize((ancho, alto), Image.BILINEAR)
            for k, foto in enumerate(fotos):
                x, y = hueco + k * (LADOS[0] + hueco), hueco
                for l in LADOS:
                    c = redondo(foto, l); f.paste(c, (x + (LADOS[0] - l) // 2, y), c); y += l + hueco
            total.paste(f.convert('L') if j else f, (0, (i * 2 + j) * alto))
    return total


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('nombres', nargs='*', default=[]); p.add_argument('--pruebas', action='store_true')
    p.add_argument('--salida', default=os.environ.get('BURBUJA_AVATARES', 'salida/avatares')); o = p.parse_args(); d = Path(o.salida)
    fotos, van = [], []
    for n in o.nombres or DOCE:
        for c in ('maestros', 'pruebas')[:1 + o.pruebas]:
            if (d / c / f'{n}.png').exists(): fotos.append(Image.open(d / c / f'{n}.png').convert('RGB')); van.append(n); break
    if not fotos: raise SystemExit(f'No hay avatares en {d}')
    hoja(fotos).save(d / 'hoja.png'); print('hoja.png:', ', '.join(van))
