"""Que los paquetes vayan solos por donde se llega antes, entre dos máquinas, por internet y con el faro de Burbuja de verdad.

    sudo python3 menos_ping.py abre  --programa burbuja --datos d1 --enlace enlace.txt --informe abre.json --manda
    sudo python3 menos_ping.py entra --programa burbuja --datos d2 --enlace enlace.txt --informe entra.json

Las dos se mandan todo el tiempo veinte paquetes por segundo por la red de la burbuja. La de --manda, que tiene que ser Linux y
desechable, le pone y le quita 150 ms a lo que sale de ella por UDP: el camino directo se vuelve lento y el del faro, que va por TCP, no se
entera. Al final deja de llegar al faro, como si se hubiera caído. En las dos se cuenta por dónde van, lo que se tarda y lo que se pierde.
La corre menos-ping.yml, que antes les cierra el paso a los faros de n0: así el que mejor les queda es el nuestro.
"""
import argparse, collections, re, socket, statistics, subprocess, sys, threading, time
from pathlib import Path

from consola import PLAZOS, Consola, Fallo, limpiar
from red_real import FUERA, Informe

PUERTO, CADA = 28304, 0.05
FARO = "mx1.faros.burbujalan.com"
RETRASO = "150ms"


class Platica(threading.Thread):
    """Manda, contesta lo que le mandan y apunta lo que tardó cada respuesta y cuáles llegaron."""

    def __init__(self, mia, suya):
        super().__init__(daemon=True)
        self.s, self.suya = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), (suya, PUERTO)
        self.s.bind((mia, PUERTO))
        self.s.settimeout(0.01)
        self.tardan, self.llegan = [], []
        self.start()

    def run(self):
        n, toca = 0, time.monotonic()
        while True:
            if time.monotonic() >= toca:
                n, toca = n + 1, toca + CADA
                self.manda(f"P {n} {time.monotonic()}")
            try:
                que, *resto = self.s.recvfrom(200)[0].decode().split()
            except OSError:
                continue
            ahora = time.monotonic()
            if que == "P":
                self.llegan.append((ahora, int(resto[0])))
                self.manda(" ".join(["R", *resto]))
            else:
                self.tardan.append((ahora, 1000 * (ahora - float(resto[1]))))

    def manda(self, texto):
        try:
            self.s.sendto(texto.encode(), self.suya)
        except OSError:
            pass

    def desde(self, antes):
        """Lo que se tardaba en ese rato, los que faltaron y lo más que se estuvo sin oír nada."""
        ms = [t for cuando, t in list(self.tardan) if cuando >= antes]
        llegan = [x for x in list(self.llegan) if x[0] >= antes]
        numeros = {n for _, n in llegan}
        horas = [h for h, _ in llegan]
        return {"ms": round(statistics.median(ms)) if ms else None, "llegaron": len(numeros),
                "faltan": max(numeros) - min(numeros) + 1 - len(numeros) if numeros else None,
                "callado_ms": round(1000 * max((b - a for a, b in zip(horas, horas[1:])), default=0))}

    def poco_a_poco(self, antes):
        tramos = collections.defaultdict(list)
        for cuando, ms in list(self.tardan):
            tramos[int((cuando - antes) // 5)].append(ms)
        return [round(statistics.median(v)) for n, v in sorted(tramos.items()) if n >= 0]


def orden(texto):
    subprocess.run(texto.split(), check=True)


def lento(si):
    """Solo lo que sale por UDP, y solo de esta máquina."""
    tarjeta = subprocess.check_output(["ip", "route", "show", "default"], text=True).split("dev ")[1].split()[0]
    if not si:
        return orden(f"tc qdisc del dev {tarjeta} root")
    orden(f"tc qdisc add dev {tarjeta} root handle 1: prio bands 4")
    orden(f"tc qdisc add dev {tarjeta} parent 1:4 handle 40: netem delay {RETRASO} limit 10000")
    orden(f"tc filter add dev {tarjeta} parent 1: protocol ip prio 1 u32 match ip protocol 17 0xff flowid 1:4")


def cortar_el_faro():
    for ip in {x[4][0] for x in socket.getaddrinfo(FARO, 443, socket.AF_INET)}:
        orden(f"iptables -I OUTPUT -d {ip} -j DROP")
        orden(f"iptables -I INPUT -s {ip} -j DROP")


def persona(c):
    return next(iter(c.sala().get("gente", [])), {})


def por_el_faro(c):
    return persona(c).get("camino") == "Puente" and persona(c).get("puente_mas_rapido") is True


def directo(c):
    return persona(c).get("camino") == "Directo"


def como_va(c, p, segundos):
    """Deja pasar ese rato y cuenta cómo fue."""
    desde = time.monotonic()
    while time.monotonic() < desde + segundos:
        c.atender(desde + segundos)
    return {"camino": persona(c).get("camino"), "dice_ms": persona(c).get("ms"), **p.desde(desde)}


def cambia(c, p, informe, paso, a_donde, plazo, pierde=20):
    """Espera a que cambie de camino. Lo que se perdió se cuenta desde antes del cambio hasta un rato después."""
    desde = time.monotonic()
    with informe.intento(paso, c) as d:
        try:
            c.esperar(paso, lambda: a_donde(c), plazo)
            d["segundos"] = round(time.monotonic() - desde, 1)
        finally:
            d["despues"] = como_va(c, p, 15)
            d["desde_antes"] = {**p.desde(desde), "ms_cada_5_s": p.poco_a_poco(desde)}
        d["bien"] = (d["desde_antes"]["faltan"] or 0) <= pierde


def juntas(c, fase):
    """Ninguna sigue hasta que la otra llega aquí."""
    c.mandar({"Decir": fase})
    c.oir(f"que la otra llegue a «{fase}»", persona(c)["id"], fase, 200)


def en_la_burbuja(a, c, informe):
    desde = time.monotonic()
    c.nacer(a.papel)
    informe.paso("encender y tener internet", True, {"segundos": round(time.monotonic() - desde, 1)})
    desde = time.monotonic()
    if a.papel == "abre":
        c.mandar("AbrirSala")
        Path(a.enlace + ".parte").write_text(c.esperar("el enlace", lambda: c.sala().get("enlace"), PLAZOS["sala"]), encoding="utf-8")
        c.esperar("abrir", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
        Path(a.enlace + ".parte").replace(a.enlace)
    else:
        c.mandar({"AbrirEnlace": Path(a.enlace).read_text(encoding="utf-8").strip()[:2000]})
        c.esperar("entrar", lambda: c.sala().get("fase") in FUERA, PLAZOS["sala"])
    informe.paso("abrir la burbuja o entrar", c.sala()["fase"] == "Abierta", {"segundos": round(time.monotonic() - desde, 1), "fase": c.sala()["fase"]})
    c.esperar("a la otra persona", lambda: persona(c).get("con_tarjeta"), PLAZOS["invitados"])
    if a.papel == "abre":
        # El enlace viajó por un artefacto que cualquiera puede bajar: ya no sirve.
        c.mandar("RenovarEnlace")
    oyeron = c.mandar("ProbarRed").get("Oyeron", [])
    informe.paso("la red de la burbuja funciona", len(oyeron) == 1)


def probar(a, c, informe):
    en_la_burbuja(a, c, informe)
    p = Platica(c.sala()["mi_ip"], persona(c)["ip"])
    cambia(c, p, informe, "van directo", directo, 60)
    # Entre dos cambios pasa un minuto por lo menos.
    for fase, hacer, a_donde in (("se vuelve lento y pasan al faro", lambda: lento(True), por_el_faro),
                                 ("vuelve a ser rápido y regresan", lambda: lento(False), directo),
                                 ("otra vez lento y otra vez al faro", lambda: lento(True), por_el_faro),
                                 ("se cae el faro y vuelven solos", cortar_el_faro, directo)):
        juntas(c, fase)
        if a.manda:
            hacer()
        # Que el faro se cayó se nota en dos o tres segundos. En los demás cambios no se pierde nada.
        cambia(c, p, informe, fase, a_donde, 150, 100 if hacer is cortar_el_faro else 20)
    informe.paso("toda la prueba", True, p.desde(0))
    juntas(c, "fin")


def main():
    for flujo in (sys.stdout, sys.stderr):
        flujo.reconfigure(encoding="utf-8", errors="replace")
    q = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    q.add_argument("papel", choices=("abre", "entra"))
    for x in ("programa", "datos", "enlace", "informe"):
        q.add_argument("--" + x, required=True)
    q.add_argument("--manda", action="store_true", help="esta máquina vuelve lento su camino directo y deja de llegar al faro")
    a = q.parse_args()
    informe, c = Informe(a.papel), None
    try:
        c = Consola(a.programa, a.datos, 1.0)
        probar(a, c, informe)
    except (Fallo, OSError, KeyError, subprocess.SubprocessError) as e:
        informe.paso("terminar la prueba", False, str(e) if isinstance(e, Fallo) else type(e).__name__)
    finally:
        if c:
            informe.paso("salir y cerrarse sola", c.cerrar())
        registro = Path(a.datos, "registro.txt")
        for linea in registro.read_text(encoding="utf-8", errors="replace").splitlines() if registro.exists() else []:
            # Sin decir de quién es cada llave.
            print("  " + re.sub(r"\b(?!paquetes)[a-z2-7]{8}\b", "alguien", limpiar(linea))[:240], flush=True)
    return 0 if informe.guardar(a.informe) else 1


if __name__ == "__main__":
    sys.exit(main())
