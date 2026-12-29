"""Pruebas de las herramientas de empaquetado y de pruebas/red_real.py.   python herramientas/probar_herramientas.py"""
import hashlib, json, os, re, shutil, struct, subprocess, sys, tempfile, time, unittest
from pathlib import Path
from xml.etree import ElementTree

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent
sys.path[:0] = [str(AQUI), str(RAIZ / "pruebas")]
import licencias, red_real, release, revisar_binario  # noqa: E402

FALSA = str(AQUI / "consola_falsa.py")
RED_REAL = str(RAIZ / "pruebas" / "red_real.py")


class Carpeta(unittest.TestCase):
    def setUp(self):
        self.d = Path(tempfile.mkdtemp(prefix="burbuja-"))
        self.addCleanup(shutil.rmtree, self.d, ignore_errors=True)


class Licencias(Carpeta):
    def test_expresiones(self):
        self.assertEqual(licencias.evaluar("MIT OR Apache-2.0"), ["Apache-2.0"])
        self.assertEqual(licencias.evaluar("Unlicense/MIT"), ["Unlicense"])
        self.assertEqual(licencias.evaluar("Apache-2.0 OR GPL-2.0-only"), ["Apache-2.0"])
        self.assertEqual(licencias.evaluar("(MIT OR Apache-2.0) AND Unicode-3.0"), ["Apache-2.0", "Unicode-3.0"])
        self.assertEqual(licencias.evaluar("Apache-2.0 WITH LLVM-exception"), ["Apache-2.0 WITH LLVM-exception"])
        self.assertEqual(licencias.evaluar("MPL-2.0 OR MIT"), ["MIT"])

    def test_lo_que_no_se_acepta(self):
        for mala in ["GPL-3.0-only", "LGPL-2.1-or-later", "AGPL-3.0", "MIT AND GPL-2.0-only", "GPL-2.0 WITH Classpath-exception-2.0",
                     "", None, "MIT OR", "(MIT", "MIT Apache-2.0", "LicenseRef-propia"]:
            self.assertIsNone(licencias.evaluar(mala), mala)

    def test_mpl_solo_sin_modificar(self):
        self.assertEqual(licencias.evaluar("MPL-2.0"), ["MPL-2.0"])
        self.assertIsNone(licencias.evaluar("MPL-2.0", sin_modificar=False))

    def paquete(self, licencia, archivos=(), fuente=licencias.CRATES_IO, nombre="cosa"):
        d = self.d / nombre
        d.mkdir(exist_ok=True)
        for a, texto in archivos:
            (d / a).parent.mkdir(exist_ok=True, parents=True)
            (d / a).write_text(texto, encoding="utf-8")
        return {"name": nombre, "version": "1.0.0", "license": licencia, "manifest_path": str(d / "Cargo.toml"), "source": fuente,
                "authors": ["Ana"], "license_file": None}

    def test_textos_del_paquete_y_estandar(self):
        con = licencias.componente(self.paquete("MIT OR Apache-2.0", [("LICENSE-MIT", "texto propio"), ("license.rs", "codigo"),
                                                                       ("LICENSE-GPL", "gpl"), ("tests/LICENSE", "de prueba")]), True)
        self.assertEqual(con["textos"], ["texto propio\n"])
        sin = licencias.componente(self.paquete("MIT", nombre="sin"), True)
        self.assertIn("Copyright (c) Ana", sin["textos"][0])
        aviso = licencias.componente(self.paquete("Apache-2.0", [("NOTICE", "aviso")], nombre="aviso"), True)
        self.assertEqual(len(aviso["textos"]), 2)
        self.assertIn("Apache License", aviso["textos"][1])

    def test_falla_por_cada_paquete_malo(self):
        with self.assertRaises(licencias.Problema) as e:
            licencias.recolectar([self.paquete("GPL-3.0", nombre="uno"), self.paquete("BSD-3-Clause", nombre="dos"),
                                  self.paquete("MPL-2.0", [("LICENSE", "mpl")], fuente=None, nombre="tres")])
        for nombre in ("uno", "dos", "tres"):
            self.assertIn(f"{nombre} 1.0.0", str(e.exception))

    def test_versiones_de_wintun_y_la_letra(self):
        dll = (RAIZ / "crates/adaptador/recursos/wintun.dll").read_bytes()
        self.assertRegex(licencias.version_de_dll(dll), r"^0\.\d+")
        self.assertRegex(licencias.version_de_letra((RAIZ / "crates/app/recursos/letra/Commissioner.ttf").read_bytes()), r"^\d+\.\d+")
        with self.assertRaises(licencias.Problema):
            licencias.version_de_dll(b"no es una dll")


