"""Junta la música del trailer con los sonidos de la aplicación.

    python herramientas/video/mezclar.py MUSICA.wav CARPETA_DE_SONIDOS TRAILER.sonidos.json SALIDA.wav

La lista dice qué sonó y en qué segundo: [{"segundo": 17.14, "sonido": "inflar"}, ...]. La música baja un poco debajo de cada
sonido y vuelve sola. Sale a -16 LUFS y sin pasar de -1.5 dBFS de pico real, y se comprueba con ffmpeg: si no se cumple, el
programa termina con error."""

import json
import re
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from sonidos import sonoridad  # noqa: E402

RITMO = 48_000
SONORIDAD = -16.0
TOPE = -1.5
# Lo que se aparta del tope al limitar: el pico real entre muestras queda un poco más alto que el de las muestras.
HOLGURA = 0.3
# Sonoridad de cada uno (LUFS, los 400 ms más fuertes), con la música en su nivel. Los que marcan un golpe del guion van más arriba.
FUERZA = {
    "inflar": -12.0,
    "jugar": -12.0,
    "zambullida": -12.0,
    "superficie": -12.0,
    "entrar": -13.0,
    "salir": -14.0,
    "invitacion": -14.0,
    "listo": -14.0,
    "toque": -16.0,
    "mensaje": -16.0,
    "error": -17.0,
    "reventar": -17.0,
    "despertar": -19.0,
    "hoja": -20.0,
    "gota": -20.0,
    "cambio": -20.0,
    "cambio-apagado": -20.0,
}
# Lo más que baja la música, y qué tan rápido baja y vuelve.
AGACHA = 2.5
BAJA, SUBE = 0.03, 0.35


def leer(ruta):
    with wave.open(str(ruta), "rb") as w:
        canales, ancho, ritmo, cuantas = w.getparams()[:4]
        datos = w.readframes(cuantas)
    if ritmo != RITMO or canales not in (1, 2) or ancho not in (2, 3):
        sys.exit(f"{ruta}: hace falta un WAV de 48 kHz, de 16 o 24 bits, de uno o dos canales")
    if ancho == 2:
        x = np.frombuffer(datos, "<i2") / 2.0**15
    else:
        b = np.frombuffer(datos, np.uint8).reshape(-1, 3)
        # Los tres bytes van en la parte alta de un entero de 32 bits, para que el signo salga bien.
        x = np.zeros((len(b), 4), np.uint8)
        x[:, 1:] = b
        x = x.reshape(-1).view("<i4") / 2.0**31
    x = x.reshape(-1, canales)
    return np.repeat(x, 2, axis=1) if canales == 1 else x


def guardar(ruta, x):
    entero = np.round(np.clip(x, -1.0, 1.0) * (2**31 - 256)).astype("<i4")
    datos = entero.reshape(-1, 1).view(np.uint8)[:, 1:].tobytes()
    with wave.open(str(ruta), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(3)
        w.setframerate(RITMO)
        w.writeframes(datos)


def medir(ruta):
    """Sonoridad integrada (LUFS) y pico real (dBFS), según ffmpeg."""
    orden = ["ffmpeg", "-hide_banner", "-nostats", "-i", str(ruta), "-af", "ebur128=peak=true", "-f", "null", "-"]
    dice = subprocess.run(orden, capture_output=True, text=True, encoding="utf-8", errors="replace", check=True).stderr
    resumen = dice[dice.rindex("Summary:") :]
    integrada = re.search(r"I:\s*(-?[\d.]+) LUFS", resumen)
    pico = re.search(r"Peak:\s*(-?[\d.]+|-inf) dBFS", resumen)
    if not integrada or not pico:
        sys.exit(f"ffmpeg no midió {ruta}:\n{resumen}")
    return float(integrada[1]), float(pico[1])


def db(x):
    return 10.0 ** (x / 20.0)


def suavizar(objetivo, baja, sube):
    """Sigue a `objetivo` (en dB, de 0 para abajo) deprisa al bajar y despacio al subir. Va a pasos de un milisegundo."""
    sigue, sale = 0.0, np.empty_like(objetivo)
    kb, ks = 1 - np.exp(-0.001 / baja), 1 - np.exp(-0.001 / sube)
    for i, v in enumerate(objetivo):
        sigue += (v - sigue) * (kb if v < sigue else ks)
        sale[i] = sigue
    return sale


def limitar(x, tope):
    """Baja la ganancia solo alrededor de los picos que pasan del tope, sin deformar la onda."""
    paso = RITMO // 1000
    trozos = -(-len(x) // paso)
    pico = np.abs(np.pad(x, ((0, trozos * paso - len(x)), (0, 0)))).reshape(trozos, -1).max(axis=1)
    falta = np.minimum(1.0, tope / np.maximum(pico, 1e-9))
    # Lo más bajo de los milisegundos de al lado y después un promedio del mismo ancho: llega a tiempo y sin escalones.
    lado = 6
    v = np.lib.stride_tricks.sliding_window_view(np.pad(falta, lado, constant_values=1.0), 2 * lado + 1).min(axis=1)
    ventana = np.hanning(2 * lado + 3)[1:-1]
    v = np.convolve(np.pad(v, lado, mode="edge"), ventana / ventana.sum(), "valid")
    ganancia = np.interp(np.arange(len(x)), (np.arange(trozos) + 0.5) * paso, v)
    return x * ganancia[:, None]


def main():
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    musica_en, carpeta, lista_en, salida = map(Path, sys.argv[1:])
    musica = leer(musica_en)
    lista = json.loads(lista_en.read_text(encoding="utf-8"))
    cache, sonidos = {}, np.zeros_like(musica)
    agacha = np.zeros(len(musica) * 1000 // RITMO + 1)
    musica *= db(SONORIDAD - medir(musica_en)[0])
    for uno in lista:
        nombre, segundo = uno["sonido"], float(uno["segundo"])
        if nombre not in FUERZA:
            sys.exit(f"no conozco el sonido «{nombre}»")
        desde = round(segundo * RITMO)
        if not 0 <= desde < len(musica):
            sys.exit(f"«{nombre}» cae fuera de la música: {segundo}")
        if nombre not in cache:
            onda = leer(carpeta / f"{nombre}.wav")
            cache[nombre] = onda * db(FUERZA[nombre] - sonoridad(onda, RITMO))
        onda = cache[nombre][: len(musica) - desde]
        sonidos[desde : desde + len(onda)] += onda
        i, j = round(segundo * 1000) - 20, round((segundo + min(len(onda) / RITMO, 0.35)) * 1000)
        agacha[max(i, 0) : j] = -AGACHA
    baja = suavizar(agacha, BAJA, SUBE)
    ganancia = db(np.interp(np.arange(len(musica)) / RITMO * 1000, np.arange(len(baja)), baja))
    cruda = musica * ganancia[:, None] + sonidos

    # Limitar cambia un poco la sonoridad: se corrige hasta que queda.
    sube = 0.0
    for _ in range(6):
        guardar(salida, limitar(cruda * db(sube), db(TOPE - HOLGURA)))
        integrada, pico = medir(salida)
        if abs(integrada - SONORIDAD) <= 0.1:
            break
        sube += SONORIDAD - integrada
    print(f"{salida}: {integrada:.1f} LUFS, pico real {pico:.1f} dBFS, {len(lista)} sonidos")
    if abs(integrada - SONORIDAD) > 0.3 or pico > TOPE:
        sys.exit("la mezcla no quedó en su nivel")


if __name__ == "__main__":
    main()
