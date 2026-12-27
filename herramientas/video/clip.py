"""Hace el clip del README con el video corto de la casa: abrir la burbuja y que los amigos entren, en WebP animado y en bucle.

    python herramientas/video/clip.py casa-es.mp4 docs/imagenes/casa-es.webp [calidad]

GitHub lo reproduce solo. Tiene que pesar 3 MB o menos: si se pasa, el programa termina con error y hay que pedirle menos calidad o
menos cuadros."""

import subprocess
import sys
from pathlib import Path

from PIL import Image

ANCHO, ALTO = 820, 528
# De qué segundo a qué segundo del video, y cuántos cuadros por segundo. El video lleva 30: la mitad cae siempre en un cuadro suyo.
DE, A = 2.7, 10.5
CUADROS = 15
# Los últimos cuadros se funden con los que van antes del primero, para que el bucle no brinque.
FUNDE = 4
TOPE = 3_000_000


def cuadros(video):
    """Los del clip, y antes de ellos los que hacen falta para el fundido."""
    desde = DE - FUNDE / CUADROS
    filtro = f"fps={CUADROS},scale={ANCHO}:{ALTO}:flags=lanczos:in_color_matrix=bt709:in_range=tv"
    orden = ["ffmpeg", "-v", "error", "-ss", f"{desde:.4f}", "-i", str(video), "-t", f"{A - desde:.4f}", "-vf", filtro]
    datos = subprocess.run([*orden, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], check=True, stdout=subprocess.PIPE).stdout
    mide = ANCHO * ALTO * 3
    return [Image.frombytes("RGB", (ANCHO, ALTO), datos[i : i + mide]) for i in range(0, len(datos) - mide + 1, mide)]


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    video, sale = Path(sys.argv[1]), Path(sys.argv[2])
    calidad = int(sys.argv[3]) if len(sys.argv) == 4 else 65
    todos = cuadros(video)
    antes, clip = todos[:FUNDE], todos[FUNDE:]
    for i, previo in enumerate(antes):
        k = (i + 1) / (FUNDE + 1)
        n = len(clip) - FUNDE + i
        clip[n] = Image.blend(clip[n], previo, k * k * (3 - 2 * k))
    # Las duraciones van en milisegundos enteros: se reparten para que el total no se corra.
    marcas = [round(i * 1000 / CUADROS) for i in range(len(clip) + 1)]
    dura = [b - a for a, b in zip(marcas, marcas[1:])]
    # Cada cuadro va completo (kmax=1): al guardar solo lo que cambia quedan restos de los cuadros anteriores en los filos.
    clip[0].save(sale, save_all=True, append_images=clip[1:], duration=dura, loop=0, quality=calidad, method=6, kmax=1)
    pesa = sale.stat().st_size
    print(f"{sale}: {len(clip)} cuadros, {marcas[-1] / 1000:.2f} s, {pesa / 1e6:.2f} MB")
    if pesa > TOPE:
        sys.exit("pesa más de 3 MB")


if __name__ == "__main__":
    main()