class Binario(unittest.TestCase):
    carpetas = [r"C:\Users\Fulano\proyecto", "/home/fulano/src"]

    def busca(self, datos, usuario="Fulano"):
        return [que for que, _ in revisar_binario.hallazgos(datos, self.carpetas, usuario)]

    def test_encuentra_en_cualquier_forma(self):
        for datos in [rb"x C:\Users\Fulano\proyecto\a.rs", b"c:/users/fulano/PROYECTO/a.rs", rb"C:\\Users\\Fulano\\proyecto",
                      "C:\\Users\\Fulano\\proyecto\\a".encode("utf-16-le"), b"\x01/home/fulano/src/x.c"]:
            self.assertTrue(self.busca(datos), datos)
        self.assertEqual(self.busca(b"hecho por fulano."), ["el nombre del usuario"])
        self.assertEqual(self.busca("Fulano".encode("utf-16-le")), ["el nombre del usuario"])

    def test_no_se_asusta_de_palabras(self):
        self.assertEqual(self.busca(b"/burbuja/crates/app TriggerArgs", "rigge"), [])
        self.assertEqual(self.busca(b"the test runner failed", "runner"), [])
        self.assertTrue(self.busca(b"/home/runner/work", "runner"))


def ejecutable(banderas=0x800, recursos=(3, 16, 24), importa=("KERNEL32.dll",), tarde=(), texto=b"", mide_carga=320):
    """Un .exe de 64 bits con una sola sección, cargada en 0x1000, y solo lo que la revisión lee."""
    seccion, directorios = bytearray(16), {}

    def poner(b):
        seccion.extend(b)
        return 0x1000 + len(seccion) - len(b)

    def tabla(nombres, ancho, columna):
        filas = b""
        for n in nombres:
            fila = bytearray(ancho)
            struct.pack_into("<I", fila, columna, poner(n.encode() + b"\0"))
            filas += fila
        filas += bytes(ancho)
        return poner(filas), len(filas)

    directorios[1] = tabla(importa, 20, 12)
    if tarde:
        directorios[13] = tabla(tarde, 32, 4)
    if recursos:
        b = struct.pack("<IIHHHH", 0, 0, 0, 0, 0, len(recursos)) + b"".join(struct.pack("<II", t, 0) for t in recursos)
        directorios[2] = (poner(b), len(b))
    if mide_carga:
        carga = bytearray(320)
        struct.pack_into("<I", carga, 0, mide_carga)
        struct.pack_into("<H", carga, 78, banderas)
        directorios[10] = (poner(carga), 320)
    poner(texto)
    opcional = bytearray(240)
    struct.pack_into("<H", opcional, 0, 0x20B)
    struct.pack_into("<I", opcional, 108, 16)
    for i, par in directorios.items():
        struct.pack_into("<II", opcional, 112 + 8 * i, *par)
    cabeza = bytearray(b"MZ".ljust(0x3C, b"\0") + struct.pack("<I", 0x40))
    cabeza += b"PE\0\0" + struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, 240, 0) + opcional
    cabeza += b".todo\0\0\0" + struct.pack("<IIII", len(seccion), 0x1000, len(seccion), len(cabeza) + 40) + bytes(16)
    return bytes(cabeza + seccion)


