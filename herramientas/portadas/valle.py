"""Dos campamentos frente a frente en un valle, con la última luz: madera y pieles de un lado, piedra del otro. Los une un puente mitad y mitad.

    blender -b --factory-startup -P valle.py -- --ancho 200 --muestras 48 --salida carpeta [--gris]
Diseño propio: torre de troncos con techo de pieles y torre redonda de piedra con hiedra y linterna de arcos; cada una guarda una luz arriba.
Estandartes lisos, azafrán y azul, sin símbolos.
"""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from foto import *

OJO = 8.5; r = np.random.default_rng(7)
f = Foto('valle', lente=32, alto=OJO, aire=Aire("#8ba6d2", 6500., bruma=(520., 3.6), tinte="#b3c4de"), fuerza=.85, exposicion=1.2, contraste=.55)


# ---------- suelo ----------
def rio(y): return 1.2 + 3.4 * np.sin(np.asarray(y) / 27. + .3) * suave(10, 60, y) + 10 * np.sin(np.asarray(y) / 95.) * suave(80, 220, y)
def media(y): return 5.2 + .8 * np.sin(np.asarray(y) / 11.) + .012 * np.asarray(y)


def _alto(x, y):
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float)); d = np.abs(x - rio(y)) - media(y)
    d = d + .9 * ruido(x * .23, y * .23, octavas=3, semilla=4); orilla = -1.2 + 2.6 * suave(-2.2, 3.2, d)
    ladera = .045 * np.clip(d - 3, 0, None) + 62 * suave(26, 230, np.abs(x) - .10 * y) + 26 * suave(140, 460, y) * suave(8, 90, np.abs(x - rio(y)))
    n = .35 * ruido(x * .09, y * .09, octavas=4, semilla=8) + 9 * ruido(x * .012, y * .012, octavas=4, semilla=9) * suave(34, 160, np.abs(x) - .05 * y)
    return orilla + ladera + n * suave(-1, 5, d)


_X, _Y = np.arange(-330, 330.1, .6), np.arange(5, 480, .6); _T = np.concatenate([_alto(_X[None], q[:, None]) for q in np.array_split(_Y, 8)])
def alto(x, y):
    """La altura del suelo, leída de una tabla: se pregunta miles de veces."""
    u, v = np.clip((np.asarray(x, float) + 330) / .6, 0, len(_X) - 1.01), np.clip((np.asarray(y, float) - 5) / .6, 0, len(_Y) - 1.01); i, j = u.astype(int), v.astype(int); u, v = u - i, v - j
    return (_T[j, i] * (1 - u) + _T[j, i + 1] * u) * (1 - v) + (_T[j + 1, i] * (1 - u) + _T[j + 1, i + 1] * u) * v


def suelo():
    def forma(u, v):
        y = 9 * np.exp(v * np.log(900 / 9.)); x = np.sign(u) * np.abs(u)**1.35 * (12 + .95 * y); return np.stack([x, y, _alto(x, y)], -1)
    m = M('suelo'); p = m('NewGeometry').outputs['Position']; n1 = m('TexNoise', {'Vector': p, 'Scale': .35, 'Detail': 6.}).outputs[0]; n2 = m('TexNoise', {'Vector': p, 'Scale': 5., 'Detail': 5.}).outputs[0]
    z = m('SeparateXYZ', {0: p}).outputs[2]; pasto = m.color(n1, "#46602a", "#83903f"); tierra = m.color(n2, "#4b4336", "#8f8470")
    c = m.color(m('MapRange', {0: m.op('ADD', z, m.op('MULTIPLY', n2, .8)), 1: 1.0, 2: 1.9}).outputs[0], tierra, pasto); c = m.color(m('MapRange', {0: n1, 1: .56, 2: .66}).outputs[0], c, tierra)
    m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .9, 'Normal': m.relieve(n2, .12)})); malla('suelo', *rejilla(forma, 420, 460, (-1, 1), (0, 1)), material=m)


def agua():
    m = M('agua'); p = m('NewGeometry').outputs['Position']; q = m('Mapping', {'Vector': p, 'Scale': (1., .32, 1.)})
    n = m('TexNoise', {'Vector': q, 'Scale': 1.5, 'Detail': 5., 'Distortion': .6}).outputs[0]
    m.salir(m('BsdfPrincipled', {'Base Color': "#0f2a35", 'Roughness': .05, 'IOR': 1.36, 'Normal': m.relieve(n, .026)}))
    malla('agua', *rejilla(lambda u, v: np.stack([u * (14 + v * .35), v, 0 * u], -1), 2, 60, (-1, 1), (5, 420)), material=m)


