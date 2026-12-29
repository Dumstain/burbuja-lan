"""Cuando no todos traen lo mismo. Dos máquinas y sus Burbuja sin ventana, como en motor.py:

    python3 cruces.py versiones ana --enlace enlace.txt     las dos en Windows, y sus Dolphin son otros a cada rato
    python3 cruces.py antes     ana --enlace enlace.txt     quien está en Windows trae la Burbuja 0.1.3 y la cápsula 0.2.2, y lo hace a mano

Lo que hace a mano la persona lo hace el ejemplo de terminal del piloto.
"""
import argparse, hashlib, json, os, time
from pathlib import Path

from comun import bien, esperar, jugar, leer_argumentos, otro_disco, resumen
from consola import PLAZOS, Fallo, limpiar
from dos import Sistema
from motor import CAPSULA, Dolphin, Mia, abiertos, acceso_directo, agregar_dolphin, poner_en_casa

LA_DE_ANTES = Path(__file__).with_name("capsula-0.2.2").resolve()


class AMano(Dolphin):
    """Uno que la persona maneja sola: entra, aloja y empieza ella."""

    def __init__(self, s, a, casa, *pedido):
        esperar("su Dolphin", s.ventanas if os.name != "nt" else abiertos, 60)
        super().__init__(s, a, casa)
        self.ambiente = dict(os.environ)
        self.pedido = [a.piloto, *pedido, "--pid", str(self.dolphin.pid)]
        self.tocar()
        bien(self.contesta())


class Prueba:
    def __init__(self, b, s, a, casa):
        self.b, self.s, self.a, self.casa, self.ana, self.van = b, s, a, casa, a.quien == "ana", 0

    def paso(self, que, **detalle):
        self.b.juntos(que)
        resumen(f"- {self.a.quien}, {que}: `{json.dumps(limpiar(detalle), ensure_ascii=False)}`")

    def no(self, orden, codigo):
        r = self.b.pedir(orden)
        if (r.get("Err") or {}).get("codigo") != codigo:
            raise Fallo(f"{orden} tenía que contestar {codigo}, y contestó {r}")

    def ve(self, quien, como):
        """Cómo va el juego de esa persona, según esta Burbuja."""
        id = self.b.estado["yo"]["id"] if quien == "yo" else self.b.otro()["id"]
        self.b.partida(f"a {quien}: {como}", lambda p: any(q["quien"] == id and q["como"] == como for q in p["gente"]))

    def se_puede_entrar(self, quien=None):
        lista = lambda: (x := self.b.sala().get("aloja") or {}).get("lista") and (not quien or x["quien"] == quien)
        self.b.esperar("que se pueda entrar", lista, 180)

    def juegan(self, empieza):
        """Las dos consolas tienen que ver lo mismo."""
        self.van += 1
        self.b.juntos(f"{self.van}: listo")
        if empieza:
            empieza()
        vio, cuadros = jugar(self.s, [self.casa], 0)
        self.b.juntos(f"{self.van}: vi {hashlib.sha256(json.dumps(vio).encode()).hexdigest()[:16]}")
        return cuadros

    def los_dos_dentro(self):
        self.b.partida("a los dos dentro", lambda p: sum(q["dentro"] for q in p["gente"]) == 2)

    def empieza(self):
        # De quien trae la de antes, esta no sabe cómo va su juego.
        if self.a.que == "antes":
            self.b.partida("que Dolphin acabe de comparar", lambda p: sum(q["dentro"] and q["como"] != "Comparando" for q in p["gente"]) == 2)
        else:
            self.b.todos_bien()
        self.b.mandar({"Empezar": {"vistos": [q["nombre"] for q in self.b.piloto()["partida"]["gente"] if q["dentro"]]}})

    def acaban(self):
        """Los dos cierran, y a sus Dolphin se les olvida lo de esta partida."""
        self.b.juntos(f"{self.van}: a cerrar")
        Dolphin(self.s, self.a, self.casa).matar()
        self.b.esperar("que nadie aloje", lambda: not self.b.sala().get("aloja"), 90)
        # Mientras su Burbuja no lo note, para ella ya está abierto, y no abre otro.
        self.b.esperar("que se note que cerró", lambda: not self.b.sala()["juego"].get("abierto"), 30)
        poner_en_casa(self.s, self.a, self.a.quien)
        self.b.juntos(f"{self.van}: ya cerré")


# --- Los Dolphin de cada quien ---

def actualiza(a, version):
    """Lo reemplaza en su mismo lugar, como hace él solo."""
    puesto, guardado = Path(a.dolphin).parent, lambda v: Path(rf"C:\dolphin-{v}\Dolphin-x64")

    def mover(de, a_donde):
        a_donde.parent.mkdir(exist_ok=True)
        try:
            de.rename(a_donde)
        except PermissionError:  # el de antes se está acabando de cerrar
            return False
        return True

    for de, a_donde in ((puesto, guardado(a.trae)), (guardado(version), puesto)):
        esperar("poder cambiarlo", lambda: mover(de, a_donde), 30)
    a.trae = version