class DeWindows(Carpeta):
    def males(self, **como):
        return revisar_binario.males_de_windows(ejecutable(**como))

    def test_el_bueno_pasa(self):
        self.assertEqual(self.males(), [])

    def test_sin_la_proteccion_de_bibliotecas_no_pasa(self):
        # Ni en cero, ni con otra bandera, ni sin la estructura, ni con una de antes de que existiera.
        for como in [{"banderas": 0}, {"banderas": 0x1000}, {"mide_carga": 0}, {"mide_carga": 64}]:
            (mal,) = self.males(**como)
            self.assertIn("DependentLoadFlags", mal)

    def test_sin_manifiesto_no_pasa(self):
        for recursos in [(), (3, 14, 16)]:
            self.assertEqual(self.males(recursos=recursos), ["no lleva manifiesto"])

    def test_el_crt_se_busca_en_lo_que_carga_y_no_en_el_texto(self):
        for como in [{"importa": ["KERNEL32.dll", "VCRUNTIME140.dll"]}, {"tarde": ["MSVCP140.dll"]},
                     {"importa": ["api-ms-win-crt-heap-l1-1-0.dll"]}]:
            (mal,) = self.males(**como)
            self.assertIn("Visual C++", mal)
        self.assertEqual(self.males(texto=b"\0busca vcruntime140.dll y MSVCP140.dll\0"), [])

    def test_lo_mal_hecho_es_un_mal_y_no_una_caida(self):
        bueno = ejecutable()
        for largo in range(0, len(bueno), 7):
            self.assertTrue(revisar_binario.males_de_windows(bueno[:largo]), largo)
        self.assertTrue(revisar_binario.males_de_windows(b"\x7fELF" + bytes(500)))

    def test_la_orden_termina_con_error(self):
        for nombre, datos, codigo in [("bien.exe", ejecutable(), 0), ("mal.exe", ejecutable(banderas=0), 1)]:
            (self.d / nombre).write_bytes(datos)
            r = subprocess.run([sys.executable, str(AQUI / "revisar_binario.py"), str(self.d / nombre), "--windows"],
                               capture_output=True, timeout=30)
            self.assertEqual(r.returncode, codigo, r.stderr)


