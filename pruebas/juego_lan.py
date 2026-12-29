"""Un juego LAN de mentira, para comprobar una burbuja de verdad con la red del sistema operativo.

En una PC:    python juego_lan.py anfitrion --segundos 120
En otra:      python juego_lan.py invitado --red 192.168.77

El invitado busca la partida como lo hacen los juegos: aviso a 255.255.255.255, aviso a la red, multidifusión (Minecraft) y conexión
directa. Luego mide retraso, pérdida y velocidad, y comprueba que los puertos delicados del anfitrión no contesten. Imprime JSON.
Solo usa la biblioteca estándar de Python.

    python juego_lan.py entrar --anfitrion 192.168.77.1

Como un juego al que le dan la dirección al abrirlo: va directo a la partida, sin buscarla, y deja lo que pasó en entro.json, junto a
este archivo.
"""
import argparse, json, os, select, socket, statistics, struct, sys, threading, time

# Fuera del rango que Windows reparte (49152 en adelante): ahí aparta tramos enteros al arrancar y a veces tocan estos.
BUSCAR, PARTIDA, ANUNCIO, ECO = 28301, 28302, 28303, 28304
GRUPO, PUERTO_GRUPO = "224.0.2.60", 4445
CERRADOS = [22, 135, 139, 445, 3389, 5985]


def udp(puerto=None):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    if puerto is not None:
        s.bind(("", puerto))
    return s


def anfitrion(a):
    fin = time.time() + a.segundos
    cuentas = {"preguntas": 0, "conexiones": 0, "ecos": 0, "quienes": []}
    busca, eco, voz = udp(BUSCAR), udp(ECO), udp()
    voz.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 4)
    if a.ip:
        voz.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_IF, socket.inet_aton(a.ip))
    servidor = socket.create_server(("", PARTIDA))

    def atender(c):
        with c:
            c.settimeout(20)
            try:
                while datos := c.recv(65536):
                    c.sendall(datos)
            except OSError:
                pass

    cerraron = threading.Event()
    if a.hasta_cerrar:
        threading.Thread(target=lambda: (sys.stdin.read(), cerraron.set()), daemon=True).start()
    print("listo", file=sys.stderr, flush=True)
    siguiente = 0
    while time.time() < fin and not cerraron.is_set() and not (a.cierra and os.path.exists(a.cierra)):
        if time.time() >= siguiente:
            siguiente = time.time() + 1
            for destino, texto in [((GRUPO, PUERTO_GRUPO), f"[MOTD]prueba[/MOTD][AD]{PARTIDA}[/AD]"), (("255.255.255.255", ANUNCIO), "PARTIDA abierta")]:
                try:
                    voz.sendto(texto.encode(), destino)
                except OSError as e:
                    cuentas["error_anuncio"] = str(e)
        for s in select.select([busca, eco, servidor], [], [], 0.2)[0]:
            if s is servidor:
                c, _ = servidor.accept()
                cuentas["conexiones"] += 1
                threading.Thread(target=atender, args=(c,), daemon=True).start()
                continue
            try:
                datos, de = s.recvfrom(65535)
                if s is eco:
                    cuentas["ecos"] += 1
                    eco.sendto(datos, de)
                elif datos.startswith(b"HAY PARTIDA?"):
                    cuentas["preguntas"] += 1
                    if de[0] not in cuentas["quienes"]:
                        cuentas["quienes"].append(de[0])
                    busca.sendto(b"PARTIDA prueba", de)
            except OSError:
                pass  # En Windows un ICMP de rechazo llega como error de lectura.
    return cuentas


def preguntar(destino, segundos):
    """Manda la pregunta cada medio segundo y dice quién contestó y en cuánto tiempo."""
    s = udp(0)
    inicio = time.time()
    while time.time() - inicio < segundos:
        try:
            s.sendto(b"HAY PARTIDA?", (destino, BUSCAR))
        except OSError as e:
            return {"ok": False, "error": str(e)}
        if select.select([s], [], [], 0.5)[0]:
            try:
                datos, de = s.recvfrom(2000)
            except OSError:
                continue
            if datos.startswith(b"PARTIDA"):
                return {"ok": True, "de": de[0], "ms": round((time.time() - inicio) * 1000)}
    return {"ok": False}


def oir(s, segundos, marca):
    inicio = time.time()
    while (queda := segundos - (time.time() - inicio)) > 0:
        if select.select([s], [], [], queda)[0]:
            datos, de = s.recvfrom(2000)
            if marca in datos:
                return {"ok": True, "de": de[0], "ms": round((time.time() - inicio) * 1000)}
    return {"ok": False}