# ---------- montañas ----------
def montanas():
    def cresta(x, y, s): return sum(.5**i * (1 - np.abs(ruido(x * 2**i + 3 * i, y * 2**i, octavas=1, semilla=s + i)) * 2)**1.0 for i in range(7)) / 1.98
    def forma(u, v):
        a = u * math.radians(48); d = 1500 + 3600 * v; x, y = d * np.sin(a), d * np.cos(a); g = np.degrees(a)
        q = x / 900. + .25 * ruido(x / 500, y / 500, semilla=33), y / 900. + .25 * ruido(x / 500, y / 500, semilla=35)
        cumbre = curva([(-48, .62), (-30, .80), (-19, .62), (-8, .52), (2.4, 1.0), (9, .60), (17, .50), (27, .78), (48, .60)], g)
        perfil = suave(0, .42, v) * (1 - .55 * suave(.45, 1, v)); h = 1000 * cumbre * perfil * (.42 + .62 * np.clip(cresta(*q, 21), -.2, 1)) - 60
        return np.stack([x, y, h], -1)
    m = M('montaña'); g = m('NewGeometry'); z = m('SeparateXYZ', {0: g.outputs['Position']}).outputs[2]; nz = m('SeparateXYZ', {0: g.outputs['Normal']}).outputs[2]
    n = m('TexNoise', {'Vector': g.outputs['Position'], 'Scale': .012, 'Detail': 8.}).outputs[0]
    nieve = m.op('MULTIPLY', m('MapRange', {0: m.op('ADD', nz, m.op('MULTIPLY', n, .45)), 1: .76, 2: .84}).outputs[0], m('MapRange', {0: m.op('ADD', z, m.op('MULTIPLY', n, 300.)), 1: 170., 2: 330.}).outputs[0])
    c = m.color(nieve, m.color(n, "#33363f", "#6b6560"), "#f3f6fb"); m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .8, 'Normal': m.relieve(n, 24.)}))
    malla('montañas', *rejilla(forma, 760, 420, (-1, 1), (0, 1)), material=m)


# ---------- materiales de los campamentos ----------
def madera(nombre="madera", claro="#8a6a48", oscuro="#33241a"):
    m = M(nombre); q = m('Mapping', {'Vector': m('TexCoord').outputs['Object'], 'Scale': (9., 9., .8)}); n = m('TexNoise', {'Vector': q, 'Scale': 1.6, 'Detail': 7., 'Distortion': .4}).outputs[0]
    c = m.color(m('MapRange', {0: n, 1: .35, 2: .68}).outputs[0], oscuro, claro); c = m.color(m.op('MULTIPLY', m('ObjectInfo').outputs['Random'], .45), c, "#5b5248")
    return m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .78, 'Normal': m.relieve(n, .06)}))


def tela(nombre, color, luz, basto=60.):
    m = M(nombre); n = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': 1.1, 'Detail': 6.}).outputs[0]; c = m.color(m('MapRange', {0: n, 1: .3, 2: .75}).outputs[0], col(color) * .84, color)
    h = m('TexNoise', {'Vector': m('TexCoord').outputs['Object'], 'Scale': basto}).outputs[0]; b = m.relieve(h, .01)
    return m.salir(m.mezcla(.35, m('BsdfPrincipled', {'Base Color': c, 'Roughness': .85, 'Sheen Weight': .25, 'Normal': b}), m('BsdfTranslucent', {'Color': luz})))


def pieles():
    """Cueros y pieles de varios tonos encimados, con el pelo hacia abajo y la costura apenas visible."""
    m = M('pieles'); o = m('TexCoord').outputs['Object']; mueve = m('VectorMath', {0: o, 1: m('VectorMath', {0: m('TexNoise', {'Vector': o, 'Scale': .9, 'Detail': 3.}).outputs['Color'], 1: (1.3, 1.3, 1.3)}, operation='MULTIPLY')}, operation='ADD')
    v = m('TexVoronoi', {'Vector': mueve, 'Scale': .42}); b = m('TexVoronoi', {'Vector': mueve, 'Scale': .42}, feature='DISTANCE_TO_EDGE'); q = m('SeparateXYZ', {0: v.outputs['Color']}).outputs[0]
    pelo = m('TexNoise', {'Vector': m('Mapping', {'Vector': o, 'Scale': (14., 14., 2.2)}), 'Scale': 1.5, 'Detail': 6.}).outputs[0]; mancha = m('TexNoise', {'Vector': o, 'Scale': 1.3, 'Detail': 7.}).outputs[0]
    c = m.rampa(q, [(0, "#4a3c30"), (.4, "#7d6a55"), (.75, "#a3937c"), (1, "#5e4a38")]); c = m.color(m('MapRange', {0: mancha, 1: .4, 2: .7, 4: .6}).outputs[0], c, "#3a2d23"); c = m.color(m.op('MULTIPLY', pelo, .45), c, "#c0b196")
    costura = m('MapRange', {0: b.outputs['Distance'], 1: 0., 2: .05}).outputs[0]; c = m.color(m('MapRange', {0: costura, 3: .55, 4: 0.}).outputs[0], c, "#241a13")
    return m.salir(m.mezcla(.12, m('BsdfPrincipled', {'Base Color': c, 'Roughness': .85, 'Sheen Weight': .2, 'Normal': m.relieve(m.op('ADD', m.op('MULTIPLY', costura, .5), m.op('MULTIPLY', pelo, .6)), .07)}), m('BsdfTranslucent', {'Color': "#c08a55"})))