class Release(Carpeta):
    def archivos(self):
        for n in ["Burbuja-LAN.exe", "burbuja-lan.deb", "burbuja-lan.tar.gz", "LICENCIAS.txt"]:
            (self.d / n).write_bytes(n.encode() * 3)

    def test_forma_que_espera_la_pagina(self):
        self.archivos()
        r = release.armar(self.d, "v1.2.3", "Dumstain/burbuja-lan", "2026-12-26")
        ejemplo = json.loads((RAIZ / "pagina/src/datos/release.json").read_text(encoding="utf-8"))
        self.assertEqual(list(r), list(ejemplo))
        for mio, suyo in zip(r["archivos"], ejemplo["archivos"], strict=True):
            self.assertEqual(list(mio), list(suyo))
            self.assertEqual((mio["sistema"], mio["nombre"]), (suyo["sistema"], suyo["nombre"]))
            self.assertEqual(mio["url"], suyo["url"].replace(f"v{ejemplo['version']}", "v1.2.3"))
        self.assertEqual(r["archivos"][0]["sha256"], hashlib.sha256(b"Burbuja-LAN.exe" * 3).hexdigest())
        self.assertEqual(json.loads((self.d / "release.json").read_text(encoding="utf-8")), r)
        sumas = (self.d / "SHA256SUMS").read_bytes()
        self.assertEqual(sumas.count(b"\n"), 4)
        self.assertNotIn(b"\r", sumas)

    @unittest.skipUnless(shutil.which("node"), "sin node")
    def test_la_pagina_lo_da_por_bueno(self):
        self.archivos()
        release.armar(self.d, "v1.2.3", "Dumstain/burbuja-lan", "2026-12-26")
        # La comprobación de la página también mira videos y juegos, que aquí no vienen al caso.
        guion = ("import { readFileSync } from 'node:fs'; import { problemasParaPublicar as p } from './pagina/src/datos/comprobar.js';"
                 "const males = p(JSON.parse(readFileSync(process.argv[1], 'utf8')), {}, [], () => 1);"
                 "console.log(JSON.stringify(males.filter(m => /^(la |el tamaño|falta el archivo de )/.test(m))));")

        def males(archivo):
            r = subprocess.run(["node", "--input-type=module", "-e", guion, str(archivo)], cwd=RAIZ, capture_output=True,
                               encoding="utf-8", timeout=30)
            self.assertEqual(r.returncode, 0, r.stderr)
            return json.loads(r.stdout)

        self.assertEqual(males(self.d / "release.json"), [])
        # Unos datos de ejemplo no se pueden publicar: así se sabe que la comprobación sigue mirando el release.
        malo = json.loads((self.d / "release.json").read_text(encoding="utf-8")) | {"version": "0.0.0", "fecha": "2000-01-01"}
        for a in malo["archivos"]:
            a.update(sha256="0" * 64, bytes=11111111)
        (self.d / "malo.json").write_text(json.dumps(malo), encoding="utf-8")
        self.assertGreaterEqual(len(males(self.d / "malo.json")), 5)

    @unittest.skipUnless(shutil.which("node"), "sin node")
    def test_la_pagina_puede_salir_sin_trailer(self):
        guion = ("import { problemasParaPublicar as p } from './pagina/src/datos/comprobar.js'; const [videos, juegos] = JSON.parse(process.argv[1]);"
                 "console.log(JSON.stringify(p({ version: '1.2.3', fecha: '2026-12-27', archivos: [] }, videos, juegos, () => 1).filter(m => !/^falta el archivo de /.test(m))));")

        def males(juegos=(), **cambios):
            videos = {i: {n: f"{n}-{i}" for n in ("casa", "casa-telefono", "escudo", "capsula")} | cambios for i in ("es", "en")}
            r = subprocess.run(["node", "--input-type=module", "-e", guion, json.dumps([videos, {"conocidos": [], "otros": list(juegos)}])],
                               cwd=RAIZ, capture_output=True, encoding="utf-8", timeout=30)
            self.assertEqual(r.returncode, 0, r.stderr)
            return json.loads(r.stdout)

        self.assertEqual(males(), [])
        self.assertEqual(males(trailer="provisional-uno"), ["el video es/trailer es provisional", "el video en/trailer es provisional"])
        self.assertEqual(males(casa=None), ["falta el video es/casa", "falta el video en/casa"])
        self.assertEqual(males([{"nombre": "Inventado"}]), ["Inventado no tiene respaldo de su modo LAN"])

    @unittest.skipUnless(shutil.which("node"), "sin node")
    def test_las_portadas_oficiales_salen_todas_o_ninguna(self):
        guion = ("import { elegirCaratulas } from './pagina/src/datos/caratulas.js'; const [mias, suyas] = JSON.parse(process.argv[1]);"
                 "console.log(JSON.stringify(elegirCaratulas([{ imagen: 'uno' }, { imagen: 'dos' }], mias, suyas)));")

        def salen(**suyas):
            mias = {f"../caratulas/{n}.webp": f"mia-{n}" for n in ("dos", "uno")}
            r = subprocess.run(["node", "--input-type=module", "-e", guion, json.dumps([mias, {f"../caratulas/oficiales/{n}.webp": v for n, v in suyas.items()}])],
                               cwd=RAIZ, capture_output=True, encoding="utf-8", timeout=30)
            self.assertEqual(r.returncode, 0, r.stderr)
            return json.loads(r.stdout)

        self.assertEqual(salen(), {"fotos": ["mia-uno", "mia-dos"], "oficiales": False})
        self.assertEqual(salen(dos="suya-dos"), {"fotos": ["mia-uno", "mia-dos"], "oficiales": False})
        self.assertEqual(salen(dos="suya-dos", uno="suya-uno"), {"fotos": ["suya-uno", "suya-dos"], "oficiales": True})

    def test_rechaza(self):
        with self.assertRaisesRegex(ValueError, "faltan"):
            release.armar(self.d, "v1.2.3", "Dumstain/burbuja-lan", "2026-12-26")
        self.archivos()
        for etiqueta in ["1.2.3", "v0.0.0", "v1.2", "v1.2.3-rc1", "v1.2.3; rm -rf /"]:
            with self.assertRaisesRegex(ValueError, "etiqueta"):
                release.armar(self.d, etiqueta, "Dumstain/burbuja-lan", "2026-12-26")
        with self.assertRaisesRegex(ValueError, "repositorio"):
            release.armar(self.d, "v1.2.3", "https://otro.sitio/x", "2026-12-26")


