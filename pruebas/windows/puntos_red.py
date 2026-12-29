"""Puntos 2, 3, 5, 8 y 10: la sala con su tarjeta de verdad, un juego, y que al salir, al cerrar o al matarla no quede nada puesto."""
import hashlib, re, threading, time

from ventana_comun import anotar, esperar, juzgar

from windows.app import abrir, abrir_sala, casa, cerrar, no_se_cierra, otra_copia, quitar_notas, sala, tapar_con_otra
from windows.avisos import atender, contestar, pregunta_en
from windows.manos import arrastrar, escribir, portapapeles, tecla, traer_al_frente, vaciar_portapapeles
from windows.maquina import DE_SALA, DEL_JUEGO, JUEGO, PUERTO, cerrar_juego, firewall_del_juego, juego_abierto
from windows.ojos import foto, mundo
from windows.puesto import (DESCARGADA, Cronista, carpetas, controlador, direccion, en_irse, hay_tarjeta, olvidar_reglas, puertos_udp, puesto,
                            registro, reglas)
from windows.sistema import EJECUTABLES, NoEsta, Proceso, T, Ventana, burbujas, correr, k32, procesos, u32, ventanas

COMPLETA = {"ayudantes": 1, "tarjeta": True, "reglas": 2, "carpetas": 1}


def mi_burbuja():
    a = casa()
    antes = len(mundo.vigia.nuevas)
    a.toca("abrir_burbuja")
    m = a.espera_hoja("antes_de_empezar")
    nombre, _ = foto("antes-de-empezar", a)
    juzgar("2", m.dice("permiso_windows_titulo") and m.dice("confianza_titulo"), f"la primera vez sale «{m.titulo}» y avisa del permiso de Windows ({nombre})")
    a.toca("entendido")
    t0, preguntas = a.apreto, []
    foto("inflando", a)
    bien, vio = a.sigue(lambda m: contestar(preguntas) or m.frase in T["sala_lista"], 90)
    tardo = time.perf_counter() - t0
    time.sleep(1.5)
    nombre, _ = foto("sala", a)
    juzgar("2", bien, f"la sala está lista {tardo:.1f} s después de «Entendido»; lo que fue diciendo: {vio}; Windows preguntó: {preguntas or 'nada'} ({nombre})")
    ip, hay = direccion(), puesto()
    juzgar("2", ip and re.fullmatch(r"192\.168\.\d+\.1", ip), f"la tarjeta «Burbuja LAN» existe con la dirección {ip}")
    juzgar("2", hay == COMPLETA and len(burbujas("ventana")) == 1, f"puesto en la PC: {hay}, con {len(burbujas('ventana'))} ventana; las reglas dicen {list(reglas().values())}")
    renglon = lambda v: [" ".join(x.split()) for x in correr(["netsh", "interface", v, "show", "interfaces"])[1].splitlines() if x.rstrip().endswith("Burbuja LAN")]
    de_enlace = correr(["netsh", "interface", "ipv6", "show", "addresses", "interface=Burbuja LAN"])[1].lower().count("fe80::")
    juzgar("2", not de_enlace and "apagar IPv6" not in registro(), f"la tarjeta según Windows (índice, métrica, MTU, estado): {renglon('ipv4')}; direcciones IPv6 en ella: {de_enlace}")
    ajenas, pregunto = mundo.vigia.nuevas[antes:], pregunta_en(2, t0)
    juzgar("2", not ajenas and not pregunto, f"ventanas ajenas mientras se abría (redes, permisos): {ajenas or 'ninguna'}; Windows {'pregunta' if pregunto else 'no pregunta'} por el firewall")
    atender()
    malas = [b for b in a.p.bibliotecas() if not re.match(r"c:\\(windows\\(system32|winsxs|syswow64|assembly)|programdata\\microsoft\\windows defender)\\", b, re.I) and not b.lower().endswith(EJECUTABLES)]
    juzgar("2", not malas, f"bibliotecas cargadas que no son de Windows: {malas or 'ninguna'}")
    # La invitación.
    a.abre("invitar", "invitar")
    foto("invitar", a)
    forma, huellas = re.compile(r"(Entra a mi burbuja para jugar: https://burbujalan\.com|Join my bubble to play: https://burbujalan\.com/en)"
                                r"/u#[a-z2-7]{52}\.[a-z2-7]{26}(\.[^\s]*)?"), []
    while len(set(huellas)) < 2 and len(huellas) < 4:
        if huellas:
            time.sleep(2)
            a.apretar(*a.hallar("cambiar_enlace").centro, "cambiar_enlace")
            time.sleep(0.5)
            foto("enlace-cambiado", a)
            time.sleep(2)
        vaciar_portapapeles()
        a.apretar(*a.hallar("copiar_invitacion").centro, "copiar_invitacion")
        texto = esperar(portapapeles, 4) or ""
        time.sleep(0.6)  # la palomita sale en el cuadro siguiente
        nombre, _ = foto(f"invitacion-copiada-{len(huellas) + 1}", a)
        huellas.append(hashlib.sha256(texto.encode()).hexdigest())
        juzgar("2", forma.fullmatch(texto), f"«Copiar invitación» deja en el portapapeles la frase y un enlace con la forma esperada ({len(texto)} letras) ({nombre})")
    juzgar("2", len(set(huellas)) == 2, f"«Cambiar enlace» lo cambia por otro; toques que hicieron falta: {len(huellas) - 1} ({nombre})")
    vaciar_portapapeles()
    a.escapa()