def sillares(nombre, vuelta, alto_, hilada=.46):
    """Muro de piedra labrada a mano: hiladas de distinto alto y bloques de distinto largo."""
    U, V = np.meshgrid((np.arange(1400) + .5) / 1400, (np.arange(1400) + .5) / 1400); s, z = U * vuelta, V * alto_; z = z + .05 * ruido(s * .8, z * .8, octavas=2, semilla=6)
    k = np.floor(z / hilada); az = estudio._azar(k, k * 0, semilla=3); n = np.maximum(np.round(vuelta / (.62 + .45 * az)), 3); q = U * n + az * 7; b = np.floor(q) % n
    dx = np.minimum(q % 1, 1 - q % 1) * vuelta / n; dz = np.minimum(z / hilada % 1, 1 - z / hilada % 1) * hilada; d = np.minimum(dx, dz) + .018 * ruido(s * 5, z * 5, octavas=3, semilla=2)
    tono = estudio._azar(b, k, semilla=11); cara = suave(.0, .075, d) * (.8 + .4 * tono) + .16 * ruido(s * 3, z * 3, octavas=4, semilla=5)
    c = mezclar3(tono, ("#7d7f86", "#a39a8c", "#5f646f")) * (1 + .28 * ruido(s * 2.2, z * 2.2, octavas=5, semilla=8))[..., None]; c = c * (.35 + .65 * suave(0, .05, d))[..., None]
    humedo = np.clip(1 - z / 5 + .5 * ruido(s * .5, z * .3, octavas=4, semilla=14), 0, 1)[..., None]; c = c * (1 - .55 * humedo) + col("#3e4a28") * .55 * humedo
    m = M(nombre); return m.salir(m('BsdfPrincipled', {'Base Color': m.foto(estudio.imagen(nombre, c)), 'Roughness': .82, 'Normal': m.relieve(m.foto(estudio.imagen(nombre + '-alto', cara, True)), .07)}))


def labrada(nombre, redonda):
    """La misma piedra para repisas, arcos, muralla y puente: hiladas por rumbo si la pieza es redonda, o a lo largo si es recta."""
    m = M(nombre); x, y, z = [m('SeparateXYZ', {0: m('TexCoord').outputs['Object']}).outputs[i] for i in range(3)]; n = m('TexNoise', {'Vector': m('NewGeometry').outputs['Position'], 'Scale': 1.7, 'Detail': 9.}).outputs[0]
    s = m.op('MULTIPLY', m.op('ARCTAN2', y, x), 3.6) if redonda else m.op('ADD', x, m.op('MULTIPLY', y, .8)); v = m('CombineXYZ', {0: m.op('ADD', s, m.op('MULTIPLY', n, .10)), 1: m.op('ADD', z, m.op('MULTIPLY', n, .10))})
    b = m('TexBrick', {'Vector': v, 'Color1': "#7c7d82", 'Color2': "#aaa08f", 'Mortar': "#35332f", 'Scale': 1., 'Mortar Size': .022, 'Mortar Smooth': .5, 'Brick Width': .95, 'Row Height': .46}); c = m.color(m('MapRange', {0: n, 1: .35, 2: .7, 4: .75}).outputs[0], b.outputs['Color'], "#5a584f")
    return m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .85, 'Normal': m.relieve(m.op('SUBTRACT', m.op('MULTIPLY', n, .9), m.op('MULTIPLY', b.outputs['Fac'], .7)), .09)}))


def mezclar3(t, c): return rampa(t, [(i / (len(c) - 1), k) for i, k in enumerate(c)])


def brasa(nombre, color="#ff9a3c", fuerza=3.6): m = M(nombre); return m.salir(m('Emission', {'Color': color, 'Strength': fuerza}), aire=False)


# ---------- madera y pieles ----------
def tronco(largo, radio, punta=0., n=11, semilla=0):
    def forma(u, v):
        a = u * 2 * np.pi; k = 1 + .07 * ruido(np.cos(a) * 1.4, np.sin(a) * 1.4, v * largo * .6, octavas=3, semilla=semilla)
        q = radio * k * (1 - .10 * v) * np.where(v * largo > largo - punta, np.clip((largo - v * largo) / max(punta, 1e-6), .03, 1), 1); return np.stack([np.cos(a) * q, np.sin(a) * q, v * largo], -1)
    p, c, uv = rejilla(forma, n + 1, 26 if punta else 10); t = np.stack([np.arange(n - 1) * 0, *(np.arange(n - 1) + k for k in (0, 1))], 1)
    return p, c, uv


def viga(modelo, a, b, largo, en='copias'):
    """Un tronco del modelo (de `largo` metros) entre dos puntos."""
    a, b = np.array(a, float), np.array(b, float); o = poner(modelo, a, en=en); hacia(o, b - a, r.uniform(0, 6)); o.scale = (1, 1, np.linalg.norm(b - a) / largo); return o


def cuelga(nombre, puntos, alto_, material, onda=.30, semilla=1, corte=.0):
    """Un estandarte: cuelga de la línea de puntos, con pliegues que se abren hacia abajo. corte: cuánto sube la orilla por los lados."""
    P = np.array(puntos, float); L = np.append(0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))); L /= L[-1]; t = P[-1] - P[0]; nor = np.array([t[1], -t[0], 0]) / np.hypot(t[0], t[1])
    def forma(u, v):
        q = np.stack([np.interp(u, L, P[:, i]) for i in range(3)], -1); fondo = alto_ * (1 - corte * np.abs(2 * u - 1)**1.5)
        z = v * fondo; h = onda * (np.sin(u * 13 + 1.5 * v + semilla) * (.25 + .75 * v) + .8 * ruido(u * 2.3, v * 2.5, semilla=semilla) * v)
        q = q + nor * h[..., None]; q[..., 2] -= z; q[..., 0] += (u - .5) * -.12 * v; return q
    return malla(nombre, *rejilla(forma, 60, 90), material=material)


