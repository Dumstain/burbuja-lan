"""Burbuja abierta en Windows y manejada como lo haría una persona: tocar, teclear, abrir y cerrar hojas, y llegar a la casa o a la sala."""
import ctypes, re, subprocess, time
from ctypes import wintypes as w

from ventana_comun import esperar, pintada

from windows.avisos import atender, contestar
from windows.manos import apretar, apuntar, clic, escribir, raton, rueda, tecla, traer_al_frente
from windows.ojos import TOCABLES, Mirada, foto, medir, mundo, ojos, recorte
from windows.puesto import DESCARGADA, INSTALADA, MENU, registro
from windows.sistema import NoEsta, Proceso, T, Ventana, adentro_de, burbujas, caja_de, dichos, principal, procesos, u32, ventanas


class App:
    """La ventana de Burbuja abierta."""

    def __init__(self, v):
        self.hwnd, self.p, self.tardo, self.apreto = v.hwnd, Proceso(v.pid), {}, 0

    def caja(self):
        return caja_de(self.hwnd)

    def adentro(self):
        return adentro_de(self.hwnd)

    def escala(self):
        return (u32.GetDpiForWindow(self.hwnd) or 96) / 96

    def medida(self):
        l, t, r, b = self.caja()
        return f"{r - l}×{b - t} al {round(100 * self.escala())} % en ({l},{t})"

    def poner_medida(self, ancho, alto):
        """Como si la persona la estirara. Una ventana agrandada primero se restaura: si no, Windows mueve el marco y no lo de adentro."""
        if self.agrandada() or self.guardada():
            u32.ShowWindow(self.hwnd, 9)
            time.sleep(0.8)
        e = self.escala()
        u32.SetWindowPos(self.hwnd, None, 60, 40, round(ancho * e), round(alto * e), 0x14)
        time.sleep(1.2)

    def vive(self):
        return self.p.vive() and bool(u32.IsWindow(self.hwnd))

    def guardada(self):
        return bool(u32.IsIconic(self.hwnd))

    def agrandada(self):
        return bool(u32.IsZoomed(self.hwnd))

    def mirar(self):
        return Mirada(self)

    def es_la_del_frente(self):
        return u32.GetForegroundWindow() == self.hwnd

    def al_frente(self):
        if mundo.vigia and mundo.vigia.pregunta:
            atender()
        if self.guardada():
            u32.ShowWindow(self.hwnd, 9)
            time.sleep(0.6)
        if self.es_la_del_frente():
            return True
        if not traer_al_frente(self.hwnd):
            l, t, _, _ = self.caja()
            clic(round(l + 260 * self.escala()), round(t + 32 * self.escala()))
        return bool(esperar(self.es_la_del_frente, 1.5))

    # --- Tocar ---

    def nodos(self, clave, papel=None, plazo=10, **huecos):
        r = esperar(lambda: [n for n in self.mirar().busca(clave, papel, **huecos) if n.activo], plazo, 0.15)
        if not r:
            m = self.mirar()
            se_ve = [n.nombre for n in m.dentro if n.papel in TOCABLES]
            raise NoEsta(f"no aparece «{dichos(clave, **huecos)[0]}» en {plazo} s. Frase: «{m.frase}», hoja: {m.titulo}, se puede tocar: {se_ve}")
        return r

    def hallar(self, clave, papel=None, plazo=10, cual=0, **huecos):
        """Lo busca, baja la hoja con la rueda si hace falta y espera a que se quede quieto. Bajando se tiene más paciencia: una
        hoja larga, en la ventana agrandada y dibujada por software, tarda."""
        t0, antes, bajando, desde = time.perf_counter(), None, False, None
        while True:
            falta = t0 + (60 if bajando else plazo) - time.perf_counter()
            n = self.nodos(clave, papel, max(0.5, falta), **huecos)[cual]
            # Lo que la rueda no mueve va fijo, como los botones de abajo de una hoja larga: ya está donde se toca.
            if desde and desde[0] != n.caja:
                desde = None
            movio = not (desde and time.perf_counter() - desde[1] > 4) and self.acercar(n)
            if movio and not desde:
                desde = n.caja, time.perf_counter()
            bajando |= movio
            if movio and falta <= 0:
                raise NoEsta(f"«{clave}» no se deja traer a la vista con la rueda: {n}")
            if not movio and (falta <= 0 or antes and all(abs(a - b) <= 4 for a, b in zip(antes, n.caja))):
                return n
            antes = None if movio else n.caja
            time.sleep(0.12)

    def acercar(self, n):
        """Un empujón con la rueda si no está a la vista. Dice si hizo falta."""
        m = self.mirar()
        if not m.barra or n.nombre in T["cerrar"] or all(n.id != x.id for x in m.dentro):
            return False
        (arriba, abajo), y = m.zona(), n.centro[1]
        if arriba <= y <= abajo:
            return False
        raton(*m.medio())
        falta = (abajo - y if y > abajo else arriba - y) / (40 * self.escala())
        rueda(int(max(-8, min(8, falta - 1 if falta < 0 else falta + 1))))
        return True

    def apretar(self, x, y, que):
        """Un clic en la ventana. Antes de apretar mira que no haya otra encima, como cualquiera."""
        for _ in range(4):
            self.al_frente()
            l, t, r, b = self.caja()
            if not (l <= x < r and t <= y < b):
                raise NoEsta(f"«{que}» queda en ({x},{y}), fuera de la ventana, que está en {(l, t, r, b)}")
            apuntar(x, y)
            encima = u32.GetAncestor(u32.WindowFromPoint(w.POINT(x, y)), 2)
            if encima == self.hwnd:
                break
            if not atender():
                print(f"  (¡ojo! sobre «{que}» está otra ventana: {Ventana(encima)})")
                time.sleep(0.6)
        self.apreto = time.perf_counter()
        apretar()

    def toca(self, clave, papel=None, plazo=10, cual=0, **huecos):
        """Le da un clic, y otro si en tres segundos no cambió nada: dibujando por software hay cuadros tan lentos que un toque se
        pierde. Cuándo fue el último queda en `apreto`."""
        for vez in range(3):
            n = self.hallar(clave, papel, plazo, cual, **huecos)
            opcion, antes = n.papel in ("switch", "radio"), self._huella()
            self.apretar(*n.centro, clave)
            if n.elegido or n.papel == "textbox" or esperar((lambda: self._cambio(n)) if opcion else (lambda: self._huella() != antes), 3, 0.1) or clave.startswith("copiar"):
                break
            mundo.perdidos += 1
            print(f"  (el toque {vez + 1} en «{clave}» no hizo nada)")
            if vez and not opcion:
                break
        return n

    def _cambio(self, n):
        x = next((x for x in self.mirar().nodos if x.id == n.id), None)
        return not x or (x.elegido, x.encendido) != (n.elegido, n.encendido)

    def _huella(self):
        """Lo que se ve, sin contar por dónde anda cada burbuja."""
        return u32.GetForegroundWindow(), [(n.papel, n.nombre, n.valor, n.activo, n.elegido, n.encendido) for n in self.mirar().nodos]

    def del_techo(self, clave, hasta=None):
        """Los botones de la ventana, que se llaman igual que otros de adentro. Con `hasta`, insiste si no pasó nada."""
        for vez in range(3):
            m = self.mirar()
            n = next((n for n in m.nodos if n.papel == "button" and n.nombre in T[clave] and n.caja[1] < m.techo - 20 * self.escala()), None)
            if not n:
                raise NoEsta(f"no está «{clave}» en el techo")
            self.apretar(*n.centro, clave)
            if not hasta or esperar(hasta, 4, 0.02):
                return True
            mundo.perdidos += 1
            print(f"  (el toque {vez + 1} en «{clave}» del techo no hizo nada)")
        return False

    def guardar(self):
        """A la barra de tareas, con su botón."""
        if not self.del_techo("minimizar", self.guardada):
            raise NoEsta("el botón de minimizar no guarda la ventana")

    # --- Hojas ---

    def abre(self, boton, titulo, **huecos):
        """Toca el botón que abre una hoja y la espera. Si no se abrió, toca otra vez."""
        for vez in range(3):
            self.toca(boton)
            try:
                return self.espera_hoja(titulo, 5, **huecos)
            except NoEsta:
                if vez == 2:
                    raise
                mundo.perdidos += 1
                print(f"  (el toque {vez + 1} en «{boton}» no abrió nada)")

    def espera_hoja(self, clave, plazo=8, **huecos):
        nombres = dichos(clave, **huecos)
        if not esperar(lambda: self.mirar().titulo in nombres, plazo, 0.15):
            raise NoEsta(f"no se abrió la hoja «{nombres[0]}»; hay: {self.mirar().titulo}")
        time.sleep(0.5)  # termina de crecer
        return self.mirar()

    def capsulas(self):
        """Cómo se leen las de su pestaña: son los únicos botones altos, y dicen su nombre y cómo están. Eso último cambia cuando se
        terminan de buscar los juegos."""
        def hay():
            return [n.nombre for n in self.mirar().dentro if n.papel == "button" and n.caja[3] - n.caja[1] > 100 * self.escala()]
        antes, ahora = None, hay()
        for _ in range(12):
            if ahora and antes == ahora:
                break
            time.sleep(0.6)
            antes, ahora = ahora, hay()
        return ahora

    def usa_capsula(self):
        """La que se está viendo de cerca. El botón dice otra cosa si no se encontró su juego."""
        self.toca("usarla_igual" if self.mirar().busca("usarla_igual") else "usar_capsula")

    def sin_hoja(self, plazo=3):
        return bool(esperar(lambda: not self.mirar().hoja, plazo, 0.1))

    def escapa(self, plazo=3):
        """Escape cierra la hoja. Dice si se cerró."""
        tecla("escape")
        return self.sin_hoja(plazo)

    def sigue(self, hasta, plazo, cada=0.15):
        """Lo que va diciendo la ventana, con su segundo, hasta que `hasta(mirada)` sea cierto."""
        vio, t0 = [], time.perf_counter()
        while True:
            m = self.mirar()
            ahora = (m.frase, m.titulo, *m.avisos)
            if not vio or vio[-1][1] != ahora:
                vio.append((round(time.perf_counter() - t0, 1), ahora))
            if hasta(m):
                return True, vio
            if time.perf_counter() - t0 > plazo:
                return False, vio
            time.sleep(cada)

    # --- Teclado ---

    def enfocado(self):
        n = ojos.enfocado()
        return n if n and n.pid == self.p.pid else None

    def tabula(self):
        """Un Tab, y quién tiene el foco cuando la ventana ya lo movió."""
        antes = self.enfocado()
        tecla("tab")
        return esperar(lambda: (x := self.enfocado()) and (not antes or x.id != antes.id) and x, 0.9, 0.05) or self.enfocado()

    def recorrer(self, tope=90):
        """Tab hasta dar la vuelta: por dónde pasa el foco, y lo que se puede tocar y no alcanza. De las opciones que van juntas
        solo cuenta la elegida: a las demás se llega con las flechas."""
        self.al_frente()
        pasos, vistos = [], set()
        for _ in range(tope):
            n = self.tabula()
            if not n or n.papel not in TOCABLES | {"heading"}:
                if None in vistos:
                    break
                vistos.add(None)
                continue
            if n.id in vistos:
                break
            vistos.add(n.id)
            pasos.append(n)
        return pasos, [x.nombre for x in self.mirar().dentro if x.papel in TOCABLES and x.activo and x.id not in vistos
                       and (x.enfocable or x.papel != "radio")]

    def con_tab(self, clave, papel=None, tope=60, **huecos):
        """Llega con Tab hasta algo. No lo toca."""
        nombres = dichos(clave, **huecos)

        def es(n):
            return n and n.nombre in nombres and (n.papel == papel if papel else n.papel in TOCABLES)
        self.al_frente()
        n = self.enfocado()
        for _ in range(tope):
            if es(n):
                time.sleep(0.2)
                if es(self.enfocado()):
                    return n
            n = self.tabula()
        raise NoEsta(f"con {tope} veces Tab no se llega a «{nombres[0]}»")


