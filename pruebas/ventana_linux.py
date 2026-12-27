"""Abre la ventana de Burbuja en Linux con el .deb instalado de verdad, le toma fotos y comprueba lo que se puede medir.

    dbus-run-session -- python3 pruebas/ventana_linux.py --deb salida/burbuja-lan.deb --estudio salida/estudio/burbuja --salida ventana

Es para una máquina desechable: instala y desinstala el paquete con sudo. Necesita Xvfb, openbox, xdotool, wmctrl,
ImageMagick, weston, xdg-utils, desktop-file-utils y python3-pil. X11 va en Xvfb con openbox; Wayland, en un weston que
pinta dentro de otro Xvfb, para poder sacarle fotos y mandarle ratón y teclado. Deja fotos, registros y resumen.md en --salida.
"""
import argparse, ipaddress, json, os, re, shutil, stat, subprocess, sys, time, traceback
from pathlib import Path

from PIL import Image, ImageChops

from pantalla_linux import App, Mundo, Pantalla, burbujas, correr, del_grupo
from ventana_comun import anotar, esperar, informe, juzgar, medir_foto, pintada

PUNTOS = {
    "1": "la copia publicada no acepta --mentira, y la de estudio pinta la escena",
    "2": "motor de verdad: nombre y entrar a la casa",
    "3": "Wayland (weston)",
    "4": "la segunda copia entrega el enlace y termina",
    "5": "burbuja:// registrado y .desktop válido",
    "6": "cerrar normal: < 3 s, código 0, sin procesos",
    "7": "carpeta 0700, archivos 0600, registro sin IP",
    "8": "apt-get remove no deja nada",
    "9": "memoria y primer cuadro (informativo)",
    "extra": "mover, agrandar, minimizar y otros (fuera de los nueve)",
}


def fallas_de_dibujo(app):
    """Si la escena no se pudo dibujar queda un cielo liso de cuatro franjas, que también «varía»: hay que leer el registro."""
    todo = app.registro() + app.salidas.read_text(errors="replace")
    return [l for l in todo.splitlines() if re.search(r"escena no se puede|vidrio no compil|OpenGL viejo|panicked", l)]


def foto_y_numeros(punto, app, nombre, que):
    foto = app.pantalla.foto(nombre)
    caja = app.pantalla.caja(foto)
    if not caja:
        juzgar(punto, False, f"{que}: no se encuentra la ventana en {foto.name}")
        return None, None
    n = medir_foto(foto, caja)
    juzgar(punto, pintada(n), f"{que}: {foto.name}, ventana en x={caja[0]} y={caja[1]} de {caja[2]}×{caja[3]}, {n}")
    return foto, caja


def viva(punto, app, caja):
    """La escena se mueve: dos fotos separadas no deben ser iguales."""
    a = Image.open(app.pantalla.foto("tmp")).convert("RGB")
    time.sleep(2)
    b = Image.open(app.pantalla.foto("tmp")).convert("RGB")
    x, y, w, h = caja
    d = ImageChops.difference(a.crop((x, y, x + w, y + h)), b.crop((x, y, x + w, y + h))).convert("L")
    cambian = sum(d.histogram()[4:])
    juzgar(punto, cambian > 500, f"{app.nombre}: entre dos fotos separadas 2 s cambian {cambian} píxeles (la escena está viva)")


def primer_cuadro(app, ventana_s):
    m = esperar(lambda: re.search(r"primer cuadro a los (\d+) ms", app.registro()), 20)
    anotar("9", "DATO", f"{app.nombre}: ventana a la vista a los {ventana_s:.1f} s; el registro dice "
                        + (f"primer cuadro a los {m.group(1)} ms" if m else "NADA del primer cuadro"))


