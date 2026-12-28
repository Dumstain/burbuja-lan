"""Prueba pruebas/mezcla.py con Burbujas de mentira de las tres versiones.   python herramientas/probar_mezcla.py"""
import json, os, subprocess, sys, tempfile, threading, unittest
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent
sys.path[:0] = [str(RAIZ / "pruebas"), str(AQUI)]
import mezcla, mezcla_falsa  # noqa: E402

GUION = str(RAIZ / "pruebas" / "mezcla.py")
FALSA = str(AQUI / "mezcla_falsa.py")


def juego_de_una_pc(carpeta):
    """El juego de prueba, pero en la dirección de cada PC de mentira, porque aquí todas son la misma máquina."""
    s = (RAIZ / "pruebas" / "juego_lan.py").read_text(encoding="utf-8")
    for a, b in (('s.bind(("", puerto))', 's.bind((a.ip or "", puerto))'), ('socket.create_server(("", PARTIDA))', 'socket.create_server((a.ip or "", PARTIDA))'),
                 ("    if a.ip:\n        voz.setsockopt", "    if False:\n        voz.setsockopt"), ("time.sleep(6)", "time.sleep(1)")):
        assert s.count(a) == 1, a
        s = s.replace(a, b)
    archivo = Path(carpeta, "juego_lan.py")
    archivo.write_text(s, encoding="utf-8")
    return str(archivo)


class Mezcla(unittest.TestCase):
    redes = iter(range(1, 250))

    def escena(self, cual, nueva="0.1.3", falla=""):
        """Corre una escena entera y devuelve, de cada quien, sus pasos."""
        versiones = {mezcla.NUEVA: nueva, mezcla.MEDIA: "0.1.2", mezcla.VIEJA: "0.1.1"}
        quienes = {q: versiones[de] for q, (de, _) in mezcla.ESCENAS[cual].items()}
        gente = ",".join(f"{q}={v}" for q, v in quienes.items())
        mundo = mezcla_falsa.Mundo(next(self.redes), falla)
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
            juego, salen = juego_de_una_pc(d), {}
            for q, v in quienes.items():
                orden = [sys.executable, "-u", GUION, "estar", "--escena", cual, "--soy", q, "--gente", gente, "--programa", FALSA, "--juego", juego,
                         "--datos", str(Path(d, q)), "--enlace", str(Path(d, "enlace.txt")), "--informe", str(Path(d, f"{q}.json")), "--plazo", "0.25"]
                salen[q] = subprocess.Popen(orden, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace",
                                            env={**os.environ, "FALSA_MUNDO": str(mundo.puerto), "FALSA_VERSION": v, "PYTHONUTF8": "1"})
                if q == mezcla.ABRE:
                    while not Path(d, "enlace.txt").exists() and salen[q].poll() is None:
                        threading.Event().wait(0.1)
            r, dicho = {}, {}
            for q, p in salen.items():
                dicho[q] = p.communicate(timeout=240)[0]
                r[q] = json.loads(Path(d, f"{q}.json").read_text(encoding="utf-8"))["pasos"]
        mundo.cerrar()
        self.dicho = "\n".join(f"===== {q}\n{t}" for q, t in dicho.items())
        self.assertNotIn("ejemplo.invalid", self.dicho, "el enlace no se enseña")
        return r

    def males(self, r):
        return {(q, p["paso"]) for q, pasos in r.items() for p in pasos if not p["bien"]}

    def no_toca(self, r):
        return {p["paso"] for pasos in r.values() for p in pasos if isinstance(p["detalle"], dict) and "no_toca" in p["detalle"]}

    def test_con_la_nueva_se_prueba_todo_y_todo_pasa(self):
        for cual in mezcla.ESCENAS:
            with self.subTest(cual):
                r = self.escena(cual)
                self.assertEqual(self.males(r), set(), self.dicho)
                self.assertEqual(self.no_toca(r), set())

    def test_mientras_no_exista_la_nueva_todo_es_como_antes(self):
        for cual in mezcla.ESCENAS:
            with self.subTest(cual):
                r = self.escena(cual, nueva="0.1.2")
                self.assertEqual(self.males(r), set(), self.dicho)
                self.assertEqual(self.no_toca(r), {"compartir la cápsula", "una invitada aloja la partida"})

    def test_lo_que_esta_mal_se_nota(self):
        tarde = "una versión vieja entra cuando ya aloja la invitada"
        for falla, cual, quien, paso in [
            ("completa-a-la-vieja", "abre-nueva", "media", "una versión vieja ve la partida de la invitada y su juego no se va a la de quien abrió"),
            ("completa-al-entrar", "abre-nueva", "vieja", tarde),
            ("sin-regreso", "abre-nueva", "media", "se nota que la invitada dejó de alojar"),
            ("sin-reparto", "abre-nueva", "abre", "comparto la cápsula y se me dice con quién no se pudo"),
            ("se-instala-sola", "abre-nueva", "nueva", "me comparten la cápsula, la miro y la acepto"),
            ("corta-a-la-vieja", "abre-nueva", "vieja", "a una versión vieja no le pasa nada cuando se comparte"),
            ("callada-con-la-vieja", "abre-nueva", "vieja", "a una versión vieja le llegaron mensajes que no conoce, y siguió igual"),
            ("alojar-en-la-vieja-abre", "abre-media", "nueva", "en la burbuja de una versión vieja, una invitada no aloja"),
        ]:
            with self.subTest(falla):
                self.assertIn((quien, paso), self.males(self.escena(cual, falla=falla)), self.dicho)

    def test_otra_version_no_pasa(self):
        """Si el paquete no es de la versión que se dice, se nota antes de abrir nada."""
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
            p = subprocess.run([sys.executable, GUION, "estar", "--escena", "x", "--soy", "abre", "--gente", "abre=0.1.3", "--programa", FALSA, "--datos",
                                str(Path(d, "abre")), "--enlace", str(Path(d, "e")), "--informe", str(Path(d, "i.json"))],
                               capture_output=True, encoding="utf-8", env={**os.environ, "FALSA_VERSION": "0.1.2", "PYTHONUTF8": "1"}, timeout=60)
            self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
            self.assertIn('"dice": "0.1.2"', p.stdout)

    def test_el_reparto_cubre_las_tres_versiones(self):
        r = subprocess.run([sys.executable, GUION, "reparto", "--nueva", "0.1.3", "--media", "0.1.2", "--vieja", "0.1.1"], capture_output=True,
                           encoding="utf-8", env={**os.environ, "PYTHONUTF8": "1"}, check=True).stdout
        dice = dict(x.split("=", 1) for x in r.splitlines())
        abren, entran = json.loads(dice["abren"]), json.loads(dice["entran"])
        self.assertEqual({x["version"] for x in abren}, {"0.1.1", "0.1.2", "0.1.3"})
        self.assertEqual({(x["version"], x["sistema"]) for x in abren + entran if x["version"] == "0.1.3"}, {("0.1.3", "windows"), ("0.1.3", "linux")})
        self.assertEqual(len(dice["esperados"].split()), len(abren) + len(entran))


if __name__ == "__main__":
    unittest.main(verbosity=2)
