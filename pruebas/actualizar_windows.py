"""Dos Burbujas como las que se publican, una más nueva que la otra: la vieja se entera, se toca «Actualizar» y la nueva toma su lugar.

    python pruebas/dos_versiones.py --salida dos
    python pruebas/actualizar_windows.py --dos dos --salida actualizar [--solo clic,queda,...]

Solo para una máquina desechable, con permisos de administrador: mientras corre, github.com es un servidor de esta misma máquina, con
su línea en `hosts` y su autoridad entre las de confianza; enciende Defender, e instala y quita Burbuja con todo y sus datos. Al
terminar, `hosts` y los certificados quedan como estaban. Necesita lo mismo que ventana_windows.py y deja lo mismo en --salida.
"""
import argparse, os, sys, time, traceback
from pathlib import Path

from ventana_comun import anotar, informe, juzgar, resultados

from windows import puntos_relevo as relevo, puntos_version as v
from windows.avisos import Vigia, atender
from windows.github import GitHub
from windows.maquina import explorador_de_casa, pantalla, preparar
from windows.ojos import foto, laminas, mundo
from windows.sistema import Diario, burbujas, tapar, ventanas

PUNTOS = {
    "1": "un clic: la vieja avisa, baja, se cierra sola y queda la nueva, sin una pregunta más",
    "2": "cómo queda la PC, y que quitarla no deje nada",
    "3": "no avisa de la versión que ya tiene",
    "4": "firma ajena, programa cambiado o cortado, servidor mudo, versión menor",
    "5": "cuándo pregunta, qué dice de la persona, y el interruptor",
    "6": "con una burbuja abierta",
    "7": "Defender encendido y sin una detección",
    "8": "el GitHub de verdad y la firma de verdad, también con el programa que ya tiene la gente",
    "9": "quien no la dejó en el menú Inicio: el clic no la actualiza, le abre la descarga",
    "10": "la prueba sí nota un permiso de administrador y una pregunta del firewall",
    "11": "con una vieja que se quedó sorda: qué hacer, y que nada se pierda",
    "12": "abrir a mano una más vieja que la del menú Inicio",
    "maquina": "hosts y certificados, como estaban",
}
# En este orden. Cada una empieza de cero, menos «queda», «callada» y «quitar», que siguen de la anterior.
SECCIONES = {
    "con-burbuja": ("6", v.con_burbuja), "de-los-dos-lados": ("6", relevo.de_los_dos_lados), "sorda": ("11", relevo.sorda), "vieja-a-mano": ("12", relevo.vieja_a_mano),
    "clic": ("1", v.clic), "queda": ("2", v.queda), "callada": ("3", v.callada), "quitar": ("2", v.quitar), "sin-menu": ("9", v.sin_menu),
    "otra-llave": ("4", lambda: v.no_la_cree("otra-llave", "firmada con otra llave")),
    "menor": ("4", lambda: v.no_la_cree("menor", "una versión menor, bien firmada")),
    "cambiado": ("4", v.cambiado), "cortado": ("4", lambda: v.no_pasa("cortado", "el programa llega cortado")), "mudo": ("4", v.mudo),
    "interruptor": ("5", v.interruptor), "una-al-dia": ("5", v.una_al_dia), "testigos": ("10", v.testigos),
    "recien": ("2", v.recien), "de-verdad": ("8", v.de_verdad), "publicada": ("8", v.la_publicada),
}
# Sin permisos de administrador, como la abre la gente. Las demás van antes, con el Explorador que trae la máquina: solo con él sale Win+R,
# SmartScreen pregunta y se puede abrir una burbuja, que a quien no tiene permisos le pide una contraseña que aquí nadie sabe.
COMO_EN_CASA = {"recien", "de-verdad", "publicada"}
SIN_EL_DE_MENTIRA = {"de-verdad", "publicada", "testigos", "de-los-dos-lados", "vieja-a-mano"}


def seccion(nombre):
    punto, f = SECCIONES[nombre]
    print(f"\n=== {nombre} (punto {punto})")
    t0, mundo.momento = time.perf_counter(), nombre
    try:
        atender()
        if nombre in COMO_EN_CASA:
            explorador_de_casa()
        f()
    except Exception as e:
        print(traceback.format_exc())
        anotar(punto, "NO SE PUDO", f"{nombre}: {type(e).__name__}: {str(e)[:900]}")
        foto(f"tropiezo-{nombre}", mundo.app if mundo.app and mundo.app.vive() else None, pantalla=True)
        print("ventanas:", [str(x) for x in ventanas()[:10]], "| servidor:", [(p["de"], p["ruta"], p["contesto"]) for p in v.dos.github.peticiones], v.dos.github.tropiezos)
    v.apuntar_registro()
    print(f"=== {nombre}: {time.perf_counter() - t0:.0f} s")


def principal():
    a = argparse.ArgumentParser()
    a.add_argument("--dos", default="dos", help="la carpeta que deja dos_versiones.py")
    a.add_argument("--salida", default="actualizar")
    a.add_argument("--solo", default="", help="secciones separadas por comas: " + ", ".join(SECCIONES))
    a = a.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("Esto cambia hosts y los certificados, e instala y quita Burbuja: solo corre en una máquina desechable de GitHub.")
    pide = [x.strip() for x in a.solo.split(",") if x.strip()] or list(SECCIONES)
    if raras := set(pide) - set(SECCIONES):
        sys.exit(f"no conozco estas secciones: {', '.join(raras)}")
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    carpeta = Path(a.dos).resolve()
    mundo.empezar(carpeta / "vieja" / "Burbuja-LAN.exe", a.salida)
    sys.stdout = Diario(mundo.salida / "pasos.txt")
    pantalla()
    preparar(False)
    juzgar("7", v.poner_defender(), f"antes de empezar, Defender está encendido: {v.defender()[1]}")
    github = GitHub()
    try:
        github.poner()
        v.dos.preparar(carpeta, github)
        print(f"de la {v.dos.vieja} a la {v.dos.nueva}")
        mundo.vigia = Vigia()
        mundo.vigia.start()
        for nombre in (x for x in SECCIONES if x in pide):
            seccion(nombre)
        if set(pide) - SIN_EL_DE_MENTIRA:
            v.peticiones()
    finally:
        for _, p in burbujas():
            p.matar()
        juzgar("maquina", github.terminar(), "hosts y los certificados de confianza quedaron como estaban")
    mundo.vigia.fin.set()
    v.detecciones()
    laminas()
    return informe("Actualizar Burbuja en Windows", {k: que for k, que in PUNTOS.items() if k in resultados}, mundo.salida, tapar)


if __name__ == "__main__":
    sys.exit(principal())