def gasto(app, segundos=10):
    pid = app.p.pid
    def cpu():
        t = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return (int(t[11]) + int(t[12])) / os.sysconf("SC_CLK_TCK")
    a = cpu()
    time.sleep(segundos)
    b = cpu()
    st = Path(f"/proc/{pid}/status").read_text()
    kb = {k: int(re.search(k + r":\s+(\d+)", st).group(1)) for k in ("VmRSS", "VmHWM", "Threads")}
    pss = re.search(r"Pss:\s+(\d+)", Path(f"/proc/{pid}/smaps_rollup").read_text())
    anotar("9", "DATO", f"{app.nombre}: RSS {kb['VmRSS'] // 1024} MB, pico {kb['VmHWM'] // 1024} MB, PSS "
                        f"{int(pss.group(1)) // 1024 if pss else '?'} MB, {kb['Threads']} hilos, procesador "
                        f"{100 * (b - a) / segundos:.0f} % de un núcleo en {segundos} s (gráficos por software, {os.cpu_count()} núcleos)")


def cerrar_y_medir(app, como, accion, punto="6"):
    antes = time.monotonic()
    accion()
    try:
        codigo = app.p.wait(12)
    except subprocess.TimeoutExpired:
        app.pantalla.foto(f"{app.nombre}-no-cierra")
        juzgar(punto, False, f"{app.nombre}, {como}: 12 s después sigue abierta")
        app.terminar_a_la_fuerza()
        return False
    tardo = time.monotonic() - antes
    time.sleep(0.5)
    quedan = del_grupo(app.p.pid) + burbujas()
    return juzgar(punto, codigo == 0 and tardo < 3 and not quedan,
                  f"{app.nombre}, {como}: terminó en {tardo:.2f} s con código {codigo}; procesos que quedan: {quedan or 'ninguno'}")


def por_el_gestor(app):
    """Lo que hace «cerrar» del escritorio: el gestor manda WM_DELETE_WINDOW."""
    v = app.pantalla.ventanas_x()
    cerrar_y_medir(app, "cerrar del gestor de ventanas (wmctrl -c)",
                   lambda: correr(["wmctrl", "-i", "-c", hex(v[-1])], app.pantalla.x_env()))


def por_su_boton(app, punto="6"):
    x, y, w, _ = app.pantalla.caja()
    cerrar_y_medir(app, "su propio botón de cerrar", lambda: app.pantalla.clic(x + w - 36, y + 32), punto)


def activar(pantalla):
    if not pantalla.wayland and (v := pantalla.ventanas_x()):
        pantalla.x("windowactivate", "--sync", v[-1])


def nacer(punto, app, prefijo):
    """De la pantalla de nombre y foto a la casa, con teclado."""
    time.sleep(5)
    foto_y_numeros(punto, app, f"{prefijo}-1-nacimiento", "nombre y foto")
    perfil = app.datos / "perfil.json"
    if perfil.is_file() and json.loads(perfil.read_text())["datos"].get("nacido"):
        raise RuntimeError("la carpeta no era nueva")
    p = app.pantalla
    activar(p)
    x, y, w, h = p.caja()
    p.raton(x + w * 0.1, y + h * 0.5)
    p.escribir("Prueba")
    time.sleep(2)
    p.foto(f"{prefijo}-2-nombre-escrito")
    p.tecla("Return")
    def nacido():
        return perfil.is_file() and json.loads(perfil.read_text())["datos"]
    d = esperar(lambda: (nacido() or {}).get("nacido") and nacido(), 20)
    juzgar(punto, bool(d and d.get("nombre") == "Prueba"),
           f"escrito «Prueba» y Enter con xdotool; perfil.json dice nombre={d.get('nombre') if d else None}, nacido={bool(d)}")
    time.sleep(6)
    foto, caja = foto_y_numeros(punto, app, f"{prefijo}-3-casa", "la casa, ya dentro")
    if fallas := fallas_de_dibujo(app):
        juzgar(punto, False, f"errores de dibujo en el registro: {fallas[:4]}")
    return caja


