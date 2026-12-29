"""GameCube y Wii de un toque, por el motor: dos máquinas, cada una con la Burbuja de esta rama, sin ventana, y con su Dolphin. Aquí nadie toca al piloto:
solo se le piden a Burbuja las mismas órdenes que da la pantalla. Se turnan para alojar.

    python3 motor.py ana  --enlace enlace.txt
    python3 motor.py beto --enlace enlace.txt

Lo demás es como en dos.py.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, time
from pathlib import Path
from types import SimpleNamespace

import comun
from comun import esperar, jugar, leer_argumentos, persona, resumen
from consola import PLAZOS, Fallo, limpiar
from dos import Burbuja, Sistema

RONDAS = 4
FLATPAK = "org.DolphinEmu.dolphin-emu"
CAPSULA = Path("crates/capsulas/ejemplos/gamecube-dolphin").resolve()


def abiertos():
    """Los Dolphin que hay en este Windows."""
    dice = subprocess.check_output(["tasklist", "/fi", "imagename eq Dolphin.exe", "/fo", "csv", "/nh"], encoding="utf-8", errors="replace")
    return {int(m) for m in re.findall(r'"Dolphin\.exe","(\d+)"', dice)}


class Dolphin(comun.Piloto):
    """El que abrió Burbuja, para hacer con él lo que haría la persona: jugar y cerrar ventanas."""

    def __init__(self, s, a, casa):
        self.s, self.casa, self.piloto, self.p = s, casa, a.piloto, None
        self.dolphin = SimpleNamespace(pid=self.encontrar())

    def encontrar(self):
        if os.name == "nt":
            suyos = abiertos()
            self.s.abiertos |= suyos
        else:
            suyos = {self.s._grupo(self.s.x.create_resource_object("window", v)) for v in self.s.ventanas()}
        if len(suyos) != 1:
            raise Fallo(f"hay {len(suyos)} Dolphin abiertos, y tenía que haber uno")
        return suyos.pop()

    def matar(self, otro=False):
        """`otro`: Burbuja va a abrir uno en cuanto se cierre este."""
        if os.name == "nt":
            subprocess.run(["taskkill", "/f", "/pid", str(self.dolphin.pid)], stdout=subprocess.DEVNULL)
            self.s.abiertos.discard(self.dolphin.pid)
        else:
            os.killpg(self.dolphin.pid, 9)
        if not otro:
            esperar("que se cierre Dolphin", lambda: not self.s.ventanas(), 20)


class Mia(Burbuja):
    def piloto(self):
        return self.sala().get("piloto") or {}

    def paso(self, cual, plazo=120):
        """Si tropieza con otra cosa, no hay que esperar más."""
        def ya():
            paso = self.piloto().get("paso")
            if isinstance(paso, dict) and paso != cual:
                raise Fallo(f"esperaba {cual}, y Burbuja dice {paso}")
            return paso == cual
        self.esperar(f"el paso {cual}", ya, plazo)

    def partida(self, que, condicion, plazo=60):
        ve = lambda: (p := self.piloto().get("partida")) and condicion(p)
        try:
            return self.esperar(que, ve, plazo)
        except Fallo as e:
            raise Fallo(f"{e}; ve {json.dumps(self.piloto(), ensure_ascii=False)}") from None

    def todos_bien(self):
        dentro = lambda p: [q for q in p["gente"] if q["dentro"]]
        self.partida("a los dos bien", lambda p: len(dentro(p)) == 2 and all(q["como"] == "Bien" for q in dentro(p)))

    def como_voy(self):
        """Lo que dice Dolphin de mi juego, ya que lo comparó."""
        yo = self.estado["yo"]["id"]
        mio = lambda p: next((q["como"] for q in p["gente"] if q["quien"] == yo and q["dentro"] and q["como"] != "Comparando"), None)
        return self.partida("que se compare mi juego", mio)

    def tardo(self, orden, hasta):
        desde = time.monotonic()
        self.mandar(orden)
        hasta()
        return round(time.monotonic() - desde, 1)


def poner_en_casa(s, a, quien):
    """La carpeta de Dolphin de esa persona. La del Flatpak está donde él la pone: Burbuja solo le da permiso para leer la del juego."""
    casa = persona(s, quien)
    if a.flatpak:
        suya = Path.home() / ".var/app" / FLATPAK
        for carpeta in ("config", "data"):
            shutil.rmtree(suya / carpeta / "dolphin-emu", ignore_errors=True)
        shutil.copytree(casa / "Config", suya / "config/dolphin-emu")
        (suya / "data/dolphin-emu/Logs").mkdir(parents=True)
        shutil.rmtree(casa / "Logs")
        (casa / "Logs").symlink_to(suya / "data/dolphin-emu/Logs")
    return casa


def acceso_directo(s, a, casa):
    """El de Dolphin, que lo abre con la carpeta de esa persona."""
    if a.flatpak:
        return Path.home() / ".local/share/flatpak/exports/share/applications" / f"{FLATPAK}.desktop"
    if os.name == "nt":
        acceso = s.base / "Dolphin.lnk"
        hacer = ("$a = (New-Object -ComObject WScript.Shell).CreateShortcut($env:ACCESO); $a.TargetPath = $env:DOLPHIN; "
                 "$a.Arguments = '-u ' + $env:CASA; $a.Save()")
        subprocess.run(["powershell", "-NoProfile", "-Command", hacer], check=True, env={**os.environ, "ACCESO": str(acceso), "CASA": str(casa)})
        return acceso
    acceso = s.base / "dolphin.desktop"
    acceso.write_text(f"[Desktop Entry]\nType=Application\nName=Dolphin\nExec={a.dolphin} -u {casa}\n", encoding="utf-8")
    return acceso


def agregar_dolphin(b, acceso):
    """Como lo agregaría la persona a sus juegos: si el acceso directo trae argumentos, Burbuja los enseña y hay que decir que sí."""
    agregar = {"programa": str(acceso), "nombre": "Dolphin", "linea": None}
    r = b.mandar({"AgregarJuego": agregar})
    if "Argumentos" in r:
        r = b.mandar({"AgregarJuego": {**agregar, "linea": r["Argumentos"]["linea"]}})
    return r["Agregado"]


def ronda(b, s, a, casa, aloja, vez):
    """Una partida y su revancha. Las dos consolas tienen que ver lo mismo."""
    otro = b.otro()["nombre"]
    hecho = {"aloja": aloja, "camino": b.otro()["camino"], "ms de ida y vuelta": b.otro()["ms"]}
    en_sala = lambda: b.paso("EnSala")
    if aloja:
        if b.piloto()["falta_archivo"]:
            r = b.pedir("Alojar")
            if r != {"Err": {"codigo": "ArchivoNoSirve", "dato": None}}:
                raise Fallo(f"sin archivo, Alojar contestó {r}")
            b.mandar({"ElegirArchivo": a.disco})
        if vez == 2:
            detener(b, "Alojar")
            b.esperar("que ya no aloje", lambda: not b.sala().get("aloja"), 20)
        hecho["s en alojar"] = b.tardo("Alojar", en_sala)
    else:
        lista = lambda: (b.sala().get("aloja") or {}).get("lista")
        b.esperar("que se pueda entrar", lista, 180)
        if vez == 2:
            detener(b, "Jugar")
        try:
            hecho["s en entrar"] = b.tardo("Jugar", en_sala)
        except Fallo:
            # Lo que se detuvo ya había entrado.
            if vez != 2 or b.piloto()["paso"] != {"Tropezo": "SalaDeAntes"}:
                raise
            Dolphin(s, a, casa).matar(otro=True)
            en_sala()
        if b.como_voy() == "FaltaJuego":
            hecho["le faltaba el juego"] = True
            decir_cual_es(b, s, a, casa)
    b.todos_bien()
    suyo = Dolphin(s, a, casa)
    try:
        if vez == 1:
            hecho.update(la_cierran(b, suyo, aloja, otro))
            suyo = Dolphin(s, a, casa)
        jugando = lambda: b.partida("que ya se juega", lambda p: p["ronda"] == "Jugando")
        for cual in (0, 1):
            b.juntos(f"{vez}.{cual}: listo")
            if aloja:
                vistos = [q["nombre"] for q in b.piloto()["partida"]["gente"] if q["dentro"]]
                hecho[f"s en empezar {cual + 1}"] = b.tardo({"Empezar": {"vistos": vistos}}, jugando)
            jugando()
            vio, hecho[f"cuadros por segundo {cual + 1}"] = jugar(s, [casa], cual)
            b.juntos(f"{vez}.{cual}: vi {hashlib.sha256(json.dumps(vio).encode()).hexdigest()[:16]}")
            if aloja:
                suyo.cerrar_juego()
            b.partida("que acabó", lambda p: p["ronda"] == "Termino")
        hecho["retraso en ms"] = b.piloto()["partida"]["retraso_ms"]
        hecho["juego"] = b.piloto()["partida"]["juego"]
        b.juntos(f"{vez}: a cerrar")
        if vez == 2 and not aloja:
            # A quien aloja se le cae el suyo.
            desde = time.monotonic()
            # Lo nota su Dolphin, como un corte, o antes su Burbuja.
            avisos = [{"codigo": c, "dato": otro} for c in ("CerroLaPartida", "SeCortoLaPartida")]
            b.esperar("que diga de quién era", lambda: b.estado.get("problema") in avisos, 60)
            hecho["s en notar que se le cayó"] = round(time.monotonic() - desde, 1)
    except Fallo:
        print(suyo.lee(), flush=True)
        raise
    finally:
        suyo.matar()
    b.esperar("que nadie aloje", lambda: not b.sala().get("aloja") and b.piloto().get("paso") == "Quieto", 90)
    b.juntos(f"{vez}: ya cerré")
    return hecho


def detener(b, orden):
    """A media maniobra."""
    b.mandar(orden)
    if b.piloto().get("paso") == "EnSala":
        raise Fallo("ya no hay qué detener")
    b.mandar("Detener")
    b.paso("Quieto")


def decir_cual_es(b, s, a, casa):
    """El Dolphin de Flatpak no ve la carpeta de la persona hasta que ella dice cuál es su juego. Para eso hace falta otro Dolphin."""
    if not b.piloto()["falta_archivo"]:
        raise Fallo("le falta el juego, y no se le pregunta cuál es")
    b.mandar({"ElegirArchivo": a.disco})
    b.mandar("Jugar")
    b.paso({"Tropezo": "SalaDeAntes"})
    Dolphin(s, a, casa).matar(otro=True)
    b.esperar("entrar con otro Dolphin", lambda: b.piloto().get("paso") == "EnSala", 120)


def la_cierran(b, suyo, aloja, otro):
    """Quien aloja cierra la sala y pone otra. A quien había entrado se le dice, y en cuanto cierra su ventana vieja entra solo."""
    b.juntos("a cerrar la sala")
    if aloja:
        suyo.cerrar_sala()
        b.paso("Quieto")
        b.juntos("ya se notó")
        # Sin esperar: Dolphin todavía no termina de cerrar la de antes.
        b.tardo("Alojar", lambda: b.paso("EnSala"))
        b.todos_bien()
        return {}
    desde = time.monotonic()
    aviso = {"codigo": "CerroLaPartida", "dato": otro}
    b.esperar("que diga quién la cerró", lambda: b.estado.get("problema") == aviso, 20)
    hecho = {"s en notar que la cerraron": round(time.monotonic() - desde, 1)}
    b.esperar("que ya no se pueda entrar", lambda: not b.sala().get("aloja"), 20)
    b.juntos("ya se notó")
    b.esperar("que se pueda entrar a la nueva", lambda: (b.sala().get("aloja") or {}).get("lista"), 120)
    b.mandar("Jugar")
    b.paso({"Tropezo": "SalaDeAntes"})
    suyo.cerrar_sala()
    b.esperar("entrar sin más toques", lambda: b.piloto().get("paso") == "EnSala", 60)
    b.todos_bien()
    return hecho


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("quien", choices=["ana", "beto"])
    p.add_argument("--enlace", required=True, type=Path)
    s = Sistema()
    a = leer_argumentos(s, p)
    a.flatpak = "flatpak" in a.dolphin
    datos = s.base / "burbuja"
    b = Mia(os.environ["BURBUJA"], str(datos), 1)
    todo_bien = True
    try:
        casa = poner_en_casa(s, a, a.quien)
        b.reunirse(a.quien, a.enlace)
        mio = agregar_dolphin(b, acceso_directo(s, a, casa))
        for orden in ("MirarCapsula", "InstalarCapsula"):
            b.mandar({orden: str(CAPSULA)})
        b.juntos("ya tengo la cápsula")
        if a.quien == "ana":
            b.mandar({"ElegirJuego": mio})
        b.esperar("el piloto", lambda: bool(b.piloto()), PLAZOS["orden"])
        for vez in range(1, RONDAS + 1):
            poner_en_casa(s, a, a.quien)
            hecho = ronda(b, s, a, casa, vez % 2 == (a.quien == "ana"), vez)
            resumen(f"- {a.quien}, ronda {vez}: `{json.dumps(limpiar(hecho), ensure_ascii=False)}`")
        b.juntos("ya acabé")
        time.sleep(3)  # al salir se pierde lo que va en camino, y sin eso el otro se queda esperando
    except Fallo as e:
        todo_bien = False
        resumen(f"- {a.quien}: MAL `{limpiar(str(e))[:1500]}`")
    finally:
        b.cerrar()
    registro = "".join(r.read_text(encoding="utf-8", errors="replace") for r in datos.glob("registro*.txt"))
    for nunca in (Path(a.disco).stem, s.base.name + "/", s.base.name + "\\"):
        if nunca in registro:
            todo_bien = False
            resumen(f"- {a.quien}: MAL: el registro dice «{nunca}»")
    print(limpiar(registro))
    raise SystemExit(0 if todo_bien else 1)
