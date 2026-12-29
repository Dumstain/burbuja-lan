"""Arma lo que necesita pruebas/actualizar_windows.py: la última Burbuja publicada y la de este árbol, las dos como se publican, con sus
release.json firmados. Si el árbol todavía dice la versión publicada, la suya se sube en uno.

    python pruebas/dos_versiones.py --salida dos

Solo para una máquina desechable: cambia el código que tiene a un lado. La llave que firma se inventa aquí, entra como la de repuesto y
se borra antes de terminar. Firma openssl y no examples/firmar.rs: así el formato se comprueba por dos caminos.
"""
import argparse, json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
FIRMA = RAIZ / "crates" / "app" / "src" / "novedad" / "firma.rs"
# Llamada desde PowerShell 7, la de Windows buscaría sus módulos donde no están.
ENTORNO = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}


def correr(*orden):
    subprocess.run([str(x) for x in orden], cwd=RAIZ, check=True, env=ENTORNO)


def cambiar(archivo, patron, por):
    texto = archivo.read_text(encoding="utf-8")
    nuevo, veces = re.subn(patron, por, texto, count=1)
    if veces != 1:
        sys.exit(f"{archivo.name} ya no tiene la forma que se esperaba")
    archivo.write_text(nuevo, encoding="utf-8", newline="\n")


def llave(archivo):
    """Inventa una y devuelve la pública en hexadecimal."""
    correr("openssl", "genpkey", "-algorithm", "ed25519", "-out", archivo)
    publica = subprocess.run(["openssl", "pkey", "-in", str(archivo), "-pubout", "-outform", "DER"], check=True, capture_output=True).stdout
    return publica[-32:].hex()


def confiar(publica):
    """La pone en el lugar de la llave de repuesto. Sin ninguna, solo queda la de verdad."""
    cambiar(FIRMA, r'(LLAVES: \[&str; 2\] = \[\s*"[0-9a-f]{64}",\s*)"[0-9a-f]*"', rf'\g<1>"{publica}"')


def firmar(release, con, taller):
    prefijo = re.search(r'PREFIJO: &\[u8\] = b"([^"]*)"', FIRMA.read_text(encoding="utf-8"))[1].encode().decode("unicode_escape").encode()
    mensaje, firma = taller / "mensaje", taller / "firma"
    mensaje.write_bytes(prefijo + release.read_bytes())
    correr("openssl", "pkeyutl", "-sign", "-inkey", con, "-rawin", "-in", mensaje, "-out", firma)
    Path(f"{release}.firma").write_text(firma.read_bytes().hex() + "\n", newline="\n")


def publicar(carpeta, version, exe):
    """La carpeta de una versión, con el release.json que haría «Publicar»."""
    carpeta.mkdir(parents=True)
    shutil.copyfile(exe, carpeta / "Burbuja-LAN.exe")
    shutil.copyfile(RAIZ / "salida" / "LICENCIAS.txt", carpeta / "LICENCIAS.txt")
    for de_linux in ("burbuja-lan.deb", "burbuja-lan.tar.gz"):
        (carpeta / de_linux).write_text("de mentira\n")
    correr(sys.executable, "herramientas/release.py", "--carpeta", carpeta, "--etiqueta", f"v{version}")
    return carpeta / "release.json"


def empaquetar(donde):
    correr("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "herramientas/empaquetar.ps1")
    donde.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(RAIZ / "salida" / "Burbuja-LAN.exe", donde)


def poner_version(vieja, nueva):
    cambiar(RAIZ / "Cargo.toml", rf'(?m)^version = "{re.escape(vieja)}"', f'version = "{nueva}"')
    # En Cargo.lock, los que no vienen de ningún lado son los de aquí.
    candado = RAIZ / "Cargo.lock"
    partes = candado.read_text(encoding="utf-8").split("[[package]]")
    partes = [p if "\nsource = " in p else p.replace(f'\nversion = "{vieja}"', f'\nversion = "{nueva}"') for p in partes]
    candado.write_text("[[package]]".join(partes), encoding="utf-8", newline="\n")


def principal():
    a = argparse.ArgumentParser()
    a.add_argument("--salida", default="dos")
    salida = Path(a.parse_args().salida).resolve()
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("Esto cambia el código y mete otra llave en Burbuja: solo corre en una máquina desechable de GitHub.")
    numeros = lambda v: tuple(map(int, v.split(".")))
    arbol = re.search(r'(?m)^version = "([\d.]+)"', (RAIZ / "Cargo.toml").read_text(encoding="utf-8"))[1]
    vieja = json.loads((RAIZ / "pagina" / "src" / "datos" / "release.json").read_text(encoding="utf-8"))["version"]
    x, y, z = numeros(vieja)
    nueva, menor = arbol if numeros(arbol) > (x, y, z) else f"{x}.{y}.{z + 1}", f"{x}.{y}.{z - 1}" if z else f"{x}.{y - 1}.0"
    taller = Path(tempfile.mkdtemp())
    try:
        buena, otra = taller / "buena", taller / "otra"
        publica = llave(buena)
        llave(otra)
        confiar(publica)
        if nueva != arbol:
            poner_version(arbol, nueva)
        empaquetar(salida / "armada.exe")
        firmar(publicar(salida / "nueva", nueva, salida / "armada.exe"), buena, taller)
        # La que no debe creer: la misma, con la firma de otra llave.
        firmar(publicar(salida / "otra-llave", nueva, salida / "armada.exe"), otra, taller)
        (salida / "armada.exe").unlink()
        # Una para la que cualquier publicada es nueva: con ella se prueba el GitHub de verdad, así que solo cree en la firma de verdad.
        confiar("")
        poner_version(nueva, "0.0.1")
        empaquetar(salida / "antigua" / "Burbuja-LAN.exe")
        # La vieja sale del código que ya tiene la gente. Y una menor, bien firmada, para que no la quiera.
        correr("git", "fetch", "-q", "--depth", "1", "origin", f"refs/tags/v{vieja}")
        correr("git", "checkout", "-q", "-f", "FETCH_HEAD")
        confiar(publica)
        empaquetar(salida / "vieja" / "Burbuja-LAN.exe")
        firmar(publicar(salida / "menor", menor, salida / "vieja" / "Burbuja-LAN.exe"), buena, taller)
    finally:
        shutil.rmtree(taller)
    print(f"Listas: de la {vieja} a la {nueva}, {menor} para que no la quiera y 0.0.1 para el GitHub de verdad")


if __name__ == "__main__":
    principal()
