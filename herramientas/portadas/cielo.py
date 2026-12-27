"""Cielos con nubes de verdad (se camina por dentro de ellas) para las portadas. Python suelto, con numpy y scipy.

    python cielo.py valle avenida --salida carpeta [--chico]        deja cielo-valle.npy: [512 o 1024, 2048 o 4096, 3], lineal
La fila 0 es el horizonte y la última el cenit; la columna 0 mira a -180 grados y la de en medio hacia +Y, como la cámara de las portadas.
"""
import argparse, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates, zoom


def lineal(c):
    s = np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)]) / 255
    return np.where(s <= .04045, s / 12.92, ((s + .055) / 1.055)**2.4)


# sol: rumbo y altura en grados (0 es el frente, 90 la derecha); abajo: luz que le llega a la nube desde el suelo
CIELOS = {
    'valle': dict(semilla=5, sol=(-98, 9), luz=("#ffcb92", 5.8), arriba=("#4f84d8", .46), abajo=("#41609c", .20), cubre=-.10, corre=(3., 1.),
                  aire=[(0, "#f1c592"), (4, "#dcb79c"), (10, "#96a6bf"), (22, "#5580b4"), (45, "#2c5590"), (90, "#163767")], bruma=("#d9b699", 46.)),
    'avenida': dict(semilla=12, sol=(24, 3), luz=("#ff6a9c", .75), arriba=("#2c4c9a", .10), abajo=("#5b3a9c", .085), cubre=-.02, corre=(7., 4.),
                    aire=[(0, "#a8527e"), (4, "#5f3f86"), (10, "#2c3476"), (22, "#16245a"), (45, "#0b1538"), (90, "#060b22")], bruma=("#5a3a78", 20.)),
}


def volumen(semilla, n=96, lomo=2.9):
    """Ruido que se repite sin costura, con más peso en lo grande."""
    k = np.fft.fftfreq(n) * n; K = np.sqrt(k[:, None, None]**2 + k[None, :, None]**2 + k[None, None, :]**2); K[0, 0, 0] = 1
    f = np.fft.fftn(np.random.default_rng(semilla).normal(size=(n,) * 3)) * K**(-lomo / 2 - .35) * (K > 1.5); f[0, 0, 0] = 0
    v = np.fft.ifftn(f).real; return (v / v.std()).astype(np.float32)


class Nubes:
    BASE, ALTO = 1.5, 2.3        # kilómetros
    def __init__(s, c): s.a, s.b, s.c = volumen(c['semilla']), volumen(c['semilla'] + 1, lomo=2.2), c

    def __call__(s, x, y, z, fino=True):
        h = (z - s.BASE) / s.ALTO; q = lambda v, l: map_coordinates(v, [(x + s.c['corre'][0]) * 96 / l, (y + s.c['corre'][1]) * 96 / l, z * 96 / l], order=1, mode='grid-wrap', prefilter=False)
        n = .60 * q(s.a, 17.)
        n = n - .28 * np.abs(q(s.b, 6.1)) + .20 * (1 if fino else 0) * (.55 - np.abs(q(s.b, 2.3)))
        if fino: n = n + .11 * (.55 - np.abs(q(s.b, .83))) + .05 * q(s.a, .47)
        return np.clip((n + s.c['cubre'] - .95 * np.clip(h, 0, 1)**1.4) * 2.4, 0, 1) * np.clip(h / .07, 0, 1) * (h < 1)