def torre_de_troncos(x, y, tam=1., bandera=None, mira=.25, frente=True):
    z = float(alto(x, y)) - .3; e = lambda p: tuple(np.array([x, y, z]) + girar(np.array(p, float) * tam, z=math.degrees(mira)))
    L = lambda a, b, g=TRONCO: viga(g, e(a), e(b), 6.)
    A, B, H = 2.7, 2.15, 14.
    for lado in range(4):                                                # el cuerpo: troncos parados, un poco vencidos hacia adentro
        for i in range(11):
            s = -1 + 2 * i / 10; q = lambda m: girar((s * m, -m, 0), z=90 * lado)
            a, b = q(A), q(B); L((a[0], a[1], 0), (b[0], b[1], H + r.uniform(-.15, .25)))
        for h, m in ((3.2, 2.62), (8.2, 2.45), (12.9, 2.28)):                 # fajas
            a, b = girar((-m - .75, -m - .2, h), z=90 * lado), girar((m + .75, -m - .2, h + .02), z=90 * lado); L(a, b, DELGADO)
    for i in range(12): s = -3 + 6 * i / 11; L((s, -3.7, H + .15), (s, 3.7, H + .15), DELGADO)
    for lado in range(4):
        q = lambda *p: girar(p, z=90 * lado)
        L(q(-3.7, -3.3, H + .42), q(3.7, -3.3, H + .42)); L(q(-3.5, -3.3, H + 1.75), q(3.5, -3.3, H + 1.75), DELGADO); L(q(-2.15, -2.15, H - 3.2), q(-3.3, -3.3, H + .3), DELGADO)
        for i in range(12): s = -3.2 + 6.4 * i / 11; L(q(s, -3.3, H + .3), q(s + r.uniform(-.05, .05), -3.3, H + 1.75 + r.uniform(.0, .22)), DELGADO)
        L(q(-3., -3., H), q(-2.75, -2.75, H + 4.9)); L(q(-3.4, -3.4, H + 3.6), q(.62, .62, H + 10.6), DELGADO)      # poste y vara del techo, que se cruza arriba
        L(q(-3.6, -2.95, H + 4.35), q(3.6, -2.95, H + 4.35), DELGADO)
    def techo(u, v):
        a = u * 2 * np.pi; cuad = 1 / np.maximum(np.abs(np.cos(a)), np.abs(np.sin(a))); cuad = 1 + .80 * (cuad - 1); R = 4.15 * (1 - v)**1.0 * cuad + .25; vence = -.55 * np.sin(np.pi * v) * (1 - .8 * np.abs(np.sin(2 * a))**2)
        orla = (1 - v)**6 * (.35 * ruido(np.cos(a) * 3, np.sin(a) * 3, semilla=5) - .35 * (1 - np.abs(np.sin(2 * a)))); return np.stack([np.cos(a) * R, np.sin(a) * R, H + 3.7 + 6. * v + vence + orla + .06 * ruido(np.cos(a) * 4, np.sin(a) * 4, v * 5, semilla=6)], -1)
    p, c, uv = rejilla(techo, 160, 50); malla('techo', p * tam, c, uv, PIEL).matrix_world = __import__('mathutils').Matrix.Translation((x, y, z)) @ __import__('mathutils').Matrix.Rotation(mira, 4, 'Z')
    f.foco(e((0, 0, H + 2.6)), 260 * tam**2, "#ffa04e", .5); o = esfera('farol', e((-1.2, -3.0, H + 2.7)), .22 * tam, FUEGO)
    if bandera: L((-1.75, -3.95, H + .15), (1.75, -3.95, H + .15), DELGADO); cuelga('estandarte-azafrán', [e((-1.5, -4.02, H + .1)), e((1.5, -4.02, H + .1))], bandera * tam, AZAFRAN, semilla=3, corte=.10)


def empalizada(puntos, alto_=4.6):
    P = np.array(puntos, float); L = np.append(0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))); n = int(L[-1] / .46)
    for d in np.linspace(0, L[-1], n):
        x, y = np.interp(d, L, P[:, 0]), np.interp(d, L, P[:, 1]); z = float(alto(x, y)) - .4
        o = poner(POSTE, (x, y, z), (r.normal(0, .025), r.normal(0, .025), r.uniform(0, 6)), 1.); o.scale = (1, 1, (alto_ + r.uniform(-.35, .35)) / 5.)


def tienda(x, y, radio=3., altura=4.4, giro=0., luz=70.):
    z = float(alto(x, y)) - .1; n = 9
    def forma(u, v):
        a = u * 2 * np.pi; costilla = np.abs(np.cos(a * n / 2)); R = radio * (1 - v)**.72 * (.90 + .10 * costilla) * (1 + .03 * ruido(np.cos(a) * 3, np.sin(a) * 3, v * 3, semilla=2)) + .12
        return np.stack([np.cos(a) * R, np.sin(a) * R, altura * (v - .05 * np.sin(np.pi * v) * (1 - costilla))], -1)
    p, c, uv = rejilla(forma, 100, 36); v = uv[c].mean(1); puerta = (np.abs(v[:, 0] - .75) < .055 * (1 - v[:, 1] / .5)); o = malla('tienda', p, c[~puerta], None, PIEL); o.location = (x, y, z); o.rotation_euler = (0, 0, giro)
    for i in range(n): a = 2 * np.pi * i / n + giro; viga(DELGADO, (x + .5 * np.cos(a), y + .5 * np.sin(a), z + altura * .86), (x - .5 * np.cos(a + .3), y - .5 * np.sin(a + .3), z + altura * 1.22), 6.)
    f.foco((x, y, z + 1.4), luz, "#ffb060", .4)


