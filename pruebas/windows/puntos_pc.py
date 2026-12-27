"""Puntos 6, 7 y 9: otra copia y enlaces de fuera, dejarla en el menú Inicio, y quitarla de esta PC."""
import hashlib, json, os, re, subprocess, time

from ventana_comun import anotar, esperar, juzgar

from windows.app import (abrir, casa, cerrar, ejecutar, en_mas_ajustes, instalar, nacer, no_se_cierra, otra_copia, quitar_notas, sala,
                         tapar_con_otra)
from windows.avisos import contestar
from windows.manos import escribir, tecla
from windows.maquina import DE_AMIGO, DE_SALA, marca
from windows.ojos import foto, mundo, ojos
from windows.puesto import (DATOS, DESCARGADA, HKCU, INSTALADA, MENU, desinstaladores, en_aplicaciones, guardar_registro, hay_tarjeta, inventario, lo_suyo,
                            olvidar_reglas)
from windows.sistema import NoEsta, T, burbujas, clave, ps, tapar, ventanas

SIN_VENTANA = 0x08000000


def con_start_process(enlace):
    subprocess.Popen(["powershell", "-NoProfile", "-Command", f"Start-Process '{enlace}'"], creationflags=SIN_VENTANA)


def copia_y_enlaces():
    a = casa()

    def llega(que, orden, hoja=None, con_ejecutar=True):
        """Abre otra copia y mira que solo quede la primera, al frente, y con la pregunta si trae enlace."""
        preguntas = []
        otra_copia(a, orden, (lambda: ejecutar(f'"{DESCARGADA}" {orden}'.strip())) if con_ejecutar else None)
        bien = lambda: a.es_la_del_frente() and not a.guardada() and (not hoja or a.mirar().titulo in T[hoja])
        esperar(lambda: contestar(preguntas) or bien(), 30)
        time.sleep(0.8)
        nombre, _ = foto(f"segunda-{que.split(':')[0].replace(' ', '-')}", pantalla=True)
        m, al_frente = a.mirar(), bien()
        dicen = no_se_cierra(a)
        juzgar("6", al_frente and not dicen, f"{que}: queda al frente {al_frente}, hoja «{m.titulo}»; la segunda copia "
               f"{f'NO se cierra y dice {dicen}' if dicen else 'se cierra sola'} ({nombre})")
        return m

    tapar_con_otra()
    juzgar("6", not a.es_la_del_frente(), "la primera está tapada por otra ventana agrandada")
    llega("tapada: abrir otra vez el ejecutable", "")
    juzgar("6", a.del_techo("minimizar", a.guardada), "el botón de minimizar la guarda en la barra de tareas")
    llega("guardada: abrir otra vez el ejecutable", "")
    for que, enlace, hoja in (("enlace de sala", DE_SALA, "enlace_burbuja_titulo"), ("enlace de amistad", DE_AMIGO, "enlace_amistad_titulo")):
        tapar_con_otra()
        m = llega(f"{que}: con la primera tapada", enlace, hoja)
        anotar("6", "DATO", f"{que}: dice {m.parrafos}, botones {[x.nombre for x in m.dentro if x.papel == 'button']}")
        time.sleep(6)
        m = a.mirar()
        juzgar("6", m.titulo in T[hoja] and not burbujas("ayudante") and not hay_tarjeta(), f"{que}: seis segundos después sigue preguntando y nada entró solo")
        cerro = a.escapa()
        time.sleep(2)
        juzgar("6", cerro and a.mirar().busca("abrir_burbuja") and not burbujas("ayudante"), f"{que}: Escape la cierra y no pasa nada más")
    a.guardar()
    llega("enlace guardada: con la primera en la barra de tareas", DE_SALA, "enlace_burbuja_titulo", con_ejecutar=False)
    a.escapa()
    otra_copia(a, "burbuja://basura")
    bien, vio = a.sigue(lambda m: m.avisos, 20)
    nombre, _ = foto("enlace-basura", a)
    juzgar("6", bien and not a.mirar().hoja and not no_se_cierra(a), f"un enlace que no sirve se contesta con un aviso: {vio[-1][1][2:]} ({nombre})")
    quitar_notas()


