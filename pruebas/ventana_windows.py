"""Abre Burbuja completa en Windows (la ventana, el motor y la tarjeta de red de verdad) y la maneja como una persona.

    python pruebas/ventana_windows.py --programa salida/Burbuja-LAN.exe --salida ventana [--solo abrir,burbuja,...]

Solo para una máquina desechable, con permisos de administrador: cambia el firewall, la resolución y la escala de la pantalla,
instala y quita Burbuja y borra su carpeta de datos. Lee la ventana por UI Automation (la interfaz publica sus botones con
AccessKit) y la toca con ratón y teclado de verdad. Necesita comtypes y Pillow, y OpenGL 2 o más nuevo: en GitHub lo pone el
flujo con Mesa. Deja fotos, lo que se podía leer en cada una, registros y resumen.md en --salida. Nunca escribe direcciones IP
de verdad ni el enlace de la sala. Las piezas están en pruebas/windows/.
"""
import argparse, json, os, sys, time, traceback

from ventana_comun import anotar, informe, juzgar, resultados

from windows.app import quitar_notas
from windows.avisos import Vigia, atender
from windows.maquina import cerrar_juego, descargar, pantalla, preparar
from windows.ojos import foto, laminas, mundo
from windows.puesto import DESCARGADA, guardar_registro, puesto
from windows.puntos_hojas import abrir_la_primera, hojas_de_la_casa, hojas_de_la_sala, sin_grafica, solo_teclado
from windows.puntos_medidas import al_150, gasto, pantallas, tamanos
from windows.puntos_pc import copia_y_enlaces, en_el_menu_inicio, quitarla
from windows.puntos_red import a_la_fuerza, con_la_equis, enlace_en_mi_sala, mi_burbuja, salir_de_la_burbuja, tras_el_permiso, un_juego, vueltas
from windows.sistema import Diario, burbujas, tapar, ventanas

PUNTOS = {
    "0": "sin controlador de gráficos: lo explica en una ventana y sale",
    "1": "abrirla, nombre y figura, la casa y el número",
    "2": "abrir mi burbuja: tarjeta, firewall, un ayudante, invitación",
    "3": "un juego agregado a mano: se abre y la sala lo nota",
    "4": "cada hoja, Escape, y todo con Tab y Enter",
    "5": "salir no deja nada puesto",
    "6": "segunda copia y enlaces de fuera",
    "7": "menú Inicio, Aplicaciones instaladas, burbuja:// y Licencias",
    "8": "matar al ayudante o a Burbuja, y limpiar después",
    "9": "quitar Burbuja, sin y con el perfil",
    "10": "cerrar con la X y la sala abierta",
    "11": "900×600, agrandada, al 150 % y recién abierta en pantallas de laptop",
    "12": "memoria y procesador (informativo), y que abierta no vaya creciendo",
    "avisos": "Windows pregunta por el firewall o pone otras ventanas",
}
# En este orden. La primera va sola, antes de poner el controlador de gráficos.
SECCIONES = {
    "sin-grafica": ("0", sin_grafica), "abrir": ("1", abrir_la_primera), "hojas-casa": ("4", hojas_de_la_casa), "burbuja": ("2", mi_burbuja),
    "hojas-sala": ("4", hojas_de_la_sala), "juego": ("3", un_juego), "enlace-en-sala": ("6", enlace_en_mi_sala), "copia": ("6", copia_y_enlaces),
    "menu": ("7", en_el_menu_inicio), "quitar": ("9", quitarla), "teclado": ("4", solo_teclado), "salir": ("5", salir_de_la_burbuja),
    "permiso": ("2", tras_el_permiso),
    "fuerza": ("8", a_la_fuerza), "equis": ("10", con_la_equis), "vueltas": ("5", vueltas), "gasto": ("12", gasto), "tamanos": ("11", tamanos),
    "pantallas": ("11", pantallas), "escala": ("11", al_150),
}