def mover_y_agrandar(app, etiqueta):
    """La ventana no tiene barra del sistema: moverla, estirarla y agrandarla dependen de ella misma."""
    p = app.pantalla
    activar(p)

    def estirar(cuando):
        for intento in (1, 2):
            a = p.caja()
            p.arrastrar(a[0] + a[2] - 2, a[1] + a[3] - 2, -60, -40)
            b = p.caja()
            bien = b and b[2] < a[2] - 30 and b[3] < a[3] - 15
            juzgar("extra", bien, f"{etiqueta}, estirar desde la esquina (-60,-40) {cuando}, intento {intento}: {a} → {b}")
            if bien:
                return

    estirar("recién abierta")
    a = p.caja()
    dx = 90 if a[0] + a[2] + 90 <= p.ancho else -90
    dy = 45 if a[1] + a[3] + 45 <= p.alto else -45
    p.arrastrar(a[0] + 260, a[1] + 32, dx, dy)
    b = p.caja()
    juzgar("extra", b and abs(b[0] - a[0] - dx) < 25 and abs(b[1] - a[1] - dy) < 25,
           f"{etiqueta}, arrastrar el techo ({dx:+},{dy:+}): {a} → {b}")
    estirar("después de moverla")
    a = p.caja()
    p.clic(a[0] + a[2] - 80, a[1] + 32)
    time.sleep(2.5)
    b = p.caja()
    foto = p.foto(f"{etiqueta}-agrandada")
    juzgar("extra", b and b[2] > a[2] and b[3] > a[3], f"{etiqueta}, botón agrandar: {a} → {b} en pantalla de {p.ancho}×{p.alto} ({foto.name})")
    if b:
        p.clic(b[0] + b[2] - 80, b[1] + 32)
        time.sleep(2.5)
        c = p.caja()
        juzgar("extra", c and abs(c[2] - a[2]) < 3 and abs(c[3] - a[3]) < 3, f"{etiqueta}, restaurar: {b} → {c}")


def llave_publica():
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
    import base64
    b = Ed25519PrivateKey.generate().public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
    return base64.b32encode(b).decode().rstrip("=").lower()


def segunda_copia(app, orden, enlace, etiqueta):
    antes = time.monotonic()
    env = app.pantalla.app_env({})
    codigo, dicho = correr(orden, env, 20)
    tardo = time.monotonic() - antes
    time.sleep(0.5)
    otras = [l for l in burbujas() if l.split()[0] != str(app.p.pid)]
    juzgar("4", codigo == 0 and tardo < 10 and not otras and app.p.poll() is None,
           f"{etiqueta}: código {codigo} en {tardo:.2f} s; otras Burbuja vivas: {otras or 'ninguna'}; la primera sigue: "
           f"{app.p.poll() is None}" + (f"; dijo: {dicho[:300]}" if dicho else ""))