def un_juego():
    casa()
    a = sala()  # recién abierta: sin el juego de antes
    a.abre("elegir_juego", "juegos")
    if not a.mirar().busca("tus_juegos", "radio")[0].elegido:
        a.toca("tus_juegos", "radio")
    foto("juegos-en-la-sala", a)
    a.toca("agregar_juego")
    d = esperar(lambda: [v for v in ventanas() if v.clase == "#32770" and v.titulo in T["agregar_juego"]], 15)
    time.sleep(1.2)
    nombre, _ = foto("elegir-archivo", pantalla=True)
    if not juzgar("3", d, f"«Agregar un juego» abre el cuadro de archivos de Windows ({nombre})"):
        raise NoEsta("sin cuadro de archivos")
    # Mientras el cuadro busca sugerencias se le puede ir una letra: se revisa lo escrito antes de Enter, y cada vez se escribe más despacio.
    for vez in range(4):
        escribir(str(DEL_JUEGO), 0.02 + 0.04 * vez)
        time.sleep(0.3)
        vaciar_portapapeles()
        tecla("a", "control")
        tecla("c", "control")
        if esperar(lambda: portapapeles() == str(DEL_JUEGO), 1):
            break
        print("  (la ruta no quedó bien escrita; otra vez)")
    tecla("enter")
    elegido = esperar(lambda: a.mirar().busca("alojar"), 15)
    time.sleep(1)
    nombre, _ = foto("juego-elegido", a)
    juzgar("3", elegido and not a.mirar().hoja, f"escrita su ruta con teclado, el centro dice «Alojar» y la hoja se cierra sola ({nombre})")
    a.toca("alojar")
    v = esperar(juego_abierto, 20, 0.05)
    tardo = Proceso(v[0].pid).nacio() - time.time() + time.perf_counter() - a.apreto if v else 0
    time.sleep(1.5)
    nombre, _ = foto("juego-abierto", pantalla=True)
    juzgar("3", v, f"«Alojar» abre el juego en {tardo:.1f} s; al frente queda {Ventana(u32.GetForegroundWindow())} ({nombre})")
    time.sleep(4)
    a.al_frente()
    time.sleep(1)
    foto("sala-con-juego-abierto", a)
    a.abre("escudo", "escudo")
    suyas = lambda: [x for x in a.mirar().dentro if x.papel == "switch" and str(PUERTO) in x.nombre]
    esperar(lambda: len(suyas()) >= 2, 12)
    time.sleep(0.5)
    nombre, _ = foto("escudo-con-juego", a)
    juzgar("3", len(suyas()) == 2 and all(x.encendido for x in suyas()), f"la sala lo nota: en el Escudo salen {[x.nombre for x in suyas()]}, abiertos ({nombre})")
    a.escapa()
    # Con el juego ya abierto: si el centro todavía se deja tocar, no debe abrir otro.
    m = a.mirar()
    centro = m.busca("alojar") or m.busca("jugando_a", juego=JUEGO)
    if centro and centro[0].activo:
        a.toca("alojar")
        time.sleep(4)
    cuantos = len([1 for _, n in procesos() if n == DEL_JUEGO.name])
    nombre, _ = foto("alojar-otra-vez", pantalla=True)
    juzgar("3", centro and cuantos == 1, f"con el juego abierto el centro dice «{centro[0].nombre if centro else 'otra cosa'}» y no se abre otro "
           f"({cuantos} abierto); al frente queda «{Ventana(u32.GetForegroundWindow()).titulo}» ({nombre})")
    cerrar_juego()
    a.al_frente()
    a.abre("escudo", "escudo")
    limpio = esperar(lambda: a.mirar().dice("nada_a_la_vista"), 15)
    nombre, _ = foto("escudo-al-cerrar-el-juego", a)
    juzgar("3", limpio, f"al cerrar el juego el Escudo dice «{T['nada_a_la_vista'][0]}»: {bool(limpio)}; salen {[x.nombre for x in a.mirar().dentro if x.papel == 'switch']} ({nombre})")
    a.escapa()
    # Lo que pasa si la persona dijo que no cuando Windows le preguntó por su juego.
    firewall_del_juego("block")
    a.toca("alojar")
    bien, vio = a.sigue(lambda m: any(DEL_JUEGO.name in x for x in m.avisos), 25)
    nombre, _ = foto("firewall-bloquea", a)
    juzgar("3", bien, f"con el juego bloqueado en el firewall lo avisa: {vio[-2:]} ({nombre})")
    cerrar_juego()
    firewall_del_juego("allow")


