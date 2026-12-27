"""Estudio de los avatares: la misma luz, cámara y salida para todos. Solo Blender y numpy; nada de archivos de fuera.

    blender -b --factory-startup -P pez.py -- prueba 384      prueba chica en <salida>/pruebas (forma: gris por tres lados)
    blender -b --factory-startup -P pez.py -- foto            maestro de 1024 en <salida>/maestros
    python estudio.py entrega pez                             con Pillow: jpg de 512 y webp de 320 a partir del maestro
    Opciones: --salida CARPETA (o BURBUJA_AVATARES; por omisión ./salida/avatares)  --muestras N  --semilla N

Un avatar nuevo:  import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from estudio import *
    e = Estudio("rana", cielo=("#0d2b1a", "#2c6b2f"), suelo="#123018")   # colores del telón, de abajo arriba
    malla("cuerpo", *rejilla(funcion, 400, 300), material=piel("piel", "#3fae2a"))
    e.luces_de_fondo(24, ("#fff6d8", "#d8ffc0"), fuerza=5);  e.terminar()
Medidas: el protagonista cabe en un círculo de radio 1 alrededor del origen (70 % del cuadro). La cámara mira desde -Y,
Z es arriba, X la derecha; el sol entra por arriba a la derecha. El fondo vive en y de 4 a 11; lo de adelante, en y < -1.
Piezas: rejilla, malla, tubo, isosuperficie (formas) - Mat, piel, petalo, agua, brillo (materiales) - ojo, gotas, donde,
hoja_de_pasto, repartir, burbujas, pelusa (cosas) - e.ventana, e.tamiz, e.causticas, e.luces_de_fondo (luz) - ruido, celdas,
escamas, curva, suave, rampa, col, texeles, imagen (números). Flor: la de mariposa.py. Fondo con cosas: colección 'fondo'.
Todo color se escribe "#rrggbb"; las funciones de numpy reciben y devuelven arreglos lineales.
"""
import argparse, math, os, sys, time
from pathlib import Path

try:
    import bpy
    from mathutils import Matrix, Vector
except ImportError:
    bpy = None
import numpy as np

AQUI = Path(__file__).resolve().parent
SOL = np.array([.46, -.62, .64]); SOL /= np.linalg.norm(SOL)
CONTRALUZ = np.array([.42, .72, .55]); CONTRALUZ /= np.linalg.norm(CONTRALUZ)


# ---------- números y color ----------
def col(c, a=None):
    """'#rrggbb' (o arreglo ya lineal) a color lineal."""
    if isinstance(c, str):
        s = np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)]) / 255
        c = np.where(s <= .04045, s / 12.92, ((s + .055) / 1.055) ** 2.4)
    c = np.asarray(c, float)
    return c if a is None else np.append(c[:3], a)