def por_el_menu():
    """Como una persona: tecla Windows, escribir, Enter."""
    tecla("win")
    time.sleep(2)
    escribir("burbuja lan")
    busca = lambda: [v for v in ventanas() if v.programa.lower() == "searchhost.exe"]
    esperar(lambda: any("burbuja lan" in x.lower() and "app" in x.lower() for v in busca() for x in ojos.letras(v.hwnd)), 25, 0.5)
    time.sleep(1.5)
    foto("menu-inicio", pantalla=True)
    tecla("enter")


def desde_aplicaciones(a):
    """«Desinstalar» en Aplicaciones instaladas: solo enseña la pregunta, con Burbuja abierta y con ella cerrada."""
    otra_copia(a, como=lambda: ejecutar(f'"{INSTALADA}" --quitar'))
    m = a.espera_hoja("quitar_burbuja", 30)
    time.sleep(3)
    nombre, _ = foto("desinstalar-con-ella-abierta", a)
    dicen = no_se_cierra(a)
    juzgar("7", m and a.es_la_del_frente() and INSTALADA.exists() and not dicen, f"«Desinstalar» con Burbuja abierta: la primera viene al frente con la "
           f"hoja «{a.mirar().titulo}» y no se quita nada solo ({nombre})")
    a.escapa()
    cerrar(a)
    a = abrir(INSTALADA, "--quitar")
    m = a.espera_hoja("quitar_burbuja", 30)
    time.sleep(3)
    nombre, _ = foto("desinstalar-con-ella-cerrada", a)
    juzgar("7", m and INSTALADA.exists() and MENU.exists() and en_aplicaciones(), f"y con ella cerrada: abre con esa hoja y todo sigue instalado ({nombre})")
    a.escapa()