def enlace_en_mi_sala():
    a = sala()
    otra_copia(a, DE_SALA)
    m = a.espera_hoja("enlace_burbuja_titulo", 60)
    nombre, _ = foto("enlace-con-mi-sala-abierta", a)
    juzgar("6", m.dice("se_cerrara_tu_burbuja"), f"con mi burbuja abierta, un enlace avisa que se va a cerrar ({nombre})")
    dicen = no_se_cierra(a)
    juzgar("6", not dicen, f"la segunda copia se cierra sola{f': NO, y dice {dicen}' if dicen else ''}")
    a.toca("ahora_no")
    time.sleep(1.5)
    juzgar("6", not a.mirar().hoja and hay_tarjeta() and a.mirar().busca("salir"), "«Ahora no» deja mi burbuja como estaba")


# --- Salir ---

def sale(a, con_la_equis=False, retrato=None):
    """Sale de la burbuja con «Salir» o cerrando la ventana: en cuántos segundos se va todo, qué se queda, en qué orden se fue, y a
    los cuántos segundos preguntó Windows por el firewall, si preguntó. `retrato`: cómo se llama la foto de cómo queda la pantalla."""
    mundo.momento = f"al salir con {'la X' if con_la_equis else '«Salir»'}"
    cronista = Cronista(a.p.pid)
    if con_la_equis:
        a.del_techo("cerrar", lambda: not u32.IsWindowVisible(a.hwnd))
    else:
        a.toca("salir")
    t0 = a.apreto
    tardo, quedan, orden = cronista.cuenta(t0)
    pregunto = pregunta_en(6, t0)
    if retrato:
        foto(retrato, pantalla=True)
    atender()
    if con_la_equis:
        if not a.p.espera(15):
            quedan["ventana"] = 1
        mundo.app = None
    return tardo, quedan, orden, pregunto


def salir_de_la_burbuja():
    a = sala()
    time.sleep(2)
    antes = puesto()
    anotar("5", "DATO", f"puertos UDP de Burbuja con la sala abierta: {sorted(puertos_udp(a.p.pid))}")
    tardo, quedan, orden, pregunto = sale(a, retrato="casa-al-salir")
    juzgar("5", antes == COMPLETA and not quedan, f"antes {antes}; al salir todo se va en {tardo} s; se queda: {quedan or 'nada'}; en este orden: {orden}")
    juzgar("5", not pregunto, f"Windows {f'pregunta por el firewall {pregunto} s después de «Salir»' if pregunto else 'no pregunta nada'}")
    anotar("5", "DATO", f"el controlador se queda a propósito para la próxima: {controlador()}")
    a.nodos("abrir_burbuja", plazo=15)
    juzgar("5", a.mirar().frase in T["sin_amigos"], f"la casa dice «{a.mirar().frase}»; avisos: {a.mirar().avisos or 'ninguno'}")
    bien, tardo, vio, _ = abrir_sala(a)
    juzgar("5", bien and puesto() == COMPLETA, f"se puede volver a abrir: lista en {tardo} s, {vio}")
    casa()
    bloqueada()