# --- Abrir y cerrar ---

def lo_escrito(cuadro):
    """Lo que dice el renglón de un cuadro de Windows; None si no tiene renglón."""
    lista = u32.FindWindowExW(cuadro, None, "ComboBox", None)
    renglon = u32.FindWindowExW(lista or cuadro, None, "Edit", None)
    if not renglon:
        return None
    b = ctypes.create_unicode_buffer(4000)
    u32.SendMessageW(renglon, 0x000D, len(b), ctypes.addressof(b))  # WM_GETTEXT
    return b.value


def ejecutar(orden):
    """Win+R, como una persona. Así Windows le da al programa el derecho de ponerse al frente."""
    for _ in range(3):
        if mundo.vigia and mundo.vigia.pregunta:
            atender()
        tecla("r", "win")
        cuadro = esperar(lambda: [v for v in ventanas() if v.clase == "#32770" and v.titulo in ("Run", "Ejecutar")], 4)
        if cuadro:
            if not esperar(lambda: u32.GetForegroundWindow() == cuadro[0].hwnd, 1.5):
                traer_al_frente(cuadro[0].hwnd)
            time.sleep(0.4)
            # A una máquina ocupada se le puede ir una letra: se revisa lo escrito antes de Enter.
            for vez in range(3):
                if u32.GetForegroundWindow() != cuadro[0].hwnd:
                    break
                tecla("a", "control")
                escribir(orden, 0.02 + 0.04 * vez)
                tecla("suprimir")  # lo que Windows completó por su cuenta
                time.sleep(0.2)
                if esperar(lambda: lo_escrito(cuadro[0].hwnd) in (orden, None), 1):
                    tecla("enter")
                    return True
                print(f"  (en Ejecutar quedó {lo_escrito(cuadro[0].hwnd)!r}; otra vez)")
        tecla("escape")
    return False