def rayos(c, nubes, az, al, pasos):
    """Luz que llega por cada dirección (radianes)."""
    d = np.stack([np.sin(az) * np.cos(al), np.cos(az) * np.cos(al), np.sin(al)]).astype(np.float32); g = np.degrees(al)
    p = [q[0] for q in c['aire']]; v = np.array([lineal(q[1]) for q in c['aire']]); fondo = np.stack([np.interp(g, p, v[:, i]) for i in range(3)], -1)
    a, b = np.radians(c['sol']); sol = np.array([np.sin(a) * np.cos(b), np.cos(a) * np.cos(b), np.sin(b)]); mu = np.tensordot(sol, d, 1)
    luz, arriba, abajo = [lineal(k) * f for k, f in (c['luz'], c['arriba'], c['abajo'])]; bruma, lejos = lineal(c['bruma'][0]), c['bruma'][1]
    fondo = fondo + (.10 * np.exp((mu - 1) * 9) + .16 * np.exp((mu - 1) * 60))[..., None] * luz
    hg = lambda k: (1 - k * k) / (1 + k * k - 2 * k * mu)**1.5; fase = .30 + .10 * hg(.72) + .22 * hg(-.15)
    sen = np.maximum(d[2], .03); ini, fin = Nubes.BASE / sen, (Nubes.BASE + Nubes.ALTO) / sen; paso = (fin - ini) / pasos
    pasa = np.ones(mu.shape, np.float32); suma = np.zeros(mu.shape + (3,), np.float32); donde = np.zeros(mu.shape, np.float32)
    corre = np.random.default_rng(1).random(mu.shape)
    for i in range(pasos):
        t = ini + paso * (i + corre); P = d * t; r = nubes(*P)
        va = (r > .002) & (pasa > .01)
        if not va.any(): continue
        Q = P[:, va]; hondo = np.zeros(va.sum(), np.float32); antes = 0
        for l in (.07, .18, .40, .85, 1.7):
            hondo += nubes(*(Q + sol[:, None] * l), fino=l < .5) * (l - antes); antes = l
        h = np.clip((Q[2] - Nubes.BASE) / Nubes.ALTO, 0, 1)
        directa = (.75 * np.exp(-5.5 * hondo) + .25 * np.exp(-1.3 * hondo)) * (1 - .55 * np.exp(-7 * r[va])) * fase[va]
        col = directa[:, None] * luz + (arriba * (.35 + .65 * h[:, None]) + abajo * (1 - h[:, None])**2)
        lejania = np.exp(-t[va] / lejos)[:, None]; col = col * lejania + bruma * (1 - lejania)
        tapa = 1 - np.exp(-r[va] * np.minimum(paso[va], .35) * 7.5); suma[va] += (pasa[va] * tapa)[:, None] * col; pasa[va] *= 1 - tapa
    borde = np.clip(g / 2.2, 0, 1)[..., None]; pasa = pasa[..., None]; return suma * borde + fondo * (1 - borde * (1 - pasa))


def tomar(c, nubes, az, al, pasos):
    trozos = np.array_split(np.arange(len(al)), max(1, len(al) // 12))
    with ThreadPoolExecutor(5) as e: return np.concatenate(list(e.map(lambda i: rayos(c, nubes, *np.meshgrid(az, al[i]), pasos), trozos))).astype(np.float32)


def hacer(nombre, chico=False):
    c = CIELOS[nombre]; nubes = Nubes(c); alto = 512 if chico else 1024; ancho = 4 * alto
    ang = lambda n, a, b: np.radians(a + (np.arange(n) + .5) / n * (b - a))
    todo = tomar(c, nubes, ang(ancho // 8, -180, 180), ang(alto // 8, 0, 90), 30); todo = np.clip(zoom(todo, (8, 8, 1), order=1, mode='nearest', grid_mode=True), 0, None)
    i, j = ancho // 2 - ancho // 10, ancho // 2 + ancho // 10; k = int(alto * .56)      # lo que ve la cámara va con todo el detalle: 72 grados de lado y 50 de alto
    fino = tomar(c, nubes, ang(ancho, -180, 180)[i:j], ang(alto, 0, 90)[:k], 64)
    fino = gaussian_filter(fino, (alto / 1500, alto / 1500, 0), mode='nearest')      # se lleva el grano de caminar a pasos
    p = np.minimum(np.minimum(np.arange(j - i), np.arange(j - i)[::-1]) / 60, 1)[None, :, None] * np.minimum(np.arange(k)[::-1] / 60, 1)[:, None, None]
    todo[:k, i:j] = todo[:k, i:j] * (1 - p) + fino * p; return todo


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0]); p.add_argument('cuales', nargs='+', choices=CIELOS); p.add_argument('--salida', default='salida/portadas'); p.add_argument('--chico', action='store_true')
    o = p.parse_args(); d = Path(o.salida); d.mkdir(parents=True, exist_ok=True)
    for n in o.cuales: t = time.time(); np.save(d / f'cielo-{n}.npy', hacer(n, o.chico).astype(np.float16)); print(f'cielo-{n}.npy: {time.time() - t:.0f} s')