def versiones(p):
    b, a = p.b, p.a
    if p.ana:
        b.mandar({"ElegirArchivo": a.disco})
    else:
        actualiza(a, "2609b")
    b.juntos("cada quien trae el suyo")
    otra = {"OtraVersion": {"suya": "2609b", "de_quien_aloja": "2612"}}
    if p.ana:
        b.mandar("Alojar")
        b.paso("EnSala")
        p.ve("Beto", otra)
        p.no({"Empezar": {"vistos": ["Ana"]}}, "NoEmpezo")
    else:
        p.se_puede_entrar()
        p.ve("yo", otra)
        p.no("Jugar", "Interno")
        if (cuantos := len(abiertos())) > 0:
            raise Fallo(f"la versión es otra, y hay {cuantos} Dolphin abiertos")
    p.paso("con otra versión no se entra, y a los dos se les dice")
    if not p.ana:
        actualiza(a, "2612")
        p.ve("yo", "SinSaber")
        b.mandar("Jugar")
        b.paso("EnSala")
    p.paso("actualizó el suyo, y juegan", cuadros=p.juegan(p.ana and p.empieza))
    p.acaban()

    # Hasta la 2603a, Dolphin dice que todos están bien.
    actualiza(a, "2603a")
    b.juntos("los dos con la 2603a")
    if p.ana:
        b.mandar("Alojar")
        b.paso("EnSala")
    else:
        p.se_puede_entrar()
        b.esperar("que pregunte cuál es mi juego", lambda: b.piloto()["falta_archivo"], 60)
        p.no("Jugar", "ArchivoNoSirve")
        b.mandar({"ElegirArchivo": str(otro_disco(p))})
        b.esperar("que diga que ese no es", lambda: b.piloto()["archivo"] == "otro.iso" and b.piloto()["falta_archivo"], 30)
        p.no("Jugar", "OtroJuego")
        b.mandar({"ElegirArchivo": a.disco})
        b.esperar("que con ese sí", lambda: not b.piloto()["falta_archivo"], 30)
        b.mandar("Jugar")
        b.paso("EnSala")
    p.paso("con la 2603a se compara el disco, y juegan", cuadros=p.juegan(p.ana and p.empieza))
    p.acaban()


# --- La Burbuja de antes ---

def antes(p):
    b, a = p.b, p.a
    for vez in (1, 2):
        # La vez 1 aloja quien trae la nueva; la 2, quien trae la de antes.
        alojo = (vez == 1) != a.vieja
        if not alojo:
            p.se_puede_entrar(b.otro()["id"])
        b.mandar("Alojar" if alojo else "Jugar")
        if a.vieja:
            suyo = AMano(p.s, a, p.casa, *(["alojar", "--juego", "DBUEBL", "--puerto", "2626"] if alojo else ["entrar"]))
        else:
            b.paso("EnSala")
            p.los_dos_dentro()
        empieza = alojo and (suyo.empezar if a.vieja else p.empieza)
        dentro = [] if a.vieja else [(q["nombre"], q["quien"] is not None, q["como"]) for q in b.piloto()["partida"]["gente"]]
        p.paso(f"aloja {'la de antes' if vez == 2 else 'la nueva'}", gente=dentro, cuadros=p.juegan(empieza), problema=b.estado.get("problema"))
        p.acaban()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("que", choices=["versiones", "antes"])
    p.add_argument("quien", choices=["ana", "beto"])
    p.add_argument("--enlace", required=True, type=Path)
    s = Sistema()
    a = leer_argumentos(s, p)
    a.flatpak = "flatpak" in a.dolphin
    a.vieja, a.trae = a.que == "antes" and os.name == "nt", "2612"
    datos = s.base / "burbuja"
    b = Mia(os.environ["BURBUJA_DE_ANTES" if a.vieja else "BURBUJA"], str(datos), 1)
    todo_bien = True
    try:
        casa = poner_en_casa(s, a, a.quien)
        b.reunirse(a.quien, a.enlace)
        mio = agregar_dolphin(b, acceso_directo(s, a, casa))
        for orden in ("MirarCapsula", "InstalarCapsula"):
            b.mandar({orden: str(LA_DE_ANTES if a.vieja else CAPSULA)})
        b.juntos("ya tengo la cápsula")
        if a.quien == "ana":
            b.mandar({"ElegirJuego": mio})
        b.esperar("la cápsula en la sala", lambda: (b.sala().get("juego") or {}).get("mio") and b.sala().get("capsula"), PLAZOS["orden"])
        if not a.vieja:
            b.esperar("el piloto", lambda: bool(b.piloto()), PLAZOS["orden"])
        if a.que == "antes" and not a.vieja:
            b.mandar({"ElegirArchivo": a.disco})
        prueba = Prueba(b, s, a, casa)
        prueba.paso("listos", entrada=b.sala()["capsula"].get("entrada"))
        {"versiones": versiones, "antes": antes}[a.que](prueba)
        b.juntos("ya acabé")
        time.sleep(3)  # al salir se pierde lo que va en camino, y sin eso el otro se queda esperando
    except Fallo as e:
        todo_bien = False
        ve = {k: v for k, v in b.sala().items() if k in ("juego", "capsula", "aloja", "piloto", "puedo_alojar")} if b.estado else {}
        resumen(f"- {a.quien}: MAL `{limpiar(str(e))[:1500]}`; ve `{json.dumps(limpiar(ve), ensure_ascii=False)[:3000]}`")
    finally:
        b.cerrar()
    print(limpiar("".join(r.read_text(encoding="utf-8", errors="replace") for r in datos.glob("registro*.txt"))))
    raise SystemExit(0 if todo_bien else 1)
