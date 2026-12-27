"""Compone la música del video de Burbuja. Todo sale de fórmulas: no usa grabaciones ni muestras de nadie.

    python herramientas/video/musica.py salida.wav        (necesita numpy y scipy)

Va en Mi mayor y a 84 pulsos por minuto. Los sonidos de la aplicación están en Mi con novena, así que caen dentro de la canción. Los
compases de `FORMA` son los que manda el guion del video: si cambia uno, cambia el otro.
"""
import sys
import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt
from scipy.io import wavfile

F = 48_000
PULSO = 60 / 84
COMPAS = 4 * PULSO
rng = np.random.default_rng(84)

NOTAS = {n: i for i, n in enumerate(["Do", "Do#", "Re", "Re#", "Mi", "Fa", "Fa#", "Sol", "Sol#", "La", "La#", "Si"])}


def hz(nota):
    """«Sol#4» en hercios."""
    return 440 * 2 ** ((NOTAS[nota[:-1]] + 12 * (int(nota[-1]) + 1) - 69) / 12)


# Bajo, colchón y notas del arpegio de cada compás.
MI = ("Mi2", ["Sol#3", "Si3", "Re#4", "Fa#4"], ["Mi4", "Si4", "Fa#4", "Sol#4", "Si4", "Mi5"])
DO = ("Do#2", ["Mi3", "Si3", "Re#4", "Sol#4"], ["Do#4", "Sol#4", "Mi4", "Si4", "Sol#4", "Re#5"])
LA = ("La1", ["Mi3", "Si3", "Do#4", "Sol#4"], ["La4", "Mi4", "Si4", "Do#5", "Sol#4", "Mi5"])
FA = ("Fa#1", ["La3", "Do#4", "Mi4", "Sol#4"], ["Fa#4", "Do#5", "La4", "Mi5", "Do#5", "Sol#5"])
SI = ("Si1", ["Mi3", "Fa#3", "Si3", "Mi4"], ["Si4", "Fa#4", "Mi4", "Si4", "Fa#5", "Mi5"])
SI2 = ("Si1", ["Re#3", "Fa#3", "Si3", "Fa#4"], ["Si4", "Fa#4", "Re#5", "Si4", "Fa#5", "Re#5"])
SOL = ("Sol#1", ["Si3", "Re#4", "Fa#4", "Si4"], ["Sol#4", "Re#5", "Si4", "Fa#5", "Re#5", "Si5"])
FORMA = [MI, MI, DO, LA, FA, SI, MI, DO, LA, SI2, LA, SOL, FA, SI, MI]
LARGO = int((len(FORMA) * COMPAS + 3.2) * F)


class Pista:
    def __init__(self):
        self.x = np.zeros((LARGO, 2))

    def poner(self, inicio, onda, fuerza=1.0, lado=0.0):
        """`lado`: -1 izquierda, 1 derecha."""
        i = int(inicio * F)
        n = min(len(onda), LARGO - i)
        if n <= 0:
            return
        a = (lado + 1) * np.pi / 4
        self.x[i : i + n, 0] += onda[:n] * fuerza * np.cos(a)
        self.x[i : i + n, 1] += onda[:n] * fuerza * np.sin(a)


def tiempo(segundos):
    return np.arange(int(segundos * F)) / F


def rampa(t, largo):
    return np.where(t < largo, 0.5 - 0.5 * np.cos(np.pi * np.clip(t / largo, 0, 1)), 1)


def filtro(x, tipo, corte, orden=2):
    return sosfilt(butter(orden, corte, tipo, fs=F, output="sos"), x, axis=0)


def vidrio(f, caida, ataque=0.004):
    """Una barra de vidrio: parciales que no son múltiplos enteros, cada uno se apaga a su ritmo."""
    t = tiempo(min(caida * 7, 6))
    s = sum(p * np.sin(2 * np.pi * f * m * t + rng.uniform(0, 6)) * np.exp(-t / (caida * d))
            for m, p, d in [(1, 1, 1), (2.01, 0.22, 0.6), (2.756, 0.2, 0.4), (5.404, 0.09, 0.22), (8.93, 0.03, 0.1)] if f * m < F * 0.45)
    return s * rampa(t, ataque)


def colchon(f, largo, brillo):
    """Tres voces apenas desafinadas, con entrada y salida lentas para que un compás se funda en el otro."""
    t = tiempo(largo + 1.9)
    s = np.zeros_like(t)
    for cents in (-5, 0.8, 6):
        w = 2 * np.pi * f * 2 ** (cents / 1200) * t + rng.uniform(0, 6)
        for n in range(1, 13):
            if f * n < 9000:
                s += np.sin(n * w) * n ** -(2.35 - brillo) * (1 + 0.15 * np.sin(2 * np.pi * 0.31 * t + n))
    sale = np.clip((t[-1] - t) / 1.9, 0, 1)
    return s * rampa(t, 0.75) * (0.5 - 0.5 * np.cos(np.pi * sale)) / 3