def primeros_cuadros():
    return re.findall(r"primer cuadro a los (\d+) ms", registro())


def abrir(programa, argumento="", como=None, plazo=60):
    """Abre el programa con Win+R, o con `como()`, y espera su ventana contestando lo que pregunte Windows. Apunta cuánto tardó."""
    previos, preguntas, cuadros = {p.pid for _, p in burbujas()}, [], len(primeros_cuadros())
    if como:
        como()
    elif not ejecutar(f'"{programa}" {argumento}'.strip()):
        print("  (no salió el cuadro Ejecutar: se abre con el Explorador)")
        subprocess.Popen(["explorer.exe", str(programa)])
    hasta, v = time.perf_counter() + plazo, None
    while not v and time.perf_counter() < hasta:
        contestar(preguntas)
        v = principal(menos=previos)
        time.sleep(0.03)
    if not v:
        foto("no-abre", pantalla=True)
        raise NoEsta(f"no salió la ventana en {plazo} s; procesos: {[(x, p.orden()) for x, p in burbujas()]}; ventanas: {[str(x) for x in ventanas()[:8]]}")
    a, visto = App(v), time.time()
    nacio = a.p.nacio()
    pinto = esperar(lambda: pintada(medir(recorte(a.caja()))), 30, 0.05)
    a.tardo = {"a la vista": round(visto - nacio, 2), "pintada": round(time.time() - nacio, 2) if pinto else None, "preguntas de Windows": preguntas}
    if "--datos" not in argumento:
        primero = esperar(lambda: primeros_cuadros()[cuadros:], 10)
        a.tardo["primer cuadro según ella (ms)"] = int(primero[-1]) if primero else None
    print(f"  abierta: {a.tardo}")
    mundo.app = a
    return a