# ---------- piedra ----------
def torre_de_piedra(x, y, radio=3.3, altura=21., bandera=None, hiedra=0, mira=-.3):
    z = float(alto(x, y)) - .5; m = PIEDRA
    def cuerpo(u, v): a = u * 2 * np.pi; R = radio * (1 + .16 * (1 - v)**3); return np.stack([np.cos(a) * R, np.sin(a) * R, v * altura], -1)
    en = lambda o: setattr(o, 'location', (x, y, z)) or o
    en(malla('torre', *rejilla(cuerpo, 121, 60), material=m)); R = radio + .55
    # remate: repisa, linterna de ocho arcos con la luz adentro y techo bajo con pasto encima
    def torno(nombre, perfil, material, liso=False):
        P = np.array(perfil); k = range(len(P)); o = en(malla(nombre, *rejilla(lambda u, v: np.stack([np.cos(u) * np.interp(v, k, P[:, 0]), np.sin(u) * np.interp(v, k, P[:, 0]), np.interp(v, k, P[:, 1])], -1), 121, len(P), (0, 2 * np.pi), (0, len(P) - 1)), material=material))
        if not liso: o.data.shade_flat()
    h = altura; torno('repisa', [(radio - .05, h - 1.3), (radio + .15, h - 1.2), (radio + .5, h - .5), (R + .1, h - .45), (R + .1, h - .1), (R - .05, h - .05), (R - .05, h + .75), (R + .05, h + .8), (R + .05, h + .98), (R - .4, h + .98), (R - .42, h), (0, h)], LISA)
    n, Rl, H, vano = 8, radio - .15, 3.5, .66; t = np.linspace(0, 2 * np.pi, n * 24 + 1); c = np.abs((t * n / 2 / np.pi) % 1 - .5) * 2; arco = np.where(c < vano, h + H - 1.30 + 1.05 * np.sqrt(np.clip(1 - (c / vano)**2, 0, 1)), h)       # hasta dónde sube el hueco en cada rumbo
    k = len(t); i = np.arange(k - 1); aro = lambda q, z: np.stack([np.cos(t) * q, np.sin(t) * q, z + 0 * t], -1); tiras = lambda a, b: malla('linterna', np.concatenate([a, b]), np.stack([i, i + 1, i + k + 1, i + k], 1), material=LISA)
    for a, b in ((aro(Rl, arco), aro(Rl, h + H)), (aro(Rl - .55, h + H), aro(Rl - .55, arco)), (aro(Rl - .55, arco), aro(Rl, arco))): en(tiras(a, b)).data.shade_flat()
    torno('alero', [(0, h + H - .02), (Rl + .55, h + H - .05), (Rl + .75, h + H + .02), (Rl + .75, h + H + .28), (Rl + .5, h + H + .34)], LISA)
    torno('techo-vivo', [(Rl + .70, h + H + .28), (Rl + .45, h + H + .62), (Rl * .72, h + H + 1.45), (Rl * .38, h + H + 2.15), (.30, h + H + 2.5), (0, h + H + 2.6)], VIVO, True)
    k = 5200; g, q = r.uniform(0, 6.28, k), r.uniform(.05, 1, k)**.5; b = np.stack([np.cos(g) * q * (Rl + .55), np.sin(g) * q * (Rl + .55), h + H + .45 + 2.0 * (1 - q)], -1); en(malla('pasto-techo', *navajas(b, np.stack([np.cos(g) * .5, np.sin(g) * .5, 1 + 0 * g], -1) + r.normal(0, .25, (k, 3)), r.uniform(.25, .6, k), .05), material=HIERBA))
    en(esfera('lumbre', (0, 0, 0), .42, FUEGO)).location = (x, y, z + h + 1.95); f.foco((x, y, z + h + 1.9), 420, "#ffb468", .4)
    frente = math.atan2(-y, -x)
    for h, g in ((.74, .66), (.48, .55), (.20, .20)):                            # ventanas angostas con luz adentro
        a = frente + g; k = radio * (1 + .16 * (1 - h)**3); c = np.array([math.cos(a), math.sin(a), 0]) * (k + .015); t = np.array([-math.sin(a), math.cos(a), 0]); v = np.array([0, 0, 1.])
        for mat, w, H, s in ((LISA, .42, 1.95, .02), (FUEGO, .21, 1.6, .05)):
            B = np.linspace(0, np.pi, 9); q = [c + t * -w, *[c + t * (-w * np.cos(b)) + v * (H - w + w * np.sin(b)) for b in B], c + t * w]; q = [p + (0, 0, h * altura) + c / k * s for p in q]
            q = np.array(q); o = malla('ventana', np.vstack([q, q.mean(0)]), [(i, (i + 1) % len(q), len(q)) for i in range(len(q))], material=mat); en(o)
        f.foco(np.array([x, y, z + h * altura + 1]) + c / k * (k + .7), 14, "#ffb060", .2)
    if bandera:
        A = np.linspace(-.40, .40, 9) + frente + mira; k = R + .16; cuelga('estandarte-azul', [(x + math.cos(a) * k, y + math.sin(a) * k, z + altura - .1) for a in A], bandera, AZUL, semilla=8, corte=.10)
        viga(DELGADO, *[(x + math.cos(a) * k * 1.02, y + math.sin(a) * k * 1.02, z + altura - .05) for a in (A[0] - .06, A[-1] + .06)], 6.)
    if hiedra:                                                       # hojas sobre la piedra, más tupidas abajo y del lado del río
        k = 26000; v = r.uniform(0, 1, k)**1.7 * .82; a = r.uniform(-1.9, 1.9, k); vive = ruido(a * 1.6 + 5, v * 5, octavas=4, semilla=21) + .55 - 1.25 * v - .35 * np.abs(a + .9) > 0; v, a = v[vive], a[vive] + frente; R = radio * (1 + .16 * (1 - v)**3) + r.uniform(.02, .20, len(v))
        fuera = np.stack([np.cos(a), np.sin(a), 0 * a], -1); b = fuera * R[:, None]; b[:, 2] = v * altura; va = fuera * .55 + r.normal(0, .55, b.shape) - (0, 0, .5); va /= np.linalg.norm(va, axis=1, keepdims=True); en(malla('hiedra', *navajas(b, va, r.uniform(.16, .30, len(b)), .17, (0, 0, -.2)), material=HIEDRA))