def suave(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mezclar(a, b, f):
    """Mezcla dos colores (o campos de color) con un factor por punto."""
    f = np.asarray(f, float)[..., None]
    return col(a) * (1 - f) + col(b) * f


def rampa(x, paradas):
    """paradas: [(posición, color), ...]"""
    p = [q[0] for q in paradas]; c = np.array([col(q[1]) for q in paradas])
    return np.stack([np.interp(x, p, c[:, i]) for i in range(3)], -1)


def curva(puntos, t):
    """Curva suave (cúbica sin rebotes) que pasa por los puntos [(t, valor...), ...]."""
    p = np.array(puntos, float); x, y = p[:, 0], p[:, 1:]
    h = np.diff(x)[:, None]; d = np.diff(y, axis=0) / h
    m = np.zeros_like(y); m[0], m[-1] = d[0], d[-1]
    mismo = d[:-1] * d[1:] > 0
    m[1:-1] = np.where(mismo, 2 * d[:-1] * d[1:] / np.where(mismo, d[:-1] + d[1:], 1), 0)
    t = np.asarray(t, float); i = np.clip(np.searchsorted(x, t, 'right') - 1, 0, len(x) - 2)
    H = h[i, 0][..., None]; s = np.clip((t - x[i])[..., None] / H, 0, 1)
    r = (y[i] * (1 + 2 * s) * (1 - s) ** 2 + m[i] * H * s * (1 - s) ** 2
         + y[i + 1] * s * s * (3 - 2 * s) + m[i + 1] * H * s * s * (s - 1))
    return r[..., 0] if r.shape[-1] == 1 else r


def _azar(*ejes, semilla):
    h = np.uint32(semilla * 2654435761 % 2**32)
    for i, e in enumerate(ejes):
        h = (h ^ e.astype(np.int64).astype(np.uint32)) * np.uint32((0x9E3779B1, 0x85EBCA77, 0xC2B2AE3D)[i % 3])
        h ^= h >> np.uint32(15)
    h = h * np.uint32(0x2C1B3C6D); h ^= h >> np.uint32(12)
    return h / 2**32


def ruido(*p, octavas=4, semilla=1):
    """Ruido suave de 1 a 3 dimensiones, entre -1 y 1."""
    p = np.broadcast_arrays(*[np.asarray(q, float) for q in p]); total = 0; amp = 1; peso = 0
    for o in range(octavas):
        q = [c * 2**o + 17.3 * o for c in p]; i = [np.floor(c) for c in q]
        f = [(c - k) for c, k in zip(q, i)]; f = [t * t * t * (t * (6 * t - 15) + 10) for t in f]
        v = 0
        for esquina in range(2**len(p)):
            b = [(esquina >> k) & 1 for k in range(len(p))]
            w = 1
            for k in range(len(p)): w = w * (f[k] if b[k] else 1 - f[k])
            v = v + w * _azar(*[i[k] + b[k] for k in range(len(p))], semilla=semilla + o)
        total = total + amp * (v * 2 - 1); peso += amp; amp *= .5
    return total / peso


def celdas(x, y, semilla=1, desorden=.9):
    """Distancia a la semilla más cercana, a la segunda, y un azar por celda."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    ix, iy = np.floor(x), np.floor(y); d1 = np.full(x.shape, 9.); d2 = d1.copy(); quien = d1 * 0
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            cx, cy = ix + a, iy + b
            d = np.hypot(cx + .5 + desorden * (_azar(cx, cy, semilla=semilla) - .5) - x,
                         cy + .5 + desorden * (_azar(cx, cy, semilla=semilla + 7) - .5) - y)
            cerca = d < d1; d2 = np.where(cerca, d1, np.minimum(d2, d))
            quien = np.where(cerca, _azar(cx, cy, semilla=semilla + 13), quien); d1 = np.where(cerca, d, d1)
    return d1, d2, quien


def escamas(a, b, semilla=2, filo=1.9):
    """Escamas redondas montadas como tejas: a crece hacia donde apunta el borde libre (hacia la cola), b de lado.
    Devuelve la altura (0 a 1, más alta en el borde) y un azar por escama."""
    alto = np.zeros(np.shape(a)); tono = alto.copy(); libre = np.ones(np.shape(a), bool)
    for k in (2, 1, 0):  # la que nace más adelante tapa a las demás
        i = np.floor(a) - k; q = a - i; j = b + .5 * (i % 2); w = j % 1 - .5
        largo = 1.05 + .75 * np.sqrt(1 - (filo * w)**2); aqui = libre & (q < largo)
        alto = np.where(aqui, .25 + .75 * (q / largo)**2 - .5 * w**2, alto)
        tono = np.where(aqui, _azar(i, np.floor(j), semilla=semilla), tono); libre &= ~aqui
    return alto, tono


# ---------- formas ----------
def rejilla(f, nu, nv, u=(0, 1), v=(0, 1)):
    """Superficie f(U, V) -> xyz[..., 3]. Devuelve vértices, caras y uv para malla()."""
    U, V = np.meshgrid(np.linspace(*u, nu), np.linspace(*v, nv), indexing='ij')
    P = np.asarray(f(U, V)).reshape(-1, 3)
    i = np.arange((nu - 1) * nv).reshape(nu - 1, nv)[:, :-1].ravel()
    return P, np.stack([i, i + nv, i + nv + 1, i + 1], 1), np.stack([U.ravel(), V.ravel()], 1)


def malla(nombre, puntos, caras, uv=None, material=None, en='sujeto', colores=None):
    puntos = np.asarray(puntos, np.float32); caras = np.asarray(caras, np.int32); k = caras.shape[1]
    m = bpy.data.meshes.new(nombre)
    m.vertices.add(len(puntos)); m.vertices.foreach_set('co', puntos.ravel())
    m.loops.add(caras.size); m.loops.foreach_set('vertex_index', caras.ravel())
    m.polygons.add(len(caras)); m.polygons.foreach_set('loop_start', np.arange(0, caras.size, k, dtype=np.int32))
    if uv is not None:
        m.uv_layers.new(name='uv').data.foreach_set('uv', np.asarray(uv, np.float32)[caras.ravel()].ravel())
    if colores is not None:
        c = np.ones((len(puntos), 4), np.float32); c[:, :3] = colores
        m.attributes.new('color', 'FLOAT_COLOR', 'POINT').data.foreach_set('color', c.ravel())
    m.update(calc_edges=True); m.validate(); m.shade_smooth()
    o = bpy.data.objects.new(nombre, m); coleccion(en).objects.link(o)
    if material is not None: m.materials.append(getattr(material, 'mat', material))
    return o


def coleccion(nombre):
    c = bpy.data.collections.get(nombre)
    if c is None:
        c = bpy.data.collections.new(nombre); bpy.context.scene.collection.children.link(c)
    return c


def marcos(P):
    """Tangente y dos normales sin torsión a lo largo de una línea."""
    T = np.gradient(P, axis=0); T /= np.linalg.norm(T, axis=1, keepdims=True) + 1e-9
    a = np.array([0, 0, 1.]) if abs(T[0, 2]) < .9 else np.array([1., 0, 0])
    N = np.zeros_like(P); n = a - T[0] * a.dot(T[0])
    for i in range(len(P)):
        n = n - T[i] * n.dot(T[i]); n /= np.linalg.norm(n) + 1e-9; N[i] = n
    return T, N, np.cross(T, N)


def tubo(puntos, radios, lados=20, n=80):
    """Tubo suave que pasa por los puntos; radios: uno por punto. Las puntas se cierran si el radio llega a 0."""
    puntos = np.asarray(puntos, float); t = np.linspace(0, 1, len(puntos))
    s = np.linspace(0, 1, n)
    P = curva(np.column_stack([t, puntos]), s); R = curva(np.column_stack([t, radios]), s)
    _, N, B = marcos(P); a = np.linspace(0, 2 * np.pi, lados + 1)
    V = P[:, None] + R[:, None, None] * (np.cos(a)[None, :, None] * N[:, None] + np.sin(a)[None, :, None] * B[:, None])
    k = lados + 1; i = np.arange((n - 1) * k).reshape(n - 1, k)[:, :-1].ravel()
    uv = np.stack(np.meshgrid(s, a / 2 / np.pi, indexing='ij'), -1).reshape(-1, 2)
    return V.reshape(-1, 3), np.stack([i, i + 1, i + k + 1, i + k], 1), uv


def isosuperficie(f, caja, paso, alcance=None, abierta=False):
    """Malla donde f(X, Y, Z) = 0 (negativo adentro). Para líquidos: distancias unidas con union_suave.
    alcance: estira x, y fuera de la caja hasta esa distancia (un mar entero con detalle solo en el centro).
    abierta: quita las paredes y el piso donde la caja corta el volumen."""
    import openvdb
    a, b = np.array(caja[0], float), np.array(caja[1], float); orilla, fin = 0., b[0]
    lejos = lambda q: q
    if alcance:
        orilla = .5; c = (alcance - fin - orilla) / orilla**3; lejos = lambda q: q + np.sign(q) * c * np.clip(np.abs(q) - fin, 0, None)**3
    a[:2] -= orilla; b[:2] += orilla; n = np.ceil((b - a) / paso).astype(int)
    x, y, z = [np.arange(n[i]) * paso + a[i] for i in range(3)]; x, y = lejos(x), lejos(y); d = np.empty(n, np.float32)
    for i in range(0, n[0], 24):  # por rebanadas: la memoria no crece con el detalle
        d[i:i + 24] = f(*np.meshgrid(x[i:i + 24], y, z, indexing='ij'))
    g = openvdb.FloatGrid(4 * paso); g.copyFromArray(np.clip(d, -4 * paso, 4 * paso))
    v, q = g.convertToQuads(0.); q = q.astype(np.int64)
    if abierta: q = q[np.all((v[q] > 1.5) & (v[q] < n - 2.5), axis=(1, 2))]
    v = v * paso + a; v[:, :2] = lejos(v[:, :2]); return v, q, None


def union_suave(a, b, k):
    h = np.clip(.5 + .5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def girar(P, x=0, y=0, z=0):
    """Gira puntos en grados: primero x, luego y, luego z."""
    P = np.asarray(P, float)
    for eje, g in enumerate((x, y, z)):
        c, s = math.cos(math.radians(g)), math.sin(math.radians(g)); i, j = [(1, 2), (2, 0), (0, 1)][eje]
        Q = P.copy(); Q[..., i] = c * P[..., i] - s * P[..., j]; Q[..., j] = s * P[..., i] + c * P[..., j]; P = Q
    return P


# ---------- materiales ----------
def imagen(nombre, pixeles, dato=False):
    """Arreglo [alto, ancho, (1|3|4)] lineal a imagen de Blender. La fila 0 es v=0. dato=True: alturas y máscaras."""
    p = np.asarray(pixeles, np.float32); p = p[..., None] if p.ndim == 2 else p
    q = np.ones(p.shape[:2] + (4,), np.float32); q[..., :3] = p[..., :3]
    if p.shape[2] == 4: q[..., 3] = p[..., 3]
    i = bpy.data.images.new(nombre, p.shape[1], p.shape[0], float_buffer=True, alpha=True, is_data=dato)
    if not dato: i.colorspace_settings.name = 'Linear Rec.709'
    i.alpha_mode = 'CHANNEL_PACKED'
    i.pixels.foreach_set(q.ravel()); i.pack(); return i


DETALLE = 1.


def texeles(ancho, alto):
    """U, V del centro de cada pixel, para calcular una imagen con la misma función que la forma. En las pruebas sale a la mitad."""
    ancho, alto = int(ancho * DETALLE), int(alto * DETALLE)
    return np.meshgrid((np.arange(ancho) + .5) / ancho, (np.arange(alto) + .5) / alto)


class Mat:
    """Material por nodos en corto: m('BsdfTranslucent', {'Color': '#fff'}) ; un nodo como valor conecta su primera salida."""

    def __init__(s, nombre, mundo=None):
        s.mat = mundo or bpy.data.materials.new(nombre)
        s.a = s.mat.node_tree; s.a.nodes.clear()

    def poner(s, enchufe, v):
        if isinstance(v, bpy.types.Node): v = v.outputs[0]
        if isinstance(v, bpy.types.NodeSocket): s.a.links.new(v, enchufe); return
        if isinstance(v, (str, tuple, list, np.ndarray)) and enchufe.type != 'MENU':
            v = col(v) if isinstance(v, str) else np.asarray(v, float)
            if enchufe.type == 'RGBA' and len(v) == 3: v = np.append(v, 1)
            v = [float(k) for k in v]
        enchufe.default_value = v

    def __call__(s, tipo, entradas=None, **propiedades):
        n = s.a.nodes.new('ShaderNode' + tipo)
        for k, v in propiedades.items(): setattr(n, k, v)
        for k, v in (entradas or {}).items(): s.poner(n.inputs[k], v)
        return n

    def op(s, operacion, a, b=0., c=0.):
        n = s.a.nodes.new('ShaderNodeMath'); n.operation = operacion
        for i, v in enumerate((a, b, c)): s.poner(n.inputs[i], v)
        return n

    def color(s, f, a, b, modo='MIX'):
        n = s.a.nodes.new('ShaderNodeMix'); n.data_type = 'RGBA'; n.blend_type = modo
        por = {i.identifier: i for i in n.inputs}
        s.poner(por['Factor_Float'], f); s.poner(por['A_Color'], a); s.poner(por['B_Color'], b)
        return next(o for o in n.outputs if o.identifier == 'Result_Color')

    def rampa(s, f, paradas, suave=False):
        n = s('ValToRGB', {'Fac': f}); e = n.color_ramp.elements
        if suave: n.color_ramp.interpolation = 'EASE'
        while len(e) < len(paradas): e.new(1)
        for x, (p, c) in zip(e, paradas): x.position = p
        for x, (p, c) in zip(e, paradas): x.color = [*col(c), 1]
        return n.outputs['Color']

    def foto(s, img, **k):
        n = s('TexImage', k or None); n.image = img; n.interpolation = 'Cubic'; n.extension = 'EXTEND'; return n

    def mezcla(s, f, a, b):
        n = s('MixShader'); s.poner(n.inputs[0], f); s.poner(n.inputs[1], a); s.poner(n.inputs[2], b); return n

    def suma(s, a, b):
        n = s('AddShader'); s.poner(n.inputs[0], a); s.poner(n.inputs[1], b); return n

    def relieve(s, altura, distancia=.01, fuerza=1., normal=None):
        n = s('Bump', {'Height': altura, 'Distance': distancia, 'Strength': fuerza})
        if normal is not None: s.poner(n.inputs['Normal'], normal)
        return n

    def salir(s, superficie=None, volumen=None):
        n = s('OutputMaterial')
        if superficie is not None: s.poner(n.inputs['Surface'], superficie)
        if volumen is not None: s.poner(n.inputs['Volume'], volumen)
        return s


def piel(nombre, color, humedo=.6, aspero=.42, carne=.25, rojo="#ff6a3a", hondo=.06, relieve=None, **principled):
    """Piel mojada con luz por dentro. color: '#..', imagen o nodo. relieve: imagen de alturas (en unidades de escena)."""
    m = Mat(nombre)
    if isinstance(color, bpy.types.Image): color = m.foto(color)
    e = {'Base Color': color, 'Roughness': aspero, 'Subsurface Weight': carne, 'Subsurface Radius': col(rojo) + .05,
         'Subsurface Scale': hondo, 'Coat Weight': humedo, 'Coat Roughness': .08, 'Coat IOR': 1.4}
    if relieve is not None: e['Normal'] = m.relieve(m.foto(relieve), 1.)
    e.update({k.replace('_', ' '): v for k, v in principled.items()})
    return m.salir(m('BsdfPrincipled', e))


def petalo(nombre, color, paso=.5, luz=None, relieve=None, alfa=None, aspero=.45, brillo=.35, m=None):
    """Lámina que deja pasar la luz (pétalo, hoja, aleta). paso: cuánta atraviesa; luz: su color al atravesar;
    alfa: opacidad (número, imagen o nodo) para telas de verdad transparentes."""
    m = m or Mat(nombre)
    a_nodo = lambda x: m.foto(x) if isinstance(x, bpy.types.Image) else x
    color, luz, alfa = a_nodo(color), a_nodo(luz), a_nodo(alfa)
    n = {} if relieve is None else {'Normal': m.relieve(m.foto(relieve) if isinstance(relieve, bpy.types.Image) else relieve, 1.)}
    frente = m('BsdfPrincipled', {'Base Color': color, 'Roughness': aspero, 'Coat Weight': brillo, 'Coat Roughness': .15, **n})
    s = m.mezcla(paso, frente, m('BsdfTranslucent', {'Color': color if luz is None else luz, **n}))
    if alfa is not None: s = m.mezcla(alfa, m('BsdfTransparent'), s)
    return m.salir(s)


def agua(nombre="agua", tinte=None, espesor=1., sombra=.8, indice=1.333, aspero=0., cuerpo=None):
    """Agua o vidrio. tinte: color que toma la luz en una unidad de camino. Su sombra deja pasar luz (sin cáusticas).
    cuerpo: función(m) -> color que se tiñe en cada cara; para láminas tan delgadas que el tinte no alcanza a notarse."""
    m = Mat(nombre)
    v = m('BsdfPrincipled', {'Base Color': (1, 1, 1) if cuerpo is None else cuerpo(m), 'Transmission Weight': 1., 'Roughness': aspero, 'IOR': indice})
    s = m.mezcla(m.op('MULTIPLY', m('LightPath').outputs['Is Shadow Ray'], sombra), v, m('BsdfTransparent'))
    return m.salir(s, m('VolumeAbsorption', {'Color': tinte, 'Density': espesor}) if tinte is not None else None)


def brillo(nombre, color, fuerza=1.):
    m = Mat(nombre)
    if isinstance(color, bpy.types.Image): color = m.foto(color)
    return m.salir(m('Emission', {'Color': color, 'Strength': fuerza}))


# ---------- cosas ----------
def esfera(nombre, centro, radio, material=None, en='sujeto', n=48, escala=(1, 1, 1)):
    f = lambda u, v: np.stack([np.sin(v) * np.cos(u), np.sin(v) * np.sin(u), np.cos(v)], -1) * radio * np.array(escala)
    p, c, uv = rejilla(f, 2 * n + 1, n + 1, (0, 2 * np.pi), (0, np.pi))
    o = malla(nombre, p, c[:, ::-1], uv, material, en); o.location = centro; return o


def hacia(o, direccion, giro=0.):
    """Orienta el eje Z de un objeto hacia una dirección."""
    o.rotation_euler = (Vector(direccion).to_track_quat('Z', 'Y') @ Matrix.Rotation(giro, 3, 'Z').to_quaternion()).to_euler()
    return o


def ojo(centro, radio, mira, iris=("#ffb12e", "#8a3b00"), pupila=.55, blanco="#1b0d06", borde=.86, nombre="ojo", en='sujeto'):
    """Ojo vivo: iris hundido con fibras, pupila honda y córnea mojada que atrapa la ventana del estudio.
    iris: color de dentro y de fuera; pupila y borde: fracción del radio; blanco: lo que rodea al iris."""
    U, V = texeles(512, 256); a, r = U * 2 * np.pi, V
    fibras = ruido(np.cos(a) * 9, np.sin(a) * 9, r * 2.2, octavas=3, semilla=5)
    ri = (r - pupila) / (borde - pupila)
    c = mezclar(iris[0], iris[1], np.clip(ri + .35 * fibras, 0, 1)) * (1 + .5 * fibras)[..., None]
    c = mezclar(c, "#020202", 1 - suave(pupila - .03, pupila + .03, r)); c = mezclar(c, blanco, suave(borde - .05, borde + .02, r))
    # el domo se recorre desde el polo que mira: v=1 es el ecuador
    def forma(u, v):
        x = v * np.pi / 2; h = np.cos(x) - .16 * (1 - suave(.55, 1., v))
        return np.stack([np.sin(x) * np.cos(u * 2 * np.pi), np.sin(x) * np.sin(u * 2 * np.pi), h], -1) * radio
    dentro = malla(nombre, *rejilla(forma, 97, 40), material=piel(nombre + "-iris", imagen(nombre, np.clip(c, 0, 1)), humedo=0, aspero=.5, carne=0), en=en)
    m = Mat(nombre + "-cornea")  # fresnel sobre transparente: refleja sin oscurecer ni sembrar ruido
    s = m.mezcla(m.op('MINIMUM', m.op('MULTIPLY', m('Fresnel', {'IOR': 1.45}), 3.), 1.), m('BsdfTransparent'), m('BsdfGlossy', {'Roughness': .02}))
    fuera = esfera(nombre + "-cornea", (0, 0, 0), radio * 1.02, m.salir(s), en)
    for o in (dentro, fuera): o.location = centro; hacia(o, mira)
    return dentro, fuera


def gotas(lista, material=None, nombre="rocio", en='sujeto', n=40):
    """Rocío: lista de (punto, normal, radio, alto) con alto = 0.5..0.9 del radio. Cada gota se asienta sobre la superficie."""
    material = material or agua(nombre, sombra=.95); salen = []
    def forma(u, v):
        x = v * np.pi; borde = np.where(np.cos(x) < 0, .32, 1)  # casi plana por debajo, donde toca
        return np.stack([np.sin(x) * np.cos(u), np.sin(x) * np.sin(u), np.cos(x) * borde], -1)
    p, c, uv = rejilla(forma, 2 * n + 1, n + 1, (0, 2 * np.pi)); base = None
    for punto, normal, r, alto in lista:
        o = malla(nombre, p, c[:, ::-1], uv, material, en) if base is None else bpy.data.objects.new(nombre, base.data)
        if base is None: base = o
        else: coleccion(en).objects.link(o)
        o.location = punto; o.scale = (r, r, r * alto); salen.append(hacia(o, normal))
    return salen


def donde(e, puntos):
    """Dónde toca al sujeto la mirada de la cámara que pasa por (x, z): [(punto, normal), ...]. Para poner rocío a ojo."""
    bpy.context.view_layer.update(); g = bpy.context.evaluated_depsgraph_get(); c = e.camara.location; sale = []
    for x, z in puntos:
        ok, p, n, *_ = e.esc.ray_cast(g, c, (Vector((x, 0, z)) - c).normalized())
        if ok: sale.append((np.array(p), np.array(n) * (-1 if n.dot(p - c) > 0 else 1)))
    return sale


def hoja_de_pasto(nombre, color, largo=1., ancho=.05, curva_=.35, material=None, en='fondo'):
    """Una hoja de pasto que nace en el origen y sube; úsala con repartir()."""
    def f(u, v):
        w = ancho * np.sin(np.pi * np.clip(v * .82 + .18, 0, 1)) ** .8
        return np.stack([(u - .5) * w, curva_ * v**2 * largo - np.abs(u - .5) * w * .5, v * largo * (1 - .15 * v)], -1)
    return malla(nombre, *rejilla(f, 7, 24), material=material or petalo(nombre, color, .55), en=en)


def repartir(modelo, lugares, en=None):
    """Repite un objeto sin gastar memoria. lugares: (x, y, z, giro_z, inclinación, escala), en radianes."""
    for x, y, z, g, i, s in lugares:
        o = bpy.data.objects.new(modelo.name, modelo.data); (coleccion(en) if en else modelo.users_collection[0]).objects.link(o)
        o.location = (x, y, z); o.rotation_euler = (i, 0, g); o.scale = (s,) * 3
    modelo.hide_render = True


def burbujas(lista, en='sujeto', nombre="burbuja"):
    """Burbujas de aire dentro del agua: (centro, radio)."""
    m = Mat(nombre); f = m('LayerWeight', {'Blend': .5}).outputs['Facing']
    s = m.mezcla(m.op('MULTIPLY', m.op('POWER', f, 2.2), .9), m('BsdfTransparent'), m('BsdfGlossy', {'Roughness': .03}))
    s = m.suma(s, m('Emission', {'Color': "#bfefff", 'Strength': m.op('MULTIPLY', m.op('POWER', f, 5.), .5)}))
    m.salir(s)
    return [esfera(nombre, c, r, m, en, 32) for c, r in lista]


def pelusa(nombre, puntos, direcciones, largo, grueso, color, caida=(0, 0, -.2), desorden=.35, semilla=3, en='sujeto', aspero=.35):
    """Pelo corto: un pelo por punto. largo y color pueden ser uno o uno por pelo."""
    r = np.random.default_rng(semilla); n = len(puntos); k = 6; s = np.linspace(0, 1, k)[None, :, None]
    D = np.asarray(direcciones, float) + r.normal(0, desorden, (n, 3)); D /= np.linalg.norm(D, axis=1, keepdims=True)
    L = np.broadcast_to(np.asarray(largo, float), n)[:, None, None] * r.uniform(.7, 1.15, (n, 1, 1))
    P = np.asarray(puntos)[:, None] + L * (D[:, None] * s + np.asarray(caida, float) * s**2)
    h = bpy.data.hair_curves.new(nombre); h.add_curves([k] * n)
    h.position_data.foreach_set('vector', P.astype(np.float32).ravel())
    h.attributes.new('radius', 'FLOAT', 'POINT').data.foreach_set('value', np.tile(grueso * (1 - .85 * s.ravel()), n).astype(np.float32))
    c = np.ones((n, 4), np.float32); c[:, :3] = col(color)
    h.attributes.new('tinte', 'FLOAT_COLOR', 'CURVE').data.foreach_set('color', c.ravel())
    m = Mat(nombre); a = m('Attribute', attribute_name='tinte')
    m.salir(m('BsdfHairPrincipled', {'Color': a.outputs['Color'], 'Roughness': aspero, 'Radial Roughness': .5}, parametrization='COLOR'))
    h.materials.append(m.mat); o = bpy.data.objects.new(nombre, h); coleccion(en).objects.link(o); return o


# ---------- estudio ----------
class Estudio:
    """cielo: colores del telón de abajo arriba. suelo: lo que se refleja por debajo. apertura: diámetro del lente en
    unidades (más grande, más borroso). foco: punto nítido. campo: ancho del cuadro en y=0. contraluz, sol, relleno: fuerzas."""

    def __init__(s, nombre, cielo=("#2a7fb8", "#9fe0f5"), suelo="#3b6f86", halo="#fff3d0", fuerza_halo=.55, apertura=.42, foco=(0, -.3, 0),
                 campo=2.86, altura=0., sol=3.2, contraluz=2.6, relleno=.42, telon=None, bruma=.10, exposicion=0., distancia=9.):
        p = argparse.ArgumentParser(prog=nombre)
        p.add_argument('que', nargs='?', default='prueba', choices=('forma', 'prueba', 'foto')); p.add_argument('lado', nargs='?', type=int)
        p.add_argument('--salida', default=os.environ.get('BURBUJA_AVATARES', 'salida/avatares'))
        p.add_argument('--muestras', type=int); p.add_argument('--semilla', type=int, default=1)
        s.op = p.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
        s.nombre = nombre; s.inicio = time.time()
        bpy.ops.wm.read_factory_settings(use_empty=True)
        s.esc = e = bpy.context.scene; s._tarjeta()
        s.foto = s.op.que == 'foto'; globals()['DETALLE'] = 1. if s.foto else .5; s.lado = s.op.lado or (1024 if s.foto else 384)
        c = e.cycles; c.samples = s.op.muestras or (640 if s.foto else 96); c.seed = s.op.semilla
        c.use_adaptive_sampling = True; c.adaptive_threshold = .008 if s.foto else .03
        c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.denoising_use_gpu = True; c.denoising_prefilter = 'ACCURATE'
        c.max_bounces = 16; c.transmission_bounces = 12; c.transparent_max_bounces = 24; c.volume_bounces = 0
        c.caustics_reflective = False; c.caustics_refractive = False; c.sample_clamp_indirect = 6; c.blur_glossy = .3
        e.render.resolution_x = e.render.resolution_y = s.lado; e.render.metadata_input = 'SCENE'
        for k in dir(e.render):  # sin fecha ni rutas de la máquina dentro del PNG
            if k.startswith('use_stamp_'): setattr(e.render, k, False)
        e.view_settings.view_transform = 'Khronos PBR Neutral'; e.view_settings.exposure = exposicion
        s._camara(apertura, foco, campo, altura, distancia); s._luces(sol, contraluz, relleno, cielo, suelo)
        s._telon(cielo, halo, fuerza_halo, telon)
        if bruma: s._bruma(bruma)

    def _tarjeta(s):
        s.esc.render.engine = 'CYCLES'; p = bpy.context.preferences.addons['cycles'].preferences; s.tarjeta = 'CPU'
        for tipo in ('OPTIX', 'CUDA', 'HIP', 'ONEAPI', 'METAL'):
            try: p.compute_device_type = tipo; p.get_devices()
            except Exception: continue
            if any(d.type == tipo for d in p.devices):
                for d in p.devices: d.use = d.type == tipo
                s.esc.cycles.device = 'GPU'; s.tarjeta = tipo; return

    def _camara(s, apertura, foco, campo, altura, distancia):
        d = bpy.data.cameras.new('camara'); o = bpy.data.objects.new('camara', d); s.esc.collection.objects.link(o); s.camara = s.esc.camera = o
        o.location = (0, -distancia, altura); s.apuntar(o)
        d.lens = 36 * distancia / campo; d.clip_end = 200
        d.dof.use_dof = apertura > 0
        if apertura: d.dof.aperture_fstop = d.lens / 1000 / apertura
        eje = -np.array(o.location) / np.linalg.norm(o.location)
        d.dof.focus_distance = float((np.array(foco) - np.array(o.location)).dot(eje))

    def apuntar(s, o, a=(0, 0, 0)):
        o.rotation_euler = (Vector(a) - o.location).to_track_quat('-Z', 'Y').to_euler()

    def _sol(s, nombre, de, fuerza, color, angulo):
        l = bpy.data.lights.new(nombre, 'SUN'); l.energy = fuerza; l.color = col(color); l.angle = math.radians(angulo)
        o = bpy.data.objects.new(nombre, l); s.esc.collection.objects.link(o); return hacia(o, de)

    def ventana(s, lugar, tam, fuerza, color="#ffffff", a=(0, 0, 0), nombre='ventana'):
        """Luz suave ovalada: da el reflejo grande y limpio."""
        l = bpy.data.lights.new(nombre, 'AREA'); l.shape = 'ELLIPSE'; l.size, l.size_y = tam; l.energy = fuerza; l.color = col(color)
        o = bpy.data.objects.new(nombre, l); s.esc.collection.objects.link(o); o.location = lugar; s.apuntar(o, a); return o

    def tamiz(s, patron, lado=4.5, lejos=2.5, nitidez=.6):
        """Lámina invisible entre el sol y el sujeto que lo deja pasar a manchas (luz de agua, sombra de hojas).
        patron(x, y) -> cuánta luz pasa; entre 0 y 1. nitidez: grados del sol (menos, más nítido)."""
        U, V = texeles(768, 768); m = Mat('tamiz')
        m.salir(m('BsdfTransparent', {'Color': m.foto(imagen('tamiz', patron((U - .5) * lado, (V - .5) * lado), dato=True))}))
        o = malla('tamiz', *rejilla(lambda u, v: np.stack([(u - .5) * lado, (v - .5) * lado, 0 * u], -1), 2, 2), material=m, en='luz')
        o.location = SOL * lejos; hacia(o, SOL)
        for k in ('camera', 'diffuse', 'glossy', 'transmission'): setattr(o, 'visible_' + k, False)
        s.sol.data.angle = math.radians(nitidez)

    def causticas(s, lentes, receptores):
        """Luz concentrada de verdad bajo las gotas grandes: lentes, sus objetos; receptores, donde cae. Sin esto el rocío sale gris."""
        s.sol.data.cycles.is_caustics_light = True; s.esc.cycles.caustics_refractive = True
        for o in lentes:
            o.cycles.is_caustics_caster = True
            for n in o.active_material.node_tree.nodes:  # su sombra ya la hace la luz concentrada
                if n.type == 'MATH': n.inputs[1].default_value = 0
        for o in receptores: o.cycles.is_caustics_receiver = True

    def _luces(s, sol, contraluz, relleno, cielo, suelo):
        s.sol = s._sol('sol', SOL, sol, "#fff0d8", 5)
        s.contraluz = s._sol('contraluz', CONTRALUZ, contraluz, "#ffe9c4", 9)
        s.ventana((3.6, -5.2, 5.2), (1.7, 1.5), 170, "#fff8ec")
        w = bpy.data.worlds.new('cielo'); s.esc.world = w; m = Mat('', w)
        g = m('TexCoord').outputs['Generated']; z = m('SeparateXYZ', {0: g}).outputs[2]
        c = m.rampa(m.op('MULTIPLY_ADD', z, .5, .5), [(0, col(suelo) * .5), (.44, suelo), (.52, "#e6f4fb"), (.66, "#8cc9f2"), (1, "#3f8fdc")])
        n = m('TexNoise', {'Vector': g, 'Scale': 2.2, 'Detail': 4.}).outputs[0]
        nube = m.op('MULTIPLY', m('MapRange', {0: n, 1: .52, 2: .68}).outputs[0], m('MapRange', {0: z, 1: .0, 2: .25}).outputs[0])
        s.fondo_del_mundo = m('Background', {'Color': m.color(nube, c, (1.15, 1.13, 1.1)), 'Strength': relleno})
        x = m('OutputWorld'); m.poner(x.inputs[0], s.fondo_del_mundo)

    def _telon(s, cielo, halo, fuerza, telon):
        """Fondo a 11 unidades: degradado, halo tibio del lado del sol y manchas anchas para que no sea un degradado de imprenta."""
        U, V = texeles(384, 384); x, z = (U - .5) * 14, (V - .5) * 14
        if telon is not None: c = telon(x, z)
        else:
            h = .5 + z / 6.2 + .10 * ruido(x * .35, z * .35, octavas=2, semilla=9)
            c = rampa(h, [(i / (len(cielo) - 1), k) for i, k in enumerate(cielo)])
            c = c * (1 + .16 * ruido(x * .5, z * .5, octavas=2, semilla=4))[..., None]
            c = c + (fuerza * np.exp(-((x - 2.1)**2 + (z - 2.3)**2) / 5.0))[..., None] * col(halo)
        p, k, uv = rejilla(lambda u, v: np.stack([(u - .5) * 14, 0 * u + 11, (v - .5) * 14], -1), 2, 2)
        s.telon = malla('telon', p, k, uv, brillo('telon', imagen('telon', np.clip(c, 0, 4))), 'fondo')

    def _bruma(s, fuerza):
        """Resplandor leve del lente en lo muy claro."""
        g = bpy.data.node_groups.new('revelado', 'CompositorNodeTree'); g.interface.new_socket('Image', in_out='OUTPUT', socket_type='NodeSocketColor')
        r = g.nodes.new('CompositorNodeRLayers'); b = g.nodes.new('CompositorNodeGlare'); o = g.nodes.new('NodeGroupOutput')
        for k, v in {'Type': 'Bloom', 'Threshold': .9, 'Strength': fuerza, 'Size': .55, 'Smoothness': .4, 'Maximum': 6.}.items(): b.inputs[k].default_value = v
        g.links.new(r.outputs[0], b.inputs[0]); g.links.new(b.outputs[0], o.inputs[0])
        s.esc.compositing_node_group = g; s.esc.render.use_compositing = True

    def luces_de_fondo(s, n=26, colores=("#fff6d8", "#ffffff"), fuerza=9., zona=((-2.6, 2.6), (5, 10), (-2.6, 2.6)), tam=(.02, .06), semilla=2, libre=0.):
        """Círculos de luz: chispas de verdad, muy desenfocadas. libre: radio alrededor del centro que se deja sin chispas."""
        r = np.random.default_rng(semilla); ms = [brillo('chispa', c, fuerza) for c in colores]; base = {}
        for _ in range(n):
            while True:
                p = [r.uniform(*k) for k in zona]
                if math.hypot(p[0], p[2]) >= libre: break
            i = r.integers(len(ms)); t = r.uniform(*tam)
            if i not in base: base[i] = o = esfera('chispa', p, 1., ms[i], 'fondo', 12)
            else: o = bpy.data.objects.new('chispa', base[i].data); coleccion('fondo').objects.link(o); o.location = p
            o.scale = (t,) * 3

    def terminar(s):
        d = Path(s.op.salida).resolve(); r = s.esc.render; r.image_settings.file_format = 'PNG'; r.image_settings.color_mode = 'RGB'
        armar = time.time() - s.inicio
        if s.op.que == 'forma': return s._forma(d)
        r.image_settings.color_depth = '8'
        ruta = d / ('maestros' if s.foto else 'pruebas') / f'{s.nombre}.png'; ruta.parent.mkdir(parents=True, exist_ok=True)
        r.filepath = str(ruta); t = time.time(); bpy.ops.render.render(write_still=True)
        print(f'{ruta.name}: {s.lado} px, {s.esc.cycles.samples} muestras, {s.tarjeta}; armar {armar:.1f} s, foto {time.time() - t:.1f} s')

    def _forma(s, d):
        """La forma sola, en barro, por delante, por un lado y por arriba."""
        f = bpy.data.collections.get('fondo')
        if f: f.hide_render = True
        m = Mat('barro'); m.salir(m('BsdfPrincipled', {'Base Color': (.5, .5, .5), 'Roughness': .45}))
        s.esc.view_layers[0].material_override = m.mat; s.camara.data.dof.use_dof = False
        r = s.esc.render; r.resolution_x = r.resolution_y = L = s.op.lado or 400; tiras = []; s.esc.cycles.samples = 32
        lejos = np.linalg.norm(s.camara.location)
        for k, lugar in enumerate(((0, -lejos, 0), (lejos, 0, 0), (0, -.01, lejos))):
            if k: s.camara.location = lugar; s.apuntar(s.camara)
            r.filepath = str(d / 'pruebas' / f'_{s.nombre}-{k}.png'); bpy.ops.render.render(write_still=True)
            i = bpy.data.images.load(r.filepath); a = np.empty(L * L * 4, np.float32); i.pixels.foreach_get(a); tiras.append(a.reshape(L, L, 4)); os.remove(r.filepath)
        i = bpy.data.images.new('tira', 3 * L, L); i.pixels.foreach_set(np.concatenate(tiras, 1).ravel())
        i.filepath_raw = str(d / 'pruebas' / f'{s.nombre}-forma.png'); i.file_format = 'PNG'; i.save()


# ---------- copias de entrega (fuera de Blender) ----------
def entregar(nombre, salida, app=None, pagina=None):
    from PIL import Image
    salida = Path(salida); m = Image.open(salida / 'maestros' / f'{nombre}.png').convert('RGB')
    app = Path(app or salida / 'entrega' / 'app'); pagina = Path(pagina or salida / 'entrega' / 'pagina')
    for carpeta, lado, tope, ext in ((app, 512, 90, 'jpg'), (pagina, 320, 24, 'webp')):
        carpeta.mkdir(parents=True, exist_ok=True); r = carpeta / f'{nombre}.{ext}'; chica = m.resize((lado, lado), Image.LANCZOS)
        for q in range(95, 40, -1):
            if ext == 'jpg': chica.save(r, quality=q, subsampling=0, optimize=True, progressive=True)
            else: chica.save(r, quality=q, method=6)
            if r.stat().st_size <= tope * 1000: break
        print(f'{r.name}: {lado} px, calidad {q}, {r.stat().st_size / 1000:.0f} KB')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description='Copias de entrega a partir del maestro')
    p.add_argument('que', choices=('entrega',)); p.add_argument('nombres', nargs='+')
    p.add_argument('--salida', default=os.environ.get('BURBUJA_AVATARES', 'salida/avatares')); p.add_argument('--app'); p.add_argument('--pagina')
    o = p.parse_args()
    for n in o.nombres: entregar(n, o.salida, o.app, o.pagina)