def otra_copia(a, orden="", como=None):
    """Abre otra copia mientras `a` está abierta."""
    if como:
        como()
    else:
        subprocess.Popen([str(DESCARGADA), *([orden] if orden else [])])
    # Que alcance a nacer: si no, parecería que ya se cerró.
    esperar(lambda: sobran(a), 3, 0.02)


def sobran(a):
    return [p for _, p in burbujas("ventana") if p.pid != a.p.pid]


def no_se_cierra(a, plazo=12):
    """Las otras copias tienen que cerrarse solas después de pasar el recado. Si alguna no, qué dice; y se cierra a la fuerza."""
    if esperar(lambda: not sobran(a), plazo):
        return []
    dicen = []
    for p in sobran(a):
        suyas = [v for v in ventanas() if v.pid == p.pid]
        dicen.append(" | ".join(x for v in suyas for x in ojos.letras(v.hwnd)) or "nada")
        for v in suyas:
            u32.SetForegroundWindow(v.hwnd)
        time.sleep(0.5)
        foto("copia-que-no-se-cierra", pantalla=True)
        p.matar()
    a.al_frente()
    return dicen


def cerrar(a, plazo=20):
    """Con la X. Devuelve cuánto tardó en terminar, o nada si no terminó."""
    a.del_techo("cerrar", lambda: not u32.IsWindowVisible(a.hwnd))
    mundo.app = None
    return round(time.perf_counter() - a.apreto, 2) if a.p.espera(plazo) else None


