"""Arma un disco de GameCube con un programa propio. Todo lo que lleva adentro se hace aquí: no copia nada de ningún disco.

    python disco.py prueba.dol cargador.bin prueba.iso
"""
import struct, sys
from pathlib import Path

ID, NOMBRE = "DBUEBL", "Prueba de red"
CARGADOR, PROGRAMA = 0x2440, 0x4000


def letrero():
    """opening.bnr: el dibujo liso y los textos que Dolphin enseña en su lista."""
    dibujo = struct.pack(">3072H", *([0x9DFF] * 3072))
    campos = [(NOMBRE, 32), ("Burbuja LAN", 32), (NOMBRE, 64), ("Burbuja LAN", 64), ("Programa casero de prueba", 128)]
    return b"BNR1" + bytes(28) + dibujo + b"".join(t.encode("latin-1", "replace")[: n - 1].ljust(n, b"\0") for t, n in campos)


def pedazos(dol):
    """(lugar en el dol, destino, tamaño) de cada pedazo del programa."""
    n = struct.unpack(">54I", dol[: 54 * 4])
    return [(n[i], n[18 + i], n[36 + i]) for i in range(18) if n[36 + i]]


def disco(dol, cargador):
    cargador = bytearray(cargador)
    entrada = struct.unpack(">I", dol[0xE0:0xE4])[0]
    struct.pack_into(">I", cargador, 0x100, entrada)
    for i, (lugar, destino, tamano) in enumerate(pedazos(dol)):
        struct.pack_into(">3I", cargador, 0x104 + 12 * i, destino, tamano, PROGRAMA + lugar)
    if CARGADOR + 0x20 + len(cargador) > PROGRAMA:
        raise SystemExit("el cargador no cabe")
    indice = PROGRAMA + (len(dol) + 0xFF & ~0xFF)
    banner = letrero()
    lugar_banner = indice + 0x100
    archivos = struct.pack(">3I", 0x01000000, 0, 2) + struct.pack(">3I", 0, lugar_banner, len(banner)) + b"opening.bnr\0"
    d = bytearray(lugar_banner + len(banner) + 0xFFF & ~0xFFF)
    d[0:6] = ID.encode("ascii")
    struct.pack_into(">I", d, 0x1C, 0xC2339F3D)
    d[0x20 : 0x20 + len(NOMBRE)] = NOMBRE.encode("ascii")
    struct.pack_into(">6I", d, 0x420, PROGRAMA, indice, len(archivos), len(archivos), lugar_banner, len(banner))
    struct.pack_into(">I", d, 0x458, 1)  # región: América
    d[CARGADOR : CARGADOR + 10] = b"2026/12/28"
    struct.pack_into(">3I", d, CARGADOR + 0x10, 0x81200000, len(cargador), 0)
    d[CARGADOR + 0x20 : CARGADOR + 0x20 + len(cargador)] = cargador
    d[PROGRAMA : PROGRAMA + len(dol)] = dol
    d[indice : indice + len(archivos)] = archivos
    d[lugar_banner : lugar_banner + len(banner)] = banner
    return bytes(d)


if __name__ == "__main__":
    programa, cargador, salida = map(Path, sys.argv[1:])
    salida.write_bytes(disco(programa.read_bytes(), cargador.read_bytes()))
