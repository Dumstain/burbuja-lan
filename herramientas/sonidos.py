"""Mide y dibuja los sonidos de Burbuja: aquí nadie se fía del oído.

    python herramientas/sonidos.py medir CARPETA            comprueba la tabla de docs/interfaz.md; termina con error si algo se sale
    python herramientas/sonidos.py retratar CARPETA A_DONDE  describe cada WAV, sin juzgarlo
    python herramientas/sonidos.py dibujar CARPETA A_DONDE   una lámina por WAV: onda y espectrograma
    python herramientas/sonidos.py pieza CARPETA SALIDA.mp3  todos seguidos y un trozo de cada ambiente, para escucharlos

CARPETA es la que deja `cargo run --release -p sonido --example guardar_wav -- CARPETA 40`."""

import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from scipy import signal

AVISO, PRESENCIA, TOQUE, AMBIENTE = (-23.0, 1.0, -6.0), (-26.0, 1.0, -8.0), (-31.0, 1.5, -12.0), (-40.0, 2.0, -24.0)
# Sonoridad máxima en 400 ms, cuánto se puede apartar y tope del pico real.
NIVELES = {
    "invitacion": AVISO, "toque": AVISO, "jugar": AVISO, "inflar": AVISO,
    "entrar": PRESENCIA, "salir": PRESENCIA, "listo": PRESENCIA, "mensaje": PRESENCIA, "reventar": PRESENCIA, "error": PRESENCIA,
    "gota": TOQUE, "hoja": TOQUE, "cambio": TOQUE, "despertar": TOQUE,
    "zambullida": AVISO, "superficie": AVISO,
    "ambiente-dia": AMBIENTE, "ambiente-noche": AMBIENTE, "ambiente-hondo": AMBIENTE,
}  # fmt: skip
ORDEN = ["gota", "cambio", "cambio-apagado", "hoja", "despertar", "mensaje", "entrar", "salir", "listo", "toque", "invitacion", "inflar", "jugar",
         "reventar", "error", "zambullida", "superficie"]  # fmt: skip
# Lo que puede perder un sonido de la aplicación en el parlante chico de una laptop, y el golpe más fuerte que se permite (50 ms, en LUFS).
CHICO_HZ, CHICO_PIERDE = 300, 2.0
GOLPE = {"reventar": -19.5}
BANDAS = (500, 1000, 2000, 4000, 8000)
NADA = 1e-12