@unittest.skipUnless(shutil.which("node"), "sin node")
class Fotos(unittest.TestCase):
    """La foto de un amigo que no llega, en la escena de la página: con una red y un reloj de mentira."""
    GUION = """
        const { Escenario } = await import('./pagina/src/escena/estados.js');
        let ahora = 0, fallan = +process.argv[1], relojes = [];
        const pedidos = [], puestas = [];
        globalThis.setTimeout = (f, ms) => { relojes.push({ f, a: ahora + ms }); return relojes.at(-1); };
        globalThis.clearTimeout = r => { relojes = relojes.filter(x => x !== r); };
        globalThis.fetch = async url => {
          if (!String(url).includes('rana')) return { ok: true, blob: async () => 'otra' };
          pedidos.push(ahora);
          if (fallan-- > 0) throw new Error('sin red');
          return { ok: true, blob: async () => 'rana' };
        };
        globalThis.createImageBitmap = async b => b;
        const pasan = async ms => {
          for (const fin = ahora + ms; ;) {
            for (let i = 0; i < 5; i++) await new Promise(setImmediate);
            const r = relojes.filter(x => x.a <= fin).sort((x, y) => x.a - y.a)[0];
            if (!r) { ahora = fin; return; }
            relojes.splice(relojes.indexOf(r), 1); ahora = r.a; r.f();
          }
        };
        const suyo = { quieta: true, hilos: new Map(), burbujas: { get: () => ({}) }, foto: (id, foto) => { if (foto === 'rana') puestas.push(id); } };
        const escena = new Proxy(suyo, { get: (o, k) => o[k] ?? (() => {}) });
        const marco = { ancho: 390, alto: 844 };
    """

    def correr(self, fallan, pasos):
        guion = self.GUION + pasos + "console.log(JSON.stringify({ pedidos, puestas }));"
        r = subprocess.run(["node", "--input-type=module", "-e", guion, str(fallan)], cwd=RAIZ, capture_output=True, encoding="utf-8", timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)

    def test_en_la_invitacion_se_vuelve_a_pedir_mientras_se_vea(self):
        pasos = "new Escenario(escena, { figuras: { c: 'rana' } }).ir('sola', marco, 0); await pasan(120000);"
        self.assertEqual(self.correr(2, pasos), {"pedidos": [0, 800, 3200], "puestas": ["c"]})
        self.assertEqual(self.correr(4, pasos), {"pedidos": [0, 800, 3200, 18200, 19000], "puestas": ["c"]})

    def test_a_quien_ya_no_se_ve_no_se_le_pide(self):
        pasos = """const e = new Escenario(escena); e.ir('cierre', marco, 1); await pasan(5000);
                   e.ir('portada', marco, 0); await pasan(120000);"""
        self.assertEqual(self.correr(99, pasos), {"pedidos": [0, 800, 3200], "puestas": []})

    def test_si_cambio_de_avatar_el_de_antes_no_se_vuelve_a_pedir(self):
        pasos = """const e = new Escenario(escena, { figuras: { c: 'rana' } }); e.ir('sola', marco, 0); await pasan(5000);
                   e.cambiarFigura('c', 'pez'); await pasan(120000);"""
        self.assertEqual(self.correr(99, pasos), {"pedidos": [0, 800, 3200], "puestas": []})


class Nombre(unittest.TestCase):
    """El nombre vive en crates/comun. Lo que no es Rust lo repite, y aquí se comprueba que diga lo mismo."""
    comun = (RAIZ / "crates/comun/src/lib.rs").read_text(encoding="utf-8")

    def constante(self, cual):
        return re.search(rf'pub const {cual}: &str = "(.+)";', self.comun)[1]

    def test_lo_que_se_baja_y_el_paquete_se_llaman_como_la_aplicacion(self):
        nombre = self.constante("NOMBRE")
        archivo = nombre.lower().replace(" ", "-")
        self.assertEqual([n for _, n in release.ARCHIVOS], [nombre.replace(" ", "-") + ".exe", archivo + ".deb", archivo + ".tar.gz"])
        for guion in ["empaquetar.sh", "empaquetar.ps1"]:
            texto = (AQUI / guion).read_text(encoding="utf-8")
            suyos = [n for _, n in release.ARCHIVOS if (guion == "empaquetar.ps1") == n.endswith(".exe")]
            for n in suyos:
                self.assertIn(n, texto)
            # Lo que contesta --version.
            self.assertIn(f'"{nombre} $', texto)
        self.assertIn(f"\nPackage: {archivo}\n", (AQUI / "empaquetar.sh").read_text(encoding="utf-8"))
        menu = (RAIZ / f"paquete/linux/{archivo}.desktop").read_text(encoding="utf-8").splitlines()
        for renglon in [f"Name={nombre}", f"Icon={archivo}", f"StartupWMClass={archivo}", "MimeType=x-scheme-handler/burbuja;"]:
            self.assertIn(renglon, menu)

    def test_la_direccion_del_codigo_es_una_sola(self):
        codigo = self.constante("CODIGO").removeprefix("https://github.com/")
        lista = subprocess.run(["git", "ls-files", "paquete", "herramientas", "docs", ".github", "crates", "pruebas", "*.md"],
                               cwd=RAIZ, capture_output=True, encoding="utf-8", timeout=30, check=True)
        dueño, vistas = codigo.split("/")[0], 0
        for ruta in lista.stdout.splitlines():
            if not ruta.endswith((".md", ".py", ".sh", ".ps1", ".rs", ".txt", ".yml", ".toml", ".policy", ".1", "copyright")):
                continue
            for otra in re.findall(rf"{dueño}/burbuja[\w-]*", (RAIZ / ruta).read_text(encoding="utf-8")):
                vistas += 1
                self.assertEqual(otra, codigo, ruta)
        self.assertGreater(vistas, 10)


