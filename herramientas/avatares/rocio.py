"""Rocío bien asentado y círculos de luz que no tapan el fondo. Lo usan la hoja, la margarita y la gota.

    from rocio import *
    asentar([(punto, normal, radio), ...], [objetos donde se posan]);  velar_circulos()
"""
from estudio import *


def llena(u, v):
    """Gota casi redonda: se levanta de lo encerado y por eso agranda lo que tiene debajo. Lo de abajo queda hundido: así nunca hay aire en medio."""
    x = v * np.pi; return np.stack([np.sin(x) * np.cos(u), np.sin(x) * np.sin(u), .88 * np.cos(x) + .40], -1)


def asentar(lista, bases, material=None, alto=.88, foco=1.8, sombra=.75, luz="#ffffff"):
    """Pone las gotas y pinta en la base lo que cada una hace con el sol: un punto de luz del lado contrario y una sombra corta
    debajo. Calculada de verdad, la sombra cae lejos donde el sol pasa rasante y la gota parece flotar."""
    baja = -SOL * [1, .5, 1]                                                 # con menos hondura: la sombra asoma por debajo y no detrás de la gota
    material = material or agua("rocio", sombra=1.); p, c, uv = rejilla(llena, 129, 97, (0, 2 * np.pi)); modelo = None
    for punto, normal, t in lista:
        if modelo is None: o = modelo = malla("rocio", p, c[:, ::-1], uv, material)
        else: o = bpy.data.objects.new("rocio", modelo.data); coleccion('sujeto').objects.link(o)
        o.location = punto; o.scale = (t, t, t * alto); hacia(o, normal)
    for base in bases:
        n = len(base.data.vertices); P = np.empty(n * 3, np.float32); base.data.vertices.foreach_get('co', P); P = P.reshape(-1, 3); tono = np.ones((n, 4), np.float32)
        for punto, normal, t in lista:
            d = P - punto; ladea = baja - baja.dot(normal) * normal; ladea /= np.linalg.norm(ladea) + 1e-9; hondo = d @ normal; a = d @ ladea / t
            r = np.linalg.norm(d - np.outer(hondo, normal), axis=1) / t; b2 = np.clip(r**2 - a**2, 0, None)
            punto_de_luz = np.exp(-(((a - .50) / .34)**2 + b2 / .34)) * (1 - suave(.8, .95, r))
            cae = np.exp(-(((a - 1.08) / .52)**2 + b2 / .95)) * suave(.94, 1.04, r); frente = suave(.15, -.95, a) * (1 - suave(.92, 1., r)); aro = np.exp(-((r - .93) / .09)**2)
            k = (1 + foco * punto_de_luz[:, None] * col(luz)) * ((1 - sombra * cae) * (1 - .6 * sombra * frente) * (1 - .25 * sombra * aro))[:, None]
            tono[:, :3] *= np.where((np.abs(hondo) < t)[:, None], k, 1)
        base.data.attributes.new('sol', 'FLOAT_COLOR', 'POINT').data.foreach_set('color', tono.ravel())
    for mat in {b.active_material for b in bases}:
        m = Mat.__new__(Mat); m.mat, m.a = mat, mat.node_tree; sol = m('Attribute', attribute_name='sol').outputs['Color']
        for nodo in [k for k in m.a.nodes if k.type in ('BSDF_PRINCIPLED', 'BSDF_TRANSLUCENT')]:
            q = nodo.inputs['Base Color' if nodo.type == 'BSDF_PRINCIPLED' else 'Color']; m.poner(q, m.color(1., q.links[0].from_socket, sol, 'MULTIPLY'))


def velar_circulos():
    """El círculo de luz se suma a lo que tiene atrás en vez de taparlo: tenue sigue siendo luz y no una ficha gris."""
    for mat in [m for m in bpy.data.materials if m.name.startswith('chispa')]:
        m = Mat.__new__(Mat); m.mat, m.a = mat, mat.node_tree; n = {k.type: k for k in m.a.nodes}
        m.poner(n['OUTPUT_MATERIAL'].inputs['Surface'], m.suma(n['EMISSION'], m('BsdfTransparent')))