def bajo(f, largo):
    t = tiempo(largo + 0.25)
    s = np.sin(2 * np.pi * f * t) + 0.35 * np.sin(4 * np.pi * f * t) + 0.12 * np.sin(6 * np.pi * f * t)
    return s * rampa(t, 0.02) * np.exp(-t / (largo * 1.6)) * np.clip((t[-1] - t) / 0.25, 0, 1)


def bombo():
    t = tiempo(0.42)
    return np.sin(2 * np.pi * (46 * t + 60 * 0.032 * (1 - np.exp(-t / 0.032)))) * np.exp(-t / 0.13) * rampa(t, 0.002)


def grano(dura, bajo_, alto):
    t = tiempo(dura * 7)
    return filtro(rng.standard_normal(len(t)), "band", (bajo_, alto)) * np.exp(-t / dura) * rampa(t, 0.0015)


def gota(f):
    """Una gota que cae: el tono sube justo al final del golpe."""
    t = tiempo(0.3)
    return np.sin(2 * np.pi * f * (0.75 * t + 0.25 * np.maximum(t - 0.015, 0))) * np.exp(-t / 0.05) * rampa(t, 0.004)


def componer():
    pads, campanas, voz, graves, golpes, agua = (Pista() for _ in range(6))
    en = lambda compas, pulso=0.0: compas * COMPAS + pulso * PULSO
    lleno = {6, 7, 8, 9, 12, 13}

    for c, (raiz, acorde, arpegio) in enumerate(FORMA):
        ultimo = c == len(FORMA) - 1
        brillo = [0.35, 0.45, 0.5, 0.55, 0.65, 0.85, 1, 0.95, 0.95, 1, 0.7, 0.7, 0.95, 1, 0.6][c]
        for i, n in enumerate(acorde):
            pads.poner(en(c), colchon(hz(n), COMPAS * (1.35 if ultimo else 1), brillo), 0.2, (-0.6, 0.45, -0.25, 0.65)[i])
        # Arpegio: primero gotas sueltas, después corcheas.
        if c < 2:
            golpes_arp = [(0, 0), (2.5, 3)] if c == 0 else [(0.5, 2), (2, 4), (3.5, 1)]
        elif c < 6:
            golpes_arp = [(p, i) for i, p in enumerate([0, 1, 1.5, 2.5, 3, 3.5][: 3 + c - 2])]
        elif ultimo:
            golpes_arp = []
        else:
            golpes_arp = [(p / 2, [0, 1, 2, 3, 4, 5, 3, 1][p]) for p in range(8)]
        for k, (p, i) in enumerate(golpes_arp):
            fuerza = (0.2 if c in lleno else 0.15) * (1 if k % 2 == 0 else 0.72) * rng.uniform(0.9, 1.05)
            campanas.poner(en(c, p) + rng.uniform(0, 0.006), vidrio(2 * hz(arpegio[i]), 0.36), fuerza, 0.55 * (-1) ** k)
        # Bajo
        if c >= 2:
            if c in lleno:
                for p, l, v in [(0, 1.4, 1), (1.5, 0.7, 0.7), (2.5, 1.2, 0.85)]:
                    graves.poner(en(c, p), bajo(hz(raiz), l * PULSO), 0.34 * v)
            else:
                graves.poner(en(c), bajo(hz(raiz), 3.4 * PULSO), 0.3 if c > 3 else 0.2)
        # Percusión suave
        if c in lleno:
            for p, v in [(0, 1), (1.75, 0.35), (2, 0.9)]:
                golpes.poner(en(c, p), bombo(), 0.5 * v)
            for p in (1, 3):
                golpes.poner(en(c, p), grano(0.03, 1500, 6000), 0.17, 0.12)
                golpes.poner(en(c, p) + 0.011, grano(0.05, 1100, 4200), 0.1, -0.2)
        if c in lleno | {10, 11}:
            for p in range(8):
                golpes.poner(en(c, p / 2), grano(0.018, 5200, 14000), (0.15 if p % 2 else 0.075) * (1 if c in lleno else 0.6), 0.35)

    # La voz de vidrio: el motivo de la invitación (Sol#, Si, Fa#) y su respuesta.
    frases = {
        6: [(0, "Sol#5", 1), (0.75, "Si5", 0.9), (1.5, "Fa#6", 1.1)],
        7: [(0, "Mi6", 0.95), (0.75, "Si5", 0.8), (1.5, "Sol#5", 0.9), (3, "Si5", 0.7)],
        8: [(0, "Do#6", 0.95), (0.75, "Si5", 0.8), (1.5, "Mi5", 0.9), (3, "Sol#5", 0.7)],
        9: [(0, "Fa#5", 0.85), (0.75, "Si5", 0.85), (1.5, "Re#6", 0.95), (2.5, "Fa#6", 1)],
        12: [(0, "Do#6", 0.9), (0.75, "Mi6", 0.9), (1.5, "Sol#6", 1), (3, "Mi6", 0.7)],
        13: [(0, "Fa#6", 1), (1.5, "Mi6", 0.85), (2.5, "Si5", 0.8)],
        14: [(0, "Sol#5", 0.9), (0.75, "Si5", 0.9), (1.5, "Fa#6", 1.05)],
    }
    for c, notas in frases.items():
        for p, n, v in notas:
            voz.poner(en(c, p), vidrio(hz(n), 0.95, 0.006), 0.2 * v, 0.1)
            voz.poner(en(c, p), vidrio(hz(n) / 2, 0.8, 0.012), 0.09 * v, -0.15)

    # Crecida hacia el compás en que se abre la burbuja, y otra, más corta, hacia la noche.
    for c, dura in ((6, COMPAS), (12, COMPAS * 0.6)):
        t = tiempo(dura)
        x = t / dura
        ruido = rng.standard_normal(len(t))
        soplo = filtro(ruido, "band", (400, 1500)) * (1 - x) + filtro(ruido, "band", (1200, 5200)) * x
        golpes.poner(en(c) - dura, soplo * x**2.6 * np.clip((1 - x) / 0.02, 0, 1), 0.13)
    golpes.poner(en(6), bombo(), 0.55)

    # Agua: un rumor que respira y gotas sueltas.
    t = np.arange(LARGO) / F
    for lado in (0, 1):
        r = filtro(rng.standard_normal(LARGO), "band", (420, 4200), 1)
        agua.x[:, lado] = r * (0.55 + 0.3 * np.sin(2 * np.pi * 0.11 * t + lado) + 0.15 * np.sin(2 * np.pi * 0.27 * t + 2 * lado)) * 0.045
    for _ in range(26):
        agua.poner(rng.uniform(0, LARGO / F - 1), gota(rng.uniform(700, 1900)), rng.uniform(0.012, 0.035), rng.uniform(-0.8, 0.8))

    # El bombo aparta un poco al colchón y al bajo: la música respira con él.
    aire = np.ones(LARGO)
    for c in lleno:
        for p in (0, 2):
            i = int(en(c, p) * F)
            n = min(int(0.4 * F), LARGO - i)
            aire[i : i + n] = np.minimum(aire[i : i + n], 1 - 0.32 * np.exp(-np.arange(n) / F / 0.13))
    pads.x *= aire[:, None]
    graves.x *= (0.35 + 0.65 * aire)[:, None]

    # Eco de corchea con puntillo para el vidrio.
    def eco(x, vueltas=4, resto=0.36):
        d, y = int(0.75 * PULSO * F), x.copy()
        for k in range(1, vueltas + 1):
            z = np.zeros_like(x)
            z[d * k :] = x[: -d * k]
            y += filtro(z[:, ::-1] if k % 2 else z, "low", 5200 / k**0.5, 1) * resto**k
        return y

    campanas.x, voz.x = eco(campanas.x), eco(voz.x, 3, 0.3)

    # Sala: una cola larga y clara, distinta en cada oído.
    t = tiempo(3.4)
    sala = np.stack([filtro(rng.standard_normal(len(t)), "low", 10000, 1) * np.exp(-t / 0.55) + filtro(rng.standard_normal(len(t)), "low", 1700, 1) * np.exp(-t / 0.95) * 0.7 for _ in range(2)], 1)
    sala *= rampa(t, 0.022)[:, None]
    sala /= np.sqrt((sala**2).sum(0))
    manda = filtro(pads.x * 0.35 + campanas.x * 0.55 + voz.x * 0.6 + golpes.x * 0.12, "high", 180)
    cola = np.stack([fftconvolve(manda[:, k], sala[:, k])[:LARGO] for k in (0, 1)], 1)

    mezcla = pads.x * 0.55 + campanas.x * 0.95 + voz.x * 0.85 + graves.x * 0.72 + golpes.x * 0.9 + agua.x + cola * 0.85
    mezcla = filtro(mezcla, "high", 32)
    # Entrada y salida
    t = np.arange(LARGO) / F
    mezcla *= (rampa(t, 1.2) * np.clip((t[-1] - t) / 2.6, 0, 1) ** 1.4)[:, None]
    # Solo se redondean los picos; el resto conserva su respiración.
    mezcla = np.tanh(mezcla / np.abs(mezcla).max() * 1.5)
    return mezcla * 10 ** (-3.5 / 20) / np.abs(mezcla).max()


if __name__ == "__main__":
    x = componer()
    wavfile.write(sys.argv[1] if len(sys.argv) > 1 else "musica.wav", F, (x * 32767).astype(np.int16))
    print(f"{len(x) / F:.2f} s; compás de {COMPAS:.4f} s")