def enlaces(app, prefijo, punto="4"):
    """La primera copia ya está en la casa con la carpeta de siempre."""
    p = app.pantalla
    k = llave_publica()
    time.sleep(1)
    antes = Image.open(p.foto("tmp")).convert("RGB")

    def cambio(nombre, que):
        time.sleep(4)
        foto = p.foto(nombre)
        d = ImageChops.difference(antes, Image.open(foto).convert("RGB")).convert("L")
        distintos = sum(d.histogram()[30:])
        juzgar(punto, distintos > 60000, f"{que}: la primera enseña algo nuevo ({distintos} píxeles muy distintos), ver {foto.name}")

    segunda_copia(app, ["/usr/bin/burbuja", "--abrir", f"burbuja://a/{k}"], k, f"{prefijo}: burbuja --abrir burbuja://a/<llave>")
    cambio(f"{prefijo}-4-enlace-amistad", "enlace de amistad")
    activar(p)
    p.tecla("Escape")
    time.sleep(2)
    antes = Image.open(p.foto("tmp")).convert("RGB")
    segunda_copia(app, ["xdg-open", f"burbuja://u/{llave_publica()}.{'a' * 26}"], k, f"{prefijo}: xdg-open burbuja://u/<llave>.<pase> (por el .desktop)")
    cambio(f"{prefijo}-5-enlace-sala", "enlace de sala por el sistema")
    activar(p)
    p.tecla("Escape")
    time.sleep(2)

    # Minimizada y llega un enlace: debería volver a la vista.
    a = p.caja()
    p.clic(a[0] + a[2] - 124, a[1] + 32)
    time.sleep(3)
    guardada = p.caja() is None
    p.foto(f"{prefijo}-6-minimizada")
    juzgar("extra", guardada, f"{prefijo}, botón minimizar: la ventana " + ("desaparece de la pantalla" if guardada else "sigue a la vista"))
    if guardada:
        segunda_copia(app, ["/usr/bin/burbuja", "--abrir", f"burbuja://a/{llave_publica()}"], k, f"{prefijo}: enlace con la primera minimizada")
        time.sleep(4)
        volvio = p.caja() is not None
        foto = p.foto(f"{prefijo}-7-tras-enlace-minimizada")
        dicho = f"{prefijo}, enlace con la ventana minimizada: " + ("vuelve a la vista" if volvio else "NO vuelve a la vista") + f" ({foto.name})"
        if p.wayland and not volvio:
            # Wayland no deja que un programa se traiga al frente solo: únicamente puede pedir atención.
            anotar("extra", "DATO", dicho + "; en Wayland solo puede pedir atención")
        else:
            juzgar("extra", volvio, dicho)
    if not p.wayland and p.caja():
        p.tecla("Escape")
        time.sleep(1)
        a = p.caja()
        p.clic(a[0] + a[2] - 124, a[1] + 32)
        time.sleep(3)
        segunda_copia(app, ["/usr/bin/burbuja", "--abrir"], k, f"{prefijo}: tocar el icono del menú otra vez (--abrir sin enlace)")
        time.sleep(3)
        juzgar("extra", p.caja() is not None, f"{prefijo}, el icono del menú con la ventana minimizada: "
               + ("vuelve a la vista" if p.caja() else "NO vuelve a la vista"))


def permisos(carpeta, etiqueta):
    carpeta = Path(carpeta)
    if not carpeta.is_dir():
        return anotar("7", "NO SE PUDO", f"{etiqueta}: no existe {carpeta}")
    malos, vistos = [], []
    for p in [carpeta, *sorted(carpeta.rglob("*"))]:
        modo = stat.S_IMODE(p.lstat().st_mode)
        nombre = "." if p == carpeta else str(p.relative_to(carpeta))
        vistos.append(f"{modo:04o} {nombre}")
        if modo != (0o700 if p.is_dir() else 0o600):
            malos.append(f"{modo:04o} {nombre}")
    print(f"--- {etiqueta}\n" + "\n".join(vistos))
    juzgar("7", not malos, f"{etiqueta}: {len(vistos)} entradas; " + (f"con otro modo: {', '.join(malos)}" if malos else "todas 0700/0600: " + ", ".join(vistos)))


def direcciones(texto):
    """Las mismas dos expresiones que usa red_real.py: `app::aplicacion` o `07:40:05` no cuentan."""
    halladas = re.findall(r"(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?![\w]|\.\d)", texto)
    halladas += re.findall(r"(?<![\w:.])(?=[0-9a-fA-F]*:[0-9a-fA-F]*:)[0-9a-fA-F:]{3,39}(?![\w:])", texto)
    bien = []
    for t in halladas:
        try:
            ipaddress.ip_address(t)
            bien.append(t)
        except ValueError:
            pass
    return bien


def registros(app):
    t = app.registro() + app.salidas.read_text(errors="replace")
    ips = direcciones(t)
    lineas = app.registro().splitlines()
    print(f"--- registro de {app.nombre}\n" + "\n".join(lineas[:80]))
    if quejas := app.salidas.read_text(errors="replace").strip():
        print(f"--- salida del proceso {app.nombre}\n{quejas[:3000]}")
    if not lineas:
        return anotar("7", "NO SE PUDO", f"{app.nombre}: el registro está vacío, no prueba nada sobre IP")
    juzgar("7", not ips, f"{app.nombre}: {len(lineas)} renglones de registro y la salida del proceso, "
                         + (f"con {len(ips)} direcciones IP" if ips else "sin ninguna dirección IP"))
    shutil.copy(app.datos / "registro.txt", app.pantalla.mundo.salida / f"registro-{app.nombre}.txt")


