"""Lo que comparten las pruebas que abren la ventana de verdad: anotar, esperar, medir fotos y escribir el resumen."""
import os, time

from PIL import Image, ImageStat

resultados = {}


def anotar(punto, estado, dicho):
    """estado: PASA, FALLA, NO SE PUDO o DATO."""
    resultados.setdefault(punto, []).append((estado, dicho))
    print(f"[{punto}] {estado}: {dicho}", flush=True)


def juzgar(punto, bien, dicho):
    anotar(punto, "PASA" if bien else "FALLA", dicho)
    return bien


def esperar(condicion, plazo, cada=0.1):
    hasta = time.monotonic() + plazo
    while True:
        r = condicion()
        if r:
            return r
        if time.monotonic() > hasta:
            return None
        time.sleep(cada)


def medir_foto(ruta, caja):
    """Números que distinguen una escena pintada de un cuadro negro o liso."""
    x, y, w, h = caja
    im = Image.open(ruta).convert("RGB")
    im = im.crop((max(0, x), max(0, y), min(im.width, x + w), min(im.height, y + h))).resize((236, 152), Image.NEAREST)
    colores = im.getcolors(236 * 152)
    s = ImageStat.Stat(im)
    return {"colores": len(colores), "desviacion": round(sum(s.stddev) / 3, 1), "media": round(sum(s.mean) / 3, 1),
            "dominante_pct": round(100 * max(c for c, _ in colores) / (236 * 152), 1)}


def pintada(m):
    return m["colores"] > 300 and m["desviacion"] > 12 and m["dominante_pct"] < 60


def informe(titulo, puntos, salida, tapar=lambda texto: texto):
    """Escribe resumen.md, también en el resumen de GitHub. Devuelve 1 si algo falló o no se pudo comprobar."""
    renglones = [f"# {titulo}", "", "| Punto | Qué | Resultado |", "|---|---|---|"]
    detalle = []
    for k, que in puntos.items():
        de_este = resultados.get(k, [])
        estados = [e for e, _ in de_este if e != "DATO"]
        if "FALLA" in estados:
            r = "FALLA"
        elif "NO SE PUDO" in estados or not de_este:
            r = "NO SE PUDO"
        else:
            r = "PASA" if estados else "DATO"
        renglones.append(f"| {k} | {que} | {r} |")
        detalle += ["", f"## {k}. {que}"] + [f"- {e}: {d}" for e, d in de_este]
    texto = tapar("\n".join(renglones + detalle) + "\n")
    (salida / "resumen.md").write_text(texto, encoding="utf-8")
    print(texto)
    if en := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(en, "a", encoding="utf-8") as f:
            f.write(texto)
    return 1 if any(e not in ("PASA", "DATO") for v in resultados.values() for e, _ in v) else 0
