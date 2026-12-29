"""La pompa donde vive la cápsula que está en uso y el vaho de la que no tiene su juego. Sin Blender: solo numpy y Pillow.

    python -B herramientas/arte/capsula/pompa_y_vaho.py        deja pompa.webp y vaho.webp en crates/app/recursos/capsula

La pompa lleva los colores de las burbujas de la casa: rosa arriba, lila y celeste a los lados, verde claro abajo, y la ventana
reflejada arriba a la izquierda. El vaho encaja en el mismo cuadro que las capas de la cápsula, a tres cuartos de su tamaño (330 x 510).
"""
from pathlib import Path

import numpy as np
from PIL import Image

SALE = Path(__file__).resolve().parents[3] / "crates/app/recursos/capsula"
FINO = 3
L, R, CAMPO = .37 * np.cos(np.radians(8.)), .56, 1.36      # los mismos números que vidrio.py
AGUA = .525 * np.cos(np.radians(8.)) + .012      # donde empieza el agua, de arriba abajo: ahí ya no se empaña


def suave(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def guardar(nombre, color, alfa, calidad):
    """Se dibuja al triple y se promedia con el color ya multiplicado, para que no nazcan orillas."""
    h, w = alfa.shape[0] // FINO, alfa.shape[1] // FINO
    pre = np.dstack([color * alfa[..., None], alfa]).reshape(h, FINO, w, FINO, 4).mean((1, 3))
    a = pre[..., 3:]
    limpio = np.where(a > .004, pre[..., :3] / np.maximum(a, 1e-4), color.reshape(h, FINO, w, FINO, 3).mean((1, 3)))
    f = SALE / nombre
    Image.fromarray((np.clip(np.dstack([limpio, a]), 0, 1) * 255 + .5).astype(np.uint8), "RGBA").save(f, quality=calidad, alpha_quality=100, method=6)
    print(nombre, w, "x", h, round(f.stat().st_size / 1000, 1), "KB")


def pompa(lado=400):
    n = lado * FINO; y, x = np.mgrid[0:n, 0:n].astype(np.float32); x, y = (x + .5) / n * 2 - 1, (y + .5) / n * 2 - 1
    x, y = x * 1.02, y * 1.02; r = np.hypot(x, y); g = np.degrees(np.arctan2(-y, x)) % 360; dentro = 1 - suave(1 - 1.6 / lado, 1 + 1.6 / lado, r)
    paradas = [(0, "#86ccfb"), (40, "#aeb6ff"), (75, "#dfb4f1"), (105, "#ecb9e6"), (140, "#aeb6ff"), (180, "#74c6f8"), (215, "#79dcea"), (250, "#a6ebd4"), (285, "#c8f0c2"), (320, "#98e6dc"), (360, "#86ccfb")]
    c = lambda h: [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    # La película delgada: el color se corre un poco hacia la orilla, y ondea.
    vira = (g + 26 * np.sin(np.radians(g * 2 + 40)) + 60 * suave(.80, 1, r) - 20) % 360
    color = np.stack([np.interp(vira, [p for p, _ in paradas], [c(h)[k] for _, h in paradas]) for k in range(3)], -1)
    color = color * suave(.35, .92, r)[..., None] + np.array([.74, .92, 1.]) * (1 - suave(.35, .92, r))[..., None]; alfa = .085 + .10 * suave(.30, .86, r) + .52 * suave(.70, .985, r)**1.5
    luz = np.exp(-((r - .905) / .030)**2) * .42      # el aro claro de adentro
    color = color * (1 - luz[..., None]) + luz[..., None]; alfa = np.maximum(alfa, luz * .75)
    # La ventana, doblada por la esfera: un cuadro de bordes suaves arriba a la izquierda, y su eco abajo a la derecha.
    for a0, a1, r0, r1, f in ((112, 158, .60, .86, .60), (300, 328, .74, .86, .34)):
        medio, ancho = (a0 + a1) / 2, (a1 - a0) / 2; u = np.abs((g - medio + 180) % 360 - 180) / ancho; v = np.abs(r - (r0 + r1) / 2) / ((r1 - r0) / 2)
        caja = (np.clip(u, 0, 9)**3.2 + np.clip(v, 0, 9)**3.2)**(1 / 3.2); m = (1 - suave(.93, 1.05, caja)) * f * (.62 + .38 * np.clip((r - r0) / (r1 - r0), 0, 1))
        k = (m / np.maximum(alfa + (1 - alfa) * m, 1e-4))[..., None]; color = color * (1 - k) + np.array([.72, .935, 1.]) * k; alfa = alfa + (1 - alfa) * m
    filo = np.exp(-((r - .990) / .0070)**2); color = color * (1 - filo[..., None] * .62) + np.array([.56, .80, .96]) * filo[..., None] * .62; alfa = np.maximum(alfa, filo * .86)
    guardar("pompa.webp", color, alfa * dentro, 84)


def vaho():
    ancho, alto = 330, 510; w, h = ancho * FINO, alto * FINO; azar = np.random.default_rng(23)
    u = w / CAMPO; x, y = np.meshgrid((np.arange(w, dtype=np.float32) + .5 - w / 2) / u, (np.arange(h, dtype=np.float32) + .5 - h / 2) / u)
    adentro = (R - .052) - np.hypot(x, np.clip(np.abs(y) - L, 0, None))      # cuánto falta para tocar la pared
    nube = np.zeros((h, w), np.float32)
    for celdas, peso in ((4, .40), (9, .34), (21, .26)):
        chica = Image.fromarray((azar.random((round(celdas * 1.55), celdas)) * 255).astype(np.uint8)); nube += np.asarray(chica.resize((w, h), Image.BICUBIC), np.float32) / 255 * peso
    # Más cerrado abajo, donde está el agua fría, y ralo arriba: así se condensa de verdad.
    alfa = (.60 + .26 * suave(-.75, .25, y) + .34 * (nube - .5)) * suave(-.004, .085, adentro) * suave(AGUA + .012, AGUA - .012, y)
    color = np.stack([np.full_like(alfa, v) for v in (.925, .972, .990)], -1); color -= (.05 * (1 - suave(.0, .16, adentro)))[..., None] * np.array([1.1, .5, .3])
    puestas = []
    for intento in range(1500):
        t = .0085 + .026 * azar.random()**(4.2 if intento > 200 else 1.5); cx, cy = azar.uniform(-R, R), azar.uniform(-R - L, R + L)
        if (R - .06) - np.hypot(cx, max(abs(cy) - L, 0)) < t * .4 or cy > AGUA - t * 1.7 or any(np.hypot(cx - px, cy - py) < (t + pt) * 1.10 for px, py, pt in puestas): continue
        puestas.append((cx, cy, t)); cae = 1.10 + .5 * max(0, t - .018) / .014      # las grandes se cuelgan
        i0, i1 = (int(np.clip((v * u) + h / 2, 0, h)) for v in (cy - t * 1.5, cy + t * 1.8)); j0, j1 = (int(np.clip((v * u) + w / 2, 0, w)) for v in (cx - t * 1.3, cx + t * 1.3))
        a, b = (x[i0:i1, j0:j1] - cx) / t, (y[i0:i1, j0:j1] - cy) / (t * cae); q = np.hypot(a * (1 + .16 * np.clip(-b, 0, 1)), b); cubre = 1 - suave(.84, 1.06, q)
        # Una gota voltea lo que tiene detrás: oscura arriba, clara abajo, y el brillo de la ventana.
        luz = suave(-.7, .9, b)[..., None]; tono = np.array([.44, .70, .82]) * (1 - luz) + np.array([.95, .995, 1.]) * luz; tono = tono * (1 - .20 * suave(.6, 1., q)[..., None])
        brillo = np.exp(-((a + .32)**2 + (b + .40)**2) * 15)[..., None]; tono = tono + (1 - tono) * brillo; zona = np.s_[i0:i1, j0:j1]; k = cubre[..., None]
        color[zona] = color[zona] * (1 - k) + tono * k; alfa[zona] = alfa[zona] * (1 - cubre) + (.46 + .5 * brillo[..., 0]) * cubre
    guardar("vaho.webp", color, np.clip(alfa, 0, .93) * (adentro > 0), 58); print(len(puestas), "gotas")


if __name__ == "__main__":
    SALE.mkdir(exist_ok=True); pompa(); vaho()
