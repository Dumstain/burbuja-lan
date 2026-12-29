"""Los objetos que acompañan a la cápsula: el servidor, la carpeta, el globo y la ventana de la serie de la casa. Al servidor y a la
carpeta se les quita el verde: junto al vidrio de la cápsula tiraba a juguete. Sin Blender: solo numpy y Pillow.

    python -B herramientas/arte/capsula/objetos_chicos.py        lee origen/ y los deja en crates/app/recursos/capsula
"""
from pathlib import Path

import numpy as np
from PIL import Image

AQUI = Path(__file__).resolve().parent
SALE = AQUI.parents[2] / "crates/app/recursos/capsula"


def suave(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def a_hsv(c):
    m, n = c.max(-1), c.min(-1); d = np.maximum(m - n, 1e-6); r, g, b = np.moveaxis(c, -1, 0)
    h = np.where(m == r, (g - b) / d % 6, np.where(m == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    return h, np.where(m > 0, (m - n) / np.maximum(m, 1e-6), 0), m


def de_hsv(h, s, v):
    k = lambda n: (n + h / 60) % 6
    f = lambda n: v - v * s * np.clip(np.minimum(k(n), 4 - k(n)), 0, 1)
    return np.stack([f(5), f(3), f(1)], -1)


def azula(a):
    """Lo que va de amarillo verdoso a turquesa se recorre hacia el azul; las luces ámbar se quedan."""
    h, s, v = a_hsv(a[..., :3]); es = suave(62, 84, h) * (1 - suave(176, 190, h)); nuevo = np.where(h < 186, 201 - (186 - np.clip(h, 84, 186)) * .16, h)
    h = h * (1 - es) + nuevo * es; s = s * (1 - .10 * es); v = v * (1 + .10 * es)
    return np.dstack([np.clip(de_hsv(h, s, v), 0, 1), a[..., 3]])


if __name__ == "__main__":
    for nombre, hacer, calidad in (("servidor", azula, 86), ("carpeta", azula, 88), ("globo", None, 88), ("ventana", None, 88)):
        a = np.asarray(Image.open(AQUI / "origen" / f"{nombre}.webp").convert("RGBA")).astype(np.float32) / 255
        if hacer: a = hacer(a)
        i = Image.fromarray(np.uint8(np.round(a * 255)), "RGBA")
        if nombre == "servidor": i = i.crop(i.getchannel("A").point(lambda v: 255 * (v > 6)).getbbox()); i = i.resize((264, round(i.height * 264 / i.width)), Image.LANCZOS)
        f = SALE / f"{nombre}.webp"; i.save(f, quality=calidad, alpha_quality=100, method=6); print(f.name, *i.size, round(f.stat().st_size / 1000, 1), "KB")
