"""De los archivos ya compilados saca SHA256SUMS y release.json, con la forma que espera la página (pagina/src/datos).

    python herramientas/release.py --carpeta salida --etiqueta v1.2.3 --repo Dumstain/burbuja-lan

Solo usa la biblioteca estándar.
"""
import argparse, datetime, hashlib, json, re, sys
from pathlib import Path

ARCHIVOS = [("windows", "Burbuja-LAN.exe"), ("linux-deb", "burbuja-lan.deb"), ("linux-tar", "burbuja-lan.tar.gz")]
# Van en la suma de comprobación aunque la página no los enlace.
ACOMPANAN = ["LICENCIAS.txt"]


def huella(ruta):
    # A mano y no con hashlib.file_digest: ubuntu-22.04 trae Python 3.10.
    h = hashlib.sha256()
    with open(ruta, "rb") as f:
        while trozo := f.read(1 << 20):
            h.update(trozo)
    return h.hexdigest()


def armar(carpeta, etiqueta, repo, fecha):
    m = re.fullmatch(r"v(\d+\.\d+\.\d+)", etiqueta)
    if not m or m[1] == "0.0.0":
        raise ValueError(f"la etiqueta tiene que ser vX.Y.Z, no {etiqueta!r}")
    if not re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9._-]+", repo):
        raise ValueError(f"el repositorio tiene que ser dueño/nombre, no {repo!r}")
    carpeta = Path(carpeta)
    faltan = [n for n in [n for _, n in ARCHIVOS] + ACOMPANAN if not (carpeta / n).is_file() or not (carpeta / n).stat().st_size]
    if faltan:
        raise ValueError(f"faltan o están vacíos: {', '.join(faltan)}")
    sumas = {n: huella(carpeta / n) for n in [n for _, n in ARCHIVOS] + ACOMPANAN}
    base = f"https://github.com/{repo}/releases/download/{etiqueta}"
    release = {"version": m[1], "fecha": fecha,
               "archivos": [{"sistema": s, "nombre": n, "url": f"{base}/{n}", "bytes": (carpeta / n).stat().st_size, "sha256": sumas[n]}
                            for s, n in ARCHIVOS]}
    (carpeta / "release.json").write_text(json.dumps(release, indent=2) + "\n", encoding="utf-8", newline="\n")
    (carpeta / "SHA256SUMS").write_text("".join(f"{h}  {n}\n" for n, h in sumas.items()), encoding="utf-8", newline="\n")
    return release


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--carpeta", required=True)
    p.add_argument("--etiqueta", required=True)
    p.add_argument("--repo", default="Dumstain/burbuja-lan")
    p.add_argument("--fecha", default=datetime.datetime.now(datetime.timezone.utc).date().isoformat())
    a = p.parse_args()
    try:
        release = armar(a.carpeta, a.etiqueta, a.repo, a.fecha)
    except (ValueError, OSError) as e:
        print(f"No se puede armar el release: {e}", file=sys.stderr)
        return 1
    print(json.dumps(release, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