def ecos(ip, cuantos, largo, cada):
    s = udp(0)
    idas, vueltas = {}, []
    for i in range(cuantos):
        idas[i] = time.perf_counter()
        s.sendto(struct.pack("!I", i) + os.urandom(largo - 4), (ip, ECO))
        hasta = time.perf_counter() + cada
        while (queda := hasta - time.perf_counter()) > 0:
            if select.select([s], [], [], queda)[0]:
                n = struct.unpack("!I", s.recv(65535)[:4])[0]
                vueltas.append((time.perf_counter() - idas[n]) * 1000)
    while select.select([s], [], [], 1)[0]:
        n = struct.unpack("!I", s.recv(65535)[:4])[0]
        vueltas.append((time.perf_counter() - idas[n]) * 1000)
    if not vueltas:
        return {"ok": False, "perdida": 1}
    vueltas.sort()
    return {"ok": True, "bytes": largo, "mediana_ms": round(statistics.median(vueltas), 2), "p99_ms": round(vueltas[int(len(vueltas) * 0.99) - 1], 2), "perdida": round(1 - len(vueltas) / cuantos, 3)}


def partida(ip, megas):
    datos = os.urandom(int(megas * 1024 * 1024))
    recibido = bytearray()
    try:
        inicio = time.time()
        with socket.create_connection((ip, PARTIDA), 10) as c:
            conectar = (time.time() - inicio) * 1000
            c.settimeout(60)
            hilo = threading.Thread(target=lambda: (c.sendall(datos), c.shutdown(socket.SHUT_WR)), daemon=True)
            hilo.start()
            while trozo := c.recv(65536):
                recibido += trozo
        t = time.time() - inicio
    except OSError as e:
        return {"ok": False, "error": str(e), "recibidos": len(recibido)}
    return {"ok": bytes(recibido) == datos, "conectar_ms": round(conectar), "mbit_s_ida_y_vuelta": round(2 * len(datos) * 8 / t / 1e6, 1)}


def cerrado(ip, puerto):
    """Bien cerrado es que no conteste nada: ni que sí ni que no."""
    s = socket.socket()
    s.settimeout(3)
    try:
        s.connect((ip, puerto))
        return "ABIERTO"
    except socket.timeout:
        return "callado"
    except OSError as e:
        return "rechazado" if getattr(e, "winerror", e.errno) in (10061, 111) else "callado"
    finally:
        s.close()


def invitado(a):
    grupo = udp(PUERTO_GRUPO)
    grupo.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, struct.pack("4s4s", socket.inet_aton(GRUPO), socket.inet_aton(a.ip or "0.0.0.0")))
    anuncio = udp(ANUNCIO)
    r = {"busca_todos": preguntar("255.255.255.255", 12)}
    if a.red:
        r["busca_red"] = preguntar(f"{a.red}.255", 8)
    ip = a.anfitrion or next((r[k]["de"] for k in ("busca_red", "busca_todos") if r.get(k, {}).get("ok")), None)
    r["multidifusion"], r["anuncio"] = oir(grupo, 6, b"[AD]"), oir(anuncio, 6, b"PARTIDA")
    if not ip:
        return r
    r["directo"] = preguntar(ip, 6)
    r["eco_chico"], r["eco_grande"], r["eco_enorme"] = ecos(ip, 200, 100, 0.02), ecos(ip, 60, 1372, 0.02), ecos(ip, 40, 4000, 0.03)
    r["partida"] = partida(ip, a.megas)
    r["cerrados"] = {p: cerrado(ip, p) for p in CERRADOS}
    r["bien"] = all(r[k]["ok"] for k in ("busca_todos", "directo", "anuncio", "eco_chico", "eco_grande", "partida")) and all(v == "callado" for v in r["cerrados"].values())
    return r


def entrar(a):
    r = {"directo": preguntar(a.anfitrion, 20), "eco": ecos(a.anfitrion, 50, 100, 0.02), "partida": partida(a.anfitrion, 1)}
    r["bien"] = all(x["ok"] for x in r.values())
    aqui = os.path.dirname(os.path.abspath(__file__))
    provisional = os.path.join(aqui, "entro.parte")
    with open(provisional, "w", encoding="utf-8") as f:
        json.dump(r, f)
    os.replace(provisional, os.path.join(aqui, "entro.json"))
    # Un rato más abierto, para que se vea que el juego está corriendo.
    time.sleep(6)
    return r


p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("papel", choices=["anfitrion", "invitado", "entrar"])
p.add_argument("--segundos", type=int, default=120)
p.add_argument("--hasta-cerrar", action="store_true", help="termina antes si le cierran la entrada")
p.add_argument("--cierra", metavar="ARCHIVO", help="termina antes si aparece ese archivo")
p.add_argument("--ip", help="mi dirección en la burbuja (solo para la multidifusión)")
p.add_argument("--red", help="los tres primeros números de la red de la burbuja, como 192.168.77")
p.add_argument("--anfitrion", help="dirección del anfitrión, para no depender de los avisos")
p.add_argument("--megas", type=float, default=4)
a = p.parse_args()
print(json.dumps({"anfitrion": anfitrion, "invitado": invitado, "entrar": entrar}[a.papel](a), ensure_ascii=False, indent=1))
