"""Recorta Commissioner a latín con la flama al máximo y deja solo el eje de peso. Uso: python herramientas/letra.py"""
from io import BytesIO
from pathlib import Path
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

pagina = Path(__file__).resolve().parent.parent
letra = TTFont(pagina.parent / "crates/app/recursos/letra/Commissioner.ttf")
letra = instancer.instantiateVariableFont(letra, {"FLAR": 100, "VOLM": 0, "slnt": 0, "wght": (300, 700)})
# Guardar y volver a abrir deja parejas las tablas de variación antes de recortar.
paso = BytesIO()
letra.save(paso)
letra = TTFont(BytesIO(paso.getvalue()))

opciones = Options()
opciones.layout_features = ["kern", "liga", "calt", "ccmp", "locl", "mark", "mkmk", "tnum", "pnum", "rvrn"]
opciones.flavor = "woff2"
recorte = Subsetter(opciones)
recorte.populate(unicodes=[*range(0x20, 0x7F), *range(0xA0, 0x180), 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x20AC, 0x2192])
recorte.subset(letra)
letra.flavor = "woff2"
salida = pagina / "src/letra/commissioner.woff2"
letra.save(salida)
print(salida, salida.stat().st_size, "bytes")