def bloqueada():
    """Como si alguna vez hubieran contestado «Cancelar» a la pregunta del firewall: las dos reglas que Windows escribe."""
    mundo.deja_reglas = True
    for p in ("tcp", "udp"):
        correr(["netsh", "advfirewall", "firewall", "add", "rule", "name=Burbuja LAN", "dir=in", "action=block", f"program={DESCARGADA}", f"protocol={p}", "profile=public"])
    a = sala()
    a.abre("escudo", "escudo")
    dice = esperar(lambda: a.mirar().dice("firewall_bloquea", programa=DESCARGADA.name), 10)
    nombre, _ = foto("escudo-con-burbuja-bloqueada", a)
    juzgar("5", dice, f"con Burbuja bloqueada en el firewall de Windows el Escudo lo dice: {a.mirar().parrafos} ({nombre})")
    a.escapa()
    casa()
    olvidar_reglas()
    mundo.deja_reglas = False


def vueltas():
    """Abrir y salir muchas veces: ¿la tarjeta nace siempre?, ¿se va todo siempre, sin que Windows pregunte? Las dos cosas fallan solo
    de vez en cuando."""
    cuenta, sin_tarjeta = [], lambda: len(re.findall(r"sin tarjeta de red|tarjeta de red se murió", registro()))
    for n in range(1, 9):
        a = casa()
        mundo.momento, muertes = "al abrir la burbuja", sin_tarjeta()
        bien, lista, vio, _ = abrir_sala(a, 40)
        time.sleep(3)
        r = {"vuelta": n, "lista": lista if bien else None, "tarjeta muerta": sin_tarjeta() > muertes}
        if r["tarjeta muerta"]:
            foto("tarjeta-muerta", a)
            print("  ", vio, registro().splitlines()[-4:])
        tardo, quedan, orden, pregunto = sale(a, n % 2 == 0)
        r |= {"se va todo en": tardo, "se queda": quedan, "Windows pregunta": pregunto, "orden": orden}
        cuenta.append(r)
        print(f"  {r}")
    muertas, preguntas = [r["vuelta"] for r in cuenta if r["tarjeta muerta"]], [r for r in cuenta if r["Windows pregunta"]]
    juzgar("2", not muertas and all(r["lista"] for r in cuenta), f"abre bien en {len([r for r in cuenta if r['lista'] and not r['tarjeta muerta']])} de {len(cuenta)} vueltas, lista en "
           f"{sorted(r['lista'] or 99 for r in cuenta)} s; la tarjeta murió al nacer en: {muertas or 'ninguna'}")
    juzgar("5", not any(r["se queda"] for r in cuenta), f"al salir todo se va en {[r['se va todo en'] for r in cuenta]} s; se queda: {[r['se queda'] for r in cuenta if r['se queda']] or 'nada'}")
    juzgar("5", not preguntas, f"al salir Windows pregunta por el firewall en {len(preguntas)} de {len(cuenta)} vueltas: {[(r['vuelta'], r['Windows pregunta'], r['orden']) for r in preguntas]}")


def tras_el_permiso():
    """Al terminar de pedirlo, Windows puede dejar a Burbuja guardada o detrás de otra ventana. Aquí lo da sin preguntar: en cuanto nace el ayudante se
    le hace eso mismo a la ventana, y tiene que regresar sola."""
    casa()
    tapar_con_otra()
    notas = next(v.hwnd for v in ventanas() if v.programa.lower() == "notepad.exe")
    guardar, tapar = lambda a: u32.ShowWindow(a.hwnd, 6), lambda a: traer_al_frente(notas)
    for vez, (como, esconder, agrandada) in enumerate((("guardada", guardar, False), ("guardada", guardar, True), ("detrás de otra", tapar, False))):
        a, vio = casa(), []
        if agrandada:
            u32.ShowWindow(a.hwnd, 3)
            esperar(a.agrandada, 5)

        def al_nacer():
            if esperar(lambda: burbujas("ayudante"), 30, 0.01):
                threading.Thread(target=esconder, args=(a,)).start()
                t0 = time.perf_counter()
                while (t := time.perf_counter() - t0) < 4:
                    esta = "guardada" if a.guardada() else "al frente" if a.es_la_del_frente() else "detrás de otra"
                    if not vio or vio[-1][1] != esta:
                        vio.append((round(t, 2), esta))
                    time.sleep(0.005)

        mirando = threading.Thread(target=al_nacer)
        mirando.start()
        a.toca("abrir_burbuja")
        mirando.join()
        nombre, _ = foto(f"tras-el-permiso-{vez + 1}", pantalla=True)
        juzgar("2", como in [x for _, x in vio] and vio[-1][1] == "al frente", f"si al dar el permiso queda {como}, regresa sola: {vio} ({nombre})")
        juzgar("2", a.agrandada() == agrandada, f"y regresa {'agrandada' if agrandada else 'del tamaño que tenía'}")
        juzgar("2", a.sigue(lambda m: m.frase in T["sala_lista"], 60)[0], "y la burbuja queda lista")
        if agrandada:
            u32.ShowWindow(a.hwnd, 9)
    casa()
    quitar_notas()