def nacer(a, nombre="Tomás", menu=False):
    """De la pantalla del nombre a la casa."""
    a.nodos("nacer_pregunta", "textbox", 30)
    a.al_frente()
    escribir(nombre)
    s = a.mirar().busca("menu_inicio", "switch")
    if s and s[0].encendido != menu:
        a.toca("menu_inicio", "switch")
    a.toca("empezar")
    a.nodos("abrir_burbuja", plazo=30)


def casa(tiempo=20):
    """Burbuja abierta en la casa, sin hojas ni sala: de donde sale casi todo."""
    a = mundo.app
    if not (a and a.vive()):
        v = principal()
        a = App(v) if v else abrir(DESCARGADA)
    mundo.app = a
    a.al_frente()
    if esperar(lambda: (m := a.mirar()).busca("nacer_pregunta", "textbox") or m.busca("casa_tu") or m.busca("salir"), 30) and a.mirar().busca("nacer_pregunta", "textbox"):
        nacer(a)
    for _ in range(4):
        if not a.mirar().hoja:
            break
        a.escapa(1.5)
    if a.mirar().busca("salir"):
        a.toca("salir")
        a.nodos("abrir_burbuja", plazo=tiempo)
        if esperar(lambda: mundo.vigia and mundo.vigia.pregunta, 5):
            atender()
    a.nodos("abrir_burbuja", plazo=tiempo)
    return a


def abrir_sala(a, plazo=90):
    """Toca «Abrir mi burbuja», contesta el aviso de la primera vez y espera a que esté lista: si abrió, en cuántos segundos, lo
    que fue diciendo y lo que preguntó Windows."""
    a.toca("abrir_burbuja")
    preguntas, empezo = [], a.apreto

    def ya(m):
        nonlocal empezo
        if m.titulo in T["antes_de_empezar"]:
            a.toca("entendido")
            empezo = a.apreto
        contestar(preguntas)
        return m.frase in T["sala_lista"]
    bien, vio = a.sigue(ya, plazo)
    return bien, round(time.perf_counter() - empezo, 1), vio, preguntas


def sala():
    """Mi burbuja abierta y sin hojas."""
    a = mundo.app
    if a and a.vive() and a.al_frente() and a.mirar().busca("salir"):
        if a.mirar().hoja:
            a.escapa()
        return a
    a = casa()
    bien, _, vio, _ = abrir_sala(a)
    if not bien:
        raise NoEsta(f"la burbuja no abrió: {vio}")
    return a


def instalar(a):
    """«Tú», «Dejar Burbuja en el menú Inicio», si no está ya."""
    if not INSTALADA.exists():
        a.abre("casa_tu", "casa_tu")
        a.toca("menu_inicio", "button")
        esperar(lambda: INSTALADA.exists() and MENU.exists(), 10)
        a.escapa()


def en_mas_ajustes(a):
    """«Tú», con lo de abajo desplegado."""
    a.abre("casa_tu", "casa_tu")
    if not a.mirar().busca("quitar_burbuja") + a.mirar().busca("borrar_perfil"):
        a.toca("mas_ajustes")
        time.sleep(0.6)


# --- Otras ventanas ---

def tapar_con_otra():
    """Pone el Bloc de notas agrandado encima de todo."""
    suya = lambda: next((v for v in ventanas() if v.programa.lower() == "notepad.exe"), None)
    if not suya():
        ejecutar("notepad")
        esperar(suya, 10)
        time.sleep(1)
    if v := suya():
        u32.ShowWindow(v.hwnd, 3)
        traer_al_frente(v.hwnd)


def quitar_notas():
    for pid, n in procesos():
        if n.lower() == "notepad.exe":
            Proceso(pid).matar()