def leer(ruta):
    """Muestras entre -1 y 1, de dos columnas, y la frecuencia."""
    with wave.open(str(ruta), "rb") as w:
        canales, ancho, ritmo, cuantas = w.getparams()[:4]
        datos = np.frombuffer(w.readframes(cuantas), np.uint8)
    if ancho == 1:
        x = datos / 128.0 - 1.0
    else:
        alto = np.zeros((len(datos) // ancho, 4), np.uint8)
        alto[:, 4 - ancho :] = datos.reshape(-1, ancho)
        x = alto.reshape(-1).view("<i4") / 2.0**31
    x = x.reshape(-1, canales)
    return (np.repeat(x, 2, axis=1) if canales == 1 else x[:, :2]), ritmo


def db(x):
    return 20.0 * np.log10(np.maximum(x, NADA))


def filtro_k(ritmo):
    """Los dos filtros de la norma ITU-R BS.1770, para cualquier frecuencia."""

    def biquad(hz, q, ganancia=None):
        k = np.tan(np.pi * hz / ritmo)
        a0 = 1 + k / q + k * k
        if ganancia is None:
            b = [1.0, -2.0, 1.0]
        else:
            alto = 10 ** (ganancia / 20)
            medio = alto**0.4996667741545416
            b = [(alto + medio * k / q + k * k) / a0, 2 * (k * k - alto) / a0, (alto - medio * k / q + k * k) / a0]
        return [*b, 1.0, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]

    return np.array([biquad(1681.974450955533, 0.7071752369554196, 3.999843853973347), biquad(38.13547087602444, 0.5003270373238773)])


def sonoridad(x, ritmo, segundos=0.4):
    """La ventana más fuerte, en LUFS; de 400 ms si no se dice otra cosa. Lo que dura menos se mide con silencio alrededor."""
    ventana = int(segundos * ritmo)
    y = signal.sosfilt(filtro_k(ritmo), np.pad(x, ((ventana, ventana), (0, 0))), axis=0)
    suma = np.cumsum((y**2).sum(axis=1))
    return -0.691 + 10 * np.log10(max((suma[ventana:] - suma[:-ventana]).max() / ventana, NADA))


def pico_real(x):
    return db(np.abs(signal.resample_poly(x, 8, 1, axis=0, padtype="line")).max())


def contorno(x, ritmo, ms=2.0):
    n = max(int(ritmo * ms / 1000), 1)
    junto = (x**2).sum(axis=1)
    return np.sqrt(np.convolve(junto, np.ones(n) / n, "same"))


def subida(x, ritmo):
    """Milisegundos entre el 10 % y el 90 % del punto más alto."""
    e = contorno(x, ritmo)
    arriba = int(np.argmax(e >= 0.9 * e.max()))
    callados = np.nonzero(e[:arriba] < 0.1 * e.max())[0]
    return 1000 * (arriba - (callados[-1] if len(callados) else 0)) / ritmo


def centros(x, ritmo, donde=(0.0, 0.1, 0.3, 0.8)):
    """Centro espectral en varios momentos después del comienzo, en hercios; None donde ya no hay sonido."""
    e = contorno(x, ritmo)
    inicio = int(np.argmax(e > 0.05 * e.max()))
    n, salen = int(0.04 * ritmo), []
    for t in donde:
        a = inicio + int(t * ritmo)
        trozo = x[a : a + n]
        if len(trozo) < n or np.abs(trozo).max() < 10 ** (-80 / 20):
            salen.append(None)
            continue
        p = (np.abs(np.fft.rfft(trozo * np.hanning(n)[:, None], axis=0)) ** 2).sum(axis=1)
        salen.append(float((p * np.fft.rfftfreq(n, 1 / ritmo)).sum() / p.sum()))
    return salen


def caidas(x, ritmo):
    """Segundos que tarda cada octava en bajar 60 dB desde su punto más alto (extrapolado de los primeros 25)."""
    salen = []
    for hz in BANDAS:
        if hz * 1.42 > ritmo / 2:
            salen.append(None)
            continue
        sos = signal.butter(3, [hz / 1.414, hz * 1.414], "bandpass", fs=ritmo, output="sos")
        e = db(contorno(signal.sosfilt(sos, x, axis=0), ritmo, 20.0))
        alto = int(np.argmax(e))
        if e[alto] < -90:
            salen.append(None)
            continue
        baja = np.nonzero(e[alto:] < e[alto] - 25)[0]
        salen.append(60 / 25 * baja[0] / ritmo if len(baja) else None)
    return salen


def correlacion(x):
    a, b = x[:, 0], x[:, 1]
    junta = np.sqrt((a**2).sum() * (b**2).sum())
    return float((a * b).sum() / junta) if junta > 0 else 1.0


def anchura(x):
    """Lo que hay a los lados respecto a lo que hay en medio, en dB."""
    medio, lado = x.sum(axis=1), x[:, 0] - x[:, 1]
    return float(db(np.sqrt((lado**2).mean())) - db(np.sqrt((medio**2).mean())))


def pierde_en_mono(x, ritmo):
    """Decibeles de sonoridad que cambian al sumar los dos canales en uno."""
    mono = np.repeat(x.mean(axis=1)[:, None], 2, axis=1)
    return sonoridad(mono, ritmo) - sonoridad(x, ritmo)


def pierde_en_chico(x, ritmo):
    """Decibeles de sonoridad que cambian en un parlante que no llega a los graves."""
    sos = signal.butter(4, CHICO_HZ, "highpass", fs=ritmo, output="sos")
    return sonoridad(signal.sosfilt(sos, x, axis=0), ritmo) - sonoridad(x, ritmo)


def cola(x, ritmo):
    """Segundos entre el punto más alto y el último momento a menos de 60 dB de él."""
    e = contorno(x, ritmo, 10.0)
    vivos = np.nonzero(e > e.max() / 1000)[0]
    return (vivos[-1] - int(np.argmax(e))) / ritmo


def altisimos(x, ritmo):
    """Lo más fuerte por encima de 18 kHz respecto a lo más fuerte de todo, en dB."""
    n = min(4096, len(x))
    hz, p = signal.welch(x, ritmo, window="blackmanharris", nperseg=n, axis=0)
    p = p.sum(axis=1)
    arriba = p[hz > 18_000]
    return 10 * np.log10(max(arriba.max() / p.max(), NADA)) if len(arriba) else -120.0


def retrato(x, ritmo):
    return {
        "dura": len(x) / ritmo,
        "subida": subida(x, ritmo),
        "centros": centros(x, ritmo),
        "caidas": caidas(x, ritmo),
        "cola": cola(x, ritmo),
        "lufs": sonoridad(x, ritmo),
        "pico": pico_real(x),
        "corr": correlacion(x),
        "ancho": anchura(x),
        "mono": pierde_en_mono(x, ritmo),
        "chico": pierde_en_chico(x, ritmo),
        "golpe": sonoridad(x, ritmo, 0.05),
        "agudo": altisimos(x, ritmo),
    }


def renglon(nombre, r):
    lista = lambda v, forma: "/".join("-" if u is None else format(u, forma) for u in v)  # noqa: E731
    return (
        f"{nombre:<30} {r['dura']:5.2f} s  sube {r['subida']:6.1f} ms  centro {lista(r['centros'], '.0f'):<20} Hz  "
        f"cae {lista(r['caidas'], '.1f'):<20} s  cola {r['cola']:4.2f} s  {r['lufs']:6.1f} LUFS  {r['pico']:6.1f} dBTP  "
        f"corr {r['corr']:5.2f}  lados {r['ancho']:6.1f} dB  mono {r['mono']:+5.1f} dB  "
        f"chico {r['chico']:+5.1f} dB  golpe {r['golpe']:6.1f} LUFS  >18k {r['agudo']:5.0f} dB"
    )


def faltas(nombre, x, ritmo, r):
    """Lo que está mal en un sonido, dicho con palabras."""
    meta, holgura, tope = NIVELES[nombre]
    ambiente, malas = nombre.startswith("ambiente"), []
    if abs(r["lufs"] - meta) > holgura:
        malas.append(f"sonoridad {r['lufs']:.1f}, debía ser {meta:.0f} ±{holgura:g}")
    if r["pico"] > tope:
        malas.append(f"pico real {r['pico']:.1f}, tope {tope:.0f}")
    if r["corr"] < 0.2:
        malas.append(f"correlación {r['corr']:.2f}")
    if r["mono"] < -3.0:
        malas.append(f"en mono pierde {-r['mono']:.1f} dB")
    if abs(x.mean()) > 10 ** (r["pico"] / 20) * 0.003:
        malas.append(f"corriente continua {x.mean():.1e}")
    if r["agudo"] > -60:
        malas.append(f"queda sonido por encima de 18 kHz: {r['agudo']:.0f} dB")
    # La zambullida y la superficie son de la página y del video: ahí el golpe grave es adrede.
    if not ambiente and nombre not in ("zambullida", "superficie") and r["chico"] < -CHICO_PIERDE:
        malas.append(f"en un parlante chico pierde {-r['chico']:.1f} dB")
    if r["golpe"] > GOLPE.get(nombre, 0):
        malas.append(f"pega a {r['golpe']:.1f} LUFS, tope {GOLPE[nombre]}")
    if not ambiente:
        alto = np.abs(x).max()
        if np.abs(x[0]).max() > 0 or np.abs(x[-1]).max() > 0:
            malas.append("no empieza o no termina en silencio")
        if np.abs(x[-int(0.06 * ritmo) : -int(0.04 * ritmo)]).max() > alto * 10 ** (-54 / 20):
            malas.append("la cola se corta antes de apagarse")
    return malas


def salto(x, ritmo, da_vueltas):
    """El mayor cambio brusco: lo que asoma por encima de 17 kHz respecto al pico. Un chasquido lo llena todo; el vidrio, no.
    Lo que da vueltas se mira también en el empalme."""
    orilla = int(0.1 * ritmo)
    antes = x[-2 * orilla :] if da_vueltas else np.zeros((2 * orilla, 2))
    sos = signal.butter(6, 17_000, "highpass", fs=ritmo, output="sos")
    y = signal.sosfilt(sos, np.concatenate([antes, x]), axis=0)[orilla:]
    return db(np.abs(y).max() / np.abs(x).max())


def onda_de(ruta):
    """El nombre del sonido de un archivo: «gota-3.wav» y «cambio-apagado-2.wav» son variantes."""
    partes = ruta.stem.split("-")
    return "-".join(partes[:2]) if partes[0] == "ambiente" else partes[0]


def medir(carpeta):
    malos, vistos = 0, set()
    for ruta in sorted(carpeta.rglob("*.wav")):
        nombre = onda_de(ruta)
        x, ritmo = leer(ruta)
        r = retrato(x, ritmo)
        malas = faltas(nombre, x, ritmo, r)
        if (chasquido := salto(x, ritmo, nombre.startswith("ambiente"))) > -38:
            malas.append(f"salto brusco ({chasquido:.0f} dB)")
        vistos.add(nombre)
        malos += bool(malas)
        print(renglon(ruta.relative_to(carpeta).with_suffix("").as_posix(), r), " MAL: " + "; ".join(malas) if malas else "")
    if faltan := set(NIVELES) - vistos:
        sys.exit(f"faltan: {', '.join(sorted(faltan))}")
    if malos:
        sys.exit(f"{malos} fuera de la tabla")
    print("todo dentro de la tabla")


def retratar(carpeta, salida):
    renglones = [renglon(r.stem, retrato(*leer(r))) for r in sorted(carpeta.glob("*.wav"))]
    salida.write_text("\n".join(renglones) + "\n", encoding="utf-8")


def dibujar(carpeta, salida):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    salida.mkdir(parents=True, exist_ok=True)
    for ruta in sorted(carpeta.glob("*.wav")):
        x, ritmo = leer(ruta)
        r = retrato(x, ritmo)
        largo = ruta.stem.startswith("ambiente")
        # Un poco de silencio antes, para que se vea el primer instante.
        x = np.pad(x, ((int(0.06 * ritmo), 0), (0, 0)))
        fig, (a, b, c) = plt.subplots(3, 1, figsize=(13, 9), height_ratios=(1.2, 3, 1), constrained_layout=True)
        t = np.arange(len(x)) / ritmo
        a.plot(t, x[:, 0], lw=0.5, color="#1c7fc4", label="izquierda")
        a.plot(t, x[:, 1], lw=0.5, color="#e0672f", alpha=0.6, label="derecha")
        a.set_xlim(0, t[-1])
        a.legend(loc="upper right", fontsize=8)
        a.set_title(renglon(ruta.stem, r), fontsize=7)
        ventana = int(ritmo * (0.085 if largo else 0.035))
        hz, cuando, s = signal.spectrogram(x.sum(axis=1), ritmo, "hann", ventana, ventana - int(ritmo * (0.03 if largo else 0.003)), 8192)
        s = 10 * np.log10(np.maximum(s, 1e-20))
        b.pcolormesh(cuando, hz, s, vmin=s.max() - 85, vmax=s.max(), cmap="magma", shading="nearest", rasterized=True)
        b.set_yscale("log")
        b.set_ylim(60, 20_000)
        b.set_yticks([100, 200, 500, 1000, 2000, 5000, 10_000, 18_000], ["100", "200", "500", "1k", "2k", "5k", "10k", "18k"])
        b.set_xlim(0, t[-1])
        c.plot(t, db(contorno(x, ritmo, 5.0)), color="#1c7fc4", lw=0.8)
        c.set_ylim(-100, 0)
        c.set_xlim(0, t[-1])
        c.grid(alpha=0.3)
        fig.savefig(salida / f"{ruta.stem}.png", dpi=75)
        plt.close(fig)


def pieza(carpeta, salida):
    """Los sonidos en orden, con 0.8 s entre uno y otro, y al final 12 s de cada ambiente."""
    trozos, ritmo = [], 48_000
    calla = np.zeros((int(0.8 * ritmo), 2))
    for nombre in ORDEN:
        if (ruta := carpeta / f"{nombre}.wav").exists():
            trozos += [leer(ruta)[0], calla]
    for nombre in ("ambiente-dia", "ambiente-noche", "ambiente-hondo"):
        if (ruta := carpeta / f"{nombre}.wav").exists():
            x = leer(ruta)[0][: 12 * ritmo].copy()
            orilla = np.linspace(0, 1, ritmo)[:, None]
            x[:ritmo] *= orilla
            x[-ritmo:] *= orilla[::-1]
            trozos += [x, calla]
    datos = np.round(np.concatenate(trozos) * (2**31 - 1)).astype("<i4").tobytes()
    orden = ["ffmpeg", "-v", "error", "-y", "-f", "s32le", "-ar", str(ritmo), "-ac", "2", "-i", "-", "-b:a", "256k", str(salida)]
    subprocess.run(orden, input=datos, check=True)


def main():
    ordenes = {"medir": (medir, 1), "retratar": (retratar, 2), "dibujar": (dibujar, 2), "pieza": (pieza, 2)}
    hace, cuantos = ordenes.get(sys.argv[1] if len(sys.argv) > 1 else "", (None, 0))
    sys.stdout.reconfigure(encoding="utf-8")
    if hace is None or len(sys.argv) != 2 + cuantos:
        sys.exit(__doc__)
    hace(*map(Path, sys.argv[2:]))


if __name__ == "__main__":
    main()