def seccion(nombre):
    punto, f = SECCIONES[nombre]
    print(f"\n=== {nombre} (punto {punto})")
    t0, mundo.momento, mundo.deja_reglas = time.perf_counter(), nombre, False
    try:
        atender()
        f()
        return True
    except Exception as e:
        print(traceback.format_exc())
        anotar(punto, "NO SE PUDO", f"{nombre}: {type(e).__name__}: {str(e)[:900]}")
        try:
            foto(f"tropiezo-{nombre}", mundo.app if mundo.app and mundo.app.vive() else None, pantalla=True)
            print("ventanas:", [str(v) for v in ventanas()[:10]], "| puesto:", puesto())
            cerrar_juego()
            quitar_notas()
        except Exception as otra:
            print("  (al mirar el tropiezo:", otra, ")")
        return False
    finally:
        print(f"=== {nombre}: {time.perf_counter() - t0:.0f} s")


def principal():
    a = argparse.ArgumentParser()
    a.add_argument("--programa", required=True)
    a.add_argument("--salida", default="ventana")
    a.add_argument("--solo", default="", help="secciones separadas por comas: " + ", ".join(SECCIONES))
    a.add_argument("--tope", type=float, default=38, help="minutos después de los cuales ya no se empieza otra sección")
    a = a.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("Esto cambia el firewall y la pantalla, e instala y quita Burbuja: solo corre en una máquina desechable de GitHub.")
    pide = [x.strip() for x in a.solo.split(",") if x.strip()] or [x for x in SECCIONES if x != "sin-grafica"]
    if raras := set(pide) - set(SECCIONES):
        sys.exit(f"no conozco estas secciones: {', '.join(raras)}")
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    mundo.empezar(a.programa, a.salida)
    sys.stdout = Diario(mundo.salida / "pasos.txt")
    antes = mundo.salida / "resultados.json"
    if antes.is_file():
        resultados.update(json.loads(antes.read_text(encoding="utf-8")))
    pantalla()
    descargar(mundo.programa, DESCARGADA)
    if pide == ["sin-grafica"]:
        seccion("sin-grafica")
        antes.write_text(tapar(json.dumps(resultados, ensure_ascii=False)), encoding="utf-8")
        return 0
    preparar("quitar" in pide)
    mundo.vigia = Vigia()
    mundo.vigia.start()
    t0 = time.perf_counter()
    for nombre in (x for x in SECCIONES if x in pide and x != "sin-grafica"):
        if time.perf_counter() - t0 > a.tope * 60:
            anotar(SECCIONES[nombre][0], "NO SE PUDO", f"{nombre}: no se empezó, ya habían pasado {a.tope:.0f} minutos")
        elif not seccion(nombre) and nombre == "abrir":
            print("Si no se puede abrir, lo demás no tiene sentido.")
            break
    mundo.vigia.fin.set()
    anotar("avisos", "DATO", f"en toda la prueba aparecieron {len(mundo.vigia.nuevas)} ventanas ajenas: {mundo.vigia.nuevas[:30] or 'ninguna'}")
    juzgar("avisos", not mundo.firewall, f"Windows preguntó por el firewall de Burbuja {len(mundo.firewall)} veces: {[(x['hora'], x['cuando'], x['contesto']) for x in mundo.firewall] or 'ninguna'}")
    anotar("avisos", "DATO", f"toques que no hicieron nada y hubo que repetir (dibujando por software): {mundo.perdidos}")
    guardar_registro()
    for _, p in burbujas():
        p.matar()
    laminas()
    antes.write_text(tapar(json.dumps(resultados, ensure_ascii=False, indent=1)), encoding="utf-8")
    return informe("Burbuja completa en Windows", {k: v for k, v in PUNTOS.items() if k in resultados}, mundo.salida, tapar)


if __name__ == "__main__":
    sys.exit(principal())