def en_el_menu_inicio():
    a = casa()
    a.abre("casa_tu", "casa_tu")
    a.hallar("menu_inicio", "button")
    foto("tu-antes-de-instalar", a)
    a.toca("menu_inicio", "button")
    bien, vio = a.sigue(lambda m: INSTALADA.exists() and MENU.exists() and not m.busca("menu_inicio", "button"), 15)
    time.sleep(0.4)
    nombre, _ = foto("tu-recien-instalada", a)
    _, despues = a.sigue(lambda m: False, 3)
    juzgar("7", bien, f"«{T['menu_inicio'][0]}»: se copia y sale en el menú; el botón desaparece. Avisos: {[x[1][2:] for x in vio + despues if x[1][2:]] or 'ninguno'} ({nombre})")
    a.escapa()
    igual = hashlib.sha256(INSTALADA.read_bytes()).digest() == hashlib.sha256(mundo.programa.read_bytes()).digest()
    juzgar("7", igual and not marca(INSTALADA), f"la copia es idéntica a la descargada ({igual}) y no lleva la marca de internet ({not marca(INSTALADA)}); en su carpeta hay {sorted(x.name for x in INSTALADA.parent.iterdir())}")
    acceso = ps(f"$a=(New-Object -ComObject WScript.Shell).CreateShortcut('{MENU}'); $a.TargetPath + '|' + $a.Arguments + '|' + $a.WorkingDirectory + '|' + $a.IconLocation")
    juzgar("7", acceso.lower().startswith(str(INSTALADA).lower()), f"el acceso del menú lleva a: {acceso}")
    orden = clave(HKCU, r"Software\Classes\burbuja\shell\open\command")
    juzgar("7", orden and str(INSTALADA).lower() in orden.lower(), f"burbuja:// abre: {orden}")
    e = en_aplicaciones()
    version = ps(f"(Get-Item '{INSTALADA}').VersionInfo.ProductVersion")
    kb = -(-INSTALADA.stat().st_size // 1024)
    debe = {"DisplayName": "Burbuja LAN", "DisplayVersion": ".".join(version.split(".")[:3]), "DisplayIcon": str(INSTALADA),
            "InstallLocation": str(INSTALADA.parent), "Publisher": "Dumstain", "URLInfoAbout": "https://github.com/Dumstain/burbuja-lan",
            "UninstallString": f'"{INSTALADA}" --quitar', "NoModify": 1, "NoRepair": 1, "EstimatedSize": kb}
    juzgar("7", e == debe and len(desinstaladores()) == 1, f"entrada en Aplicaciones instaladas ({desinstaladores() or 'NO HAY'}): {e}")
    desde_aplicaciones(a)
    a = mundo.app
    cerrar(a)
    try:
        a = abrir(INSTALADA, como=por_el_menu, plazo=30)
        como = "buscándola en el menú Inicio"
    except NoEsta:
        tecla("escape")
        a = abrir(INSTALADA, como=lambda: os.startfile(MENU))
        como = "por su acceso directo (la búsqueda del menú no la abrió en esta máquina)"
    p = a.tardo["preguntas de Windows"]
    a.nodos("abrir_burbuja", plazo=30)
    nombre = json.loads((DATOS / "perfil.json").read_text(encoding="utf-8"))["datos"]["nombre"]
    juzgar("7", a.p.ruta().lower() == str(INSTALADA).lower() and not p and nombre == "Tomás", f"abierta {como}: corre {a.p.ruta()}, con el perfil de «{nombre}»; Windows preguntó: {p or 'nada'}")
    cerrar(a)
    # Un enlace con Burbuja cerrada, y otro con ella abierta.
    a = abrir(INSTALADA, como=lambda: con_start_process(DE_SALA))
    p = a.tardo["preguntas de Windows"]
    m = a.espera_hoja("enlace_burbuja_titulo", 30)
    nombre, _ = foto("enlace-abre-la-instalada", a)
    juzgar("7", a.p.ruta().lower() == str(INSTALADA).lower(), f"Start-Process con un enlace abre la copia instalada y pregunta «{m.titulo}»; Windows preguntó: {p or 'nada'} ({nombre})")
    a.escapa()
    con_start_process(DE_AMIGO)
    preguntas = []
    bien, _ = a.sigue(lambda m: contestar(preguntas) or m.titulo in T["enlace_amistad_titulo"], 20)
    dicen = no_se_cierra(a)
    juzgar("7", bien and not dicen, f"y con ella abierta lo recibe la misma ventana ({bien}); la segunda copia {f'NO se cierra y dice {dicen}' if dicen else 'se cierra sola'}; "
           f"Windows preguntó: {preguntas or 'nada'}")
    a.escapa()
    # Licencias.
    a.abre("casa_tu", "casa_tu")
    a.toca("licencias")
    v = esperar(lambda: [v for v in ventanas() if "LICENCIAS" in v.titulo.upper()], 15)
    time.sleep(1.5)
    nombre, _ = foto("licencias", pantalla=True)
    largo = (DATOS / "LICENCIAS.txt").stat().st_size if (DATOS / "LICENCIAS.txt").exists() else 0
    juzgar("7", v and largo > 50_000, f"«Licencias» abre {[str(x) for x in v or []]}, de {largo // 1024} KB ({nombre})")
    quitar_notas()
    a.al_frente()
    a.escapa()


# --- Quitar ---

def pedir_que_se_quite(a, perfil, retrato):
    """Con qué código termina, en cuántos segundos, y a los cuántos desaparece el programa."""
    en_mas_ajustes(a)
    a.abre("quitar_burbuja", "quitar_burbuja")
    if perfil:
        a.toca("borrar_tambien", "switch")
    permiso = esperar(lambda: a.mirar().dice("quitar_pide_permiso"), 6)
    time.sleep(0.6)
    nombre, _ = foto(retrato, a)
    dice = "quitar_con_perfil" if perfil else "quitar_explicado"
    juzgar("9", permiso and a.mirar().dice(dice), f"la hoja explica qué se va y avisa que Windows va a pedir permiso: {a.mirar().parrafos} ({nombre})")
    a.toca("quitar")
    t0, preguntas = a.apreto, []
    mundo.app = None
    salio = esperar(lambda: contestar(preguntas) or not a.p.vive(), 60)
    fin = round(time.perf_counter() - t0, 1)
    if not salio:
        foto(f"{retrato}-no-termina", pantalla=True)
    fuera = esperar(lambda: not INSTALADA.parent.exists(), 40)
    juzgar("9", salio and a.p.codigo() == 0 and fuera, f"termina en {fin} s con código {a.p.codigo()}; el programa desaparece a los {time.perf_counter() - t0:.1f} s")
    time.sleep(1)


def quitarla():
    mundo.deja_reglas = True  # aquí ya no se borra lo que Windows deje escrito
    # Desde la copia instalada, después de usar la sala y sin borrar el perfil.
    a = casa()
    instalar(a)
    cerrar(a)
    abrir(INSTALADA)
    sala()
    a = casa()
    time.sleep(2)
    perfil = (DATOS / "perfil.json").read_bytes()
    print("  antes de quitarla:", lo_suyo())
    pedir_que_se_quite(a, False, "quitar-sin-perfil")
    foto("quitada", pantalla=True)
    queda = lo_suyo()
    datos = queda.pop("datos", [])
    juzgar("9", not queda, f"quitada desde la instalada, de lo que promete quitar se queda: {queda or 'nada'}")
    juzgar("9", "llave" in " ".join(datos) and (DATOS / "perfil.json").read_bytes() == perfil, f"el perfil se conserva: {datos}")
    # Con la descargada: la instala, usa la sala, y la quita ella misma con todo y perfil.
    a = abrir(DESCARGADA)
    a.nodos("abrir_burbuja", plazo=30)
    instalar(a)
    juzgar("9", INSTALADA.exists() and MENU.exists(), "al volver sigue siendo la misma persona, y se puede poner otra vez en el menú Inicio")
    sala()
    a = casa()
    time.sleep(2)
    guardar_registro()
    pedir_que_se_quite(a, True, "quitar-con-perfil")
    queda = lo_suyo()
    juzgar("9", not queda, f"quitada desde la descargada con el perfil, se queda: {queda or 'nada'}")
    # Sin instalar, en ese lugar está «Borrar mi perfil y mis amigos».
    a = abrir(DESCARGADA)
    nacer(a, "Inés")
    en_mas_ajustes(a)
    a.abre("borrar_perfil", "borrar_perfil_pregunta")
    nombre, _ = foto("borrar-perfil", a)
    a.toca("borrar")
    mundo.app = None
    juzgar("9", a.p.espera(20) and a.p.codigo() == 0 and not DATOS.exists(), f"sin instalar, «{T['borrar_perfil'][0]}» cierra Burbuja y no deja su carpeta: "
           f"{sorted(x.name for x in DATOS.iterdir()) if DATOS.exists() else 'ya no está'} ({nombre})")
    # Todo lo que sigue nombrando a Burbuja o a Wintun en esta PC.
    nuevo = sorted(inventario() - (mundo.antes or set()))
    (mundo.salida / "lo-que-quedo.txt").write_text(tapar("\n".join(nuevo)), encoding="utf-8")
    de_windows = re.compile(r"Prefetch|AppCompatFlags|MuiCache|UserAssist|\\bam\\|RunMRU|RecentDocs|\\Recent\\|FeatureUsage|ComDlg32|CIDSizeMRU|SharedAccess\\Epoch|"
                            r"ApplicationAssociationToasts|UFH\\SHC|Downloads|Notepad|TypedPaths|Search|CloudStore|C:\\Juegos|Carrera", re.I)
    suyos = [x for x in nuevo if not de_windows.search(x)]
    anotar("9", "DATO", f"en el registro y en el disco, además de la huella que Windows guarda de todo programa ({len(nuevo) - len(suyos)} renglones), se quedan {len(suyos)}: {suyos or 'nada'}")
    olvidar_reglas()
    mundo.deja_reglas = False