def muralla(puntos, altura=6.5, grueso=1.1):
    P = np.array(puntos, float); L = np.append(0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))); n = int(L[-1] / 1.5); d = np.linspace(0, L[-1], n + 1); X, Y = [np.interp(d, L, P[:, i]) for i in (0, 1)]; Z = np.array([float(alto(x, y)) for x, y in zip(X, Y)]); Z = np.convolve(np.pad(Z, 3, 'edge'), np.ones(7) / 7, 'valid')
    for i in range(n):
        a, b = np.array([X[i], Y[i]]), np.array([X[i + 1], Y[i + 1]]); t = (b - a) / np.linalg.norm(b - a); nor = np.array([-t[1], t[0]]) * grueso / 2; h = altura + (1.15 if i % 2 else 0)
        q = [(*(p + s * nor), z) for z in (Z[i] - 1, Z[i] + h) for p, s in ((a, -1), (b, -1), (b, 1), (a, 1))]; o = malla('muralla', q, [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)], material=MURO); o.data.shade_flat()


# ---------- puente: medio de madera, medio de piedra ----------
def puente(y=60.):
    c = float(rio(y)); w = 1.5; a, b = c - 9.5, c + 9.5; piso = lambda x: 2.6 + 2.2 * (1 - ((x - c) / 9.5)**2)
    arco = lambda x: np.where(np.abs(x - c - .2) < 6.4, 3.75 * np.sqrt(np.clip(1 - ((x - c - .2) / 6.4)**2, 0, 1)) + .1, -1.)
    X = np.linspace(c + .1, b + 2, 60); arriba, abajo = piso(X) + .0, np.minimum(arco(X), piso(X) - .45); P, C = [], []
    for s in (-w, w):
        for q in (abajo, arriba + .75): P.append(np.stack([X, y + s + 0 * X, q], -1))
    P = np.concatenate(P); n = len(X); i = np.arange(n - 1)
    for p, q in ((0, 1), (3, 2), (2, 0), (1, 3)): C.append(np.stack([p * n + i, p * n + i + 1, q * n + i + 1, q * n + i], 1))
    C = np.concatenate(C + [np.array([[0, n, 3 * n, 2 * n]])]); malla('puente-piedra', P, C, material=MURO).data.shade_flat()
    for x in np.arange(a - 1, c + .1, .34): viga(DELGADO, (x, y - w - .25, piso(x)), (x + r.normal(0, .03), y + w + .25, piso(x)), 6.)
    for s in (-w, w):
        Q = np.linspace(a - 1, c + .2, 6)
        for p, q in zip(Q, Q[1:]): viga(TRONCO, (p, y + s, piso(p) - .3), (q, y + s, piso(q) - .3), 6.); viga(DELGADO, (p, y + s, piso(p) + 1.05), (q, y + s, piso(q) + 1.05), 6.)
        for p in Q: viga(DELGADO, (p, y + s, piso(p) - .3), (p, y + s, piso(p) + 1.2), 6.)
        for p in (c - 6.2, c - 2.6): viga(TRONCO, (p, y + s * 1.15, -1.3), (p + .15, y + s, piso(p) - .3), 6.)
        viga(DELGADO, (c - 6.2, y + s * 1.1, .3), (c - 2.6, y + s, piso(c - 2.6) - .5), 6.); viga(DELGADO, (c - 2.6, y + s * 1.1, .3), (c - 6.2, y + s, piso(c - 6.2) - .5), 6.)