def rastro(mundo):
    """Archivos con «burbuja» en el nombre, fuera de lo que es de la prueba misma."""
    podar = ["/proc", "/sys", "/tmp", "/home/runner", "/opt", "/usr/local/lib/android", "/usr/share/dotnet", "/usr/share/swift",
             "/usr/local/share/vcpkg", "/var/lib/docker"]
    orden = ["sudo", "find", "/", "-xdev", "("]
    for i, d in enumerate(podar):
        orden += (["-o"] if i else []) + ["-path", d]
    _, s = correr(orden + [")", "-prune", "-o", "-iname", "*burbuja*", "-print"], plazo=240)
    return {l for l in s.splitlines() if l.startswith("/")}


def seccion(punto, f):
    try:
        f()
    except Exception as e:
        traceback.print_exc()
        anotar(punto, "NO SE PUDO", f"{type(e).__name__}: {str(e)[:700]}")


def terminar(m):
    for t in m.fotos.glob("*-tmp.png"):
        t.unlink()
    return informe(f"Ventana en {m.sistema}", PUNTOS, m.salida, lambda texto: texto.replace(str(m.raiz), "<pruebas>"))


def principal():
    a = argparse.ArgumentParser()
    a.add_argument("--deb", required=True)
    a.add_argument("--estudio", help="binario compilado con --features estudio, para la casa de mentira")
    a.add_argument("--salida", default="ventana")
    a = a.parse_args()
    os.umask(0o022)  # el de un escritorio corriente; el de la máquina de pruebas puede ser otro
    m = Mundo(a.salida)
    datos_de_siempre = m.raiz / "casa" / ".local" / "share" / "burbuja-lan"
    pantallas = []

    antes_de_instalar = rastro(m)
    codigo, dicho = correr(["sudo", "apt-get", "install", "-y", str(Path(a.deb).resolve())], plazo=600)
    print(dicho[-5000:])
    if codigo != 0:
        anotar("1", "FALLA", f"apt-get install del .deb salió con {codigo}: {dicho[-800:]}")
        return terminar(m)
    _, ficha = correr(["dpkg-query", "-W", "-f", "${Version} ${Status}\nDepends: ${Depends}\n", "burbuja-lan"])
    anotar("1", "DATO", f".deb instalado: {ficha}")
    anotar("1", "DATO", "burbuja --version: " + correr(["/usr/bin/burbuja", "--version"], m.base)[1])
    _, lista = correr(["dpkg", "-L", "burbuja-lan"])

    def punto5():
        e = m.base
        _, quien = correr(["xdg-mime", "query", "default", "x-scheme-handler/burbuja"], e)
        juzgar("5", quien == "burbuja-lan.desktop", f"xdg-mime query default x-scheme-handler/burbuja → «{quien}»")
        c, s = correr(["desktop-file-validate", "/usr/share/applications/burbuja-lan.desktop"], e)
        juzgar("5", c == 0 and not s, f"desktop-file-validate: código {c}, salida: {s or '(nada)'}")
        _, v = correr(["grep", "-H", "burbuja", "/usr/share/applications/mimeinfo.cache"])
        anotar("5", "DATO", v or "mimeinfo.cache no menciona burbuja")

    def x11():
        p = Pantalla(m, 99, 1440, 900)
        pantallas.append(p)

        def mentira_del_deb():
            datos = Path(m.base["TMPDIR"]) / "burbuja-mentira"
            c, s = correr(["/usr/bin/burbuja", "--mentira", "casa"], p.app_env({}))
            juzgar("1", c == 2 and not datos.exists(), f"el .deb con --mentira casa: código {c}, creó datos: {datos.exists()}, dijo: {s or '(nada)'}")

        def mentira_de_estudio():
            if not a.estudio:
                return anotar("1", "NO SE PUDO", "no hay binario de estudio")
            datos = Path(m.base["TMPDIR"]) / "burbuja-mentira"
            shutil.rmtree(datos, ignore_errors=True)
            app = App(p, "estudio-casa", str(Path(a.estudio).resolve()), ["--mentira", "casa"], {}, datos)
            s = app.esperar_ventana()
            time.sleep(8)
            _, caja = foto_y_numeros("1", app, "x11-estudio-mentira-casa", "binario con --features estudio (NO el del .deb), --mentira casa")
            if caja:
                viva("1", app, caja)
            f = fallas_de_dibujo(app)
            juzgar("1", not f, f"errores de dibujo en el registro: {f[:4] or 'ninguno'}")
            primer_cuadro(app, s)
            por_su_boton(app)

        def minimizada_y_cerrada():
            datos = m.raiz / "datos-nuevos"
            app = App(p, "x11-minimizada", "/usr/bin/burbuja", ["--datos", str(datos)], {}, datos)
            app.esperar_ventana()
            time.sleep(6)
            v = p.ventanas_x()[-1]
            x, y, w, _ = p.caja()
            p.clic(x + w - 124, y + 32)
            time.sleep(3)
            if p.ventanas_x():
                return anotar("6", "NO SE PUDO", "no se minimizó")
            cerrar_y_medir(app, "cerrar del gestor con la ventana minimizada",
                           lambda: correr(["wmctrl", "-i", "-c", hex(v)], p.x_env()))

        def de_verdad():
            datos = m.raiz / "datos-nuevos"
            app = App(p, "x11-datos", "/usr/bin/burbuja", ["--datos", str(datos)], {"BURBUJA_REGISTRO": "debug"}, datos)
            s = app.esperar_ventana()
            caja = nacer("2", app, "x11")
            primer_cuadro(app, s)
            if caja:
                viva("2", app, caja)
            gasto(app)
            seccion("extra", lambda: mover_y_agrandar(app, "x11"))
            por_su_boton(app)
            registros(app)

        def con_enlaces():
            app = App(p, "x11-siempre", "/usr/bin/burbuja", [], {}, datos_de_siempre)
            s = app.esperar_ventana()
            caja = nacer("2", app, "x11-siempre")
            primer_cuadro(app, s)
            if caja:
                seccion("4", lambda: enlaces(app, "x11"))
            activar(p)
            if p.ventanas_x():
                por_el_gestor(app)
            else:
                anotar("6", "NO SE PUDO", "la ventana quedó minimizada: se restaura para cerrarla")
                correr(["wmctrl", "-a", "Burbuja LAN"], p.x_env())
                time.sleep(2)
                por_el_gestor(app)
            registros(app)

        for f, punto in ((mentira_del_deb, "1"), (mentira_de_estudio, "1"), (de_verdad, "2"), (minimizada_y_cerrada, "6"), (con_enlaces, "4")):
            seccion(punto, f)
            for app in m.apps:
                app.terminar_a_la_fuerza()

    def wayland():
        p = Pantalla(m, 98, 1600, 1000, wayland=True)
        pantallas.append(p)
        # Carpeta de siempre, pero de otra persona recién llegada.
        shutil.rmtree(datos_de_siempre, ignore_errors=True)
        app = App(p, "wayland", "/usr/bin/burbuja", [], {"BURBUJA_REGISTRO": "debug"}, datos_de_siempre)
        s = app.esperar_ventana()
        caja = nacer("3", app, "wayland")
        primer_cuadro(app, s)
        if caja:
            x, y, w, h = caja
            juzgar("3", abs(w - 1180) <= 2 and abs(h - 760) <= 2 and x >= 0 and y >= 0 and x + w <= p.ancho and y + h <= p.alto,
                   f"se ve completa: mide {w}×{h} (se pide 1180×760) en ({x},{y}) de una pantalla de {p.ancho}×{p.alto}")
            viva("3", app, caja)
            gasto(app)
            seccion("extra", lambda: mover_y_agrandar(app, "wayland"))
        por_su_boton(app, "3")
        registros(app)
        if caja:
            otra = App(p, "wayland-enlaces", "/usr/bin/burbuja", [], {}, datos_de_siempre)
            otra.esperar_ventana()
            time.sleep(8)
            seccion("4", lambda: enlaces(otra, "wayland"))
            if otra.p.poll() is None:
                if p.caja():
                    por_su_boton(otra)
                else:
                    anotar("extra", "DATO", "wayland: la ventana quedó minimizada y sin panel no hay cómo traerla; se mata el proceso")
                    otra.terminar_a_la_fuerza()

    def fotos_y_permisos():
        # Con una foto propia aparece la subcarpeta de imágenes: se pone por la consola del mismo .deb.
        datos = m.raiz / "datos-nuevos"
        foto = m.raiz / "foto.png"
        Image.new("RGB", (300, 300), (30, 140, 90)).save(foto)
        p = subprocess.Popen(["/usr/bin/burbuja", "--consola", "--datos", str(datos)], env=m.base, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
        try:
            time.sleep(3)
            salida, _ = p.communicate(json.dumps({"PonerFoto": str(foto)}) + "\n", timeout=60)
        finally:
            if p.poll() is None:
                p.kill()
        anotar("7", "DATO", f"burbuja --consola PonerFoto: código {p.returncode}; respuestas: "
                            f"{[l for l in salida.splitlines() if l.startswith(chr(123) + chr(34) + 'respuesta')]}")
        ya = m.raiz / "ya-estaba"
        ya.mkdir(mode=0o755)
        correr(["/usr/bin/burbuja", "--consola", "--datos", str(ya)], m.base, 30)
        anotar("7", "DATO", f"--datos sobre una carpeta que ya existía con 0755: queda {stat.S_IMODE(ya.stat().st_mode):04o}")
        permisos(datos, "carpeta nueva con --datos")
        permisos(datos_de_siempre, "carpeta de siempre (~/.local/share/burbuja-lan)")
        _, sobra = correr(["find", str(m.raiz / "casa"), str(m.raiz / "run"), str(m.raiz / "tmp"), "-iname", "*burbuja*"])
        anotar("7", "DATO", "fuera de la carpeta de datos, con nombre burbuja: " + sobra.replace(str(m.raiz), "<pruebas>").replace("\n", ", "))

    seccion("5", punto5)
    seccion("1", x11)
    for p in pantallas:
        p.cerrar()
    seccion("3", wayland)
    for app in m.apps:
        app.terminar_a_la_fuerza()
    for p in pantallas:
        p.cerrar()
    seccion("7", fotos_y_permisos)

    def punto8():
        propios = [l for l in lista.splitlines() if "burbuja" in l]
        c, s = correr(["sudo", "apt-get", "remove", "-y", "burbuja-lan"], plazo=600)
        print(s[-3000:])
        quedan = [l for l in propios if os.path.lexists(l)]
        nuevos = sorted(rastro(m) - antes_de_instalar)
        _, dentro = correr(["sudo", "grep", "-rIls", "burbuja", "/usr/share/applications", "/usr/share/icons/hicolor", "/usr/share/polkit-1",
                            "/etc", "/var/lib/polkit-1"])
        _, estado = correr(["dpkg-query", "-W", "-f", "${Status}", "burbuja-lan"])
        juzgar("8", c == 0 and not quedan and not nuevos and not dentro,
               f"remove: código {c}; de {len(propios)} rutas del paquete quedan {quedan or 'ninguna'}; archivos nuevos con nombre burbuja "
               f"en el disco: {nuevos or 'ninguno'}; archivos del sistema que lo mencionan: {dentro or 'ninguno'}; dpkg: {estado}")
        juzgar("8", datos_de_siempre.is_dir(), f"los datos de la persona siguen en ~/.local/share/burbuja-lan: {datos_de_siempre.is_dir()}")

    seccion("8", punto8)
    return terminar(m)


if __name__ == "__main__":
    sys.exit(principal())