# --- A la fuerza ---

def a_la_fuerza():
    # Windows quita la tarjeta para reinstalarla y la devuelve: el ayudante la enciende otra vez, sin otro permiso, y la persona ni se entera.
    a = sala()
    mundo.momento = "cuando Windows reinstala la tarjeta con la sala abierta"
    ayudante, t0 = burbujas("ayudante")[0][1].pid, time.perf_counter()
    salio, dijo = correr(["pnputil", "/restart-device", r"SWD\Wintun\{3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}"])
    _, vio = a.sigue(lambda m: False, 6)
    calla = not any(x in T["no_se_ven"] for _, dice in vio for x in dice)
    sigue = puesto() == COMPLETA and direccion() and [p.pid for _, p in burbujas("ayudante")] == [ayudante]
    pregunto = pregunta_en(1, t0)
    juzgar("8", salio == 0 and calla and sigue and not pregunto, f"Windows reinstala la tarjeta ({salio}: {' '.join(dijo.split())}): la ventana dice {vio}; "
           f"{'sigue' if sigue else 'NO sigue'} el mismo ayudante, con {puesto()}; Windows {'pregunta' if pregunto else 'no pregunta'} por el firewall")
    atender()
    # El ayudante, con la sala abierta.
    mundo.momento = "al matar al ayudante con la sala abierta"
    burbujas("ayudante")[0][1].matar()
    time.sleep(0.3)
    bien, vio = a.sigue(lambda m: m.busca("activar_red"), 15)
    nombre, _ = foto("ayudante-muerto", a)
    juzgar("8", bien and a.vive(), f"matan al ayudante: la ventana sigue viva y dice {vio} ({nombre})")
    time.sleep(2)
    anotar("8", "DATO", f"lo que queda puesto sin el ayudante: {puesto()}")
    mundo.momento = "con «Activar la red»"
    a.toca("activar_red")
    t0 = a.apreto
    bien, vio = a.sigue(lambda m: m.frase in T["sala_lista"], 60)
    juzgar("8", bien and puesto() == COMPLETA, f"«Activar la red» la repone: {vio}; queda {puesto()}")
    pregunto = pregunta_en(6, t0)
    juzgar("8", not pregunto, f"al activar la red de nuevo Windows {f'pregunta por el firewall, a los {pregunto} s' if pregunto else 'no pregunta nada'}")
    atender()
    burbujas("ayudante")[0][1].matar()
    time.sleep(1.5)
    a.toca("salir")
    a.nodos("abrir_burbuja", plazo=20)
    bien, vio = a.sigue(lambda m: any(x in T["restos"] for x in m.avisos), 12)
    nombre, _ = foto("casa-con-restos", a)
    hay = {k: v for k, v in puesto().items() if v}
    juzgar("8", bien or not hay, f"matan al ayudante y la persona sale: queda {hay or 'nada'}; la casa ofrece limpiar: {bien} {vio[-1:]} ({nombre})")
    # Burbuja, con la sala abierta: el ayudante debe limpiar solo.
    a = sala()
    mundo.momento = "al matar a Burbuja con la sala abierta"
    cronista, t0 = Cronista(a.p.pid), time.perf_counter()
    a.p.matar()
    mundo.app = None
    tardo, quedan, orden = cronista.cuenta(t0)
    juzgar("8", not quedan, f"matan a Burbuja con la sala abierta: el ayudante limpia solo en {tardo} s; se queda: {quedan or 'nada'}; en este orden: {orden}")
    a = abrir(DESCARGADA)
    a.nodos("abrir_burbuja", plazo=30)
    _, vio = a.sigue(lambda m: any(x in T["restos"] for x in m.avisos), 6)
    juzgar("8", not a.mirar().busca("quitar_restos"), f"al volver a abrir no ofrece quitar nada, porque no quedó nada: {vio[-1:]}")
    # Los dos a la vez, como en un corte de luz.
    a = sala()
    for _, p in burbujas("ayudante") + burbujas("ventana"):
        k32.TerminateProcess(p.asa, 1)
    mundo.app = None
    time.sleep(2)
    hay = puesto()
    a = abrir(DESCARGADA)
    a.nodos("abrir_burbuja", plazo=30)
    bien, vio = a.sigue(lambda m: m.busca("quitar_restos"), 15)
    time.sleep(0.6)
    nombre, _ = foto("ofrece-limpiar", a)
    juzgar("8", bien, f"matan a los dos a la vez: queda {hay}; al volver a abrir lo ofrece: {vio} ({nombre})")
    a.con_tab("quitar_restos")
    foto("ofrece-limpiar-con-tab", a)
    a.toca("quitar_restos")
    t0, preguntas = a.apreto, []
    limpio = esperar(lambda: contestar(preguntas) or not (reglas() or carpetas() or burbujas("ayudante") or hay_tarjeta()), 40)
    tardo = time.perf_counter() - t0
    _, vio = a.sigue(lambda m: False, 3)
    juzgar("8", limpio, f"«{T['quitar_restos'][0]}» lo quita en {tardo:.1f} s: queda {puesto()}, controlador {controlador() or 'ninguno'}; después dice {vio[-2:]}")