# ---------- naturaleza ----------
def conifera(nombre, H, semilla):
    q = np.random.default_rng(semilla); B, V, L, A, D = [], [], [], [], []
    for z in np.arange(.08 * H, H * .985, H / 46) + q.uniform(-.012, .012, 42)[:len(np.arange(.08 * H, H * .985, H / 46))] * H:
        k = max(1 - z / H, .01); largo = H * .20 * k**.75 + .05 * H * .3
        for a in q.uniform(0, 2 * np.pi) + np.arange(7) * 2 * np.pi / 7 + q.normal(0, .2, 7):
            l = largo * q.uniform(.45, 1.2); d = np.array([math.cos(a), math.sin(a), .18 * (1 - 2.2 * k)]); d /= np.linalg.norm(d); t = np.array([-math.sin(a), math.cos(a), 0]); s = np.linspace(.12, .97, 9)
            eje = np.array([0, 0, z]) + l * (d * s[:, None] + np.array([0, 0, -.34]) * s[:, None]**2); B.append([[0, 0, z]]); V.append([d]); L.append([l]); A.append([.10 * l + .05]); D.append([[0, 0, -.34]])
            for g in (-1, 1): B.append(eje); V.append((d * .75 + g * t * .8 + q.normal(0, .12, (9, 3)))); L.append(l * .42 * (1.08 - s)); A.append(np.full(9, .055 * H / 9)); D.append(np.tile([0, 0, -.45], (9, 1)))
    B, V, L, A, D = [np.concatenate(i) for i in (B, V, L, A, D)]; p = navajas(B, V, L, A, D, k=3); t = tubo([(0, 0, -.5), (0, 0, H * .5), (0, 0, H)], [.018 * H, .011 * H, 0], 7, 8)
    m = M(nombre); g = m('ObjectInfo').outputs['Random']; c = m.color(g, "#1d3222", "#3b4f2a"); m.salir(m.mezcla(.18, m('BsdfPrincipled', {'Base Color': c, 'Roughness': .75}), m('BsdfTranslucent', {'Color': "#5d7a34"})))
    P, C = juntar([p, t]); return guardado(malla(nombre, P, C, material=m))


def bosque():
    M3 = [conifera(f'pino{i}', h, 40 + i) for i, h in enumerate((15., 12., 17.))]; k = 9000; y = 70 * np.exp(r.uniform(0, 1.9, k)); x = r.uniform(-1, 1, k) * (20 + .62 * y); d = np.abs(x - rio(y)) - media(y)
    va = (d > 8 + .05 * y) & ((np.abs(x) > 34) | (y > 118)) & (ruido(x * .02, y * .02, octavas=2, semilla=17) + .35 * suave(20, 90, np.abs(x)) > -.02); x, y = x[va][:1500], y[va][:1500]; n = 0
    for x, y, z, g, e in zip(x, y, alto(x, y) - .2, r.uniform(0, 6, k), r.uniform(.6, 1.15, k)): poner(M3[n % 3], (x, y, z), (0, 0, g), e); n += 1
    for x, y, e in ((-31, 74, 1.1), (-35, 66, .9), (34, 72, 1.05), (31, 62, .8), (-27.5, 58, .75), (38, 80, 1.2)): poner(M3[n % 3], (x, y, float(alto(x, y)) - .2), (0, 0, x), e); n += 1


def pasto():
    m = M('pasto'); g = m('ObjectInfo').outputs['Random']; c = m.color(g, "#5f8030", "#b3b358"); m.salir(m.mezcla(.35, m('BsdfPrincipled', {'Base Color': c, 'Roughness': .6}), m('BsdfTranslucent', {'Color': "#a7b04a"}))); matas = []
    for i in range(3):
        n = 110; a = r.uniform(0, 6.28, n); q = r.uniform(0, 1, n)**.5 * .42; b = np.stack([np.cos(a) * q, np.sin(a) * q, 0 * a - .05], -1); va = np.stack([np.cos(a) * .35, np.sin(a) * .35, 1 + 0 * a], -1) + r.normal(0, .2, (n, 3)); matas.append(guardado(malla('mata', *navajas(b, va, r.uniform(.22, .62, n), .022, (.25, 0, -.32)), material=m)))
    k = 16000; y = 15 * np.exp(r.uniform(0, 1.75, k)); x = r.uniform(-1, 1, k) * (3 + .42 * y); va = np.abs(x - rio(y)) - media(y) > .9 + r.uniform(0, 1.4, k); x, y = x[va][:9000], y[va][:9000]
    for n, (x, y, z, g, e) in enumerate(zip(x, y, alto(x, y), r.uniform(-.6, .6, k), r.uniform(.7, 1.5, k))): poner(matas[n % 3], (x, y, z), (0, 0, g), e)