class Instalador(Carpeta):
    sh = shutil.which("sh")

    @unittest.skipUnless(sh, "sin sh")
    def test_instala_y_quita_sin_dejar_nada(self):
        fuente, raiz = self.d / "fuente", self.d / "raiz"
        fuente.mkdir()
        for n in ["instalar.sh", "io.github.dumstain.burbuja.policy", "burbuja-lan.desktop", "burbuja.1", "LEEME.txt"]:
            shutil.copy(RAIZ / "paquete/linux" / n, fuente / n)
        for n in ["burbuja", "burbuja-lan.png", "LICENSE", "LICENCIAS.txt"]:
            (fuente / n).write_text(n)

        def correr(*args):
            return subprocess.run([self.sh, (fuente / "instalar.sh").as_posix(), *args], env={**os.environ, "DESTDIR": raiz.as_posix()},
                                  capture_output=True, text=True, timeout=30)

        def instalados():
            return sorted(p.relative_to(raiz).as_posix() for p in raiz.rglob("*") if p.is_file())

        self.assertEqual(correr("--otra-cosa").returncode, 2)
        r = correr()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(len(instalados()), 9, instalados())
        politica = raiz / "usr/share/polkit-1/actions/io.github.dumstain.burbuja.policy"
        # Con un error de XML, polkit se salta el archivo entero sin decirlo.
        programa = ElementTree.parse(politica).find("action/annotate[@key='org.freedesktop.policykit.exec.path']")
        self.assertEqual(programa.text, "/usr/local/bin/burbuja")
        r = correr("--quitar")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(instalados(), [])
        (fuente / "burbuja").unlink()
        self.assertEqual(correr().returncode, 1)