def con_la_equis():
    a = sala()
    mundo.momento = "al cerrar con la X y la sala abierta"
    foto("antes-de-la-equis", a)
    cronista = Cronista(a.p.pid)
    oculta = a.del_techo("cerrar", lambda: not u32.IsWindowVisible(a.hwnd))
    t0 = a.apreto
    se_oculto = time.perf_counter() - t0
    salio = a.p.espera(15)
    fin = time.perf_counter() - t0
    tardo, quedan, orden = cronista.cuenta(t0)
    mundo.app = None
    juzgar("10", oculta and salio and a.p.codigo() == 0 and fin < 5 and not quedan and not burbujas(),
           f"la X con la sala abierta: la ventana se va en {se_oculto:.2f} s, el proceso termina en {fin:.2f} s con código {a.p.codigo()} y todo se va en {tardo} s; "
           f"se queda: {quedan or 'nada'}; procesos: {len(burbujas())}; en este orden: {orden}")
    pregunto = pregunta_en(8, t0)
    nombre, _ = foto("despues-de-la-equis", pantalla=True)
    juzgar("10", not pregunto, f"después de cerrar Windows {f'pregunta por el firewall, a los {pregunto} s' if pregunto else 'no pregunta nada'} ({nombre})")
    atender()
    # Guardada en la barra de tareas, con «Cerrar ventana» del sistema.
    a = sala()
    a.guardar()
    time.sleep(1)
    t0 = time.perf_counter()
    u32.PostMessageW(a.hwnd, 0x10, 0, 0)
    salio = a.p.espera(15)
    fin, quedan = time.perf_counter() - t0, en_irse()
    if not salio:
        a.p.matar()
    mundo.app = None
    juzgar("10", salio and not quedan, f"guardada y cerrada desde la barra de tareas: termina en {fin:.2f} s con código {a.p.codigo()}; se queda: {quedan or 'nada'}")
    # Recuerda su lugar.
    a = casa()
    l, t, _, _ = a.caja()
    arrastrar(l + 300, t + 32, -170, 60)
    movida = a.caja()
    juzgar("10", abs(movida[0] - l + 170) < 25 and abs(movida[1] - t - 60) < 25, f"se arrastra por el techo: {(l, t)} → {movida[:2]}")
    fin = cerrar(a)
    a = casa()
    juzgar("10", fin and all(abs(x - y) <= 2 for x, y in zip(a.caja(), movida)), f"cerrar en la casa tarda {fin} s; al volver a abrir recuerda su lugar: {movida} → {a.caja()}")
