"""El vaho de las burbujas de «Lo demás lo hace Burbuja»: neblina clara y gotitas condensadas en la cara de adentro del vidrio.

Uso: python -B herramientas/arte/vaho.py        (necesita numpy y Pillow; deja pagina/src/arte/vaho.webp)
"""
from pathlib import Path

import numpy as np
from PIL import Image

LADO, FINO = 384, 3     # px de la imagen y cuántas veces más grande se dibuja
SALE = Path(__file__).resolve().parents[2] / "pagina/src/arte/vaho.webp"


def suave(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def main():
    azar, n = np.random.default_rng(11), LADO * FINO
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n * 2 - 1
    lejos = np.hypot(x, y)

    # La neblina: pareja en medio, donde va el trámite, y rala y dispareja hacia la orilla.
    nube = np.zeros((n, n), np.float32)
    for celdas, peso in ((5, .5), (11, .3), (23, .2)):
        chica = Image.fromarray((azar.random((celdas, celdas)) * 255).astype(np.uint8))
        nube += np.asarray(chica.resize((n, n), Image.BICUBIC), np.float32) / 255 * peso
    alfa = .94 * (1 - suave(.56, 1.06, lejos + (nube - .5) * .42))
    color = np.stack([np.full_like(alfa, v) for v in (.945, .985, .995)], -1)

    # Las gotas: muchas muy chicas y pocas grandes. En medio no hay, para no estorbar a la letra.
    puestas = []
    for intento in range(2600):
        r = .008 + .034 * azar.random() ** (7 if intento > 260 else 1.6)
        d, a = azar.random() ** .5 * .95, azar.random() * 2 * np.pi
        cx, cy = d * np.cos(a), d * np.sin(a)
        if d < .60 + r * 3 or any(np.hypot(cx - px, cy - py) < (r + pr) * 1.12 for px, py, pr in puestas):
            continue
        puestas.append((cx, cy, r))
        i0, i1, j0, j1 = [int(np.clip((v + 1) / 2 * n, 0, n)) for v in (cy - r * 1.4, cy + r * 1.4, cx - r * 1.2, cx + r * 1.2)]
        u, v = (x[i0:i1, j0:j1] - cx) / r, (y[i0:i1, j0:j1] - cy) / (r * 1.08)
        q = np.hypot(u, v)
        # Una gota voltea lo que tiene detrás: oscura arriba, clara abajo, y un brillo de la ventana.
        cubre = (1 - suave(.86, 1.04, q)) * (.30 + .62 * suave(.62, .78, d))
        luz = suave(-.7, .9, v)[..., None]
        tono = np.array([.36, .66, .80]) * (1 - luz) + np.array([.93, .99, 1.]) * luz
        tono = tono * (1 - .22 * suave(.6, 1., q)[..., None])
        brillo = np.exp(-((u + .32) ** 2 + (v + .40) ** 2) * 16)[..., None]
        tono = tono + (1 - tono) * brillo
        zona = np.s_[i0:i1, j0:j1]
        c = cubre[..., None]
        color[zona] = color[zona] * (1 - c) + tono * c
        # Debajo de la gota no hay neblina: por ahí se ve el agua.
        alfa[zona] = alfa[zona] * (1 - cubre) + (.62 + .38 * brillo[..., 0]) * cubre
    alfa *= 1 - suave(.965, .99, lejos)

    pre = np.dstack([color * alfa[..., None], alfa]).reshape(LADO, FINO, LADO, FINO, 4).mean((1, 3))
    limpio = np.dstack([pre[..., :3] / np.maximum(pre[..., 3:], 1e-4), pre[..., 3]])
    Image.fromarray((np.clip(limpio, 0, 1) * 255 + .5).astype(np.uint8), "RGBA").save(SALE, quality=80, alpha_quality=80, method=6)
    print(SALE.name, SALE.stat().st_size // 1024, "KB,", len(puestas), "gotas")


main()