class RedReal(Carpeta):
    def lanzar(self, papel, fallo="", extra=()):
        sala = self.d / "sala"
        sala.mkdir(exist_ok=True)
        # Cada uno en su carpeta de datos: son computadoras distintas.
        quien = f"{papel}{len(list(self.d.glob('*.log')))}"
        orden = [sys.executable, RED_REAL, papel, "--programa", FALSA, "--juego", FALSA, "--datos", str(self.d / quien), "--enlace",
                 str(self.d / "enlace.txt"), "--informe", str(self.d / f"informe-{quien}.json"), *extra]
        log = open(self.d / f"{quien}.log", "w+", encoding="utf-8")
        self.addCleanup(log.close)
        entorno = {**os.environ, "FALSA_SALA": str(sala), "FALSA_PC": str(self.d / quien), "FALSA_FALLO": fallo}
        p = subprocess.Popen(orden, stdout=log, stderr=subprocess.STDOUT, env=entorno)
        self.addCleanup(lambda: p.poll() is None and p.kill())
        p.log, p.informe = log, Path(orden[orden.index("--informe") + 1])
        return p

    def acabar(self, p):
        codigo = p.wait(timeout=120)
        p.log.seek(0)
        return codigo, p.log.read(), json.loads(p.informe.read_text(encoding="utf-8"))

    def test_una_burbuja_entera_con_dos_invitados(self):
        # Con menos plazo, el juego de prueba (una copia recién hecha de Python, que Windows revisa antes) no llega a arrancar.
        jefe = self.lanzar("anfitrion", extra=["--invitados", "2", "--segundos-juego", "1", "--plazo", "0.3"])
        for _ in range(200):
            if (self.d / "enlace.txt").exists():
                break
            self.assertIsNone(jefe.poll(), "el anfitrión se fue antes")
            time.sleep(0.05)
        a_la_vista = self.lanzar("invitado", extra=["--plazo", "0.3", "--nombre", "Ana"])
        oculto = self.lanzar("invitado", extra=["--plazo", "0.3", "--nombre", "Beto", "--ocultar-ip", "--ahora-no"])
        todos = {"alojar la partida", "al terminar puede alojar cualquiera", "instalar la cápsula que me comparten al entrar",
                 "se nota que el anfitrión cerró"}
        for p, ultimos in [(jefe, {"entrar a la partida de Ana de un toque", "entrar a la partida de Beto de un toque", "al final la cápsula la tienen todos",
                                   "vuelven todos los invitados", "a quien oculta su IP solo se llega por el puente"}),
                           (a_la_vista, todos | {"entrar a la partida de Anfitrion de un toque", "entrar a la partida de Beto de un toque"}),
                           (oculto, todos | {"decirle «Ahora no» a la cápsula", "entrar a la partida de Ana de un toque",
                                             "con mi IP oculta todo va por el puente"})]:
            codigo, texto, informe = self.acabar(p)
            self.assertEqual(codigo, 0, texto)
            self.assertTrue(informe["bien"], texto)
            entero = json.dumps(informe) + texto
            self.assertNotIn("secreto", entero)
            self.assertNotIn("203.0.113.7", entero)
            self.assertLessEqual(ultimos, {x["paso"] for x in informe["pasos"]})

    def test_fallos_que_se_cuentan(self):
        (self.d / "enlace.txt").write_text("https://ejemplo.invalid/u#secreto")
        for fallo, pista, plazo in [("mudo", "esperando el primer estado", "0.03"), ("muere", "se cerró (código 3)", "0.2"),
                                    ("rechaza", "EnlaceNoSirve", "0.2")]:
            codigo, texto, informe = self.acabar(self.lanzar("invitado", fallo, ["--plazo", plazo]))
            self.assertEqual(codigo, 1, texto)
            self.assertFalse(informe["bien"])
            self.assertIn(pista, texto)
            self.assertNotIn("203.0.113.7", texto + json.dumps(informe))

    def test_sin_tarjeta_y_sin_invitados(self):
        codigo, texto, _ = self.acabar(self.lanzar("anfitrion", "sintarjeta", ["--plazo", "0.2"]))
        self.assertEqual(codigo, 1)
        self.assertIn("SinTarjeta", texto)
        codigo, texto, _ = self.acabar(self.lanzar("anfitrion", "basura", ["--plazo", "0.02", "--invitados", "1"]))
        self.assertEqual(codigo, 1)
        self.assertIn("a los invitados", texto)
        self.assertIn("[ip]", texto)
        self.assertNotIn("203.0.113.7", texto)
        self.assertNotIn("2001:db8::7", texto)

    def test_tapa_direcciones_ajenas_y_nada_mas(self):
        texto = "de 192.168.77.4 a 224.0.2.60 y 255.255.255.255; 8.8.8.8, fe80::1 y 2001:db8::1. Versión 1.101.0 a las 12:30:45."
        self.assertEqual(red_real.limpiar(texto),
                         "de 192.168.77.4 a 224.0.2.60 y 255.255.255.255; [ip], [ip] y [ip]. Versión 1.101.0 a las 12:30:45.")

    def test_juntar(self):
        bueno = {"maquina": "a", "bien": True, "pasos": [{"paso": "x", "bien": True, "detalle": None}]}
        (self.d / "informe-anfitrion.json").write_text(json.dumps(bueno))
        (self.d / "informe-roto.json").write_text("{")

        def juntar(*args):
            return subprocess.run([sys.executable, RED_REAL, "juntar", *args, "--salida", str(self.d / "todo.json")], capture_output=True,
                                  encoding="utf-8", timeout=30, env={**os.environ, "GITHUB_STEP_SUMMARY": str(self.d / "resumen.md")})

        uno = str(self.d / "informe-anfitrion.json")
        self.assertEqual(juntar(uno, "--esperados", "anfitrion").returncode, 0)
        r = juntar(uno, "--esperados", "anfitrion", "invitado-linux")
        self.assertEqual(r.returncode, 1)
        self.assertIn("invitado-linux: no dejó informe", r.stdout)
        self.assertEqual(juntar(uno, str(self.d / "informe-roto.json")).returncode, 1)
        self.assertEqual(juntar().returncode, 1)
        self.assertIn("Red de verdad", (self.d / "resumen.md").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
