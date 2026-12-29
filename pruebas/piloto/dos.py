"""El piloto por internet: dos máquinas, cada una con la Burbuja que se baja cualquiera y con su Dolphin. Se turnan para alojar.

    python3 dos.py ana  --enlace enlace.txt
    python3 dos.py beto --enlace enlace.txt

Ana abre la burbuja y deja su enlace en ese archivo; alguien se lo lleva a Beto. Se ponen de acuerdo con dichos de la sala. Dónde está Burbuja lo
dice BURBUJA. Ni el enlace ni ninguna dirección de internet llegan al registro.
"""
import argparse, hashlib, json, os
from pathlib import Path

from comun import PUERTO, bien, esperar, jugar, leer_argumentos, probar, resumen
from consola import PLAZOS, Consola, limpiar

if os.name == "nt":
    from en_windows import Windows as Sistema
else:
    from en_linux import Linux as Sistema

RONDAS = 10


class Burbuja(Consola):
    def otro(self):
        return next(iter(self.sala().get("gente", [])), {})

    def juntos(self, texto):
        """Nadie sigue hasta que los dos digan lo mismo."""
        oido = lambda: any(t == texto and de != self.estado["yo"]["id"] for de, t in self.dichos)
        self.esperar(f"que el otro diga «{texto}»", oido, 120, cada=(2, lambda: self.enviar({"Decir": texto})))
        self.enviar({"Decir": texto})

    def reunirse(self, quien, enlace):
        self.nacer(quien.capitalize())
        self.mandar("AbrirSala" if quien == "ana" else {"AbrirEnlace": enlace.read_text(encoding="utf-8").strip()})
        self.esperar("la tarjeta de red", lambda: self.sala().get("fase") == "Abierta", PLAZOS["sala"])
        if quien == "ana":
            nuevo = enlace.with_suffix(".parte")
            nuevo.write_text(self.esperar("el enlace", lambda: self.sala().get("enlace"), PLAZOS["orden"]), encoding="utf-8")
            nuevo.replace(enlace)
        self.esperar("al otro", lambda: self.otro().get("con_tarjeta"), PLAZOS["invitados"])
        if quien == "ana":
            self.mandar("RenovarEnlace")  # Viajó por donde otros lo podrían leer.
        self.esperar("que se mida el camino", lambda: self.otro().get("ms") and self.otro()["camino"] != "Buscando", PLAZOS["camino"])


def ronda(b, mesa, aloja, vez):
    """Una partida y su revancha. Las dos consolas tienen que ver lo mismo."""
    ms = b.otro()["ms"]
    hecho = {"aloja": aloja, "camino": b.otro()["camino"], "ms de ida y vuelta": ms}
    if aloja:
        p = mesa.aloja(ms=ms)
        hecho["alojar"] = bien(p.contesta())["ms"]
        abierta = lambda: any(x["puerto"] == PUERTO and x["udp"] and x["abierta"] for x in b.sala()["escudo"]["puertas"])
        b.esperar("que el Escudo le abra a los de la burbuja", abierta, PLAZOS["orden"])
    b.juntos(f"{vez}: la sala está abierta")
    if not aloja:
        p = mesa.entra(b.otro()["ip"])
        hecho["entrar"] = bien(p.contesta())["ms"]
    for cual in (0, 1):
        if cual:
            if aloja:
                p.cerrar_juego()
            esperar("que se note que acabó", lambda: p.sala()["jugando"] is False)
        b.juntos(f"{vez}.{cual}: listo")
        if aloja:
            p.empezar()
        vistos, hecho[f"cuadros por segundo {cual + 1}"] = jugar(mesa.s, [p.casa], cual)
        b.juntos(f"{vez}.{cual}: vi {hashlib.sha256(json.dumps(vistos).encode()).hexdigest()[:16]}")
    return hecho


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("quien", choices=["ana", "beto"])
    p.add_argument("--enlace", required=True, type=Path)
    s = Sistema()
    a = leer_argumentos(s, p)
    b = Burbuja(os.environ["BURBUJA"], str(s.base / "burbuja"), 1)
    todo_bien = True
    try:
        b.reunirse(a.quien, a.enlace)
        for vez in range(1, RONDAS + 1):
            hecho, falla = probar(s, a, lambda mesa: ronda(b, mesa, vez % 2 == (a.quien == "ana"), vez))
            resumen(f"- {a.quien}, ronda {vez}: `{json.dumps(limpiar(falla or hecho), ensure_ascii=False)}`")
            todo_bien &= not falla
            b.juntos(f"{vez}: ya cerré")
    finally:
        b.cerrar()
    raise SystemExit(0 if todo_bien else 1)