def piedras():
    m = M('canto'); p = m('TexCoord').outputs['Object']; n = m('TexNoise', {'Vector': p, 'Scale': 3., 'Detail': 7.}).outputs[0]; nz = m('SeparateXYZ', {0: m('NewGeometry').outputs['Normal']}).outputs[2]
    c = m.color(n, "#4d5056", "#a09a90"); c = m.color(m.op('MULTIPLY', m('MapRange', {0: m.op('ADD', nz, n), 1: 1.05, 2: 1.4}).outputs[0], .7), c, "#4f5f2a"); m.salir(m('BsdfPrincipled', {'Base Color': c, 'Roughness': .7, 'Normal': m.relieve(n, .06)})); modelos = []
    for k in range(5):
        def forma(u, v, k=k):
            d = np.stack([np.sin(v) * np.cos(u), np.sin(v) * np.sin(u), np.cos(v)], -1); g = 1 + .42 * ruido(*(d[..., i] * 1.3 for i in range(3)), octavas=4, semilla=60 + k); return d * g[..., None] * (1, .8, .6)
        q, c, uv = rejilla(forma, 41, 21, (0, 2 * np.pi), (0, np.pi)); modelos.append(guardado(malla('canto', q, c[:, ::-1], uv, m)))
    for i in range(520):
        y = 14 * math.exp(r.uniform(0, 1.9)); l = r.choice((-1, 1)); x = float(rio(y)) + l * (float(media(y)) + r.normal(-.6, 1.1)); e = .12 + .75 * r.uniform()**3.5; poner(modelos[i % 5], (x, y, max(float(alto(x, y)), -.25) + .1 * e), (r.uniform(-.3, .3), r.uniform(-.3, .3), r.uniform(0, 6)), e)
    for x, y, e in ((-3.4, 17.5, 1.0), (-4.6, 19.4, .7), (6.3, 21., 1.15), (4.9, 23.6, .6), (.6, 30., .5), (2.3, 34., .7)): poner(modelos[int(y) % 5], (x, y, max(float(alto(x, y)), -.2)), (0, .1, x), e)


def tapa_el_sol():
    """La montaña de la izquierda, fuera de cuadro: deja el valle en sombra y solo dora lo alto."""
    a, b = [math.radians(q) for q in SOL]; lejos = 420.; d = np.array([math.sin(a), math.cos(a)]); t = np.array([-d[1], d[0]]); base = np.array([0, 48.]) + d * lejos
    def forma(u, v): p = base + t * u[..., None]; h = lejos / math.cos(0) * math.tan(b) + 15.5 + 3.5 * ruido(u * .03, semilla=3); return np.stack([p[..., 0], p[..., 1], v * h - 5], -1)
    m = Mat('negro'); m.salir(m('BsdfDiffuse', {'Color': (0, 0, 0)})); o = malla('ladera', *rejilla(forma, 200, 2, (-330, 330), (0, 1)), material=m); o.visible_camera = o.visible_diffuse = o.visible_glossy = o.visible_transmission = False


SOL = (-126, 10)
MADERA = madera(); PIEL = pieles(); AZAFRAN = tela('azafrán', "#f09a1e", "#ffbe4a"); VIVO = M('vivo'); VIVO.salir(VIVO('BsdfPrincipled', {'Base Color': "#46552a", 'Roughness': .9})); HIERBA = M('hierba'); HIERBA.salir(HIERBA.mezcla(.35, HIERBA('BsdfPrincipled', {'Base Color': "#768038", 'Roughness': .6}), HIERBA('BsdfTranslucent', {'Color': "#b3b04a"}))); AZUL = tela('azul', "#2473d8", "#4fa4ff"); FUEGO = brasa('fuego')
PIEDRA = sillares('piedra', 21., 21.); LISA, MURO = labrada('lisa', True), labrada('muro', False)
HIEDRA = M('hiedra'); HIEDRA.salir(HIEDRA.mezcla(.3, HIEDRA('BsdfPrincipled', {'Base Color': "#35501f", 'Roughness': .5}), HIEDRA('BsdfTranslucent', {'Color': "#7c9a35"})))
TRONCO, DELGADO, POSTE = [guardado(malla(n, *tronco(l, q, p, semilla=i), material=MADERA)) for i, (n, l, q, p) in enumerate((('tronco', 6., .27, 0), ('delgado', 6., .13, 0), ('poste', 5., .23, .8)))]

paso = lambda q: print(f'  {q}: {time.time() - f.inicio:.0f} s', flush=True)
suelo(); agua(); montanas(); tapa_el_sol(); paso('paisaje')
torre_de_troncos(-11.9, 46, 1., bandera=9.5); torre_de_troncos(-17.6, 104, .95, bandera=8., mira=.1); empalizada([(-14.8, 45), (-24, 40)]); empalizada([(-8.6, 66), (-7.2, 78), (-9.5, 96), (-13.4, 103)], 2.6)
for x, y, R, h, g in ((-11.2, 69, 2.7, 4.3, .4), (-12.6, 83, 3.2, 5.0, .1), (-17.5, 74, 2.8, 4.4, .9), (-20, 90, 3., 4.6, .3), (-13., 96, 2.6, 4.2, .6)): tienda(x, y, R, h, g)
torre_de_piedra(12.6, 46, altura=18.5, bandera=9.5, hiedra=1); torre_de_piedra(15.6, 104, 2.9, 17., bandera=8.); torre_de_piedra(30, 170, 3.2, 20., bandera=9.); muralla([(11.6, 50.5), (11.8, 62), (12.6, 80), (14.4, 101)], 4.6); muralla([(17, 107), (29, 166)], 5.); muralla([(15.8, 45.5), (28, 41)], 5.)
paso('campamentos'); puente(); bosque(); pasto(); piedras(); paso('naturaleza'); f.sol(SOL, 12., "#ffb05c", 1.); f.terminar()
